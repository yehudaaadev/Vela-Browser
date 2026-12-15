# Changelog

All notable changes to Oxyn are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.0] - 2026-12-15

### Added
- Signed update verification (`crates/oxyn-app/src/update.rs`): Ed25519 manifest signature verification with dual-key rotation, version + `published_at` downgrade protection, streaming SHA-256 + exact-size verification, Windows `WinVerifyTrust` Authenticode check, and atomic `.part` staged downloads.
- Full EN/ID i18n coverage (`crates/oxyn-app/src/i18n.rs`, `scheme.rs`, `window.rs`): localized all `oxyn://` internal pages (`bookmarks`, `history`, `downloads`, `settings`, `https-warning`, `crash`, `about`) and the Win32 chrome popup menu.
- Native Win32 UI Automation provider (`crates/oxyn-app/src/uia.rs`): `IRawElementProviderSimple` + `ISelectionItemProvider` (`ControlType.TabItem`) for owner-drawn tabs and `IInvokeProvider` (`ControlType.Button`) for toolbar/close buttons, plus `WS_TABSTOP` on all owner-drawn chrome controls.
- Nightly libFuzzer CI workflow (`.github/workflows/fuzz.yml`) covering `bookmark_import`, `tracking_stripper`, and `chunked_decoder`.

## [0.3.0-beta.1] - 2026-12-14

### Added
- Stability & crash recovery: atomic config/store writes, `--safe-mode`, per-tab renderer crash isolation (`oxyn://crash`) with Reload, local-only crash reports (`%LOCALAPPDATA%\Oxyn\crashes\`) + "Open Crash Folder", and `scripts/soak-test.ps1`.
- Security hardening: `docs/threat-model.md`, `docs/security-review.md`, POST-only `oxyn://api/*` routes, download filename & session-restore URL sanitization, hard agent isolation from `oxyn://` and private windows, adversarial agent test suite, `cargo-audit` + clippy CI gates, and seeded parser fuzzing (`crates/oxyn-fuzz`).
- Updates & hygiene: manual-only GitHub Releases update checker (disabled by default unless `UPDATE_REPO` is set), `docs/update-check.md`, SHA-256 verification guide in `docs/auto-update-design.md`, and visible Chromium-age warning banner in chrome.
- Performance: async adblock loading off the startup critical path, `OXYN_PROFILE_STARTUP=1` profiling, per-host cosmetic CSS cache, off-UI-thread filter list updates, and memory-pressure-aware tab sleeping (`GlobalMemoryStatusEx`, configurable `memory_pressure_sleep_pct`).
- Accessibility & polish: visible `ODS_FOCUS` focus rings across chrome buttons/tabs, `F6` / `Shift+F6` chrome focus cycling, automatic `set_accessibility_state(ENABLED)` when a screen reader is active, `scripts/check-uia.ps1` + `docs/accessibility-report.md`, Windows High Contrast & TextScaleFactor support, first-run `oxyn://welcome` with neutral search-engine choice, and English/Indonesian (`en`/`id`) string externalization.
- Agent UX: scoped task sessions (`task.start`, `task.status`, `task.end`), per-task domain allowlist, loop protection, action previews, Pause/Resume/Stop controls in chrome menu, `page.get_text` and `page.find` (accessibility-tree only, no arbitrary JS), and `docs/agent-quickstart.md`.
- Beta documentation: `docs/known-issues.md`, `ROADMAP.md`, and `docs/release-checklist.md`.

## [0.2.0] - 2026-12-10

### Added
- Owner-drawn Win32 top chrome with security indicator (`HTTPS`/`HTTP`/`Oxyn`), compact menu, always-visible AI status/kill switch, and Windows Light/Dark theme support.
- Trusted `oxyn://` internal pages (`newtab`, `about`, `bookmarks`, `history`, `downloads`, `settings`) with strict CSP and origin isolation.
- `oxyn-core` crate for local bookmarks, history, permissions, third-party cookie rules, HTTPS-first policy, downloads tracking, and session restore.
- `oxyn-mcp-stdio` stdio-to-HTTP MCP bridge and `tabs.wait_for_load`.

## [0.1.0] - 2026-12-09

### Added
- Stages 1-3 baseline: Windows `x86_64` CEF browser shell (`oxyn-app`), built-in EasyList/EasyPrivacy ad & tracker blocking (`oxyn-adblock`), sleeping tabs (`oxyn-tabs`), local MCP agent server (`oxyn-agent`), Windows CEF sandbox release bundle, and end-to-end verification (`scripts/verify-agent.ps1`).
