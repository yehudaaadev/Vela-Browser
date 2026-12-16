# Vela Browser Roadmap

## Completed

- **Stages 1–3**: Win32 + CEF Alloy shell, built-in Brave `adblock-rust` (EasyList/EasyPrivacy + tracking param stripping + cosmetic CSS), sleeping tabs, localhost-only MCP agent server with native Win32 confirmations and Kill Switch.
- **Stage 4 (`0.2.0`)**: Daily-driver browsing (bookmarks + HTML import, history, downloads, Find in page, session restore, permissions, context menu), privacy defaults (third-party cookie blocking, HTTPS-first, referrer trimming, private windows, zero Vela telemetry), Light/Dark Win32 chrome, `vela://` internal pages, `oxyn-mcp-stdio` bridge, `tabs.wait_for_load`, Windows Inno Setup installer.
- **Stage 5 (`0.3.0-beta.1`)**:
  - Stability: atomic writes + corrupted-config resilience, `--safe-mode`, per-tab renderer crash isolation & reload page, local-only crash reports, soak harness.
  - Security: threat model, `vela://` POST/CSP/isolation hardening, download/session/path-traversal sanitization, hard agent isolation from `vela://` and private windows, adversarial agent test suite, clippy-clean CI + `cargo-audit` + parser fuzzing, security review doc.
  - Updates & hygiene: manual GitHub Releases update checker (disabled by default), SHA-256 verification docs, visible Chromium-age chrome warning banner.
  - Performance: async adblock init off startup critical path, startup profiling (`OXYN_PROFILE_STARTUP`), memory-pressure-aware sleeping (`GlobalMemoryStatusEx`), per-host cosmetic CSS cache & off-UI-thread filter updates.
  - Polish & accessibility: `F6` chrome focus cycling + `ODS_FOCUS` focus rings, screen-reader AX enablement + UIA inspection script, Windows High-Contrast & TextScaleFactor support, first-run welcome with neutral search-engine choice, EN/ID string externalization.
  - Agent UX: scoped task sessions (`task.start`/`task.status`/`task.end`), per-task domain allowlist, loop protection, action previews, UI Pause/Resume/Stop, `page.get_text` + `page.find` (no arbitrary JS), quickstart guide.

## Post-Beta (`0.4.0`)

- **Completed in `0.4.0`**:
  - **Signed manifest & updater verification**: Ed25519 manifest signature verification with dual-key rotation, version + timestamp downgrade protection, streaming SHA-256 + exact-size verification, Windows `WinVerifyTrust` Authenticode check, and atomic `.part` staged downloads in `crates/oxyn-app/src/update.rs`.
  - **Full EN/ID i18n coverage**: Externalized all `vela://` internal pages (`newtab`, `welcome`, `bookmarks`, `history`, `downloads`, `settings`, `https-warning`, `crash`, `about`) and the Win32 chrome popup menu into `crates/oxyn-app/src/i18n.rs`.
  - **Native UIA `TabItem` / `Button` provider**: Implemented `IRawElementProviderSimple` + `ISelectionItemProvider` + `IInvokeProvider` in `crates/oxyn-app/src/uia.rs` for owner-drawn tabs and toolbar buttons (`WM_GETOBJECT` + `UiaReturnRawElementProvider`) with `WS_TABSTOP`.
  - **Nightly `cargo-fuzz` CI**: Added `.github/workflows/fuzz.yml` running nightly libFuzzer jobs across `bookmark_import`, `tracking_stripper`, and `chunked_decoder`.
- **Remaining future work**:
  - **Code signing certificate & release channel**: Provision Authenticode certificate + embedded release Ed25519 public key and configure `UPDATE_REPO`.
  - **Cross-platform exploration**: Evaluate macOS / Linux native shells while keeping `oxyn-core`, `oxyn-tabs`, `oxyn-adblock`, and `oxyn-agent` platform-agnostic.
