# Oxyn Project State (Stage 6b + Stage 7 Part A Complete — `0.4.0`)

Updated: 2026-12-16

## Completed

- **Stages 1–6 (`0.4.0`)**: Native Win32 + CEF Alloy shell, Brave `adblock-rust`, sleeping tabs, `oxyn-core`, privacy defaults, `oxyn-agent` MCP server + `oxyn-mcp-stdio`, stability/security hardening, signed Ed25519 + `WinVerifyTrust` update verification, full EN/ID i18n, native Win32 UIA `TabItem`/`Button` providers, Stage 6 design tokens/icons/internal pages/branding.
- **Stage 7 Part A — Daily-Driver & Direct2D Visual Chrome**:
  - **Single-instance & CLI URL forwarding**: `crates/oxyn-app/src/ipc.rs` (per-profile SHA-256 Named Mutex + `WM_COPYDATA` URL forwarding with scheme filtering) + positional CLI URL/file parsing in `config.rs`.
  - **HTML5 Fullscreen video**: `DisplayHandler::on_fullscreen_mode_change` in `cef_app.rs` wired to multi-monitor borderless fullscreen & chrome hide/restore (`Esc` DOM exit) in `window.rs` / `tabs.rs`.
  - **Address bar autocomplete dropdown**: `EN_CHANGE` + `Up`/`Down`/`Enter`/`Esc` in `window.rs` driving a non-activating Direct2D `WS_POPUP` dropdown backed by `tabs::suggest_local_urls`.
  - **Tab Search & Recently Closed**: `Ctrl+Shift+A` custom Direct2D `WS_POPUP` Tab Search (open + recently closed tabs; site adblock toggle rebound to `Ctrl+Shift+E`, updated in `oxyn://shortcuts`) and a "Recently Closed" flyout submenu (last 10 closed tabs).
  - **Crash recovery**: Incremental `save_session()` + `crash::begin_session() -> bool` unclean-exit detection + non-blocking Direct2D top recovery banner (`[Restore]` / `[Dismiss]`, EN/ID).
  - **Direct Save as PDF**: `Ctrl+Shift+S`, overflow menu, and page context menu via `GetSaveFileNameW` + `BrowserHost::print_to_pdf` + `OxynPdfPrintCallback` (recorded in `oxyn://downloads`).
  - **Default-browser & clean uninstall**: `crates/oxyn-app/src/default_browser.rs` (opt-in `HKCU` capabilities + `ms-settings:defaultapps` from `oxyn://settings`) and `installer/oxyn.iss` (`registerbrowser` opt-in task + unchecked-by-default uninstall checkbox for `%LOCALAPPDATA%\Oxyn`).
  - **Direct2D chrome & custom popups**: `crates/oxyn-app/src/d2d.rs` (`ID2D1HwndRenderTarget` + `ID2D1DCRenderTarget` + DirectWrite + GDI fallback), CEF `download_image` BGRA8888 per-tab site favicons, and `crates/oxyn-app/src/popups.rs` replacing all `TrackPopupMenu` usages with custom rounded `WS_POPUP` surfaces.
- **Stage 6b — Svelte 5 UI Rebuild & Website Color-Scheme Sync**:
  - **Svelte 5 SPA (`ui/`)**: All 13 internal pages (`NewTab`, `Settings`, `Bookmarks`, `History`, `Downloads`, `Agent`, `About`, `Licenses`, `Shortcuts`, `Welcome`, `Error`, `HttpsWarning`, `Crash`) built with Svelte 5 + Vite 6.4.6 + `@lucide/svelte` (`0.511.0`, ISC in `THIRD_PARTY_NOTICES.md`). Production bundle: `app.js` 83.17 kB (28.93 kB gzip), `index.css` 16.36 kB (3.09 kB gzip), `index.html` 0.37 kB (0.24 kB gzip).
  - **Strict CSP & Read-Only API (`crates/oxyn-app/src/scheme.rs`)**: All `oxyn://*` internal page routes and `/assets/*` served with `OXYN_SPA_CSP` (`script-src 'self'; style-src 'self'`, zero `'unsafe-inline'`); added read-only `GET oxyn://api/{bootstrap,bookmarks,history,downloads,agent-log,about,licenses}` with `Cache-Control: no-store` and `may_serve_oxyn` cross-origin rejection.
  - **Website `prefers-color-scheme` sync**: CDP `Emulation.setEmulatedMedia` verified in both Light (`DARK=false`, `docs/screenshots/stage6b/color-test-light.png`) and Dark (`DARK=true`, `docs/screenshots/stage6b/color-test-dark.png`) modes, plus Light/Dark screenshots captured in `docs/screenshots/stage6b/`.
  - **Workspace rule**: Added `GEMINI.md` documenting parallel stage execution during background test/build runs.
- **Oxyn Rail — Total Visual Overhaul (Soft Porcelain & Midnight Slate + Frameless Chrome + Minimal Zen New Tab)**:
  - **Palette (`tokens.rs`, `theme.rs`, `ui/src/styles/tokens.css`)**: Soft Porcelain (`#f5f6fa`) Light and Midnight Slate (`#181a20`) Dark with gentle cobalt/periwinkle accent (`#3b6cf5` / `#7ca3ff`) and seamless recessed URL pill (`bg_address = bg_surface_subtle`).
  - **Frameless Oxyn Rail (`window.rs`)**: `WM_NCCALCSIZE` + `WM_NCHITTEST` (`HTCAPTION`, `HTMAXBUTTON`, 6px resize edges), DWM rounded corners, custom `Minimize` / `Maximize` / `Close` caption buttons, readable `+ New Tab` row, and `Minimal Zen` New Tab (`NewTab.svelte`). Verified in `docs/screenshots/zen-overhaul/`.

- **Automatic Update Notifications**: Background startup check (`TIMER_UPDATE_CHECK` 5s after launch when `UPDATE_REPO` or compile-time `OXYN_UPDATE_REPO` is configured), non-blocking top Direct2D notification banner (`[Download]` / `[Dismiss]`, EN/ID), per-version `dismissed_update_version` persistence, and `auto_update_notify` toggle in `oxyn://settings` (`config.rs`, `update.rs`, `tabs.rs`, `scheme.rs`, `window.rs`, `Settings.svelte`).
- **Offline Installer & GitHub Release Pipeline**: Added `TERMS_OF_SERVICE.md`, updated `installer/oxyn.iss` with Terms/License acceptance + Language/Theme/Search Engine/Google Sign-in pre-setup wizard writing initial `config.toml`, and updated `.github/workflows/release.yml` to build `ui/` and inject `OXYN_UPDATE_REPO`.
- **DNS-over-HTTPS (DoH) & Network Proxy**: Added `doh_provider` (`cloudflare` default, `quad9`, `google`, `off`), `proxy_mode` (`system`, `direct`, `custom`, `pac`), and `proxy_server` in `config.rs`, applied live to CEF `RequestContext` in `tabs.rs` & `cef_app.rs` (with `localhost,127.0.0.1,<local>` bypass), exposed in `api/bootstrap` & `Settings.svelte`.
- **Vela Orbit Branding & Chrome Profile Import**: Rebranded to **Vela Browser** (`vela://` scheme, `vela.exe` + `vela.dll`, Vela Orbit SVG/ICO/PNG assets in `branding/`). Added Chrome Profile Discovery & Selective Import (`crates/oxyn-core/src/chrome_import.rs`, `GET vela://api/chrome/profiles`, `POST vela://api/chrome/import`, `ui/src/pages/Welcome.svelte`, `ui/src/pages/Settings.svelte`): auto-detects local Google Chrome profiles (`Local State` + `Bookmarks`), lets users choose a profile, import `http(s)` bookmarks safely, and optionally open `https://accounts.google.com` in a new tab without bypassing Chrome App-Bound Encryption.
- **Onboarding Isolation & Chrome/UI Polish**: Isolated `vela://welcome` during first run (`is_onboarding_mode()` hides sidebar/tabs/shortcuts until setup completes, then `complete_first_run()` calls `window::relayout()`), redesigned `Welcome.svelte` into a 3-step guided flow with Vela Orbit branding, live theme preview cards, and full EN/ID i18n, fixed `"Welcome to Vela - Vela"` / `"Oxyn"` window title issues (`format_window_title()`), calmed the active AI dock button from red danger to Electric Blue accent, and added global `<select>`/`checkbox`/`radio` styling in `tokens.css`.
- **Pre-Release 5-Stage Polish**: Added scrollable vertical tab rail (`WM_MOUSEWHEEL` + scrollbar), middle-click tab close, right-click tab context menu (`Mute/Pin/Duplicate/Close`), `Ctrl+M` mute, 2px top viewport loading bar (`on_loading_progress_change`), sidebar download progress pill, unfocused compact domain display in address bar, foldered Chrome bookmark import & filter chips in `Bookmarks.svelte`, Site Permissions manager (`vela://api/permissions*` + `Settings.svelte`), 100% EN/ID localization in `Settings.svelte`, `VELA_*` env var precedence, PE icon resource embedding (`vela.exe` via `BeginUpdateResourceW`), and `installer/oxyn.iss` / `.github/workflows/release.yml` version macro fixes.

## Verification Status (`2026-12-16`)

- `ui/`: `npm run check` (`svelte-check`: **0 errors**), `npm run build` (**PASS** — `svelte@5.61.1`, `npm audit`: **0 vulnerabilities**)
- `cargo test --workspace`: **111/111 PASS**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings)
- `scripts/smoke-ui.ps1` (`target\release\bundle\vela.exe`): **PASS** (UIA 17 controls, Light & Dark across 11 internal pages)
- `scripts/verify-agent.ps1 -Release -SkipBundle`: **18/18 PASS**
- `scripts/verify-color-scheme.ps1`: **PASS** (`color-test-light.png` `DARK=false`, `color-test-dark.png` `DARK=true`, plus 6 internal pages Light/Dark in `docs/screenshots/stage6b/`)
- `scripts/verify-agent.ps1 -Release -SkipBundle`: **18/18 PASS** (Stage 6 baseline)

## Pending / Human-Action Items (Stage 7 Part B)

- **Signing & distribution**: Provision Authenticode cert + production Ed25519 release pubkey, configure `git remote` / `UPDATE_REPO`, and publish signed release.
- **Manual QA**: Fill in `docs/qa-checklist.md` (human Narrator listen-through, IME composition, multi-monitor DPI drag, top-site matrix including `kagi.com`, `github.com`, `wikipedia.org`, `youtube.com`) and run 30–120 min unattended soak (`scripts/soak-test.ps1 -Minutes 30 -Release`).
