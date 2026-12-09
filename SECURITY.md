# Security Policy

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

## Stage 1 Security Notice

- **CEF sandbox is disabled in Stage 1**: `oxyn-app` depends on `cef` with
  `default-features = false` (`no_sandbox = 1`) so `cargo run -p oxyn-app` can
  execute directly during early local development without `bootstrap.exe` and
  `cdylib` bundling. Do not use Stage 1 builds to browse untrusted sites as a
  daily driver until sandboxing and `oxyn-adblock` are enabled in later stages.
- **Zero telemetry**: Oxyn does not collect telemetry, analytics, or crash
  reports and makes no unsolicited outbound network calls at startup.
