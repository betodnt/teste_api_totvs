# Cliente TOTVS Protheus com Rust + Tauri + React

Aplicativo desktop para consumir endpoints REST do TOTVS Protheus.

## Stack

- Frontend: React + TypeScript (Vite)
- Backend local: Rust via comandos Tauri
- HTTP client: `reqwest` (no Rust)

## Como rodar

```bash
npm install
npm run tauri dev
```

## Como usar

1. Informe a URL base do Protheus, por exemplo: `http://SEU_SERVIDOR:8080/rest`
2. Informe o endpoint, por exemplo: `api/framework/v1/healthcheck`
3. Escolha o método HTTP.
4. Configure autenticação por Bearer Token ou Basic Auth (se necessário).
5. Para `POST/PUT/PATCH`, informe JSON no campo de body.
6. Clique em `Enviar requisicao`.

### Fluxo de login

1. Preencha `Base URL`, `Endpoint de Login`, `Usuario` e `Senha`.
2. Clique em `Autenticar`.
3. Se a API retornar `token`, `access_token`, `jwt`, `bearerToken`, `id_token` ou `authorization`, o app salva o token na sessão.
4. Na tela de consulta, mantenha marcada a opção `Usar token da sessao automaticamente`.

### Persistencia segura de token

- O token da sessão é salvo no cofre seguro do sistema operacional usando `keyring`.
- Ao abrir o app, o token é carregado automaticamente.
- O botão `Limpar token salvo` remove o token do cofre seguro.

## Estrutura principal

- `src/App.tsx`: tela e formulário de chamadas.
- `src-tauri/src/lib.rs`: comando `protheus_request` com integração HTTP.
