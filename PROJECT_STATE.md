# Oxyn Project State (Stage 4 Complete)

Updated: 2026-12-10

## Completed & Committed on `master`

- **Part 3 UI Foundation**: Owner-drawn Win32 top chrome (tab strip, security indicator `HTTPS`/`HTTP`/`Oxyn`, compact menu, always-visible AI status + `Kill AI`, Windows Light/Dark theme) + trusted `oxyn://` `SchemeHandlerFactory` (`crates/oxyn-app/src/theme.rs`, `crates/oxyn-app/src/scheme.rs`, `crates/oxyn-app/src/window.rs`).
- **`crates/oxyn-core`**: Bookmarks, History, Permissions, Privacy (`CookiePolicy`, `HttpsFirstPolicy`), Downloads, Session Restore (`crates/oxyn-core/src/`).
- **Part 1 Core Browsing**: Bookmarks (`Ctrl+D` + HTML import + `oxyn://bookmarks`), History (search + range clear + disable toggle + `oxyn://history`), Downloads manager (`oxyn://downloads`), Find in page (`Ctrl+F` + `ImplFindHandler`), Session restore (`on`/`off`/`ask`), Shortcuts (`Ctrl+Tab`, `Ctrl+1..9`, `Ctrl+Shift+T`, zoom, `F11`), Permission prompts (`ImplPermissionHandler`), Context menu (`ImplContextMenuHandler` + `developer_mode` DevTools), CEF password manager disabled.
- **Part 2 Privacy**: Third-party cookie blocking (`OxynCookieAccessFilter`), HTTPS-first upgrade + `oxyn://https-warning`, cross-origin referrer trimming + `X-Client-Data` strip, Clear browsing data / Clear on exit, isolated Private Window (`--private-window` / `Ctrl+Shift+N`, agent disabled), CEF telemetry switches, `scripts/audit-network.ps1`, `docs/privacy.md` (with observed 12s cold-profile audit output).
- **Part 4 Agent API**: `crates/oxyn-mcp-stdio` (`oxyn-mcp-stdio.exe`, `tokio` `io-std` + `io-util`), `tabs.wait_for_load`, updated `docs/agent-api.md`.
- **Part 5 Packaging, Security & Repo Hygiene**:
  - Workspace version bumped to `0.2.0`; `url` updated to `=2.5.9` (fixes `RUSTSEC-2026-0592`).
  - `crates/oxyn-app/src/lib.rs`: Pass `OxynApp` to `execute_process` so CEF subprocesses (`NetworkService`, renderer) register the custom `oxyn://` scheme cleanly without Mojo `NetworkContext` deserialization errors.
  - `crates/oxyn-app/src/scheme.rs` & `lib.rs`: `BUNDLED_CHROMIUM_RELEASE_DATE` (`2026-12-01`) + >90-day staleness warning in `oxyn://about` and startup stderr.
  - `CHANGELOG.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `README.md`, `THIRD_PARTY_NOTICES.md`, `deny.toml`, `.github/workflows/{ci,release}.yml`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `installer/oxyn.iss`, `scripts/bump-cef.ps1`, `docs/{updating-cef,auto-update-design,code-signing,qa-checklist}.md`.

## Verification Status

- `cargo build --workspace` & `cargo test --workspace`: **PASS** (all workspace unit tests passed).
- `cargo deny check`: **PASS** (`advisories ok, bans ok, licenses ok, sources ok`).
- `scripts/verify-agent.ps1`: **17/17 PASS** (Token, DNS rebinding/Origin/Auth, MCP initialize, Deny/Allow once/Always allow dialogs, Prompt-injection framing, `page.type` normal & password Deny/Allow, `page.scroll`, `page.screenshot` off/on, `page.click`, Token no-leak, `tabs.wait_for_load`, `oxyn-mcp-stdio bridge`).
- `scripts/audit-network.ps1` (12s on `oxyn://newtab`): Executed and observed connections honestly documented in `docs/privacy.md`.
