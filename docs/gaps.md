# Oxyn Daily-Driver Completeness Gaps Audit (Stage 6, Part 5)

Reviewed from a first-time Windows desktop user's perspective against `0.4.0` + Stage 6 UI.

## 1. Print and "Save page as PDF"
- **Current status**: CEF 158 exposes `BrowserHost::print()` (native Windows print dialog, which includes **Microsoft Print to PDF**) and `BrowserHost::print_to_pdf(...)`.
- **Action**:
  - **Implemented (small gap)**: `Ctrl+P` shortcut and Menu -> Print wired to `host.print()` (gives immediate Print + Save as PDF via Windows' built-in PDF printer).
  - **Proposed for user decision**: Direct one-click "Save as PDF..." file picker using `host.print_to_pdf` with custom margins/landscape options.

## 2. Fullscreen video, Picture-in-Picture, and Media Keys
- **Current status**: `F11` window fullscreen works; Chromium handles HTML5 `<video>` fullscreen via CEF `DisplayHandler::on_fullscreen_mode_change` (needs explicit window chrome hide/restore when web content requests fullscreen). Hardware media keys work through Chromium's OS media session on Windows when audio plays.
- **Proposed for user decision**:
  - Wire `DisplayHandler::on_fullscreen_mode_change` cleanly to hide/restore top chrome for YouTube/Twitch fullscreen video.
  - Picture-in-Picture (`documentPictureInPicture` / video PiP) requires a floating CEF popup host window; deferred pending decision.

## 3. Drag-and-drop of links/files & Default Browser registration
- **Current status**: CEF Alloy browsers handle in-page drag-and-drop; dragging a URL/file onto the top chrome is not yet wired. No Windows `HKCU\Software\RegisteredApplications` / `URLAssociations` registration exists yet.
- **Proposed for user decision**:
  - Add opt-in Inno Setup registry entries (`RegisteredApplications`, `http`/`https` ProgID) + a Settings button that opens `ms-settings:defaultapps` (strictly following Windows 10/11 default-apps rules, never hijacking defaults silently).

## 4. Command-line URL arguments & Single-Instance behavior
- **Current status**: Command-line `--url=...` and positional URL arguments work on launch. Launching a second `oxyn-app.exe https://...` currently starts a second process (which can conflict on the same `OXYN_USER_DATA_DIR` profile lock).
- **Proposed for user decision**:
  - Add a per-profile Windows Named Mutex + `WM_COPYDATA` / named-pipe forwarder so launching `oxyn-app.exe <url>` while Oxyn is already running opens a new tab in the existing window and focuses it.

## 5. Spell check & Text selection / Context actions
- **Current status**: CEF's right-click context menu provides Cut, Copy, Paste, Select All, Open Link in New Tab, Copy Link Address, Back, Forward, Reload, and View Source.
- **Gap**: CEF spell-check dictionaries are not bundled (reduces binary size by ~15 MB).
- **Proposed for user decision**: Keep lightweight without bundled Hunspell dictionaries, or enable on-demand Chromium spellcheck dictionary download (explicit opt-in only, since Oxyn makes zero silent network requests).

## 6. Tab Search & Recently Closed menu
- **Current status**: `Ctrl+Shift+T` already reopens recently closed tabs from the closed-tab stack; `Ctrl+Tab` and `Ctrl+1..9` switch tabs; `Ctrl+Shift+A` is currently bound to toggling the site adblock allowlist.
- **Proposed for user decision**:
  - Add a "Recently Closed" submenu inside the main overflow menu showing the last 10 closed tabs.
  - Add a quick Tab Search popup (`Ctrl+Shift+E` or rebind site-allowlist so `Ctrl+Shift+A` opens Tab Search).

## 7. Sleep/wake, display changes, and Crash recovery
- **Current status**:
  - Per-monitor DPI (`WM_DPICHANGED`) is handled in Stage 6 Step 1.4.
  - Session restore supports `Ask`, `Restore`, and `Off`; per-tab renderer crash isolation shows `oxyn://crash` with a Reload button.
  - `crash::begin_session()` / `end_session()` already tracks unclean shutdowns.
- **Proposed for user decision**:
  - Show a non-blocking top banner on launch after an unclean exit ("Oxyn closed unexpectedly — Restore previous tabs? [Restore] [Dismiss]").

## 8. Proper Uninstall & Data-Location Note
- **Current status**:
  - **Implemented (small gap)**: `oxyn://settings` (General section) now displays the exact local data directory (`%LOCALAPPDATA%\Oxyn`) so users know where all data lives.
  - Inno Setup (`installer/oxyn.iss`) cleanly removes installed binaries and shortcuts without deleting `%LOCALAPPDATA%\Oxyn` silently; `SetupIconFile` can be pointed to `assets\branding\oxyn.ico`.
- **Proposed for user decision**:
  - Add an optional uninstall checkbox in `installer/oxyn.iss` ("Also remove local Oxyn profile data, bookmarks, and settings") defaulting to **unchecked**.
