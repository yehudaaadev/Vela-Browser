# Vela Browser Privacy Architecture & Telemetry Audit

## 1. Zero Vela Telemetry

Vela itself has **no telemetry, no crash reporting, no analytics, and no unsolicited outbound calls**.
Filter list updates (`--update-filters`) and MCP server activation (`--agent` / toolbar button) are strictly user-initiated.

## 2. CEF / Chromium Background Connections Disabled

In `OxynApp::on_before_command_line_processing`, Vela appends the following Chromium/CEF switches:
- `--disable-background-networking`
- `--disable-component-update`
- `--disable-sync`
- `--no-pings`
- `--disable-domain-reliability`

### What CEF may still contact
Even with background networking and component updates disabled, Chromium's network stack may still initiate standard OS/TLS-level connections when visiting HTTPS sites:
- **DNS resolution** (via OS resolver / DoH if configured at OS level)
- **OCSP / CRL certificate revocation checks** performed by Windows SChannel / Chromium certificate verifier when validating TLS chains

Run `scripts/audit-network.ps1` to observe live non-loopback TCP connections for any session:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\audit-network.ps1 -DurationSeconds 12 -Url "vela://newtab"
```

Observed output on a fresh profile (`2026-12-10`, 12s window on `vela://newtab`):
```text
Outgoing non-loopback TCP connections observed during 12 s on 'vela://newtab':
  172.253.118.102:443 (Established)
  216.239.38.120:443 (Established)
  34.104.35.123:80 (Established)
```
Honest note: even with `--disable-background-networking`, `--disable-component-update`, `--disable-sync`, `--no-pings`, and `--disable-domain-reliability`, stock CEF/Chromium 158 still initiates initial Google-hosted infrastructure connections on cold profile startup (such as CRLSet/Safe Browsing/Optimization Guide endpoints). Fully eliminating all Chromium background traffic requires a custom ungoogled-chromium CEF build.

## 3. What IS Protected in Stage 4

- **Ad & tracker blocking**: EasyList + EasyPrivacy network blocking, cosmetic CSS hiding, and tracking query-parameter stripping (`utm_*`, `fbclid`, `gclid`, etc.).
- **Third-party cookie blocking**: Blocked by default via `OxynCookieAccessFilter` (`can_send_cookie` / `can_save_cookie`), with per-site exceptions.
- **HTTPS-first**: `http://` navigations (excluding `localhost`, `127.0.0.1`, `[::1]`) are upgraded to `https://`. Failed upgrades show `vela://https-warning` instead of silently falling back to HTTP. Invalid certificates are blocked (`on_certificate_error` returns `0`).
- **Referrer trimming & header stripping**: Cross-origin requests use `REFERRER_POLICY_ORIGIN_WHEN_CROSS_ORIGIN` and strip `X-Client-Data`.
- **Private Windows (`--private-window` / `Ctrl+Shift+N`)**: Separate process with empty `root_cache_path`, `persist_session_cookies = 0`, history disabled, session restore disabled, and the MCP agent server forcibly disabled (`oxyn-agent` cannot access private windows).
- **Passwords**: CEF's built-in password manager is disabled (`credentials_enable_service = false`, `profile.password_manager_enabled = false`). Use an external password manager.

## 4. What is NOT Protected (Honest Limitations)

- **Browser Fingerprinting**: Vela does **not** implement canvas noise, WebGL/AudioContext spoofing, font enumeration randomization, or Navigator property spoofing. Standard Chromium/CEF fingerprinting surfaces remain visible to visited websites.
- **IP Address / Network-level anonymity**: Vela connects directly without a built-in VPN or Tor routing.
