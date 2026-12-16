# Building Vela Browser from Source (Windows x86_64)

## Prerequisites

1. **Rust (stable, `x86_64-pc-windows-msvc`)** via [rustup](https://rustup.rs/).
2. **Node.js 22+ & npm** (for building the Svelte 5 internal UI under `ui/`).
3. **Visual Studio Build Tools** (Desktop development with C++ + Windows 10/11 SDK).
4. **CMake & Ninja** (`scoop install cmake ninja`).
5. **CEF binaries** matching `Cargo.toml` (`158.1.0+158.0.7`).

## Build Steps

1. Build the static Svelte 5 UI bundle (embedded into `oxyn-app` at compile time):
   ```powershell
   cd ui
   npm ci
   npm run build
   cd ..
   ```
2. Build and test the Rust workspace:
   ```powershell
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   ```
3. Build the sandboxed release bundle:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bundle-release.ps1
   ```
