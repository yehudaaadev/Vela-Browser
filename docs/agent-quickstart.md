# Vela Browser Agent Quickstart (MCP)

Vela exposes a localhost-only Model Context Protocol (MCP) server so local AI assistants (Claude Code, Cursor, or any MCP client) can browse tabs you open for them or explicitly share. The agent server is **disabled by default** and never runs inside private windows or `--safe-mode`.

## 1. Enable the Agent Server in Vela

Start Vela with `--agent` (or toggle **AI** in the top chrome / Settings):

```powershell
.\target\release\bundle\vela.exe --agent
```

Vela binds `http://127.0.0.1:43117/mcp` (configurable via `--agent-port`) and writes a per-session 256-bit bearer token to `%LOCALAPPDATA%\Vela\agent-session.token` (restricted to your Windows user ACL). You can also click **Copy Token** in the chrome (auto-clears clipboard after 30s).

## 2. Connect via Stdio Bridge (`oxyn-mcp-stdio.exe`)

Most desktop MCP clients (Claude Code, Cursor, Claude Desktop) prefer stdio MCP servers. Vela ships `oxyn-mcp-stdio.exe`, which reads `%LOCALAPPDATA%\Vela\agent-session.token` automatically and forwards JSON-RPC over localhost HTTP.

### Claude Code (`~/.claude.json` or `.mcp.json`)

```json
{
  "mcpServers": {
    "vela": {
      "command": "C:\\path\\to\\oxyn-mcp-stdio.exe",
      "args": []
    }
  }
}
```

### Cursor (`.cursor/mcp.json`)

```json
{
  "mcpServers": {
    "vela": {
      "command": "C:\\path\\to\\oxyn-mcp-stdio.exe",
      "args": []
    }
  }
}
```

### Direct Streamable HTTP (Generic MCP Client)

- **Endpoint**: `http://127.0.0.1:43117/mcp`
- **Headers**:
  - `Authorization: Bearer <token from %LOCALAPPDATA%\Vela\agent-session.token>`
  - `Host: 127.0.0.1:43117`
  - Do **not** send a browser `Origin` header (non-empty `Origin` headers are rejected to block DNS rebinding / CSRF).

## 3. Recommended Task Session Workflow

1. Start a scoped task with `task.start`:
   ```json
   {
     "goal": "Summarize Rust 2024 release notes",
     "allowed_domains": ["blog.rust-lang.org", "doc.rust-lang.org"],
     "max_steps": 25
   }
   ```
   - `allowed_domains` restricts every subsequent tool call to those domains (and subdomains), even if other domains are globally allowed.
   - Loop protection blocks the same `(tool, domain, target)` repeating 4 times within the last 6 steps.
2. Open and wait for a page: `tabs.open` -> `tabs.wait_for_load`.
3. Read without arbitrary JS:
   - `page.get_text` (visible text via CDP `Accessibility.getFullAXTree`)
   - `page.find` (case-insensitive search across the AX tree)
   - `page.snapshot` (compact interactive element list `[e1]`, `[e2]`, ...)
4. Interact cautiously: `page.click`, `page.type`, `page.scroll` (sensitive actions like login/password/payment/submit trigger a native Win32 confirmation dialog defaulting to **Deny**).
5. Inspect or finish: `task.status` -> `task.end`.

## 4. Security Checklist & Controls

- **Hard isolation**: The agent can never access `vela://` internal pages, browser settings, or private windows.
- **Unshared tabs stay invisible**: `tabs.list` only shows tabs opened by the agent or explicitly shared by you.
- **Pause / Stop / Kill AI**:
  - **Pause / Stop task** takes effect at the next tool entry. Residual window: a tool call already waiting inside a native confirmation dialog or an in-flight CDP round-trip finishes or times out (15s UI timeout) before returning.
  - **Kill AI** (`Ctrl+Shift+K` or the red `Kill AI` button in the chrome) immediately revokes the session token, deletes `%LOCALAPPDATA%\Vela\agent-session.token`, and shuts down the HTTP server.
- **Audit log**: Every tool call and decision is appended locally to `%LOCALAPPDATA%\Vela\agent-audit.log`.
- **Screenshots off by default**: `page.screenshot` is disabled unless started with `--agent-allow-screenshot`.
