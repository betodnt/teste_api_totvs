import { FormEvent, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

type ApiResponse = {
  status: number;
  statusText: string;
  body: any;
};

type LoginResponse = ApiResponse & {
  token: string | null;
};

interface OP {
  numero: string;
  produto: string;
  descricao: string;
  quantidade: number;
  produzido: number;
  status: string;
  dataEntrega: string;
}

const mockOps: OP[] = [
  { numero: "OP_EXEMPLO", produto: "PROD_EXEMPLO", descricao: "Dados de Exemplo", quantidade: 10, produzido: 0, status: "Aberta", dataEntrega: "2024-12-31" },
];

function App() {
  const [view, setView] = useState<"login" | "dashboard">("login");
  const [serverUrl, setServerUrl] = useState("");
  const [restPort, setRestPort] = useState("4010");
  const [environment, setEnvironment] = useState("cbh74l_prod");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState("");
  const [syncError, setSyncError] = useState("");
  const [ops, setOps] = useState<OP[]>([]);
  const [isRealData, setIsRealData] = useState(false);
  const [rawJson, setRawJson] = useState("");

  const getBaseUrl = (port: string) => `https://${serverUrl}${port === '443' ? '' : ':' + port}/rest/${environment}`;

  useEffect(() => {
    const savedUrl = localStorage.getItem("protheus_url");
    const savedEnv = localStorage.getItem("protheus_env");
    const savedPort = localStorage.getItem("protheus_port");
    if (savedUrl) setServerUrl(savedUrl);
    if (savedEnv) setEnvironment(savedEnv);
    if (savedPort) setRestPort(savedPort || "4010");
  }, []);

  async function handleLogin(event: FormEvent) {
    event.preventDefault();
    setIsLoading(true);
    setError("");
    setSyncError("");
    setRawJson("");

    localStorage.setItem("protheus_url", serverUrl);
    localStorage.setItem("protheus_env", environment);
    localStorage.setItem("protheus_port", restPort);

    try {
      const loginResponse = await invoke<LoginResponse>("protheus_login", {
        payload: { baseUrl: getBaseUrl(restPort), loginEndpoint: "api/auth/login", username, password },
      });

      if (loginResponse.status >= 200 && loginResponse.status < 400) {
        await fetchAllOps();
        setView("dashboard");
      } else {
        setError(`Login Recusado: HTTP ${loginResponse.status}`);
      }
    } catch (err) {
      setError(`Erro de Rede: ${String(err)}`);
    } finally {
      setIsLoading(false);
    }
  }

  async function fetchAllOps() {
    setIsLoading(true);
    setSyncError("");
    try {
      // Removendo filtros para ver o que o Protheus realmente tem a oferecer
      const response = await invoke<ApiResponse>("protheus_request", {
        payload: {
          baseUrl: getBaseUrl(restPort),
          endpoint: "api/production/v1/productionOrders?pageSize=5",
          method: "GET",
          token: null, 
          username, 
          password,
          body: { environment }
        }
      });

      if (response.status === 200) {
        const body = response.body;
        setRawJson(JSON.stringify(body, null, 2));
        
        const items = Array.isArray(body) ? body : (body.items && Array.isArray(body.items) ? body.items : null);

        if (items && items.length > 0) {
          const mapped = items.map((item: any) => ({
            numero: item.orderNumber || item.numero || item.C2_NUM || item.id || "N/A",
            produto: item.productCode || item.product || item.C2_PRODUTO || "N/A",
            descricao: item.productDescription || item.description || "",
            quantidade: item.quantity || item.C2_QUANT || 0,
            produzido: item.producedQuantity || 0,
            status: item.status || "N/A",
            dataEntrega: item.deliveryDate || item.C2_DATPRF || ""
          }));
          setOps(mapped);
          setIsRealData(true);
        } else {
          setSyncError("Conectado, mas o servidor retornou uma lista vazia.");
          setOps([]);
          setIsRealData(true);
        }
      } else {
        setSyncError(`Erro Protheus: HTTP ${response.status}`);
        setOps(mockOps);
      }
    } catch (err) {
      setSyncError(`Erro técnico na busca: ${String(err)}`);
      setOps(mockOps);
      setIsRealData(false);
    } finally {
      setIsLoading(false);
    }
  }

  const logout = () => setView("login");

  if (view === "login") {
    return (
      <div className="app-shell animate-fade-in">
        <div className="auth-container">
          <h1 style={{ textAlign: 'center' }}>PCP Pro Cloud</h1>
          <form onSubmit={handleLogin}>
            <div className="field-group"><label>URL Cloud</label><input value={serverUrl} onChange={e => setServerUrl(e.target.value)} required /></div>
            <div className="field-group" style={{ display: 'grid', gridTemplateColumns: '2fr 1fr', gap: '10px' }}>
              <div><label>Ambiente</label><input value={environment} onChange={e => setEnvironment(e.target.value)} required /></div>
              <div><label>Porta</label><input value={restPort} onChange={e => setRestPort(e.target.value)} required /></div>
            </div>
            <div className="field-group"><label>Usuário</label><input value={username} onChange={e => setUsername(e.target.value)} required /></div>
            <div className="field-group"><label>Senha</label><input type="password" value={password} onChange={e => setPassword(e.target.value)} required /></div>
            <button type="submit" disabled={isLoading}>{isLoading ? "Sincronizando..." : "Entrar"}</button>
            {error && <div className="error-box">{error}</div>}
          </form>
        </div>
      </div>
    );
  }

  return (
    <div className="app-shell animate-fade-in">
      <header>
        <div>
          <h1>Dashboard PCP Real</h1>
          <p className={isRealData ? "status-ok" : "status-warn"}>
            {isRealData ? "🟢 CONECTADO AO PROTHEUS" : "🟡 MODO EXEMPLO"}
          </p>
        </div>
        <button className="secondary" style={{ width: 'auto' }} onClick={logout}>Sair</button>
      </header>

      {syncError && <div className="glass-card error-note"><strong>Aviso:</strong> {syncError}</div>}

      <div className="dashboard-grid">
        {ops.map((op, idx) => (
          <div key={op.numero + idx} className="glass-card op-card">
            <div className="op-header"><span className="op-number">{op.numero}</span><span className="status-badge">{op.status}</span></div>
            <div className="op-product">{op.produto}</div>
            <div className="op-info"><span>Produzido: {op.produzido} / {op.quantidade}</span></div>
          </div>
        ))}
      </div>

      {rawJson && (
        <div className="glass-card" style={{ marginTop: '2rem', background: '#000' }}>
          <h3 style={{ fontSize: '0.8rem', color: 'var(--accent)' }}>Diagnóstico de Dados (JSON Bruto):</h3>
          <pre style={{ fontSize: '0.7rem', overflow: 'auto', maxHeight: '200px', color: '#0f0' }}>{rawJson}</pre>
        </div>
      )}
    </div>
  );
}

export default App;
