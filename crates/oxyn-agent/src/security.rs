use std::{
    collections::VecDeque,
    fmt,
    fs,
    path::Path,
    sync::{Mutex, RwLock},
    time::{Duration, Instant},
};

/// Per-session 256-bit cryptographically random bearer token.
///
/// `Debug` is intentionally redacted so the token is never printed to logs.
pub struct SessionToken {
    inner: RwLock<Option<String>>,
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionToken(<redacted>)")
    }
}

impl SessionToken {
    pub fn generate() -> Result<Self, String> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| format!("CSPRNG failed: {e}"))?;
        let mut hex = String::with_capacity(64);
        for b in bytes {
            use fmt::Write;
            let _ = write!(&mut hex, "{b:02x}");
        }
        Ok(Self {
            inner: RwLock::new(Some(hex)),
        })
    }

    pub fn from_raw(token: String) -> Self {
        Self {
            inner: RwLock::new(Some(token)),
        }
    }

    /// Returns a copy of the active token for UI clipboard copy, or `None` if revoked.
    pub fn reveal_for_ui(&self) -> Option<String> {
        self.inner.read().ok()?.clone()
    }

    /// Revokes the token immediately (used by the kill switch).
    pub fn revoke(&self) {
        if let Ok(mut guard) = self.inner.write() {
            *guard = None;
        }
    }

    /// Constant-time check against an HTTP `Authorization` header (`Bearer <token>`).
    pub fn verify_auth_header(&self, auth_header: Option<&str>) -> bool {
        let Some(header) = auth_header else {
            return false;
        };
        let Some(candidate) = header.strip_prefix("Bearer ") else {
            return false;
        };
        let Ok(guard) = self.inner.read() else {
            return false;
        };
        let Some(expected) = guard.as_deref() else {
            return false;
        };
        constant_time_eq(expected.as_bytes(), candidate.as_bytes())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Validates HTTP `Host` header against loopback-only authorities to prevent DNS rebinding.
pub fn validate_host_header(host: Option<&str>) -> bool {
    let Some(raw) = host else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }

    // Handle bracketed IPv6 loopback: [::1] or [::1]:port
    if let Some(rest) = trimmed.strip_prefix("[::1]") {
        return rest.is_empty()
            || rest
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.parse::<u16>().is_ok());
    }

    let (hostname, port_opt) = match trimmed.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (trimmed, None),
    };

    if let Some(p) = port_opt
        && (p.is_empty() || p.parse::<u16>().is_err())
    {
        return false;
    }

    hostname.eq_ignore_ascii_case("127.0.0.1") || hostname.eq_ignore_ascii_case("localhost")
}

/// Writes the session bearer token to `path` and restricts file permissions to the current user.
/// Never logs or passes the token via command-line arguments.
pub fn write_restricted_token_file(path: &Path, token: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create token directory {}: {e}", parent.display()))?;
    }
    fs::write(path, token)
        .map_err(|e| format!("Failed to write token file {}: {e}", path.display()))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let user = std::env::var("USERNAME").unwrap_or_default();
        if !user.trim().is_empty() {
            let grant = format!("{}:(F)", user.trim());
            let status = std::process::Command::new("icacls")
                .arg(path)
                .arg("/inheritance:r")
                .arg("/grant:r")
                .arg(&grant)
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            if let Ok(s) = status
                && !s.success()
            {
                let _ = fs::remove_file(path);
                return Err(format!(
                    "Failed to restrict NTFS permissions on token file {}",
                    path.display()
                ));
            }
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Failed to chmod token file {}: {e}", path.display()))?;
    }

    Ok(())
}

/// Overwrites and deletes the session token file on shutdown or kill switch.
pub fn delete_token_file(path: &Path) {
    if path.exists() {
        let _ = fs::write(path, [0u8; 64]);
        let _ = fs::remove_file(path);
    }
}

/// Validates HTTP `Origin` header to block cross-origin browser requests and DNS rebinding.
///
/// Requests without an `Origin` header (standard local CLI/desktop MCP clients) pass.
/// Any `Origin` header that is `null` or non-loopback is rejected (`false` -> 403).
pub fn validate_origin_header(origin: Option<&str>) -> bool {
    let Some(raw) = origin else {
        return true;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return false;
    }
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return false;
    };
    if parsed.scheme() != "http" {
        return false;
    }
    matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]")
    )
}

pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    timestamps: Mutex<VecDeque<Instant>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            timestamps: Mutex::new(VecDeque::with_capacity(max_requests + 1)),
        }
    }

    pub fn allow(&self) -> bool {
        self.allow_at(Instant::now())
    }

    pub fn allow_at(&self, now: Instant) -> bool {
        let Ok(mut q) = self.timestamps.lock() else {
            return false;
        };
        while let Some(&front) = q.front() {
            if now.saturating_duration_since(front) >= self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= self.max_requests {
            return false;
        }
        q.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_auth_and_revocation() {
        let tok = SessionToken::generate().expect("token");
        let raw = tok.reveal_for_ui().expect("active");
        assert_eq!(raw.len(), 64);
        assert!(format!("{tok:?}").contains("<redacted>"));
        assert!(!format!("{tok:?}").contains(&raw));

        assert!(tok.verify_auth_header(Some(&format!("Bearer {raw}"))));
        assert!(!tok.verify_auth_header(Some("Bearer wrong")));
        assert!(!tok.verify_auth_header(Some(&raw)));
        assert!(!tok.verify_auth_header(None));

        tok.revoke();
        assert!(tok.reveal_for_ui().is_none());
        assert!(!tok.verify_auth_header(Some(&format!("Bearer {raw}"))));
    }

    #[test]
    fn host_header_rejects_dns_rebinding_hosts() {
        assert!(validate_host_header(Some("127.0.0.1:43117")));
        assert!(validate_host_header(Some("127.0.0.1")));
        assert!(validate_host_header(Some("localhost:43117")));
        assert!(validate_host_header(Some("LOCALHOST")));
        assert!(validate_host_header(Some("[::1]:43117")));

        assert!(!validate_host_header(None));
        assert!(!validate_host_header(Some("evil.com:43117")));
        assert!(!validate_host_header(Some("127.0.0.1.evil.com:43117")));
        assert!(!validate_host_header(Some("0.0.0.0:43117")));
        assert!(!validate_host_header(Some("192.168.1.5:43117")));
        assert!(!validate_host_header(Some("127.0.0.1:notaport")));
    }

    #[test]
    fn origin_header_rejects_external_web_pages() {
        assert!(validate_origin_header(None));
        assert!(validate_origin_header(Some("http://127.0.0.1:43117")));
        assert!(validate_origin_header(Some("http://localhost:3000")));

        assert!(!validate_origin_header(Some("https://evil.com")));
        assert!(!validate_origin_header(Some("http://evil.com:43117")));
        assert!(!validate_origin_header(Some("null")));
        assert!(!validate_origin_header(Some("https://127.0.0.1:43117")));
    }

    #[test]
    fn rate_limiter_enforces_window() {
        let rl = RateLimiter::new(2, Duration::from_secs(10));
        let t0 = Instant::now();
        assert!(rl.allow_at(t0));
        assert!(rl.allow_at(t0 + Duration::from_secs(1)));
        assert!(!rl.allow_at(t0 + Duration::from_secs(2)));
        assert!(rl.allow_at(t0 + Duration::from_secs(11)));
    }
}
