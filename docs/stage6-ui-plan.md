# Oxyn — Stage 6 UI/UX Polish & Product Completeness Plan

Status: **Proposed (awaiting user approval before implementation)**
Date: 2026-12-15
Baseline: `0.4.0` (`70361a6`)

---

## 1. Design Brief

### Principles
1. **Fast**: Chrome interactions (tab switch, hover, popover, resize, address bar suggestions) respond in under one frame. Zero heavy runtime frameworks, zero remote font/icon fetches, zero cold-start or idle-memory regression.
2. **Calm**: Low-contrast, neutral surfaces that recede behind web content. No visual noise, no promotional cards, no decorative gradients, no unrequested badges or animations.
3. **Minimal**: One clear hierarchy per screen. Every visible control earns its space with an unmistakable icon, tooltip, and accessible name; secondary actions live cleanly in the overflow menu or dedicated internal pages.
4. **Privacy-First**: Privacy protections (blocked count, third-party cookie status, HTTPS-first, local-only data) are transparent and verifiable without nagging.
5. **Unspoofable Security Boundaries**: Agent confirmation dialogs, kill switch, security indicators, and permission prompts remain native Win32 surfaces outside web content. No visual polish may weaken CSP, origin isolation, or agent confirmation defaults (`Enter` = Deny / Allow once, never Always).

### Tone & Feel
- **Visual voice**: Quiet, utilitarian Windows desktop software — crisp 1px borders, clean geometric line icons, disciplined alignment on a 4px grid, and native Light/Dark/High-Contrast parity.
- **Copy voice**: Short, plain, concrete English (with synchronized Indonesian `id` translations). No marketing filler, no unexplained technical jargon.

---

## 2. Design System

All tokens will live in a single source of truth (`crates/oxyn-app/src/tokens.rs`) that outputs:
1. Win32 `COLORREF` + scaled DPI metrics for the native chrome and dialogs, and
2. CSS custom properties (`:root { --ox-bg: ... }`) injected into every `oxyn://` internal page.

### 2.1 Color Tokens (WCAG AA Verified)

| Token | Light Mode | Dark Mode | Role |
|---|---|---|---|
| `bg.canvas` | `#F4F6F8` | `#111418` | Window chrome / page canvas |
| `bg.surface` | `#FFFFFF` | `#181C22` | Active tab, cards, address bar, popovers |
| `bg.surface_subtle` | `#EAEEF2` | `#1F242D` | Inactive tab, secondary controls |
| `bg.surface_hover` | `#E1E6EC` | `#272D38` | Hover state for chrome/page controls |
| `bg.surface_pressed` | `#D4DBE3` | `#313846` | Active/pressed state |
| `border.subtle` | `#D8DEE6` | `#282E38` | Dividers, card borders, inactive tabs |
| `border.strong` | `#B8C2CE` | `#3B4352` | Input borders, button outlines |
| `text.primary` | `#161B22` | `#E6EDF3` | Primary labels, active tab, headings (>= 12:1) |
| `text.secondary` | `#525D6A` | `#96A1AE` | Secondary copy, URLs, inactive tabs (>= 5.5:1) |
| `text.muted` | `#6E7781` | `#768390` | Hints, timestamps, slept tab titles (>= 4.5:1) |
| `accent.primary` | `#0B66D4` | `#4DA3FF` | Focus rings, active indicators, primary CTA |
| `accent.subtle` | `#E7F1FD` | `#172A42` | Selected pills, pinned/active tint |
| `semantic.success` | `#1A7F37` | `#3FB950` | Secure HTTPS, sandbox active, protection on |
| `semantic.warning` | `#9A6700` | `#D29922` | Stale Chromium banner, HTTP caution |
| `semantic.danger` | `#CF222E` | `#F85149` | Kill Switch, cert error, destructive actions |
| `agent.tint` | `#E6F4F1` | `#132D2A` | Subtle tint for agent-controlled tabs |
| `agent.accent` | `#0D7A6F` | `#2DD4BF` | Active agent indicator & task badge |
| `private.tint` | `#F0EBF8` | `#261E35` | Private window chrome accent |

- **High Contrast Mode**: Automatically overrides all tokens using Win32 `GetSysColor` (`COLOR_WINDOW`, `COLOR_WINDOWTEXT`, `COLOR_BTNFACE`, `COLOR_HIGHLIGHT`, `COLOR_HIGHLIGHTTEXT`, `COLOR_GRAYTEXT`) and CSS `forced-colors: active`.
- **Theme Default**: Follows Windows system theme (`AppsUseLightTheme`) by default, with manual override (`System` / `Light` / `Dark`) in Settings and Welcome.

### 2.2 Typography
- **UI Sans**: `"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif` (native Windows font, zero bundled font weight).
- **Monospace**: `"Cascadia Mono", "Consolas", monospace` (URLs, SHA-256 hashes, tokens, version strings).
- **Type Scale** (base 100% DPI, scaled by per-monitor DPI and Windows `TextScaleFactor` 100%-225%):
  - `caption`: `11px` / 400 (badges, shortcuts)
  - `control`: `12px` / 400-500 (tab titles, toolbar tooltips, buttons)
  - `body`: `13px` / 400 (address bar, settings descriptions, lists)
  - `heading_sm`: `15px` / 600 (section headings, dialog titles)
  - `heading_md`: `20px` / 600 (internal page titles)
  - `display`: `26px` / 600 (New Tab / Welcome title)

### 2.3 Spacing, Sizing & Radius
- **Spacing scale**: `4px`, `8px`, `12px`, `16px`, `24px`, `32px`.
- **Chrome heights (at 96 DPI, scaled dynamically with DPI)**:
  - Tab strip: `38px` (tabs `30px` tall, `4px` top/bottom breathing room)
  - Navigation toolbar: `42px` (icon buttons `32x32` hit target, address bar `32px` tall)
  - Touch-friendly spacing: >= `32x32` desktop targets, `36px` menu rows.
- **Corner radii**:
  - `4px`: compact badges, inline code
  - `6px`: toolbar icon buttons, tab cards, inputs, standard buttons
  - `10px`: cards, popovers, dialogs
  - `999px`: address bar pill / status pills / shield counter badge

### 2.4 Icon Set
- **Lucide Icons** (ISC License — recorded in `THIRD_PARTY_NOTICES.md`).
- **Rendering**:
  - Native Win32 chrome: crisp anti-aliased vector strokes via GDI+ (`gdiplus.dll` / `windows-sys` `Win32_Graphics_GdiPlus` or pre-baked vector stroke primitives) at 16x16 logical px scaled cleanly to 100%-250% DPI — zero blurry bitmaps.
  - Internal `oxyn://` pages: inline `<svg>` definitions from the same Lucide paths (100% offline, strict CSP compliant).
- **Accessibility**: Every icon-only chrome button sets both its Win32 tooltip (`TOOLTIPS_CLASSW`) and UIA `Name` (`uia.rs`).

### 2.5 Motion Rules
- Maximum duration: **140 ms** (hover/press `90ms`, popover/banner/panel transitions `130ms`, ease-out).
- Respects Windows `SPI_GETCLIENTAREAANIMATION` in native chrome and `@media (prefers-reduced-motion: reduce)` in internal pages (drops all transitions to `0ms`).

---

## 3. Audit of Current Screens

| Screen / Component | Current State | Specific Problems |
|---|---|---|
| **Main Window Chrome** (`window.rs`) | Win32 `WS_OVERLAPPEDWINDOW` + `BS_OWNERDRAW` buttons (`<`, `>`, `R`, `Oxyn`, `+`, `Blk: 0`, `AI:OFF`, `Menu`), fixed `32px`/`36px` bars | 1) Text labels instead of icons; 2) No `DWMWA_USE_IMMERSIVE_DARK_MODE` on titlebar; 3) Hardcoded 96-DPI pixel heights (`WM_DPICHANGED` unhandled); 4) Resize flicker (no double-buffered chrome paint / `WS_CLIPCHILDREN` gaps); 5) No hover states or tooltips on owner-drawn buttons. |
| **Tab Strip** (`window.rs`) | Pair of `BS_OWNERDRAW` buttons per tab (`select_btn` + always-visible `x`), text prefixes `* `, `(z) `, `[AI] `, `[title]` | 1) Cluttered text prefixes instead of clean visual states; 2) No favicons or loading indicator; 3) Close button always visible even on narrow inactive tabs; 4) No drag-to-reorder, middle-click close, or right-click tab menu (Pin, Duplicate, Close others, Mute). |
| **Address Bar & Security / Shield** (`window.rs`) | Plain Win32 `EDIT` with `WS_BORDER`, separate `Oxyn`/`HTTPS` text button, separate `Blk: 0` text toggle | 1) Dated sharp-bordered Win32 box; 2) No local bookmark/history autocomplete suggestions; 3) Shield button toggles allowlist immediately without showing blocked count, site status, or 3P cookie state in a popover. |
| **Agent Chrome Indicator** (`window.rs`) | `AI:OFF` / `AI:ON` text button; Pause/Stop buried inside popup menu | 1) Looks rough when agent is off; 2) When a task is active, Pause/Stop are not immediately visible; 3) Needs unobtrusive icon when idle/off, clear teal highlight + one-click Pause/Stop + Kill Switch when active. |
| **New Tab** (`oxyn://newtab`) | Single card with title, 2 status pills, 5 plain text links | 1) No search input; 2) No pinned shortcuts; 3) No local weekly privacy summary ("Blocked N trackers this week"). |
| **Settings** (`oxyn://settings` + Win32 modal) | Split between a cramped Win32 dialog (`show_settings_dialog`) and a sparse `oxyn://settings` page | 1) Fragmented UX (two different places for settings); 2) Not searchable; 3) Missing plain-language descriptions, per-section Reset to defaults, and data-location note; 4) No theme/locale/agent/tabs/downloads unified view. |
| **Bookmarks / History / Downloads** (`scheme.rs`) | Minimal unstyled flex rows, raw `<input type=file>`, basic inline buttons | 1) Inconsistent layout & spacing; 2) Missing keyboard navigation and unified search bar; 3) Sparse empty states. |
| **Error & Crash Pages** (`scheme.rs`) | Only `oxyn://https-warning` and `oxyn://crash` exist | 1) Missing friendly error pages for offline, DNS failure, certificate errors (with safe "Advanced" disclosure), and policy blocks. |
| **About** (`oxyn://about`) | Plain `<p>` stack | 1) Flat ungrouped text; 2) No licenses link (`oxyn://licenses`), no project link, no clean status badges. |
| **Agent Panel** | Does not exist as a dedicated page (only menu items + modal audit log) | 1) Hard to inspect server status, copy connection snippet/token, see active task + allowed domains + recent audit log, or stop/kill from one place. |
| **Welcome / First-Run** (`oxyn://welcome`) | Single-page form (search engine + language) | 1) No theme picker; 2) Doesn't clearly summarize privacy defaults + agent-off-by-default; 3) Not structured as a clean, skippable 3-step flow. |
| **Branding & App Icon** | Default Windows executable icon | 1) No original SVG logo or multi-resolution `.ico` for taskbar, window, and Inno Setup installer. |
| **Native Dialogs** (`window.rs`) | Light-only Win32 modal popups | 1) Clashes with dark theme; 2) Needs dark titlebar + token-aligned styling while staying unspoofable native OS windows. |

---

## 4. Proposed Implementation Order & Screenshot Cadence

Every numbered step below ends with:
1. `cargo test --workspace` + `cargo clippy --workspace --all-targets -- -D warnings` passing,
2. A small, focused git commit, and
3. Light + Dark screenshots saved to `docs/screenshots/stage6/` (captured via `scripts/capture-stage6.ps1`) with a one-line description for visual review.

### Phase A — Part 1: Design System & Native Shell
- **Step 1.0**: Add `scripts/capture-stage6.ps1` (automated Light + Dark window screenshot helper) and record baseline startup/idle-memory numbers.
- **Step 1.1**: Unified design tokens (`crates/oxyn-app/src/tokens.rs`) shared by Win32 chrome (`theme.rs`) and `oxyn://` CSS (`scheme.rs`), plus `DWMWA_USE_IMMERSIVE_DARK_MODE` titlebar parity.
- **Step 1.2**: Bundle Lucide icon vector definitions (`crates/oxyn-app/src/icons.rs`, record ISC license in `THIRD_PARTY_NOTICES.md`), GDI+ anti-aliased icon renderer, Win32 tooltips (`TOOLTIPS_CLASSW`), and replace every text-label chrome button with icons + tooltips + UIA names.
- **Step 1.3**: Rebuild main chrome:
  - Tab strip: favicons, ellipsis titles, hover/active close button, loading spinner, distinct visual states for pinned/slept/AI tabs, drag-to-reorder, middle-click close, right-click tab context menu (Pin, Duplicate, Close others, Mute via CEF `set_audio_muted`).
  - Address bar: rounded container, security indicator icon, local-only bookmark/history suggestion popup, and per-site Shield popover (blocked count, allow/disallow toggle, 3P cookie status).
  - Agent indicator: unobtrusive when idle, teal active highlight + one-click Pause/Stop + Kill Switch when active.
  - Clean overflow menu.
- **Step 1.4**: Flicker-free resize (double-buffered chrome painting), full per-monitor DPI scaling (`WM_DPICHANGED`, 100%-200%+), Windows 10/11 snap/maximize/restore verification.
- **Step 1.5**: Performance guard — re-measure cold start (`OXYN_PROFILE_STARTUP=1`) and idle memory vs baseline; report before/after table.

### Phase B — Part 2: Internal Pages
- **Step 2.1**: Redesign `oxyn://newtab` (optional search box, pinned shortcuts, local weekly tracker-blocked counter in `oxyn-core`, zero remote content).
- **Step 2.2**: Unified, searchable, sectioned `oxyn://settings` (General, Privacy & security, Ad blocking, Tabs & memory, AI agent, Downloads, Appearance, About) with plain-language descriptions, per-section Reset to defaults, and data-location note (wired to POST-only `oxyn://api/settings/*`).
- **Step 2.3**: Redesign `oxyn://history`, `oxyn://bookmarks`, and `oxyn://downloads` (consistent design system, search, keyboard navigation, helpful empty states).
- **Step 2.4**: Unified error & crash pages (`oxyn://error` for offline, DNS, certificate with safe "Advanced" warning, policy-blocked; redesigned `oxyn://crash`).
- **Step 2.5**: Redesign `oxyn://about` + add `oxyn://licenses` (in-app third-party notices viewer).
- **Step 2.6**: Dedicated `oxyn://agent` control panel (server status, MCP setup snippet, 30s auto-clear token copy, active task, allowed domains, recent audit log, Pause/Stop/Kill Switch).

### Phase C — Part 3: First-Run, Branding & Polish
- **Step 3.1**: Original geometric Oxyn logo SVGs in `assets/branding/` + multi-resolution `oxyn.ico` (16/24/32/48/64/256px) embedded via `build.rs` Win32 resource and wired into `installer/oxyn.iss`.
- **Step 3.2**: 3-step skippable `oxyn://welcome` (1. Theme, 2. Search engine with neutral choice, 3. Privacy defaults & Agent-off summary).
- **Step 3.3**: Microcopy & EN/ID i18n sync across all chrome labels, dialogs, and internal pages.
- **Step 3.4**: Native dialog visual polish (`show_confirm_dialog`, `show_download_confirm_dialog` with dark-mode titlebar + design-system colors while preserving unspoofable native OS isolation and safe defaults) + subtle `< 150ms` motion respecting Windows "reduce motion".

### Phase D — Part 4: Accessibility & Input
- **Step 4.1**: Full keyboard navigation + focus rings + in-app Shortcuts/Help page (`oxyn://shortcuts`, bound to `Ctrl+/`).
- **Step 4.2**: UIA (`scripts/check-uia.ps1`) + High Contrast + 150%/200% TextScaleFactor layout verification (plus documented Narrator checklist).
- **Step 4.3**: Touch/pen hit-target audit and IME verification notes (address bar + settings search).

### Phase E — Part 5: Completeness Gaps
- **Step 5.1**: Audit daily-use gaps and write `docs/gaps.md` covering all 8 required areas (Print/Save PDF, fullscreen video/PiP/media keys, drag-drop & default-browser URL handler registration, single-instance CLI URL forwarding, spell check/context actions, Tab Search `Ctrl+Shift+A` + Recently Closed menu, sleep/wake & crash tab-restore prompt, clean uninstall + data-location note).
- **Step 5.2**: Implement the small high-value gaps (Print/PDF via CEF `print()`/`print_to_pdf()`, single-instance named-pipe/WM_COPYDATA URL forwarding, Tab Search + Recently Closed menu, crash restore prompt, drag-drop URL opening, spell check/context actions) and clearly list larger OS-integration items for approval.

### Phase F — Part 6: Final Verification & Review
- **Step 6.1**: Update `docs/qa-checklist.md` with UI test cases & top-site compatibility table (`PASS/FAIL` column).
- **Step 6.2**: Add scripted UI smoke tests (`scripts/smoke-ui.ps1`).
- **Step 6.3**: Re-run `verify-agent.ps1`, 30-minute soak test (`scripts/soak-test.ps1 -Minutes 30 -Release`), `cargo test --workspace`, `cargo clippy`, `cargo audit`, `cargo deny`.
- **Step 6.4**: Write `docs/ui-review.md` (improvements, rough edges, limitations, before/after performance table, and Stage 7 recommendation).

---

## 5. Feasibility Notes & Architectural Guardrails

- **Native Window Frame (Win10/11)**: Rather than fighting fragile `WM_NCCALCSIZE` frameless hacks that break Aero Snap or Win10/11 borders, Oxyn will keep the native DWM window frame with `DWMWA_USE_IMMERSIVE_DARK_MODE` (attribute 20) so maximize, restore, multi-monitor snapping, and window shadows behave 100% natively on Windows 10 and 11.
- **Popovers over CEF HWND**: Because CEF renders in a child HWND, HTML overlays cannot span above the toolbar. The address-bar suggestions list and per-site Shield popover will be implemented as lightweight owned Win32 `WS_POPUP` windows styled with `tokens.rs` — zero Z-order flicker and completely unspoofable by web pages.
- **Per-Tab Mute**: Will verify exact `cef::ImplBrowserHost::set_audio_muted` signature in the pinned `cef = "=158.1.0+158.0.7"` crate source before wiring.
- **Icon Rendering**: Will verify `windows-sys` `Win32_Graphics_GdiPlus` availability in `0.61`; if GDI+ flat-API bindings are sparse, we can use clean GDI AA supersampling (2x offscreen DIB + `AlphaBlend` / `StretchBlt` `HALFTONE`) with zero new crate dependencies.
