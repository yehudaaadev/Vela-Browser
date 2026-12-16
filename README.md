<img src="branding/logo/vela-blue.svg" alt="Vela Orbit Logo" width="88" align="right" />

# Vela Browser

Fast, ad-free, memory-efficient Windows desktop browser built with Rust, CEF Alloy, Direct2D, and Svelte 5 — with built-in AI Agent MCP support.

<p align="left">
  <a href="https://github.com/yehudaaadev/Vale-Browser/releases"><img src="https://img.shields.io/github/v/release/yehudaaadev/Vale-Browser?include_prereleases&label=version&color=3b6cf5" alt="Version" /></a>
  <a href="https://github.com/yehudaaadev/Vale-Browser/actions/workflows/ci.yml"><img src="https://github.com/yehudaaadev/Vale-Browser/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/yehudaaadev/Vale-Browser/actions/workflows/release.yml"><img src="https://img.shields.io/badge/release-v0.5.0-3b6cf5" alt="Release" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0d1117?logo=windows" alt="Platform" />
  <img src="https://img.shields.io/badge/engine-Rust%20%2B%20CEF%20Alloy-648cff" alt="Engine" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-929baa" alt="License" /></a>
</p>

<br clear="right" />

> **Status: `0.5.0` (Windows `x86_64`)** — See [docs/known-issues.md](docs/known-issues.md) for current limitations and [CHANGELOG](PROJECT_STATE.md) for verified features.

Vela is an ad-free, memory-efficient, privacy-focused, agent-ready desktop web browser written in Rust on top of
the Chromium Embedded Framework (CEF Alloy) via [`cef-rs`](https://github.com/tauri-apps/cef-rs), Direct2D, and Svelte 5.

## Screenshots

| Light (Soft Porcelain) | Dark (Midnight Slate) |
| --- | --- |
| ![Vela New Tab Light](docs/screenshots/vela/newtab-light.png) | ![Vela New Tab Dark](docs/screenshots/vela/newtab-dark.png) |
| ![Vela Settings Light](docs/screenshots/vela/settings-light.png) | ![Vela Settings Dark](docs/screenshots/vela/settings-dark.png) |
| ![Vela AI Agent Light](docs/screenshots/vela/agent-light.png) | ![Vela AI Agent Dark](docs/screenshots/vela/agent-dark.png) |

## Documentation

- [docs/agent-quickstart.md](docs/agent-quickstart.md) & [docs/agent-api.md](docs/agent-api.md) — MCP setup for Claude Code, Cursor, and generic clients
- [docs/privacy.md](docs/privacy.md) — privacy defaults and cold-profile network audit
- [docs/threat-model.md](docs/threat-model.md) & [docs/security-review.md](docs/security-review.md) — threat model, adversarial testing, and security audit
- [docs/update-check.md](docs/update-check.md) & [docs/auto-update-design.md](docs/auto-update-design.md) — manual update checker & SHA-256 verification
- [docs/accessibility-report.md](docs/accessibility-report.md) — keyboard focus, UIA, High Contrast, and Narrator limitations
- [docs/known-issues.md](docs/known-issues.md), [ROADMAP.md](ROADMAP.md), and [docs/release-checklist.md](docs/release-checklist.md)

Stage 4–7 (`0.4.0` dev) add daily-driver browsing (bookmarks + HTML import, local history, downloads manager, Find in page, direct Save as PDF via `print_to_pdf`, session restore, shortcuts, permissions, context menu, address bar local autocomplete, `Ctrl+Shift+A` Tab Search, Recently Closed submenu, HTML5 `<video>` fullscreen, per-profile single-instance Named Mutex + `WM_COPYDATA` URL forwarding, opt-in HKCU default-browser registration + clean uninstall checkbox), privacy defaults (third-party cookie blocking, HTTPS-first with warning page, referrer trimming, private windows, zero Oxyn telemetry), stability & security hardening (atomic writes, `--safe-mode`, per-tab renderer crash isolation, unclean-exit crash recovery banner, local crash reports, hard agent isolation from `oxyn://` and private windows, clippy-clean CI + `cargo-audit` + nightly `cargo-fuzz` CI, Ed25519 + `WinVerifyTrust` signed update verification), performance work (async adblock init, per-host cosmetic CSS cache, memory-pressure-aware sleeping), Direct2D visual chrome (`ID2D1HwndRenderTarget` + `ID2D1DCRenderTarget`, per-tab site favicons, custom rounded `WS_POPUP` menus replacing `TrackPopupMenu`), accessibility & polish (`F6` focus cycling, `ODS_FOCUS` focus rings, native Win32 UIA `TabItem`/`Button` providers, Windows High Contrast & text scaling, first-run welcome with neutral search choice, full EN/ID i18n across internal pages and chrome menu), and agent task sessions (`task.start`/`task.status`/`task.end`, scoped domains, loop protection, Pause/Stop, `page.get_text` + `page.find`).

## Current Features (Stages 1–3)

- **Native Win32 + CEF shell (`oxyn-app`)**: `RuntimeStyle::ALLOY` child browsers,
  Back/Forward/Reload, configurable search engine, offline `data:text/html` start
  page (displayed with an empty address bar, also reachable via `oxyn://newtab`),
  and multi-tab open/switch/close.
- **Built-in ad & tracker blocking (`oxyn-adblock`)**:
  - Uses Brave's `adblock` (`=0.13.6`) engine hooked into CEF's
    `RequestHandler::resource_request_handler` / `ResourceRequestHandler::on_before_resource_load`
    so blocked requests are cancelled (`RV_CANCEL`) before hitting the network.
  - Bundles EasyList and EasyPrivacy under `assets/filters/` with manual,
    user-triggered updates (`--update-filters` fetching only the two official
    EasyList URLs).
  - Strips common tracking query parameters (`utm_*`, `fbclid`, `gclid`, `gbraid`,
    `wbraid`, `dclid`, `msclkid`, `mc_cid`, `mc_eid`, `yclid`, `igshid`, etc.)
    in `RequestHandler::on_before_browse`.
  - Per-site allowlist button (`Blk: N` / `Off (N)`) and shortcut (`Ctrl+Shift+E`)
    persisted to `config.toml`, plus live blocked-request count for the active tab.
- **Sleeping tabs (`oxyn-tabs`)**:
  - Tracks per-tab last-active timestamps and sleeps idle background tabs after a
    configurable timeout (default `600` seconds / 10 minutes), closing the
    underlying CEF browser while preserving URL, title, favicon URL, and top-level
    `window.scrollY`.
  - Slept tabs are marked with `(z) ` in the tab strip; clicking a slept tab
    recreates its CEF browser and reloads the page.
  - Never sleeps the active tab, pinned tabs (`Pin` button / `Ctrl+Shift+P`, marked
    with `* `), or tabs with active `<audio>`/`<video>` playback (detected via a
    lightweight pre-sleep JS probe; WebAudio-only tabs can be protected with `Pin`).
- **Local AI-agent MCP server (`oxyn-agent`)**:
  - Uses the official Rust MCP SDK (`rmcp = "=3.12.1"`) over Streamable HTTP
    (`POST http://127.0.0.1:43117/mcp`), bound strictly to `127.0.0.1` and **OFF
    by default**.
  - Tools: `tabs.list`, `tabs.open`, `tabs.close`, `tabs.switch`, `tabs.navigate`,
    `page.snapshot` (compact CEF CDP `Accessibility.getFullAXTree` wrapped in
    `<<<UNTRUSTED_PAGE_CONTENT>>>`), `page.click`, `page.type`, `page.scroll`,
    and optional `page.screenshot` (behind `--agent-allow-screenshot`). No
    arbitrary JS execution or cookie/password/storage access.
  - Security: per-session 256-bit bearer token (copied via toolbar `Tok` button,
    never logged), strict `Host`/`Origin` + `OPTIONS` preflight rejection, 64 KB
    body limit, rate limiting, `[AI]` tab isolation (`Share` button to opt in
    existing tabs), native Win32 `MessageBoxW` confirmation dialogs for new
    domains / password / payment / checkout / download actions, instant Kill
    Switch (`Kill AI` button or `Ctrl+Shift+K`), and local append-only audit log
    (`%LOCALAPPDATA%\Oxyn\agent-audit.log`, viewable via `Log` button or
    `--show-audit-log`). See [docs/agent-api.md](docs/agent-api.md).

## Workspace Layout

```text
.
├── Cargo.toml                # Workspace manifest and pinned dependencies
├── LICENSE                   # MPL-2.0 license
├── THIRD_PARTY_NOTICES.md    # Third-party and filter-list attributions
├── SECURITY.md               # Vulnerability disclosure policy and security notes
├── README.md                 # Setup, build, usage, and memory benchmark
├── assets/
│   └── filters/              # Bundled EasyList and EasyPrivacy lists
├── scripts/
│   └── measure-memory.ps1    # 10-tab memory benchmark (OFF vs ON)
├── docs/
│   └── architecture.md       # Architecture notes
└── crates/
    ├── oxyn-app/             # Win32 shell, tabs UI, address bar, CEF host
    ├── oxyn-adblock/         # adblock-rust engine, allowlist, param stripper
    ├── oxyn-tabs/            # Tab lifecycle manager and sleeping-tab state
    └── oxyn-agent/           # Local MCP agent server, policy, security, audit log
```

## Prerequisites (Windows x86_64)

1. **Rust (stable, `x86_64-pc-windows-msvc`)**:
   Install via [rustup](https://rustup.rs/) with default MSVC target.
2. **Visual Studio Build Tools (C++ workload + Windows 10/11 SDK)**:
   Install the **Desktop development with C++** workload (`cl.exe`, `link.exe`,
   and the Windows 10/11 SDK).
3. **CMake and Ninja**:
   `cef-dll-sys` compiles `libcef_dll_wrapper` using `cmake -G Ninja`:
   ```powershell
   scoop install cmake ninja
   ```

## Setup and Build from Scratch (PowerShell)

1. **Open an MSVC Developer environment** (`vcvars64.bat`):
   ```powershell
   $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
   cmd /c "call `"$vs\VC\Auxiliary\Build\vcvars64.bat`" && powershell -NoExit"
   ```
2. **Install shared CEF binaries once** (matching pinned `cef = "=158.1.0+158.0.7"`):
   ```powershell
   cargo install export-cef-dir --version 158.1.0+158.0.7
   export-cef-dir --force "$env:USERPROFILE\.local\share\cef"
   ```
   *(If you skip this, `cef-dll-sys` downloads CEF into `target/.../OUT_DIR` on first build.)*
3. **Set environment variables** in your shell session:
   ```powershell
   $env:CEF_PATH = "$env:USERPROFILE\.local\share\cef"
   $env:PATH = "$env:PATH;$env:CEF_PATH"
   ```
4. **Build and test the workspace**:
   ```powershell
   cargo test --workspace
   cargo build --workspace
   ```
5. **Run Oxyn**:
   ```powershell
   cargo run -p oxyn-app
   ```

## Configuration, CLI Flags, and Shortcuts

Oxyn reads and writes a simple TOML file at `%LOCALAPPDATA%\Oxyn\config.toml`
(override path with `OXYN_CONFIG_PATH`):

```toml
search_engine = "https://duckduckgo.com/?q={query}"
sleep_timeout_secs = 600
adblock_enabled = true
allowlist = ["example.com"]
agent_enabled = false
agent_port = 43117
agent_allow_screenshot = false
agent_allowed_domains = ["example.org"]
agent_denied_domains = []
```

- **CLI flags**:
  - `--url=<url>` (repeatable) or positional `<url>` / local HTML/PDF file path: open one or more URLs as tabs on startup (forwarded via `WM_COPYDATA` to an existing Oxyn window sharing the same profile)
  - `--search-engine=<template>`: override search URL template (must include `{query}`)
  - `--sleep-timeout=<secs>`: override idle sleep timeout (`0` disables sleeping)
  - `--no-adblock`: disable ad/tracker blocking for this run
  - `--update-filters`: manually download latest EasyList and EasyPrivacy into `%LOCALAPPDATA%\Oxyn\filters\` and exit
  - `--enable-agent`: start the localhost MCP agent server on launch (OFF by default)
  - `--agent-port=<port>`: override localhost MCP port (default `43117`)
  - `--agent-allow-screenshot`: enable the optional `page.screenshot` MCP tool
  - `--show-audit-log`: print recent local agent audit log entries and exit
  - `--enable-direct-composition`: opt back into Windows DirectComposition (disabled by default to avoid GPU process breakpoint crashes on problematic display stacks)
- **Keyboard shortcuts**:
  - `Ctrl+T` / `Ctrl+W`: New tab / Close tab
  - `Ctrl+Shift+T`: Reopen last closed tab
  - `Ctrl+Shift+A`: Open Tab Search popup (open + recently closed tabs)
  - `Ctrl+Tab` / `Ctrl+Shift+Tab`, `Ctrl+1..9`: Switch tabs
  - `Ctrl+L`: Focus and select the address bar (with local autocomplete dropdown)
  - `Ctrl+D`: Bookmark active page (`oxyn://bookmarks`)
  - `Ctrl+P` / `Ctrl+Shift+S`: Print current page / Direct Save as PDF
  - `Ctrl+F` / `Esc`: Find in page
  - `Ctrl+` `+`/`-`/`0`: Zoom in / out / reset
  - `F11`: Toggle fullscreen
  - `Ctrl+Shift+N`: Open isolated Private Window (no history, in-memory only, agent disabled)
  - `F5`: Reload active tab
  - `Ctrl+Shift+E`: Toggle ad/tracker blocking allowlist for the current site
  - `Ctrl+Shift+P`: Toggle pin on the active tab (pinned tabs never sleep)
  - `Ctrl+Shift+K`: Kill switch — immediately stop the agent server and revoke the session token
  - `Enter` (in address bar): Navigate to URL or run search query

## Local MCP Agent Demo

1. Build and run the sandboxed bundle (`powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bundle-release.ps1`, then launch `target\release\bundle\oxyn-app.exe`), and click **AI:OFF** in the toolbar (it changes to **Kill AI**) or launch with `--enable-agent`.
2. Read the per-session bearer token from `%LOCALAPPDATA%\Oxyn\agent-session.token` (NTFS-restricted to the current user, regenerated every session, deleted on shutdown/kill switch), or click **Tok** to copy it to the clipboard (auto-clears after 30 seconds if unchanged).
3. Connect any Streamable HTTP MCP client to `http://127.0.0.1:43117/mcp` with header `Authorization: Bearer <token>`, or use `oxyn-mcp-stdio.exe` for desktop MCP clients that only support `stdio` transport (reads `%LOCALAPPDATA%\Oxyn\agent-session.token` and enforces the exact same auth and confirmation rules):
   ```powershell
   $token = (Get-Content "$env:LOCALAPPDATA\Oxyn\agent-session.token" -Raw).Trim()
   $h = @{ Authorization = "Bearer $token"; Accept = "application/json, text/event-stream" }
   Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:43117/mcp" -Headers $h -ContentType "application/json" `
     -Body '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
   ```
4. Run the automated end-to-end verification suite (real MCP Streamable HTTP client + local test page + automated Win32 native dialog clicks):
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\verify-agent.ps1
   ```
5. Click **Settings** to manage adblock, per-site allowlist, sleep timeout, agent server toggle, and agent Always-Allow domains, or click **Log** to inspect the local audit log. Press `Ctrl+Shift+K` / click **Kill AI** to stop the server, revoke the token, and delete the token file immediately.

## Performance and Memory Comparison

### Startup Profiling (Release, Sandboxed)

Measured on `2026-12-14` with `OXYN_PROFILE_STARTUP=1` on `target\release\bundle\oxyn-app.exe` (Windows CEF sandbox ACTIVE, `oxyn://newtab`, same machine below):

| Phase | Time from `run_browser()` | Notes |
| --- | ---: | --- |
| `pre_cef_init` | `10 ms` | Config + store init; adblock loading moved off the startup critical path onto a background thread (`oxyn-adblock-init`). |
| `adblock_ready_at` | `43 ms` | Warm cached EasyList + EasyPrivacy deserialize (`21 ms` inside worker thread; `~114 ms` cold compile on first run), overlapping `cef::initialize`. |
| `cef_initialized` | `425 ms` | CEF browser process initialized and ready to enter the UI message loop. |

Cosmetic CSS rules are cached per host (bounded 256-host cache, invalidated on allowlist/filter changes), and filter list updates run off the UI thread. Background tab sleeping also monitors system memory load via `GlobalMemoryStatusEx` (default threshold `80%`, configurable via `memory_pressure_sleep_pct`, preserving active/pinned/audible/agent-controlled never-sleep rules).

### Memory Comparison (10 Tabs)

Run the reproducible 10-tab benchmark (The Guardian, BBC News, W3Schools, Forbes,
IGN, TechCrunch, The Verge, Wikipedia, GitHub `cef-rs`, Hacker News) across Oxyn
(3 scenarios) and installed Chromium browsers (Chrome / Brave):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure-memory.ps1
```

Measured on `2026-12-14` with `target\release\bundle\oxyn-app.exe` (`0.3.0-beta.1`, Windows CEF sandbox ACTIVE):
- **Machine**: Intel(R) Core(TM) i5-10400 CPU @ 2.90GHz, 15.8 GB RAM, Windows 11 Pro (10.0.26300)
- **Method**: Same 10 URLs launched into fresh isolated profiles (`--user-data-dir` / `OXYN_USER_DATA_DIR`), measured 20s after launch; Oxyn scenario (c) uses `--sleep-timeout=30` and is measured again +25s later after 9 idle background tabs sleep. Process tree memory is summed across all browser/renderer/GPU/utility processes belonging to each isolated profile (`PrivateMemorySize64` and `WorkingSet64`).
- **Adblock engine startup (release)**: `114 ms` cold compile -> `21 ms` warm cached load inside `oxyn-adblock-init` (overlapping `cef::initialize`).

| Browser / Scenario (10 tabs) | Processes | Total Private Memory | Total Working Set |
| --- | ---: | ---: | ---: |
| Google Chrome (fresh profile, no extensions) | 71 | 2,946.9 MB | 5,215.2 MB |
| Oxyn (a) awake, adblock OFF | 48 | 2,245.2 MB | 3,860.4 MB |
| Oxyn (b) awake, adblock ON | 16 | 1,180.1 MB | 1,870.3 MB |
| Oxyn (c) adblock ON + sleeping tabs (9 slept) | 6 | 289.7 MB | 519.8 MB |

Notes on honesty and caveats:
- Brave was not installed on the test machine and was skipped (`measure-memory.ps1` benchmarks Brave automatically when installed).
- Live news/ad-heavy sites vary over time, by region, and by bot/consent walls (in an earlier `2026-12-09` run, adblock-OFF Oxyn exceeded Chrome due to ad-iframe process explosion); repeat runs will fluctuate.
- `WorkingSet64` double-counts shared pages such as `libcef.dll`; **Total Private Memory** (`PrivateMemorySize64`) is the more accurate indicator of unshared RAM consumption.
- Ad blocking accounts for the largest awake drop because blocked third-party ad/tracker iframes never spawn extra site-isolated renderer processes, and sleeping idle tabs frees the remaining background renderers.

## License and Attribution

Oxyn is licensed under the [MPL-2.0](LICENSE). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for CEF, `cef-rs`, `adblock-rust`,
`url`, `windows-sys`, EasyList, and EasyPrivacy license notices.
