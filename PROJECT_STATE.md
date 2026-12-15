# Oxyn Project State (Stage 6 UI/UX Polish Complete — `0.4.0` + Stage 6)

Updated: 2026-12-15

## Completed & Committed on `master`

- **Stages 1–5 (`0.3.0-beta.1`) & Post-Beta (`0.4.0`)**: Native Win32 + CEF Alloy shell, Brave `adblock-rust`, sleeping tabs, `oxyn-core`, privacy defaults, `oxyn-agent` MCP server + `oxyn-mcp-stdio`, stability/security hardening, signed Ed25519 + `WinVerifyTrust` update verification, full EN/ID i18n, native Win32 UIA `TabItem`/`Button` providers, nightly `cargo-fuzz` CI.
- **Stage 6 — UI/UX Polish & Product Completeness**:
  - **Part 1 (Design System & Shell)**: `docs/stage6-ui-plan.md`, unified Light/Dark/High-Contrast tokens (`crates/oxyn-app/src/tokens.rs`), DWM dark titlebar (`DWMWA_USE_IMMERSIVE_DARK_MODE`), Lucide vector icon library (`crates/oxyn-app/src/icons.rs`, ISC recorded in `THIRD_PARTY_NOTICES.md`), Win32 tooltips & hover tracking, rounded address-bar pill, tab middle-click/context menu (Pin/Duplicate/Mute/Close Others)/drag-to-reorder, per-site Shield popover, per-monitor `WM_DPICHANGED`, and cross-thread `SharedUiSnapshot` fixing IO-thread theme/sandbox sync.
  - **Part 2 (Internal Pages)**: `crates/oxyn-app/src/pages.rs` — redesigned `oxyn://newtab` (search, shortcuts grid, local privacy summary), unified searchable 8-section `oxyn://settings` (with per-section Reset to defaults & local data-location note), `oxyn://bookmarks`/`downloads`, dedicated `oxyn://agent` control panel, unified `oxyn://error` (offline/dns/policy/cert with collapsed Advanced warning), `oxyn://about`, `oxyn://licenses`, and `Ctrl+/` `oxyn://shortcuts`.
  - **Part 3 (Branding, First-Run & Polish)**: Original SVGs (`assets/branding/oxyn-{mark,logo-light,logo-dark}.svg`) + 6-resolution `assets/branding/oxyn.ico` applied to window/taskbar (`WM_SETICON`) & `installer/oxyn.iss`, 3-step skippable `oxyn://welcome`, dark titlebars on native confirmation dialogs.
  - **Parts 4–6 (Accessibility, Gaps & Verification)**: `Ctrl+P` Print (including Microsoft Print to PDF), `docs/gaps.md`, `docs/qa-checklist.md`, `scripts/smoke-ui.ps1`, `scripts/capture-stage6.ps1`, `docs/ui-review.md`, and Light/Dark screenshots in `docs/screenshots/stage6/`.

## Verification Status (`2026-12-15`)

- `cargo test --workspace`: **98/98 PASS**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings)
- `scripts/smoke-ui.ps1`: **PASS** (UIA `ControlType.Button` + `ControlType.TabItem`, Light & Dark launch across 11 internal pages)
- `scripts/verify-agent.ps1 -Release -SkipBundle`: **18/18 PASS**
- **Performance guard (Before vs After Stage 6)**: `cef_initialized` `190ms -> 162ms`, `adblock_ready_at` `23ms -> 22ms`, idle private memory `154.6 MB -> 148.9 MB` (7 procs) — zero regression.

## Pending / Human-Action Items

- **Manual QA**: Fill in `docs/qa-checklist.md` (human Narrator listen-through, IME composition, multi-monitor DPI drag, top-site matrix) and run 30-min / 2-hour unattended soak (`scripts/soak-test.ps1 -Minutes 30 -Release`).
- **Stage 7 / Publish**: Approve larger OS-integration gaps in `docs/gaps.md`, provision Authenticode cert + Ed25519 release pubkey, configure `git remote` / `UPDATE_REPO`, and publish signed release.
