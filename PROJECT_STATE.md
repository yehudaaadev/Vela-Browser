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


## Next Session Blueprint (Ready to Execute on "lanjut")

All features below are **opt-in / user-configurable in `vela://settings`** (Brave Search remains the clean default unless the user selects `Auto` or another provider).

### 1. Local Password Manager (Windows DPAPI + CSV Import)
- **[NEW] `crates/oxyn-core/src/passwords.rs`**: `PasswordEntry { id, origin, username, encrypted_password_b64, updated_at_unix }`, `PasswordStore` backed by `passwords.json` (`config::passwords_path()`), Windows DPAPI `CryptProtectData` / `CryptUnprotectData` (via `windows-sys` `Win32::Security::Cryptography`), `import_chrome_csv(&str)` (handles `name,url,username,password`). Export `pub mod passwords;` in `crates/oxyn-core/src/lib.rs`.
- **[MODIFY] `crates/oxyn-app/src/config.rs`**: Add `passwords_path() -> PathBuf` and `pub password_manager_enabled: bool` (default `true`, toggleable in `vela://settings`).
- **[MODIFY] `crates/oxyn-app/src/tabs.rs` & `scheme.rs`**: Add `GET vela://api/passwords`, `POST vela://api/passwords/save`, `POST vela://api/passwords/delete`, `POST vela://api/passwords/import-csv` (never return plaintext passwords in `api/passwords` list; return masked or reveal only on explicit user action). Add lightweight login-form submit/autofill JS hook in `cef_app.rs` (`on_load_end` for `http(s)://` when `password_manager_enabled`).
- **[MODIFY] `ui/src/lib/api.ts`, `ui/src/lib/i18n.ts`, `ui/src/pages/Settings.svelte`**: Add Passwords manager + CSV import UI inside `#sec-privacy`.

### 2. DRM Fallback (`Open in Edge / Chrome`)
- **[MODIFY] `crates/oxyn-app/src/config.rs`**: Add `is_drm_domain(url: &str) -> bool` (`netflix.com`, `open.spotify.com`, `disneyplus.com`, `primevideo.com`, `tv.apple.com`) and `pub drm_fallback_prompt: bool` (default `true`, toggleable in `vela://settings`).
- **[MODIFY] `crates/oxyn-app/src/tabs.rs` & `window.rs`**: Add `open_in_system_browser(url: &str)` (prefers Edge/Chrome executable or `ShellExecuteW` `"open"`), add **"Open in Edge / Chrome"** to `show_tab_context_menu` in `window.rs`, and show a non-blocking top banner when `is_drm_domain` is active.

### 3. Expanded Search Providers + Opt-In Auto Search Mode
- **[MODIFY] `crates/oxyn-app/src/config.rs` & `scheme.rs`**:
  - Add presets: `perplexity` (`https://www.perplexity.ai/search?q={query}`), `qwant` (`https://www.qwant.com/?q={query}`), `bing` (`https://www.bing.com/search?q={query}`), plus bangs `!p`, `!q`, `!bi`, `!w` (Wikipedia), `!gh` (GitHub), `!yt` (YouTube).
  - Add `"auto"` mode (`search_engine = "auto"`, **not default** — user selects in `vela://settings`): deterministic local routing in `resolve_search_query()`: research/long questions (>=6 words or `why/how/explain/jelaskan/mengapa/vs`) -> Perplexity; coding/tech (`rust/python/npm/git/error/api`) -> Brave; general -> user's `auto_search_fallback` (`brave`/`google`/`duckduckgo`).
- **[MODIFY] `ui/src/pages/Settings.svelte` & `ui/src/lib/i18n.ts`**: Add `Auto (Smart)` and all new providers to the Search Engine selector.

### 4. Pinned Favorites Grid, Multi-Profile Switcher & Split View
- **[MODIFY] `crates/oxyn-app/src/window.rs` & `tabs.rs`**:
  - **Pinned Favorites**: Render pinned tabs as compact icon/title tiles in a dedicated row above `TABS` in the sidebar.
  - **Multi-Profile Switcher**: Add `profiles.json` in `oxyn_data_root()` + menu/dock switcher that launches `vela.exe` with `--user-data-dir=<profile_dir>` / `VELA_USER_DATA_DIR`.
  - **Split View**: Store `split_tab_id: Option<TabId>` in `BrowserState`; in `layout_chrome_and_browser()`, lay out primary `active_child` (left 50%) and `split_child` (right 50%) side by side, toggled via `show_tab_context_menu` ("Open in Split View").

### 5. Command Palette (`Ctrl+K`) & Reader Mode (`Ctrl+Alt+R`)
- **[MODIFY] `crates/oxyn-app/src/popups.rs` & `window.rs`**: Extend `show_tab_search` (`Ctrl+K`) into a unified **Command Palette** (switch tabs, search bookmarks/history, toggle Split View, switch search mode, open Settings/New Private Window).
- **[MODIFY] `crates/oxyn-app/src/window.rs` & `cef_app.rs`**: Add `Ctrl+Alt+R` **Reader Mode** that injects a local DOM article-extraction stylesheet/overlay matching the active Light/Dark palette.

### Verification Commands After Implementation
1. `Push-Location ui; npm run check; if ($LASTEXITCODE -eq 0) { npm run build }; Pop-Location`
2. `cargo test --workspace -q; if ($LASTEXITCODE -eq 0) { cargo clippy -q --workspace --all-targets -- -D warnings }`
3. `& .\scripts\bundle-release.ps1; if ($LASTEXITCODE -eq 0) { & .\scripts\smoke-ui.ps1 }`
