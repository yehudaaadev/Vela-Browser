# Vela Browser Daily-Driver Completeness Gaps Audit (Stage 6 -> Stage 7 Update)

Reviewed from a first-time Windows desktop user's perspective against `0.4.0` + Stage 7 Part A.

## 1. Print and "Save page as PDF"
- **Implemented in Stage 7**: Both `Ctrl+P` (`host.print()`) and direct one-click `"Save as PDF..."` (`Ctrl+Shift+S`, overflow menu, and page right-click context menu) via native Save File picker + `BrowserHost::print_to_pdf` with `OxynPdfPrintCallback` integration into `vela://downloads`.

## 2. Fullscreen video, Picture-in-Picture, and Media Keys
- **Implemented in Stage 7**: `DisplayHandler::on_fullscreen_mode_change` hides top chrome and switches to multi-monitor borderless fullscreen for HTML5 `<video>` (YouTube/Twitch), restoring normal chrome cleanly on `Esc` or tab switch/close.
- **Deferred**: Floating Picture-in-Picture (`documentPictureInPicture` / video PiP) popup host window.

## 3. Drag-and-drop of links/files & Default Browser registration
- **Implemented in Stage 7**: Opt-in `HKCU` `OxynHTM` ProgID + `Software\Clients\StartMenuInternet\Oxyn\Capabilities` + `RegisteredApplications` via `default_browser.rs`, `vela://settings` ("Open Windows Default Apps" -> `ms-settings:defaultapps`, never touching `UserChoice`), and opt-in `registerbrowser` task in `installer/oxyn.iss`.

## 4. Command-line URL arguments & Single-Instance behavior
- **Implemented in Stage 7**: Positional CLI URL/file parsing (`config.rs`) + per-profile SHA-256 Named Mutex and `WM_COPYDATA` URL forwarding (`ipc.rs`, `window.rs`) so secondary launches and external link clicks open tabs in the existing Vela window and focus it.

## 5. Spell check & Text selection / Context actions
- **Current status**: CEF's right-click context menu provides Back, Reload, Save as PDF, Open Link in New Tab, Copy Link Address, and Inspect Element (in developer mode).
- **Deferred**: Optional on-demand spellcheck dictionaries (omitted by default to save ~15 MB and keep zero silent network requests).

## 6. Tab Search & Recently Closed menu
- **Implemented in Stage 7**: Custom rounded Direct2D `WS_POPUP` Tab Search (`Ctrl+Shift+A`, searching open + recently closed tabs; site adblock allowlist rebound to `Ctrl+Shift+E`) and a "Recently Closed" flyout submenu in the main overflow menu showing up to the last 10 closed tabs.

## 7. Sleep/wake, display changes, and Crash recovery
- **Implemented in Stage 7**: Per-monitor DPI (`WM_DPICHANGED`), incremental session persistence, and unclean-exit detection via `crash::begin_session() -> bool` presenting a non-blocking Direct2D top recovery banner (`[Restore]` / `[Dismiss]`, EN/ID localized).

## 8. Proper Uninstall & Data-Location Note
- **Implemented in Stage 7**: `vela://settings` displays `%LOCALAPPDATA%\Vela`, and `installer/oxyn.iss` presents an unchecked-by-default uninstall checkbox ("Also remove local Vela profile data, bookmarks, history, and settings") skipped during silent upgrades while always cleaning up `HKCU` browser registration keys.
