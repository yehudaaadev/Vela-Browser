# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.2.x` (Stage 4, current `master`) | Yes (experimental / pre-release) |
| `< 0.2.0` | No |

## Reporting a Vulnerability

Please do not open public GitHub issues for suspected security vulnerabilities.

Report security issues privately to the project maintainers by email or private
security advisory (GitHub Security Advisories when hosted on GitHub). Include:

- Affected component (`oxyn-app`, `oxyn-adblock`, `oxyn-tabs`, `oxyn-agent`, or build scripts)
- Steps to reproduce or a minimal proof of concept
- Windows version and build target (`x86_64-pc-windows-msvc`)
- Observed impact and any suggested mitigation

We aim to acknowledge reports within 72 hours and provide an assessment or
remediation timeline within 7 days.

## Sandbox and Process Isolation

- **Bundled release builds (`scripts/bundle-release.ps1`):** `oxyn-app` builds as
  a `cdylib` (`oxyn-app.dll`) with `cef` feature `sandbox` enabled and runs via
  CEF's `bootstrap.exe` (`oxyn-app.exe`) with `Settings { no_sandbox: 0, .. }` and
  non-null `sandbox_info`. CEF renderer, GPU, and sandboxed utility subprocesses
  run under Windows restricted tokens / AppContainer sandboxing, and the UI
  displays `SBX:ON`.
- **Unbundled dev runs (`cargo run -p oxyn-app --no-default-features -- --no-sandbox`):**
  Direct binary execution without `bootstrap.exe` cannot initialize the Windows
  CEF sandbox. Dev builds require `--no-sandbox` (or debug assertions), log a
  startup warning, show `SBX:OFF`, and append `[UNSANDBOXED]` to the window title.
  Release binary execution without `bootstrap.exe` and without `--no-sandbox`
  is refused at startup.
- **What is protected:** Web page JavaScript/DOM/rendering runs inside sandboxed
  CEF subprocesses; local MCP agent endpoints (`127.0.0.1`) require a per-session
  256-bit bearer token, reject non-loopback `Host`/`Origin` and CORS preflights,
  cannot read cookies/passwords/storage or execute arbitrary JS, and prompt native
  Win32 dialogs for sensitive actions and downloads.
- **What is NOT protected:**
  - Any user-approved `cargo run --no-default-features -- --no-sandbox` session runs
    unsandboxed renderer processes.
  - Because the browser process itself runs under the current user's Windows account,
    local malware running as the same Windows user can read the user's token file
    in `%LOCALAPPDATA%\Oxyn\` or attach to processes.
  - No zero-day Chromium/CEF sandbox escapes can be mitigated in Oxyn beyond keeping
    the pinned `cef` version updated.
- **Zero telemetry:** Oxyn collects no telemetry, analytics, or crash reports and
  makes no unsolicited outbound network calls at startup (manual filter updates
  via `--update-filters` contact only `easylist.to`).
