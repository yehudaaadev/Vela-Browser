# Oxyn Stage 4 Plan — Daily-Driver Features, Privacy, UI, and Release Packaging

Status: Proposed (awaiting user approval before implementation)
Target baseline: `cef = "=158.1.0+158.0.7"`, `rmcp = "=3.12.1"`, Windows `x86_64` (`x86_64-pc-windows-msvc`), Windows CEF sandbox enabled in release bundles.

## 1. Proposed Execution Order

Work proceeds in small, separately committed steps. After each numbered item, `cargo build --workspace` and `cargo test --workspace` must pass.

1. **Part 3 — UI Foundation (first, so all Part 1 & 2 features plug into it)**
   - Owner-drawn Win32 top chrome (tab strip with favicons, close buttons, loading indicator, distinct slept/pinned/`[AI]`/`[Private]` styles; address bar with HTTPS/not-secure badge; compact menu; always-visible `[AI]` status + `Kill AI` button; light/dark theme following Windows system setting) + trusted `oxyn://` internal HTML/CSS pages (`SchemeHandlerFactory` with strict CSP, no remote content, and navigation/origin isolation).
2. **Core Data & Privacy Crate (`crates/oxyn-core`)**
   - Pure-Rust, unit-testable persistence and policy logic for bookmarks, history, permissions, cookie rules, HTTPS-first upgrade state, and session restore.
3. **Part 1 — Core Browsing Features (items 1.1 through 1.9, one commit each)**
   - 1.1 Bookmarks (bar + `oxyn://bookmarks` + Netscape HTML import)
   - 1.2 History (local-only, searchable, clear by time range, disable toggle, `oxyn://history`)
   - 1.3 Downloads Manager (`oxyn://downloads` + progress/open/cancel; `[AI]` tab confirmation & executable block preserved)
   - 1.4 Find in Page (`Ctrl+F` bar + `BrowserHost::find` + `ImplFindHandler`)
   - 1.5 Session Restore (`on` / `off` / `ask`; excludes `[AI]` and private tabs)
   - 1.6 Keyboard Shortcuts (`Ctrl+Tab`, `Ctrl+1..9`, `Ctrl+Shift+T`, `Ctrl +/-/0` zoom, `F11` fullscreen)
   - 1.7 Permission Prompts (`ImplPermissionHandler` for camera, mic, geolocation, notifications; default deny, native prompt, per-site store editable in `oxyn://settings`)
   - 1.8 Context Menu (`ImplContextMenuHandler`: Back, Reload, Copy Link, Open in New Tab, Inspect Element behind `developer_mode` setting)
   - 1.9 Passwords (disable CEF built-in password manager via `PreferenceManager::set_preference`; document external password manager usage)
4. **Part 2 — Privacy Features (items 2.1 through 2.7, one commit each)**
   - 2.1 Third-party cookie blocking by default (`ImplCookieAccessFilter`) + per-site exceptions
   - 2.2 HTTPS-first navigation upgrade + `oxyn://https-warning` page (no silent HTTP fallback)
   - 2.3 Referrer trimming (`ReferrerPolicy` cross-origin origin-only) & tracking header stripping
   - 2.4 Clear browsing data + Clear on exit
   - 2.5 Private Window (isolated `RequestContext`, in-memory only, no history, `[Private]` badge, strictly invisible to `oxyn-agent`)
   - 2.6 Outgoing network audit (`scripts/audit-network.ps1` + `docs/privacy.md`) + CEF telemetry/updater flags
   - 2.7 Honest fingerprinting protection summary in `docs/privacy.md`
5. **Part 4 — Agent API Additions (items 4.1 through 4.3)**
   - 4.1 `oxyn-mcp-stdio` binary (`rmcp` `transport-io` bridging to local HTTP MCP server via `%LOCALAPPDATA%\Oxyn\agent-session.token`)
   - 4.2 `tabs.wait_for_load` MCP tool (event-driven via `LoadHandler::on_loading_state_change`)
   - 4.3 Update `docs/agent-api.md`
6. **Part 5 — Release Packaging & Repo Hygiene (items 5.1 through 5.8)**
   - 5.1 Inno Setup per-user Windows installer + portable `.zip`
   - 5.2 SemVer + `CHANGELOG.md` + `oxyn://about` (with exact CEF/Chromium version)
   - 5.3 CEF update script (`scripts/bump-cef.ps1`), `docs/updating-cef.md`, and >90-day Chromium age warning
   - 5.4 GitHub Actions (SHA-pinned CI build/test on push/PR; tagged release with installer, zip, `SHA256SUMS.txt`)
   - 5.5 Auto-update design doc (`docs/auto-update-design.md`, design only)
   - 5.6 Code signing docs (`docs/code-signing.md`; unsigned builds work cleanly)
   - 5.7 Repo hygiene (`README.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `.github/` templates, `SECURITY.md`, `deny.toml` + `cargo deny check`, `THIRD_PARTY_NOTICES.md`)
   - 5.8 Experimental/pre-release notice in `README.md`
7. **Testing & QA**
   - Extend `scripts/verify-agent.ps1` for the new UI and `oxyn-mcp-stdio` + `tabs.wait_for_load`
   - Create `docs/qa-checklist.md` (20-site manual QA table)

## 2. Chosen UI Approach (Part 3)

**Hybrid: Owner-Drawn Win32 Top Chrome + Trusted `oxyn://` Internal Pages**

- **Native Win32 Top Chrome (`oxyn-app`)**:
  - Custom owner-drawn tab strip (close `x` button per tab, favicon rendering, loading indicator, distinct visual styles for active, slept, pinned, `[AI]`, and `[Private]` tabs).
  - Address bar with explicit security indicator (`HTTPS` vs `Not Secure` vs `Internal`).
  - Compact menu button (`...`) opening a native popup menu for Bookmarks, History, Downloads, Settings, Private Window, and About.
  - Always-visible Agent status pill (`AI: OFF` / `AI: ON`) and one-click `Kill AI` button in the top bar—cannot be obscured or spoofed by web content or renderer crashes.
  - Inline Find bar (`Ctrl+F`) and toggleable Bookmarks bar.
  - Light and Dark theme support following Windows (`AppsUseLightTheme` registry key + `WM_SETTINGCHANGE`), with manual override in Settings.
- **Trusted `oxyn://` Internal Pages (`SchemeHandlerFactory`)**:
  - `oxyn://newtab`, `oxyn://bookmarks`, `oxyn://history`, `oxyn://downloads`, `oxyn://settings`, `oxyn://about`, `oxyn://https-warning`.
  - Served locally from embedded static assets with strict CSP (`default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:`), zero remote network access, and `on_before_browse` / `SchemeHandlerFactory` checks ensuring `http://`/`https://` pages cannot iframe, fetch, or navigate to `oxyn://`.
  - Actions on `oxyn://` pages communicate via custom `oxyn://api/...` POST/GET requests handled inside `oxyn-app`'s `SchemeHandlerFactory` (never exposed to external origins).

## 3. Feasibility & `cef-rs` (`=158.1.0+158.0.7`) API Notes

All required CEF handlers were verified in `cef-158.1.0+158.0.7` (`x86_64_pc_windows_msvc.rs`) and `rmcp-3.12.1`:
- **Feasible directly**: `ImplFindHandler` + `BrowserHost::find`, `ImplContextMenuHandler` + `BrowserHost::show_dev_tools`, `ImplPermissionHandler`, `ImplCookieAccessFilter`, `Request::set_referrer`, `RequestHandler::on_certificate_error`, `request_context_create_context` (private window), `PreferenceManager::set_preference` (disable password manager), `BrowserHost::set_zoom_level`, `CookieManager::delete_cookies`, `rmcp` `transport-io`.
- **Caveats / Alternatives**:
  1. **Runtime HTTP cache clearing**: CEF does not expose a standalone `clear_http_cache()` method on `RequestContext`. In-session "Clear browsing data" will clear cookies via `CookieManager::delete_cookies` and invoke CDP `Network.clearBrowserCache` / `Storage.clearDataForOrigin` when a browser instance is active; "Clear on exit" will delete the cache directory cleanly after `cef::shutdown()`.
  2. **CEF residual network traffic**: Even with `--disable-component-update` and `--disable-background-networking`, Chromium/CEF may perform certificate/OCSP/CRL or DNS checks. `scripts/audit-network.ps1` will capture real sockets during a normal session and `docs/privacy.md` will report every observed destination honestly.
  3. **Installer choice**: **Inno Setup** (`iscc.exe`) over WiX, because CEF bundles ~50+ runtime files/locales/resources; Inno Setup supports clean wildcard directory packaging and `PrivilegesRequired=lowest` (per-user install without admin) and is pre-installed on GitHub `windows-latest` runners.
