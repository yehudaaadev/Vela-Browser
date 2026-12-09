# Oxyn Browser

Oxyn is a fast, ad-free, agent-ready desktop web browser written in Rust on top of
the Chromium Embedded Framework (CEF) via [`cef-rs`](https://github.com/tauri-apps/cef-rs).

Stage 3 adds a localhost-only Model Context Protocol (MCP) server (`oxyn-agent`)
with token auth, DNS-rebinding/CORS protection, native Win32 confirmation dialogs,
prompt-injection framing, a kill switch, and an append-only local audit log on top
of the Stage 1–2 Windows (`x86_64`) desktop browser.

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
  - Per-site allowlist button (`Blk: N` / `Off (N)`) and shortcut (`Ctrl+Shift+A`)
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
  - `--url=<url>` (repeatable): open one or more URLs as tabs on startup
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
  - `Ctrl+T`: Open new tab
  - `Ctrl+W`: Close active tab
  - `Ctrl+L`: Focus and select the address bar
  - `F5`: Reload active tab
  - `Ctrl+Shift+A`: Toggle ad/tracker blocking allowlist for the current site
  - `Ctrl+Shift+P`: Toggle pin on the active tab (pinned tabs never sleep)
  - `Ctrl+Shift+K`: Kill switch — immediately stop the agent server and revoke the session token
  - `Enter` (in address bar): Navigate to URL or run search query

## Local MCP Agent Demo

1. Start Oxyn (`cargo run -p oxyn-app`) and click **AI:OFF** in the toolbar (it changes to **Kill AI**), or launch with `--enable-agent`.
2. Click **Tok** to copy the per-session bearer token to the clipboard.
3. Connect any Streamable HTTP MCP client to `http://127.0.0.1:43117/mcp` with header `Authorization: Bearer <token>`, or test directly from PowerShell:
   ```powershell
   $token = (Get-Clipboard -Raw).Trim()
   $h = @{ Authorization = "Bearer $token"; Accept = "application/json, text/event-stream" }
   Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:43117/mcp" -Headers $h -ContentType "application/json" `
     -Body '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
   ```
4. Call `tabs.open` (unapproved domains prompt a native Windows confirmation dialog), `page.snapshot`, `page.click`, and `page.type`. Click **Log** to inspect the local audit log, or press `Ctrl+Shift+K` / click **Kill AI** to stop the server and revoke the token immediately.

## Memory Comparison (10 Tabs)

Run the reproducible 10-tab benchmark (The Guardian, BBC News, W3Schools, Forbes,
IGN, TechCrunch, The Verge, Wikipedia, GitHub `cef-rs`, Hacker News):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure-memory.ps1
```

Measured on Windows 11 x64 (`target\debug\oxyn-app.exe`, `2026-12-09`, `--sleep-timeout=30`,
measured 20s after launch before sleeping and +25s after 9 idle background tabs slept):

| Mode (10 tabs) | Oxyn Processes | Total Working Set | Total Private Memory |
| --- | ---: | ---: | ---: |
| Baseline (adblock OFF, sleeping OFF) | 75 | 6,744.2 MB | 3,970.7 MB |
| Adblock ON (before sleep, 10 tabs awake) | 18 | 2,111.7 MB | 1,307.4 MB |
| Adblock ON + Sleeping tabs ON (9 tabs slept) | 8 | 945.4 MB | 542.7 MB |

Notes on honesty and methodology:
- `WorkingSet64` sums each process's working set and double-counts shared pages
  such as `libcef.dll`; **Total Private Memory** (`PrivateMemorySize64`) is the
  more accurate indicator of unshared RAM consumption.
- Ad-heavy sites vary over time and by region; ad blocking accounts for the largest
  drop because blocked third-party ad/tracker iframes never spawn extra site-isolated
  renderer processes, and sleeping idle tabs frees the remaining background renderers.

## License and Attribution

Oxyn is licensed under the [MPL-2.0](LICENSE). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for CEF, `cef-rs`, `adblock-rust`,
`url`, `windows-sys`, EasyList, and EasyPrivacy license notices.
