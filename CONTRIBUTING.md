# Contributing to Vela Browser

Thank you for your interest in contributing to Vela Browser.

## Development Setup

1. Review [README.md](README.md) for Windows `x86_64` prerequisites (Rust stable MSVC, Visual Studio Build Tools C++ workload, CMake, Ninja, and CEF binaries).
2. Keep changes focused and small. Run `cargo build --workspace` and `cargo test --workspace` before opening a pull request.
3. Do not add telemetry, silent third-party network calls, or unconfirmed AI agent capabilities.
4. Security-sensitive changes (MCP server, CEF handlers, sandbox, permissions) must include unit tests or an update to `scripts/verify-agent.ps1`.

## Pull Requests

- Describe what changed, why, and how it was tested.
- Keep new dependencies minimal and pinned; verify license compatibility with MPL-2.0 (`cargo deny check`).
