# Vela Browser Known Issues

This document lists known limitations, unverified areas, and platform constraints in the current beta so users and testers have an accurate picture.

## Platform & Distribution

- **Windows x86_64 only**: macOS and Linux builds are not yet supported.
- **Unsigned binaries**: Beta builds are not Authenticode code-signed yet; Windows SmartScreen may warn on first run. Always verify `SHA256SUMS.txt` per [docs/auto-update-design.md](auto-update-design.md).
- **Manual updates only**: Update checking is manual-only (and disabled by default unless `UPDATE_REPO` is set). Automatic download/install is not implemented.

## Stability & Diagnostics

- **No GPU-process crash callback in `cef-rs =158.1.0+158.0.7`**: Renderer crashes are caught via `on_render_process_terminated` and isolated per tab, but GPU-process crashes are inferred rather than reported via a dedicated callback. Passing `--safe-mode` disables GPU acceleration (`--disable-gpu`) as a fallback.
- **Hard `libcef.dll` aborts leave marker-only reports**: Rust panics and renderer terminations write detailed local reports to `%LOCALAPPDATA%\Vela\crashes\`, but a hard native abort inside `libcef.dll` cannot be caught by Rust panic hooks and leaves only the unclean-shutdown marker detected on the next launch.
- **Full 2-hour soak test**: `scripts/soak-test.ps1` is included and smoke-tested, but a continuous 2-hour unattended soak across live sites has not been executed on this machine during beta prep.

## Accessibility & UI

- **Owner-drawn tab strip UIA role**: Tabs are native Win32 `BUTTON` controls (`WS_TABSTOP`) with visible focus rings and `F6` cycling, so Narrator can focus and activate them, but they announce as `Button` rather than a bespoke `Tab` / `TabItem` UIA provider.
- **Manual Narrator listen-through not verified**: Automated UIA inspection (`scripts/check-uia.ps1`) and `BrowserHost::set_accessibility_state(ENABLED)` are implemented, but a full human Narrator listen-through is pending.
- **Partial i18n coverage**: English (`en`) and Indonesian (`id`) string externalization covers `vela://newtab`, `vela://welcome`, and `vela://settings`; some secondary error/diagnostic strings may still fall back to English.

## Agent & Automation

- **Pause/Stop residual window**: Pausing or stopping an agent task takes effect at the next tool entry. A tool call already blocked on a native Win32 confirmation dialog or an in-flight CDP call completes or times out (15s UI timeout) before returning. Use **Kill AI** (`Ctrl+Shift+K`) to revoke the token and shut down the server immediately.
- **No arbitrary JavaScript execution**: By design, `oxyn-agent` does not expose `Runtime.evaluate`. Sites that require custom JS injection cannot be automated through Vela's MCP server.
- **Audio detection for sleeping tabs**: Pre-sleep probing checks `<audio>` and `<video>` elements; WebAudio-only tabs (e.g., browser synths or some web apps) should be protected with **Pin Tab** (`Ctrl+Shift+P`).
