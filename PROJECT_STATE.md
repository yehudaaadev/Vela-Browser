# Oxyn Project State (Stage 5 Beta Ready — 0.3.0-beta.1)

Updated: 2026-12-14

## Completed & Committed on `master`

- **Stages 1–4 (`0.2.0`)**: Native Win32 + CEF Alloy browser shell, Brave `adblock-rust` (EasyList/EasyPrivacy + tracking param stripping + cosmetic CSS), sleeping tabs, owner-drawn Light/Dark chrome, `oxyn://` internal pages, `oxyn-core` stores, privacy defaults (3P cookie blocking, HTTPS-first, referrer trimming, Private Window), `oxyn-agent` MCP server + `oxyn-mcp-stdio`.
- **Stage 5 Part 1 (Stability)**: Atomic writes + corrupted-config resilience, `--safe-mode`, per-tab renderer crash isolation (`oxyn://crash`), local-only crash reports (`%LOCALAPPDATA%\Oxyn\crashes\`) + "Open Crash Folder", `scripts/soak-test.ps1`.
- **Stage 5 Part 2 (Security)**: `docs/threat-model.md`, POST-only `oxyn://api/*` + CSP/origin hardening, download name & session-restore URL sanitization, hard agent isolation from `oxyn://` and private windows, clippy-clean CI + `cargo-audit` + `crates/oxyn-fuzz`, adversarial agent test suite, `docs/security-review.md`.
- **Stage 5 Part 3 (Updates & Age Warning)**: Manual-only GitHub Releases update checker (`crates/oxyn-app/src/update.rs`, disabled unless `UPDATE_REPO` is set) + `docs/update-check.md`, SHA-256 verification guide (`docs/auto-update-design.md`), visible dismissible Chromium-age warning banner in chrome (`crates/oxyn-app/src/window.rs`).
- **Stage 5 Part 4 (Performance)**: Async adblock engine init off startup critical path (`pre_cef_init=10ms`, `adblock_ready_at=43ms`, `cef_initialized=425ms` in sandboxed release), `OXYN_PROFILE_STARTUP=1`, per-host cosmetic CSS cache + off-UI-thread filter list updates, memory-pressure-aware sleeping (`GlobalMemoryStatusEx`, configurable `memory_pressure_sleep_pct`), updated `README.md` Performance section.
- **Stage 5 Part 5 (Polish & Accessibility)**: `ODS_FOCUS` focus rings + `F6` / `Shift+F6` chrome focus cycling, screen-reader `set_accessibility_state(ENABLED)` + `scripts/check-uia.ps1` + `docs/accessibility-report.md`, Windows High Contrast & `TextScaleFactor` support, first-run `oxyn://welcome` with neutral search-engine choice, EN/ID string externalization (`crates/oxyn-app/src/i18n.rs`).
- **Stage 5 Part 6 (Agent UX)**: Scoped task sessions (`crates/oxyn-agent/src/task.rs`: `task.start`, `task.status`, `task.end`), per-task domain allowlist, loop protection, action previews, UI Pause/Resume/Stop in chrome menu, `page.get_text` + `page.find` (AX tree only, zero arbitrary JS), `docs/agent-quickstart.md`.
- **Stage 5 Part 7 (Beta Release Prep)**: `README.md` honesty pass, `CHANGELOG.md`, `docs/known-issues.md`, `ROADMAP.md`, `docs/release-checklist.md`, workspace bumped to `0.3.0-beta.1`, local sandboxed beta bundle + `oxyn-mcp-stdio.exe` + `dist/oxyn-0.3.0-beta.1-windows-x64-portable.zip` + `dist/SHA256SUMS.txt`.

## Verification Status (`0.3.0-beta.1`)

- `cargo test --workspace`: **88/88 PASS**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings)
- `scripts/verify-agent.ps1 -Release -SkipBundle`: **18/18 PASS**
- `scripts/measure-memory.ps1 -SkipReleaseBuild` (`2026-12-14`, 10 tabs): Chrome `2,946.9 MB` (71 procs) vs Oxyn adblock OFF `2,245.2 MB` (48 procs), adblock ON `1,180.1 MB` (16 procs), adblock ON + sleep `289.7 MB` (6 procs).
- `scripts/check-uia.ps1`: Executed; 12 direct UIA chrome children observed (`BS_OWNERDRAW` `ControlType.Pane` limitation documented in `docs/accessibility-report.md`).
- Local artifacts in `dist/`: `oxyn-0.3.0-beta.1-windows-x64-portable.zip` + `SHA256SUMS.txt` (`ISCC.exe` not installed locally, so `.exe` installer skipped).
- Local annotated git tag `v0.3.0-beta.1` created (not pushed).

## Pending / Human-Action Items

- **Publish**: Configure git remote / `UPDATE_REPO`, push branch + `v0.3.0-beta.1` tag, upload `dist/` artifacts.
- **Manual human checks**: Full 2-hour unattended soak run (`scripts/soak-test.ps1`) and human Windows Narrator listen-through.
