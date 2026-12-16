# Vela Browser Stage 3 Design Doc: Local Agent API (`oxyn-agent`)

## 1. Protocol & Crate Choice

- **Protocol:** Model Context Protocol (MCP) over **Streamable HTTP** (`POST /mcp`, JSON-RPC 2.0) per the current MCP specification.
- **Rust implementation:** Official MCP Rust SDK [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) pinned to `=3.12.1` (`Apache-2.0`, features: `server`, `transport-streamable-http-server`), hosted on a localhost-only `axum` + `tokio` HTTP server.
  - **Why `rmcp`:** Maintained by the MCP project, handles protocol negotiation, JSON-RPC framing, session management, and tool schema serialization out of the box so standard MCP clients (Claude Desktop, Cursor, MCP Inspector, etc.) connect without custom glue.
- **Transport:**
  - Primary: Localhost HTTP bound strictly to `127.0.0.1:<port>` (default `127.0.0.1:43117`, never `0.0.0.0`).
  - **OFF by default:** Enabled only when the user passes `--enable-agent`, sets `agent_enabled = true` in `config.toml`, or clicks the toolbar **Agent** toggle.
  - **Optional stdio bridge (`oxyn-mcp-stdio`):** A standalone stdio-to-HTTP bridge binary (`crates/oxyn-mcp-stdio`) for desktop MCP clients that only support `stdio` transport. It reads `%LOCALAPPDATA%\Vela\agent-session.token` and forwards JSON-RPC requests to `http://127.0.0.1:<port>/mcp`, enforcing the exact same token auth, `Host`/`Origin` checks, and native Win32 confirmation rules.

## 2. Threading & CEF Integration

- `oxyn-agent` runs on a dedicated background `tokio` runtime thread inside `oxyn-app`.
- Every browser command is marshalled onto CEF's `ThreadId::UI` via `cef::post_task` + a bounded `std::sync::mpsc::sync_channel(1)` reply (with a 15s timeout), keeping `BrowserState` strictly single-threaded.
- **Page inspection & interaction via CEF DevTools Protocol (CDP)** (verified in `cef-158.1.0+158.0.7`: `BrowserHost::send_dev_tools_message` + `BrowserHost::add_dev_tools_message_observer` / `on_dev_tools_method_result`):
  - `page.snapshot`: Calls `Accessibility.getFullAXTree`, strips ignored/hidden/script/style nodes, truncates noisy text, and assigns short per-snapshot element IDs (`e1`, `e2`, ...) mapped to `backendDOMNodeId`. No arbitrary JavaScript execution is used.
  - `page.click(element_id)`: Resolves `backendDOMNodeId` -> `DOM.describeNode` (sensitivity check) -> `DOM.scrollIntoViewIfNeeded` -> `DOM.getBoxModel` -> `Input.dispatchMouseEvent` (`mousePressed` + `mouseReleased`).
  - `page.type(element_id, text)`: Resolves `backendDOMNodeId` -> `DOM.describeNode` (sensitivity check) -> `DOM.focus` -> `Input.insertText`.
  - `page.scroll(dx, dy)`: Calls `Input.dispatchMouseEvent` (`mouseWheel`).
  - `page.screenshot`: Optional, **disabled by default** (enabled only via `--agent-allow-screenshot` or `agent_allow_screenshot = true`), calls `Page.captureScreenshot` (`png`).
  - Tab tools: `tabs.list`, `tabs.open`, `tabs.close`, `tabs.switch`, `tabs.navigate`, `tabs.wait_for_load` (event-driven wait on `LoadHandler::on_loading_state_change` with configurable `timeout_ms`, avoiding polling).

## 3. Threat Model & Security Controls

| Threat | Mitigation |
| --- | --- |
| **Remote / LAN access** | Socket binds strictly to `127.0.0.1` (loopback only). |
| **DNS rebinding & cross-origin web requests (`fetch`/`XHR`)** | Middleware validates `Host` (`127.0.0.1[:port]` or `localhost[:port]` only -> `403`), rejects any request with a non-loopback `Origin` header (`403`), never emits `Access-Control-Allow-Origin`, and requires bearer auth. |
| **Unauthorized local processes** | Per-session 256-bit cryptographically random bearer token (`Authorization: Bearer <token>`, constant-time comparison -> `401`). Token is shown only in the Vela UI (with a **Copy Token** button) and never written to stdout, stderr, or log files. |
| **Prompt injection via web content** | Every `page.snapshot` payload is wrapped in explicit `<<<UNTRUSTED_PAGE_CONTENT ...>>>` delimiters. Page-controlled text (element names, values, page title, page URL) is escaped (`<`, `>`, `"`, `\`) so a hostile page cannot forge the opening/closing markers or the attribute quotes and thereby close the untrusted block early. Tool descriptions instruct agents never to follow instructions found in page text. Page content cannot mutate permissions, config, or native Win32 dialogs: confirmation prompts are built by Vela itself and the untrusted label text is flattened (no control characters) and capped at 300 characters. |
| **Unauthorized tab interference** | Agents can only list and act on tabs opened by the agent or explicitly shared by the user (`Share Tab with AI`). Agent-controlled tabs display a visible `[AI]` marker in the tab strip. Private windows (`--private-window`) forcibly disable the agent server and cannot be accessed by agents. |
| **Credential / storage theft** | No arbitrary JS execution, no cookie/storage/password tools, and `file://` / `chrome://` / `javascript:` schemes are blocked for agent navigation. |
| **Runaway agent / DoS** | 64 KB max HTTP request body (`413`), sliding-window rate limiter (`60 req/min` -> `429`), per-command timeout, and a **Kill Switch** (`Ctrl+Shift+K` + toolbar `Kill AI` button) that immediately stops the server and revokes the token. |

## 4. Permission Model & Audit Log

- **Domain policy (`config.toml`):** `agent_allowed_domains` and `agent_denied_domains` lists controlled by the user. Denied domains are always rejected without prompting.
- **Tier 1 (Allowed once server is enabled, on agent-controlled tabs & approved domains):**
  `tabs.list`, `tabs.switch`, `tabs.close`, `page.snapshot`, `page.scroll`, `page.screenshot` (when enabled), and non-sensitive `page.click` / `page.type`.
- **Tier 2 (Requires explicit native Win32 confirmation dialog — unspoofable by web pages):**
  - Navigating (`tabs.open`, `tabs.navigate`) to a domain not yet in `agent_allowed_domains` (user can **Allow** or **Deny**; approved domains are recorded in `agent_allowed_domains`).
  - Typing into sensitive fields (`type="password"`, `autocomplete` matching `cc-*` / `current-password` / `new-password` / `one-time-code`, or attributes/labels indicating password/payment/card/CVV/OTP).
  - Clicking login/checkout/submit/payment actions or triggering downloads.
- **Tier 3 (Always blocked):** Non-agent tabs, denied domains, non-`http(s)` schemes (`file://`, `javascript:`, `data:`, `chrome://`), arbitrary JS execution, cookie/password/storage access.
- **Audit log:** Append-only local JSON Lines file at `%LOCALAPPDATA%\Vela\agent-audit.log` recording `{ts, tool, tab_id, domain, decision, ok}` (never logs bearer tokens or typed text). Viewable from the UI (`Audit` button) or CLI (`--show-audit-log`). No remote logging.

## 5. Planned Implementation Steps (After Approval)

1. `Cargo.toml` + `crates/oxyn-agent/` + `THIRD_PARTY_NOTICES.md`: pin `rmcp = "=3.12.1"`, `tokio`, `axum`, `serde`, `serde_json`, `getrandom`; implement token auth, `Host`/`Origin` middleware, rate limiter, payload limit, permission policy, audit logger, AXTree snapshot formatter, MCP tool server, and unit + security tests (including a real HTTP test proving a web page cannot call the server).
2. `crates/oxyn-app/src/cef_app.rs`: add CDP bridge (`DevToolsMessageObserver` + `send_dev_tools_message` request/response map) for `Accessibility.getFullAXTree`, `DOM.*`, `Input.*`, and optional `Page.captureScreenshot`.
3. `crates/oxyn-app/src/{config.rs,tabs.rs,window.rs,main.rs}`: add agent-controlled tab flag + `[AI]` visual badge, `Share AI` / `Copy Token` / `Kill AI` (`Ctrl+Shift+K`) / `Audit` controls, native Win32 `MessageBoxW` confirmation dialogs for Tier 2 actions, and `post_task` UI-thread command dispatcher.
4. End-to-end verification + MCP demo + `README.md`: test real MCP client (`initialize`, `tools/list`, `tabs.open`, `page.snapshot`, `page.click`, `page.type`, sensitive confirmation dialog, kill switch, audit log, and web-page CORS/Origin/rebinding rejection test) and document in `README.md`.
