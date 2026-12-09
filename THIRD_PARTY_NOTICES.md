# Third-Party Notices

Oxyn is licensed under the Mozilla Public License, version 2.0 (MPL-2.0). See
[LICENSE](LICENSE) for the full license text.

Oxyn builds on the following third-party open-source components:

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
