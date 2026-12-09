# Oxyn Browser

Oxyn is a fast, ad-free, agent-ready desktop web browser written in Rust on top of
the Chromium Embedded Framework (CEF) via [`cef-rs`](https://github.com/tauri-apps/cef-rs).

Stage 1 delivers the Windows (`x86_64`) desktop shell in `oxyn-app` with basic
navigation, configurable search, and multi-tab browsing, alongside workspace stubs
for upcoming stages.

## Stage 1 Features

- Native Win32 window hosting CEF (`RuntimeStyle::ALLOY`) child browsers
- Navigation toolbar: Back, Forward, Reload, and an address bar supporting both
  URLs and search terms
- Configurable default search engine (`--search-engine` CLI flag or
  `OXYN_SEARCH_URL` environment variable; defaults to DuckDuckGo)
- Tab strip: open (`+` or `Ctrl+T`), switch tabs, and close tabs (`x` or `Ctrl+W`)
- Offline start page (`data:text/html`) with zero telemetry or third-party
  startup requests

## Workspace Layout

```text
.
├── Cargo.toml                # Workspace manifest and pinned dependencies
├── LICENSE                   # MPL-2.0 license
├── THIRD_PARTY_NOTICES.md    # Third-party attributions
├── SECURITY.md               # Vulnerability disclosure policy and Stage 1 notes
├── README.md                 # Setup, build, and usage instructions
├── docs/
│   └── architecture.md       # Stage 1 architecture notes
└── crates/
    ├── oxyn-app/             # Win32 shell, tabs UI, address bar, CEF host
    ├── oxyn-adblock/         # Ad/tracker blocking (stub for later stage)
    ├── oxyn-tabs/            # Tab manager and sleeping tabs (stub for later stage)
    └── oxyn-agent/           # Local agent API and permissions (stub for later stage)
```

## Prerequisites (Windows x86_64)

1. **Rust (stable, `x86_64-pc-windows-msvc`)**:
   Install via [rustup](https://rustup.rs/) with default MSVC target.
2. **Visual Studio Build Tools (C++ workload + Windows SDK)**:
   Install the **Desktop development with C++** workload (includes `cl.exe`,
   `link.exe`, and the Windows 10/11 SDK).
3. **CMake and Ninja**:
   `cef-dll-sys` compiles `libcef_dll_wrapper` using `cmake -G Ninja`:
   ```powershell
   scoop install cmake ninja
   ```

## Setup and Build from Scratch (PowerShell)

1. **Open an MSVC Developer environment** (or load `vcvars64.bat` in `cmd.exe`
   before running `cargo`, because `cmake -G Ninja` requires `cl.exe`,
   `INCLUDE`, and `LIB` in the environment):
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

## Configuration and Keyboard Shortcuts

- **Custom start URL**:
  ```powershell
  cargo run -p oxyn-app -- --url=https://example.com
  ```
- **Custom search engine template** (must include `{query}`):
  ```powershell
  $env:OXYN_SEARCH_URL = "https://kagi.com/search?q={query}"
  cargo run -p oxyn-app
  ```
  or via CLI flag:
  ```powershell
  cargo run -p oxyn-app -- --search-engine="https://search.brave.com/search?q={query}"
  ```
- **Shortcuts**:
  - `Ctrl+T`: Open new tab
  - `Ctrl+W`: Close active tab
  - `Ctrl+L`: Focus and select the address bar
  - `F5`: Reload active tab
  - `Enter` (in address bar): Navigate to URL or run search query

## License and Attribution

Oxyn is licensed under the [MPL-2.0](LICENSE). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for CEF, `cef-rs`, and
`windows-sys` license notices.
