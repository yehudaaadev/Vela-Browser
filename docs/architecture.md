# Oxyn Stage 1 Architecture

## Overview

Stage 1 uses a single desktop shell crate (`oxyn-app`) with workspace stubs for
future subsystems (`oxyn-adblock`, `oxyn-tabs`, `oxyn-agent`).

## Process Model (CEF Multi-Process)

On Windows, `oxyn-app.exe` serves as both the browser process and CEF subprocess
entry point (`renderer`, `gpu`, `utility`, `network`):

1. `main()` enables Per-Monitor V2 DPI awareness and calls `cef::api_hash(CEF_API_VERSION_LAST, 0)`.
2. `cef::execute_process` checks the `--type=` switch:
   - Non-browser subprocesses execute their CEF role and return immediately.
   - The browser process continues, initializes `OxynApp` with `Settings { no_sandbox: 1, .. }`, and enters `cef::run_message_loop()`.
3. Inside `BrowserProcessHandler::on_context_initialized`, `oxyn-app` creates the Win32 top-level window and spawns the first tab.

## Window and Tab Hosting (`oxyn-app`)

- **Top-level window (`window.rs`)**: Native Win32 `OxynMainWindow` (`WS_CLIPCHILDREN`)
  with a 32px tab strip and 36px navigation bar (`Back`, `Forward`, `Reload`,
  subclassed `EDIT` address bar).
- **Embedded web views (`cef_app.rs`, `tabs.rs`)**: Each tab owns an Alloy-style
  CEF browser (`WindowInfo::set_as_child`) parented to `main_hwnd` below the
  toolbar (`y = 68`).
- **Tab switching**: Switching tabs hides the previous tab's child `HWND`
  (`SW_HIDE`), shows and resizes the newly active tab's `HWND` (`SW_SHOW` +
  `MoveWindow`), and updates toolbar button states and address bar text.
- **Popups**: `LifeSpanHandler::on_before_popup` intercepts popup requests and
  opens `target_url` as a new tab inside the main window instead of spawning an
  unmanaged popup window.
