# Oxyn Stage 6 UI/UX Review

Date: 2026-12-15
Baseline: `0.4.0` (`70361a6`) -> Stage 6 completion

## 1. What Improved

- **Unified Design System (`crates/oxyn-app/src/tokens.rs`)**: Single Light/Dark/High-Contrast token source driving both native Win32 chrome and `--ox-*` CSS variables across every `oxyn://` page. Fixed a real IO-thread `thread_local!` bug (`tabs::SharedUiSnapshot`) so `oxyn://` internal pages now reliably reflect Light/Dark theme, `Sandbox: ACTIVE`, and locale.
- **Native Win32 Chrome Polish**:
  - Windows 10/11 native dark titlebar via `DWMWA_USE_IMMERSIVE_DARK_MODE` on both the main window and agent confirmation dialogs.
  - Replaced all text-label chrome buttons (`<`, `>`, `R`, `Oxyn`, `Blk: 0`, `AI:OFF`) with crisp vector **Lucide Icons** (`crates/oxyn-app/src/icons.rs`, ISC license in `THIRD_PARTY_NOTICES.md`), native Win32 tooltips, hover tracking, and descriptive UIA `Name`s.
  - Rounded address bar pill container with vertically centered borderless `EDIT` control and clean 1px chrome divider.
  - Tab strip: visual icon states (`Icon::Bot`, `Icon::Pin`, `Icon::Moon`, `Icon::VolumeX`, `Icon::RotateCw`, `Icon::Home`) replacing text prefixes; middle-click close, horizontal drag-to-reorder, and right-click context menu (Pin, Duplicate, Mute via CEF `set_audio_muted`, Close Other Tabs, Close).
  - Shield popover showing host, blocked count, per-site toggle, third-party cookie status, and settings shortcut.
  - Per-monitor DPI scaling (`GetDpiForWindow` + `WM_DPICHANGED`) and original multi-resolution app icon (`assets/branding/oxyn.ico` + SVGs).
- **Redesigned Internal Pages (`crates/oxyn-app/src/pages.rs`)**:
  - `oxyn://newtab` (search box, pinned Lucide shortcut grid, local session blocked counter, Sandbox/Agent pills, zero remote content).
  - Unified, searchable, 8-section `oxyn://settings` with plain-language descriptions, per-section Reset to defaults, and local data-location note.
  - Dedicated `oxyn://agent` control panel (status, MCP snippet, 30s auto-clear token copy, Pause/Stop, Kill Switch, allowed domains, recent audit log).
  - Unified `oxyn://error` (offline, DNS, policy, certificate error with collapsed "Advanced" warning — no blind click-through), `oxyn://about`, `oxyn://licenses`, 3-step skippable `oxyn://welcome`, and `Ctrl+/` `oxyn://shortcuts`.
- **Daily-Driver Gaps (`docs/gaps.md`)**: Wired `Ctrl+P` Print (including Microsoft Print to PDF), local data-location note, installer icon, and documented remaining OS-integration items for user decision.

## 2. Before / After Performance Guard

| Metric | Before Stage 6 (`0.4.0`) | After Stage 6 | Delta |
|---|---|---|---|
| `pre_cef_init` | `0 ms` | `0 ms` | `0 ms` |
| `adblock_ready_at` | `23 ms` | `22 ms` | `-1 ms` |
| `cef_initialized` | `190 ms` | `162 ms` | `-28 ms` |
| Idle private memory (1 `oxyn://newtab` tab) | `154.6 MB` (7 procs) | `148.9 MB` (7 procs) | `-5.7 MB` |

Zero cold-start or idle-memory regression.

## 3. What Still Looks or Feels Rough (Honest Assessment)

1. **Win32 GDI icon anti-aliasing**: GDI `CreatePen` + `LineTo` / `Ellipse` renders crisp at 100%-200% DPI but lacks subpixel anti-aliasing on diagonal strokes compared to Direct2D/Skia.
2. **Tab favicons from remote sites**: Remote website favicons are not yet downloaded/decoded into the Win32 tab strip (tabs show clean status/home icons instead of per-site favicons).
3. **Address bar autocomplete dropdown**: `tabs::suggest_local_urls` is implemented for local bookmarks/history, but the floating borderless Win32 suggestion dropdown popup is not yet wired to `EN_CHANGE` / arrow keys.
4. **Native Shield / Tab popovers**: Currently use native Win32 `TrackPopupMenu` (functional, instant, and unspoofable, but follows Windows classic menu styling rather than custom rounded Fluent cards).
5. **Fullscreen HTML5 video & Single-instance URL forwarding**: Documented in `docs/gaps.md` for user decision before adding OS-level hooks.
6. **Manual checks still pending**: Human Windows Narrator listen-through, live multi-monitor 150%/200% drag test, IME composition test on Japanese/Chinese keyboards, and 30-minute / 2-hour unattended soak run.

## 4. Recommendation for Stage 7

1. **Direct2D chrome surface (optional polish)**: Move top-chrome painting (`window.rs` tab strip + toolbar icons) to Win32 Direct2D (`ID2D1HwndRenderTarget`) for subpixel-smooth icons, rounded tabs, and remote favicon rendering while keeping native Win32 HWNDs/UIA intact.
2. **OS integration & daily-driver gaps**: Implement the approved items from `docs/gaps.md` (single-instance CLI URL forwarding, `on_fullscreen_mode_change` video fullscreen, opt-in Windows default-browser registration in `installer/oxyn.iss`, and unclean-exit restore banner).
3. **Production release pipeline**: Provision Authenticode code-signing certificate + embedded Ed25519 release public key, configure `UPDATE_REPO`, run full 2-hour soak test, and publish signed `0.5.0` / `1.0.0-rc.1` on GitHub Releases.
