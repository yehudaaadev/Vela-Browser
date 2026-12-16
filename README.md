<img src="branding/logo/vela-blue.svg" alt="Vela Orbit Logo" width="88" align="right" />

# Vela Browser

Fast, ad-free, memory-efficient Windows desktop browser built with Rust, CEF Alloy, Direct2D, and Svelte 5 — with built-in AI Agent MCP support.

<p align="left">
  <a href="https://github.com/yehudaaadev/Vale-Browser/releases"><img src="https://img.shields.io/github/v/release/yehudaaadev/Vale-Browser?include_prereleases&label=version&color=3b6cf5" alt="Version" /></a>
  <a href="https://github.com/yehudaaadev/Vale-Browser/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/yehudaaadev/Vale-Browser/ci.yml?branch=main&label=CI" alt="CI" /></a>
  <a href="https://github.com/yehudaaadev/Vale-Browser/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/yehudaaadev/Vale-Browser/release.yml?label=Release" alt="Release" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0d1117?logo=windows" alt="Platform" />
  <img src="https://img.shields.io/badge/engine-Rust%20%2B%20CEF%20Alloy-648cff" alt="Engine" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-929baa" alt="License" /></a>
</p>

<br clear="right" />

---

## Download & Install

Grab the latest Windows `x64` build from [**GitHub Releases**](https://github.com/yehudaaadev/Vale-Browser/releases):

- **Installer**: `VelaSetup-<version>-win64.exe` (includes Terms/License review, optional desktop shortcut, and clean uninstaller)
- **Portable**: `Vela-<version>-win64-portable.zip` (extract anywhere and run `vela.exe`)

On first launch, Vela opens a guided **3-step onboarding** (`vela://welcome`) to pick your theme (**System / Light / Dark**), language (**English / Bahasa Indonesia**), and import existing **Google Chrome** profiles & foldered bookmarks.

---

## Screenshots

| Light — Soft Porcelain | Dark — Midnight Slate |
| --- | --- |
| ![Vela New Tab Light](docs/screenshots/vela/newtab-light.png) | ![Vela New Tab Dark](docs/screenshots/vela/newtab-dark.png) |
| ![Vela Settings Light](docs/screenshots/vela/settings-light.png) | ![Vela Settings Dark](docs/screenshots/vela/settings-dark.png) |
| ![Vela AI Agent Light](docs/screenshots/vela/agent-light.png) | ![Vela AI Agent Dark](docs/screenshots/vela/agent-dark.png) |

---

## Key Features

### Vertical Rail & Daily Browsing
- **Frameless Direct2D Chrome**: Custom Windows caption controls, vertical sidebar rail (`Ctrl+B` to collapse), and a calm Minimal Zen New Tab (`vela://newtab`).
- **Scrollable & Interactive Tabs**: Smooth mouse-wheel scrolling when opening 15+ tabs, auto-scroll to active tab, drag-and-drop tab reordering, middle-click to close, and right-click menu (`Pin`, `Mute`, `Duplicate`, `Move`, `Close`).
- **Focused Visual Feedback**: 2px top viewport loading progress bar, `[Audio]` / `[Muted]` / `[Pin]` indicators, compact domain display in the unfocused address bar, download progress pill in the sidebar, and native hover tooltips.
- **Essential Tools**: Local autocomplete (`Ctrl+L`), Tab Search (`Ctrl+Shift+A`), Recently Closed tabs (`Ctrl+Shift+T`), Find in Page (`Ctrl+F`), Save as PDF (`Ctrl+Shift+S`), and crash recovery banner.

### Privacy & Network Control
- **Built-in Ad & Tracker Blocking**: Powered by Brave's `adblock-rust` (`EasyList` + `EasyPrivacy`), cosmetic CSS filtering, and tracking query-parameter stripping (`utm_*`, `fbclid`, `gclid`, etc.), with per-site allowlist toggle (`Ctrl+Shift+E`).
- **Private Search & Encrypted DNS**: **Brave Search** default (with `!d` / `!g` bangs, switchable in `vela://settings`), **DNS-over-HTTPS** (`Cloudflare`, `Quad9`, `Google`, or `Off`), and **Network Proxy** (`System`, `Direct`, `Custom SOCKS5/HTTP`, `PAC`).
- **Strict Defaults**: **HTTPS-first** warning page, third-party cookie blocking, isolated **Private Windows** (`Ctrl+Shift+N`), and a **Site Permissions** manager in `vela://settings` to review or revoke Camera, Microphone, Location, and Notification grants.

### Memory Efficiency
- **Lazy Session Restore**: Only the active tab is rendered at startup; background restored tabs stay in a slept state until clicked.
- **Automatic Sleeping Tabs**: Idle background tabs sleep automatically (configurable timeout + memory-pressure threshold via `GlobalMemoryStatusEx`) while protecting active, pinned, audible, and AI-controlled tabs.

Measured on Windows 11 Pro (`i5-10400`, `15.8 GB RAM`, 10 live websites):

| Browser / Scenario (10 tabs) | Processes | Total Private Memory | Total Working Set |
| --- | ---: | ---: | ---: |
| Google Chrome (fresh profile, no extensions) | 71 | 2,946.9 MB | 5,215.2 MB |
| Vela (`adblock OFF`, awake) | 48 | 2,245.2 MB | 3,860.4 MB |
| Vela (`adblock ON`, awake) | 16 | 1,180.1 MB | 1,870.3 MB |
| Vela (`adblock ON` + sleeping tabs) | 6 | **289.7 MB** | **519.8 MB** |

### Built-in AI Agent (MCP)
- **Localhost-Only Streamable HTTP + `stdio` Bridge**: Connects AI tools (Cursor, Antigravity, Claude Code, Playwright-style workflows) via `http://127.0.0.1:43117/mcp` or `oxyn-mcp-stdio.exe` using a per-session NTFS-restricted token (`agent-session.token`).
- **Strict Guardrails**: Per-domain native Win32 confirmation dialogs (`Allow once`, `Always allow`, `Deny`), password-field input confirmation, prompt-injection framing, hard isolation from `vela://*` and Private Windows, `AI Active` top-strip indicator, and instant **Kill Switch** (`Ctrl+Shift+K`).

---

## Architecture

```mermaid
flowchart LR
  EXE["vela.exe (CEF Bootstrap + PE Icon)"] --> APP["oxyn-app (Win32 + Direct2D + CEF Alloy)"]
  APP --> CORE["oxyn-core (Bookmarks, History, Permissions, Chrome Import)"]
  APP --> ADB["oxyn-adblock (EasyList + EasyPrivacy)"]
  APP --> TABS["oxyn-tabs (Sleep State Machine)"]
  APP --> AGENT["oxyn-agent (MCP HTTP Server + Audit Log)"]
  APP --> UI["ui/ (Svelte 5 SPA under Strict CSP vela://)"]
  STDIO["oxyn-mcp-stdio.exe"] --> AGENT
```

---

## Keyboard Shortcuts

| Shortcut | Action | Shortcut | Action |
| --- | --- | --- | --- |
| `Ctrl+T` / `Ctrl+W` | New tab / Close tab | `Ctrl+Shift+T` | Reopen closed tab |
| `Ctrl+Shift+A` | Tab Search popup | `Ctrl+Tab` / `Ctrl+1..9` | Switch tabs |
| `Ctrl+B` | Toggle sidebar rail | `Ctrl+M` | Mute / Unmute active tab |
| `Ctrl+L` | Focus address bar | `Ctrl+D` | Bookmark active page |
| `Ctrl+F` / `Esc` | Find in page | `Ctrl+P` / `Ctrl+Shift+S` | Print / Save as PDF |
| `Ctrl+Shift+P` | Pin / Unpin tab | `Ctrl+Shift+E` | Toggle site adblocker |
| `Ctrl+Shift+N` | Open Private Window | `Ctrl+Shift+K` | AI Agent Kill Switch |
| `F5` / `F11` | Reload / Fullscreen | `Ctrl+/` | View all shortcuts (`vela://shortcuts`) |

---

## Building from Source (Windows `x64`)

### Prerequisites
- Rust stable (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools (C++) + CMake & Ninja
- Node.js 22+
- CEF `158.1.0+158.0.7` (`cargo install export-cef-dir --version 158.1.0+158.0.7 --locked`)

### Build & Run
```powershell
# 1. Build Svelte 5 internal UI
Push-Location ui
npm ci
npm run build
Pop-Location

# 2. Run tests & clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# 3. Create sandboxed bundle (target\release\bundle\vela.exe)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bundle-release.ps1

# 4. Launch Vela
.\target\release\bundle\vela.exe
```

See [docs/building.md](docs/building.md) for detailed environment variables (`VELA_USER_DATA_DIR`, `VELA_CONFIG_PATH`, `VELA_UPDATE_REPO`) and verification scripts (`smoke-ui.ps1`, `verify-agent.ps1`, `measure-memory.ps1`).

---

## Documentation & License

- [PROJECT_STATE.md](PROJECT_STATE.md) — Current implementation state and verification summary
- [docs/agent-quickstart.md](docs/agent-quickstart.md) & [docs/agent-api.md](docs/agent-api.md) — MCP client setup and tool reference
- [docs/privacy.md](docs/privacy.md), [docs/threat-model.md](docs/threat-model.md), [docs/security-review.md](docs/security-review.md) — Privacy and security model
- [docs/known-issues.md](docs/known-issues.md) & [TERMS_OF_SERVICE.md](TERMS_OF_SERVICE.md) — Known limitations and terms

Licensed under the **Mozilla Public License 2.0** ([LICENSE](LICENSE)). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled open-source notices.
