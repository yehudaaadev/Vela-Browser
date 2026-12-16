# Oxyn — Stage 6b Implementation Plan: Svelte 5 UI Rebuild & Website Color-Scheme Sync

## 1. What We Found (Codebase Inspection)

1. **Top Chrome & Native Shell (`crates/oxyn-app/src/window.rs`, `d2d.rs`, `popups.rs`, `uia.rs`)**:
   - Oxyn uses a native Win32 host window (`OxynMainWindow`) with `BS_OWNERDRAW` child controls subclassed in `uia.rs` (`TabItem` and `Button` UIA providers) and painted via Direct2D/DirectWrite (`d2d.rs`) plus custom rounded `WS_POPUP` menus/autocomplete/tab-search (`popups.rs`).
   - Native confirmation dialogs (`show_confirm_dialog`, `show_download_confirm_dialog`, `MessageBoxW`) remain unspoofable Win32 dialogs.
2. **Internal `oxyn://` Pages (`crates/oxyn-app/src/scheme.rs`, `pages.rs`, `i18n.rs`, `tokens.rs`)**:
   - All 11 internal pages (`newtab`, `welcome`, `settings`, `bookmarks`, `history`, `downloads`, `agent`, `about`, `licenses`, `shortcuts`, `error`, `crash`, `https-warning`) are currently server-rendered as Rust `format!` HTML strings with inline `<style>` and `<script>`.
   - `OxynSchemeHandlerFactory` registers `oxyn://` with `CEF_SCHEME_OPTION_STANDARD | SECURE | CORS_ENABLED | FETCH_ENABLED` and enforces `may_serve_oxyn()` (rejects non-`oxyn://` referrers and restricts sub-frames to `oxyn://api/`).
   - Current CSP on `oxyn://`: `default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'self' oxyn:`. Rebuilding in Svelte 5 + Vite allows tightening CSP to `style-src 'self'; script-src 'self'` (removing `'unsafe-inline'` completely).
3. **Rust <-> UI Message Layer (`scheme.rs` + `tabs.rs`)**:
   - State-changing operations use `POST oxyn://api/*` (`settings/set`, `settings/reset`, `welcome/complete`, `agent/action`, `default-browser/register|unregister`, `privacy/clear`, `bookmarks/remove|import`, `history/clear|toggle`, `downloads/cancel|open|folder`, `permissions/remove`, `https/bypass`, `update/check|status`).
   - Read-only state is currently baked into HTML at render time. For a static Svelte SPA, we only need read-only JSON GET endpoints (e.g. `GET oxyn://api/state`, `GET oxyn://api/history?q=...`, `GET oxyn://api/bookmarks`, `GET oxyn://api/downloads`, `GET oxyn://api/error?...`, `GET oxyn://api/about`) while keeping all existing `POST oxyn://api/*` validation intact.
4. **Website `prefers-color-scheme` Bug (Part 2)**:
   - Currently `ThemeMode` only updates Win32 DWM titlebar, `ThemePalette`, and `SharedUiSnapshot.is_dark` for `oxyn://` pages. Chromium's `RequestContext` is never told about `ThemeMode`, so websites always see Windows' `AppsUseLightTheme` value.
   - `cef-158.1.0+158.0.7` exposes `RequestContext::set_chrome_color_scheme(variant: ColorVariant, user_color: u32)` (`ColorVariant::SYSTEM`, `ColorVariant::LIGHT`, `ColorVariant::DARK`) on the global `RequestContext`.

---

## 2. Proposed Svelte 5 Architecture

1. **Frontend Workspace (`ui/` at repo root)**:
   - Plain **Svelte 5** SPA + **Vite** + **TypeScript** (`strict: true`) with hash routing (`#/newtab`, `#/settings`, `#/bookmarks`, `#/history`, `#/downloads`, `#/agent`, `#/about`, `#/licenses`, `#/shortcuts`, `#/welcome`, `#/error`, `#/crash`, `#/https-warning`).
   - **Minimal dependencies** (exact pinned versions + committed `package-lock.json`):
     - `svelte`, `@sveltejs/vite-plugin-svelte`, `vite`, `typescript`, `lucide-svelte` (ISC license, recorded in `THIRD_PARTY_NOTICES.md`). No CSS/UI frameworks.
   - **CSP Tightening**:
  - `default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self' oxyn:; font-src 'self'`
  - **Why `connect-src` includes `oxyn:`**: Because `oxyn://` is registered with `CEF_SCHEME_OPTION_STANDARD`, `oxyn://welcome` / `oxyn://settings` and `oxyn://api/...` have different hosts (`welcome` vs `api`), so `'self'` alone blocks `fetch('oxyn://api/...')`. (Alternatively, serving the SPA and API under `oxyn://app/` would allow `'self'` alone; keeping `oxyn:` preserves backward compatibility with existing `oxyn://api/*` routes.)
  - Tab favicons are served only via `oxyn://` or `data:` URIs (`img-src 'self' data:`); `https:` is never added to `img-src`.
  - Automated test: fail on any CSP console violation (including Svelte transitions/inline styles).
2. **Rust Static Asset Serving & Read-Only State API (`scheme.rs`)**:
   - Serve static files from `ui/dist/` for `oxyn://app/*` and redirect/map `oxyn://newtab`, `oxyn://settings`, etc. to serve the SPA shell (`index.html`) while preserving `window.location` / hash route.
   - Add read-only `GET oxyn://api/*` endpoints (`bootstrap`, `bookmarks`, `history`, `downloads`, `agent-log`) that:
     - Are served **only** to requests originating from internal `oxyn://` pages (`may_serve_oxyn`), rejecting all other origins/referrers.
     - Send `Cache-Control: no-store`.
     - Never expose private-window data.
     - Automated test: a local `http://` page attempting `fetch()` / `<img>` to `oxyn://api/history` and `oxyn://api/bookmarks` must fail.
   - Keep all existing `POST oxyn://api/*` routes and validation unchanged; add unit tests for any new query/JSON validation and CSP header enforcement.
3. **Website Color-Scheme Sync (`cef_app.rs`, `tabs.rs`, `window.rs`)**:
   - **Primary mechanism**: Call `request_context_get_global_context().set_chrome_color_scheme(variant, 0)` on startup (`on_context_initialized`), whenever `theme` changes in Settings (`apply_setting_api`), and on `WM_SETTINGCHANGE` when `ThemeMode::System` is active.
   - **Verification & Fallback**: Do **not** assume `set_chrome_color_scheme` changes `prefers-color-scheme` for web content. Prove it with a local `matchMedia('(prefers-color-scheme: dark)').matches` test page in Light, Dark, and System. If `set_chrome_color_scheme` does not affect web content, fall back to CDP `Emulation.setEmulatedMedia` (`{ media: "", features: [{ name: "prefers-color-scheme", value: "light" | "dark" }] }`) for every tab (including new tabs, popups, and restored/woken tabs), and report which mechanism was used and why.
4. **Reproducible Build & CI**:
   - Add `docs/building.md` documenting `cd ui && npm ci && npm run build` before `cargo build`.
   - Update `.github/workflows/ci.yml` to run `npm ci`, `npm run build`, `npm audit --audit-level=high`, and `npm ls` before `cargo build --workspace`.

---

## 3. Design Brief & Design Tokens

- **Design Brief**: Fast, calm, minimal, privacy-first. Clean surface hierarchy, restrained single accent (`#0b66d4` Light / `#4da3ff` Dark), system font stack (`'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif`), zero remote assets.
- **Tokens (`ui/src/styles/tokens.css`)**:
  - Colors: `--ox-bg-canvas`, `--ox-bg-surface`, `--ox-bg-subtle`, `--ox-bg-hover`, `--ox-bg-pressed`, `--ox-border-subtle`, `--ox-border-strong`, `--ox-text-primary`, `--ox-text-secondary`, `--ox-text-muted`, `--ox-accent`, `--ox-accent-subtle`, `--ox-on-accent`, `--ox-success`, `--ox-warning`, `--ox-danger`, `--ox-agent-tint`, `--ox-agent-accent`.
  - Scale: 4px spacing grid (`--ox-space-1`..`--ox-space-8`), radii (`4px`, `6px`, `10px`, `999px`), shadows (`--ox-shadow-sm`, `--ox-shadow-md`), motion (`90ms` fast, `130ms` standard, `0ms` under `prefers-reduced-motion: reduce`), and `forced-colors: active` High Contrast overrides.
- **Screens**: `NewTab`, `Settings` (sticky sidebar, search, toggle/segmented/slider/stepper controls, confirm-reset), `Bookmarks`, `History`, `Downloads`, `Agent`, `About`, `Licenses`, `Shortcuts`, `Welcome`, `Error`, `HttpsWarning`, `Crash`.
- **Baseline Performance (`PROJECT_STATE.md` Stage 6)**: `cef_initialized` `162ms`, `adblock_ready_at` `22ms`, idle private memory `148.9 MB` (7 procs). Stage 6b must stay within this budget and report before/after + UI bundle size.
- **Icons**: Verify `@lucide/svelte` (Svelte 5 runes-compatible) vs `lucide-svelte`, pin exact version, and record ISC license in `THIRD_PARTY_NOTICES.md`.

---

## 4. Order of Work

1. **Step 1**: Scaffold `ui/` (Svelte 5 + Vite + TypeScript + `lucide-svelte`, pinned versions + `package-lock.json`), `tokens.css`, `i18n.ts`, and shared UI primitives (`Toggle`, `SegmentedControl`, `Slider`, `Card`, `EmptyState`).
2. **Step 2**: Wire static asset embedding & strict CSP (`script-src 'self'; style-src 'self'`) + read-only `GET oxyn://api/*` endpoints in `scheme.rs`, plus `docs/building.md` and `.github/workflows/ci.yml`.
3. **Step 3**: Rebuild all internal pages in Svelte (`NewTab`, `Settings` with sticky sidebar + search + confirm-reset, `Bookmarks`, `History`, `Downloads`, `Agent`, `About`, `Licenses`, `Shortcuts`, `Welcome`, `Error`/`HttpsWarning`/`Crash`) and align native dialog wording.
4. **Step 4**: Implement website `prefers-color-scheme` sync (`set_chrome_color_scheme` + live `WM_SETTINGCHANGE` + open-tab update) and add automated local test-page verification.
5. **Step 5**: Run full verification (`verify-agent.ps1`, `cargo test --workspace`, `cargo clippy`, `cargo audit`, `cargo deny check`, `npm audit`, `smoke-ui.ps1`, 30-min soak test, cold-start/memory/bundle-size benchmark), capture Light + Dark screenshots to `docs/screenshots/stage6b/`, and update `docs/qa-checklist.md`, `docs/ui-review.md`, and `PROJECT_STATE.md`.
