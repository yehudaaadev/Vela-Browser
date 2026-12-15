# Oxyn Project State (`0.4.0` Local Release Ready)

Updated: 2026-12-15

## Completed & Committed on `master`

- **Stages 1–4 (`0.2.0`)**: Native Win32 + CEF Alloy browser shell, Brave `adblock-rust` (EasyList/EasyPrivacy + tracking param stripping + cosmetic CSS), sleeping tabs, owner-drawn Light/Dark chrome, `oxyn://` internal pages, `oxyn-core` stores, privacy defaults (3P cookie blocking, HTTPS-first, referrer trimming, Private Window), `oxyn-agent` MCP server + `oxyn-mcp-stdio`.
- **Stage 5 (`0.3.0-beta.1`)**: Stability (atomic writes, `--safe-mode`, per-tab crash isolation, local crash reports, soak harness), Security (threat model, POST-only `oxyn://api/*`, hard agent isolation, adversarial tests, `cargo-audit` + `crates/oxyn-fuzz`), Updates (manual GitHub Releases checker, Chromium-age banner), Performance (async adblock init, cosmetic CSS cache, memory-pressure sleeping), Polish & Accessibility (`ODS_FOCUS` rings, `F6` focus cycling, High Contrast, TextScaleFactor, `oxyn://welcome`), Agent UX (`task.start`/`status`/`end`, scoped domains, loop protection, `page.get_text`/`page.find`).
- **Post-Beta (`0.4.0`)**:
  - **Nightly `cargo-fuzz` CI**: `.github/workflows/fuzz.yml` (nightly cron + `workflow_dispatch` on `ubuntu-latest` for `bookmark_import`, `tracking_stripper`, `chunked_decoder`).
  - **Signed manifest & updater verification**: `crates/oxyn-app/src/update.rs` (`SignedUpdateManifest`, Ed25519 signature verification via `ring` with dual-key rotation, version + `published_at` downgrade protection, streaming SHA-256 + exact-size verification, Windows `WinVerifyTrust` Authenticode check, atomic `.part` staged downloads) + updated `docs/auto-update-design.md`.
  - **Full EN/ID i18n coverage**: `crates/oxyn-app/src/i18n.rs`, `scheme.rs`, `window.rs` — localized all `oxyn://` internal pages (`newtab`, `welcome`, `bookmarks`, `history`, `downloads`, `settings`, `https-warning`, `crash`, `about`) and the Win32 chrome popup menu.
  - **Native Win32 UIA `TabItem` / `Button` provider**: `crates/oxyn-app/src/uia.rs` + `window.rs` (`WM_GETOBJECT` -> `UiaReturnRawElementProvider`, `IRawElementProviderSimple` + `ISelectionItemProvider` + `IInvokeProvider`, `WS_TABSTOP`) + updated `docs/accessibility-report.md`.
  - **Release artifacts (`dist/`)**: `oxyn-0.4.0-windows-x64-portable.zip` (SHA-256 `23b7c49dc715e9b62294fb728ebf2f2ce6705c9ac1186b9f8c3f16a48057d0ed`) + `SHA256SUMS.txt` + local annotated git tag `v0.4.0`.

## Verification Status (`0.4.0`, `2026-12-15`)

- `cargo test --workspace`: **93/93 PASS**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings)
- `scripts/bundle-release.ps1`: **PASS** (`target\release\bundle\oxyn-app.exe` built with sandbox enabled)
- `scripts/check-uia.ps1`: **PASS** — all 9 owner-drawn toolbar/close buttons report `ControlType.Button` (`Focusable=True`), active tab reports `ControlType.TabItem` (`Focusable=True`).
- `scripts/verify-agent.ps1 -Release -SkipBundle`: **18/18 PASS**
- `scripts/audit-network.ps1 -DurationSeconds 10`: **PASS** (zero Oxyn telemetry; only Chromium runtime connection `216.239.38.120:443`).
- `scripts/soak-test.ps1 -Minutes 2 -Release -SkipBundle -CycleSeconds 15 -SampleSeconds 15`: **PASS (SMOKE RUN, not a 2-hour soak)** — 8 churn cycles, 0 MCP errors, 0 crashes, 0 stderr errors, clean shutdown `True`, private memory `427.6 -> 351.4 MB`, handles `6022 -> 5716`.
- `scripts/measure-memory.ps1 -SkipReleaseBuild` (`2026-12-14`, 10 tabs): Chrome `2,946.9 MB` (71 procs) vs Oxyn adblock OFF `2,245.2 MB` (48 procs), adblock ON `1,180.1 MB` (16 procs), adblock ON + sleep `289.7 MB` (6 procs).

## Pending / Human-Action Items

- **Publish**: Configure `git remote` / `UPDATE_REPO`, provision Authenticode signing cert & Ed25519 release pubkey, push `master` + `v0.4.0` tag, and upload `dist/` artifacts to GitHub Releases.
- **Manual human checks**: Full 2-hour unattended soak run (`scripts/soak-test.ps1 -Minutes 120 -Release`) and human Windows Narrator listen-through.
