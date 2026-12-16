# Third-Party Notices

Vela Browser is licensed under the Mozilla Public License, version 2.0 (MPL-2.0). See
[LICENSE](LICENSE) for the full license text.

Vela Browser builds on the following third-party open-source components (audited via `cargo deny check` against `deny.toml`):

## Chromium

- Source: <https://www.chromium.org/>
- License: BSD-3-Clause
- Usage: Underlying browser engine distributed via CEF (`158.0.8127.108`).

## Chromium Embedded Framework (CEF)

- Repository: <https://github.com/chromiumembedded/cef>
- License: BSD-3-Clause
- Usage: Embedded web rendering engine linked and distributed at runtime via `cef-rs`.

## cef-rs (`cef` and `cef-dll-sys`)

- Repository: <https://github.com/tauri-apps/cef-rs>
- License: Apache-2.0 OR MIT
- Usage: Rust bindings and build/runtime wrapper for CEF (`=158.1.0+158.0.7`).

## windows-sys

- Repository: <https://github.com/microsoft/windows-rs>
- License: Apache-2.0 OR MIT
- Usage: Win32 API bindings for the Windows desktop host shell (`oxyn-app`).

## adblock (`adblock-rust`)

- Repository: <https://github.com/brave/adblock-rust>
- License: MPL-2.0
- Usage: Filter-list parsing and network request blocking engine (`oxyn-adblock`).

## rust-url (`url`)

- Repository: <https://github.com/servo/rust-url>
- License: Apache-2.0 OR MIT
- Usage: URL parsing, host extraction, and tracking query-parameter stripping (`oxyn-adblock`).

## EasyList and EasyPrivacy

- Source: <https://easylist.to/easylist/easylist.txt>, <https://easylist.to/easylist/easyprivacy.txt>
- Attribution: The EasyList authors
- License: Dual-licensed under GPL-3.0-or-later OR CC-BY-SA-3.0-or-later
- Usage: Bundled default ad and tracker filter lists under `assets/filters/` (and optional user-triggered updates).

## rmcp (`modelcontextprotocol/rust-sdk`)

- Repository: <https://github.com/modelcontextprotocol/rust-sdk>
- License: Apache-2.0
- Usage: Official Rust Model Context Protocol (MCP) server and Streamable HTTP transport (`oxyn-agent`).

## axum, tokio, serde, serde_json, schemars, getrandom

- Licenses: MIT / Apache-2.0
- Usage: Localhost-only HTTP transport, async runtime, JSON-RPC schema/serialization, and cryptographic session token generation (`oxyn-agent`).

## @lucide/svelte

- Repository: <https://github.com/lucide-icons/lucide>
- License: ISC
- Usage: Locally bundled vector icon set for the Svelte 5 internal UI (`ui/`).

## Lucide Icons

- Repository: <https://github.com/lucide-icons/lucide>
- License: ISC
- Usage: Vector icon geometry (`crates/oxyn-app/src/icons.rs`) rendered in the native Win32 chrome and `vela://` internal pages.
