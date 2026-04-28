use reqwest::{cookie::Jar, Client, Method, header};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use once_cell::sync::Lazy;

// Cliente global forçado para HTTP/1.1 (máxima compatibilidade com Brokers antigos)
static COOKIE_JAR: Lazy<Arc<Jar>> = Lazy::new(|| Arc::new(Jar::default()));
static CLIENT: Lazy<Client> = Lazy::new(|| {
    let mut headers = header::HeaderMap::new();
    headers.insert(header::USER_AGENT, header::HeaderValue::from_static("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"));
    headers.insert(header::CONNECTION, header::HeaderValue::from_static("keep-alive"));

    Client::builder()
        .cookie_provider(Arc::clone(&COOKIE_JAR))
        .danger_accept_invalid_certs(true)
        .default_headers(headers)
        .http1_only() // FORÇA HTTP/1.1 para compatibilidade com Cloud Broker
        .tcp_keepalive(std::time::Duration::from_secs(60))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap()
});

const KEYRING_SERVICE: &str = "totvs-protheus-tauri-client";
const KEYRING_USER: &str = "session-token";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProtheusRequestPayload {
    base_url: String,
    endpoint: String,
    method: String,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
    body: Option<Value>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProtheusResponsePayload {
    status: u16,
    status_text: String,
    body: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProtheusLoginPayload {
    base_url: String,
    login_endpoint: String,
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProtheusLoginResponsePayload {
    status: u16,
    status_text: String,
    token: Option<String>,
    body: Value,
}

fn parse_json_or_text(text: String) -> Value {
    serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text))
}

fn extract_token(body: &Value) -> Option<String> {
    let candidates = [
        body.get("token"),
        body.get("access_token"),
        body.get("jwt"),
        body.get("bearerToken"),
        body.get("id_token"),
    ];

    candidates
        .into_iter()
        .flatten()
        .find_map(|value| value.as_str().map(str::trim).map(ToString::to_string))
        .filter(|value| !value.is_empty())
}

#[tauri::command]
async fn protheus_request(
    payload: ProtheusRequestPayload,
) -> Result<ProtheusResponsePayload, String> {
    let method = Method::from_bytes(payload.method.trim().to_uppercase().as_bytes())
        .map_err(|e| format!("Metodo invalido: {e}"))?;

    let base = payload.base_url.trim().trim_end_matches('/');
    let endpoint = payload.endpoint.trim().trim_start_matches('/');
    let url = format!("{base}/{endpoint}");

    let mut request = CLIENT.request(method, &url).header("Accept", "application/json");

    let mut real_body = payload.body;
    if let Some(body) = real_body.as_mut() {
        if let Some(env) = body.get("environment").and_then(|v| v.as_str()) {
            if let Ok(env_header) = header::HeaderValue::from_str(env) {
                request = request.header("tenantId", env_header.clone());
                request = request.header("X-TOTVS-Environment", env_header);
            }
            if let Some(obj) = body.as_object_mut() {
                obj.remove("environment");
            }
        }
    }

    if let Some(token) = payload.token.as_deref() {
        if !token.trim().is_empty() {
            request = request.bearer_auth(token.trim());
        }
    }

    if let (Some(u), Some(p)) = (payload.username, payload.password) {
        request = request.basic_auth(u.trim(), Some(p.trim()));
    }

    if let Some(ref b) = real_body {
        if b.is_object() && b.as_object().unwrap().is_empty() {
        } else if !b.is_null() {
            request = request.json(&b);
        }
    }

    let response = request.send().await
        .map_err(|e| format!("Erro de rede (Cloud Broker HTTP1.1): {e}"))?;

    let status = response.status();
    let status_text = status.canonical_reason().unwrap_or("Unknown").to_string();
    let text = response.text().await.map_err(|e| format!("Erro ao ler dados: {e}"))?;
    
    Ok(ProtheusResponsePayload {
        status: status.as_u16(),
        status_text,
        body: parse_json_or_text(text),
    })
}

#[tauri::command]
async fn protheus_login(
    payload: ProtheusLoginPayload,
) -> Result<ProtheusLoginResponsePayload, String> {
    let base = payload.base_url.trim().trim_end_matches('/');
    let endpoint = payload.login_endpoint.trim().trim_start_matches('/');
    let url = format!("{base}/{endpoint}");

    let response = CLIENT.post(&url)
        .header("Accept", "application/json")
        .header("tenantId", payload.username.trim())
        .basic_auth(payload.username.trim(), Some(payload.password.trim()))
        .send()
        .await
        .map_err(|e| format!("Erro de rede no login: {e}"))?;

    let status = response.status();
    let status_text = status.canonical_reason().unwrap_or("Unknown").to_string();
    let text = response.text().await.map_err(|e| format!("Erro ao ler login: {e}"))?;
    let body = parse_json_or_text(text);
    let token = extract_token(&body);

    Ok(ProtheusLoginResponsePayload {
        status: status.as_u16(),
        status_text,
        token,
        body,
    })
}

#[tauri::command]
fn save_session_token(token: String) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok();
    if let Some(e) = entry {
        let _ = e.set_password(token.trim());
    }
    Ok(())
}

#[tauri::command]
fn load_session_token() -> Result<Option<String>, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok();
    if let Some(e) = entry {
        if let Ok(v) = e.get_password() {
            return Ok(Some(v.trim().to_string()));
        }
    }
    Ok(None)
}

#[tauri::command]
fn clear_session_token() -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok();
    if let Some(e) = entry {
        let _ = e.delete_credential();
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            protheus_request,
            protheus_login,
            save_session_token,
            load_session_token,
            clear_session_token
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
