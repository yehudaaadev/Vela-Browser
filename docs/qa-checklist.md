# Oxyn Stage 6 QA & Top-Site Compatibility Checklist

Mark each row `PASS` or `FAIL` during manual verification.

## 1. Chrome, Theme & Design System

| # | Test Case | Expected Result | Status (PASS/FAIL) | Notes |
|---|---|---|---|---|
| 1 | Cold launch in Windows Dark mode | Dark DWM titlebar, slate chrome `#111418`, rounded active tab, matching Dark `oxyn://newtab` | | |
| 2 | Switch to Light mode in `oxyn://settings` -> Appearance | Chrome, titlebar, and internal page switch immediately to Light without restart | | |
| 3 | Hover every toolbar icon button | Smooth rounded hover highlight + plain-English Win32 tooltip appears | | |
| 4 | Tab strip states (Active, Inactive, Pinned, Slept, Muted, AI) | Distinct icons/tints (no `[AI]` / `* ` / `(z) ` text prefixes) | | |
| 5 | Tab actions: middle-click, right-click menu, drag-to-reorder | Middle-click closes; right-click shows Pin/Duplicate/Mute/Close Others; horizontal drag reorders | | |
| 6 | Shield button popover | Shows host, blocked item count, site toggle, third-party cookie status, settings link | | |
| 7 | Resize window & snap left/right/maximize (Win10/11) | Smooth resize, no white flash, proper snap & restore | | |
| 8 | Multi-monitor DPI move (100% <-> 150% / 200%) | Chrome bars, icons, and address bar scale cleanly without clipping | | |
| 9 | Windows High Contrast mode | Chrome and `oxyn://` pages adapt to system High Contrast colors | | |
| 10 | Windows Text Scaling (150% / 200%) | Labels and settings rows remain readable without overlap | | |

## 2. Internal Pages & First-Run

| # | Test Case | Expected Result | Status (PASS/FAIL) | Notes |
|---|---|---|---|---|
| 11 | `oxyn://welcome` (fresh profile) | 3-step skippable setup (Theme, neutral Search Engine, Privacy & Language) | | |
| 12 | `oxyn://newtab` | Search box, pinned shortcuts grid, local session blocked count, Sandbox/Agent pills | | |
| 13 | `oxyn://settings` | 8 sections, live search filter, per-section Reset to defaults, data location note | | |
| 14 | `oxyn://bookmarks`, `oxyn://history`, `oxyn://downloads` | Consistent design system, search/filter works, clean empty states | | |
| 15 | `oxyn://error?kind=cert&url=https://expired.badssl.com/` | Clear warning, collapsed "Advanced" warning, no blind click-through | | |
| 16 | `oxyn://about` & `oxyn://licenses` | Shows version, CEF/Chromium version, Sandbox ACTIVE, opens full third-party notices | | |
| 17 | `oxyn://agent` | Shows server status, MCP snippet, Copy Token (30s auto-clear), Pause/Stop, Kill Switch, audit log | | |
| 18 | `Ctrl+/` (`oxyn://shortcuts`) | Opens keyboard shortcuts reference | | |

## 3. Accessibility, Keyboard & Input

| # | Test Case | Expected Result | Status (PASS/FAIL) | Notes |
|---|---|---|---|---|
| 19 | `F6` / `Shift+F6` focus cycling | Visible focus rings cycle across tabs, toolbar, address bar, and web page | | |
| 20 | Windows Narrator listen-through | Tabs announced as TabItem, toolbar buttons as Button with names, page content readable | | |
| 21 | IME input (Japanese / Chinese / Indonesian) | Composition works cleanly in address bar and `oxyn://settings` search | | |
| 22 | Touch / pen tap on tabs and toolbar | Reliable taps on 32px+ targets | | |

## 4. Security & Agent Guardrails

| # | Test Case | Expected Result | Status (PASS/FAIL) | Notes |
|---|---|---|---|---|
| 23 | Agent confirmation dialog (`Enter` key) | `Enter` never selects "Always allow" (safe default) | | |
| 24 | Agent Kill Switch (`Ctrl+Shift+K` or crimson icon) | Immediately stops MCP server | | |
| 25 | Private Window (`Ctrl+Shift+N`) | Isolated session, agent disabled, history not saved | | |
| 26 | `--safe-mode` launch | Ignores persisted config, bundled filters only, agent disabled | | |

## 5. Top-Site Compatibility Matrix

| Site | Loads Cleanly | Adblock Active | Login / Media / Scroll | Status (PASS/FAIL) | Notes |
|---|---|---|---|---|---|
| `https://wikipedia.org` | | | | | |
| `https://github.com` | | | | | |
| `https://youtube.com` | | | | | |
| `https://reddit.com` | | | | | |
| `https://news.ycombinator.com` | | | | | |
| `https://duckduckgo.com` | | | | | |
| `https://docs.google.com` | | | | | |
| `https://expired.badssl.com` | | | | | Cert error blocked |
