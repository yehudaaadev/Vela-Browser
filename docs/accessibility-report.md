# Oxyn Accessibility & Screen-Reader Report (Stage 5, Parts 5.1–5.3)

## Implemented Capabilities

1. **Keyboard navigation and visible focus (Part 5.1)**:
   - All top-chrome controls (tab select buttons, tab close buttons, `+`, Back, Forward, Reload, Security badge, Address bar, Shield, AI status, Menu, Find bar controls) are native Win32 `BUTTON` / `EDIT` HWNDs with `WS_TABSTOP`.
   - `F6` / `Shift+F6` cycles keyboard focus across the tab strip, toolbar buttons, address bar, and active web content area.
   - Owner-drawn chrome buttons and tabs render a 2px high-visibility focus ring (`ODS_FOCUS`) using `ThemePalette::border_active`.
   - Existing shortcuts: `Ctrl+L` (address bar), `Ctrl+T` / `Ctrl+W` / `Ctrl+Shift+T`, `Ctrl+Tab` / `Ctrl+1..9`, `Ctrl+F` + `Esc`, `F5`, `F11`, `Ctrl+Shift+K` (Kill AI).

2. **Screen-reader / UIA support (Part 5.2 + Post-Beta `0.4.0`)**:
   - Owner-drawn chrome buttons and tab buttons are subclassed in `crates/oxyn-app/src/uia.rs` (`WM_GETOBJECT` -> `UiaReturnRawElementProvider`) with native COM `IRawElementProviderSimple`, `ISelectionItemProvider` (`ControlType.TabItem`), and `IInvokeProvider` (`ControlType.Button`) providers, plus `WS_TABSTOP`.
   - On browser creation (`cef_app.rs` `on_after_created`), Oxyn checks `SystemParametersInfoW(SPI_GETSCREENREADER)` and calls `BrowserHost::set_accessibility_state(STATE_ENABLED)` so Chromium exposes the web content accessibility tree to Narrator / NVDA.
   - Automated UIA inspection script: `scripts/check-uia.ps1`.

3. **High-Contrast and Text Scaling (Part 5.3)**:
   - Detects Windows High Contrast mode via `SystemParametersInfoW(SPI_GETHIGHCONTRAST)` and switches `ThemePalette::for_mode` to `ThemePalette::high_contrast()` using `GetSysColor(...)`.
   - Reads Windows Accessibility Text Scale (`HKCU\Software\Microsoft\Accessibility\TextScaleFactor`, 100%–225%) and scales chrome/dialog fonts via `theme::scaled_font_height`.

## Verification Status

- **Unit tests**: `theme::tests::text_scale_clamps_and_scales_negative_font_heights`, `theme_mode_roundtrip`, `uia::tests::uia_role_roundtrips`, and `uia::tests::simple_provider_reports_tab_item_and_button_properties_and_patterns` pass.
- **Automated UIA tree inspection (`scripts/check-uia.ps1`)**: Executed on `2026-12-15` against `target\release\bundle\oxyn-app.exe`. Observed top-level `ControlType.Window` (`New Tab - Oxyn - Oxyn`) with 12 direct UIA child controls:
  - All 9 owner-drawn toolbar/close buttons (`<`, `>`, `R`, `Oxyn`, `+`, `Blk: 0`, `AI:OFF`, `Menu`, `x`) report `ControlType.Button` with `IsKeyboardFocusable=True` (`IInvokeProvider`).
  - Active tab (`[New Tab - Oxyn]`) reports `ControlType.TabItem` with `IsKeyboardFocusable=True` (`ISelectionItemProvider`).
- **Manual Narrator listen-through**: **Not verified** (requires interactive human listening session on Windows Narrator).
