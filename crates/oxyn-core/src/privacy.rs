use std::collections::HashSet;

use url::Url;

#[derive(Debug, Clone, Default)]
pub struct CookiePolicy {
    pub block_third_party: bool,
    pub exceptions: HashSet<String>,
}

impl CookiePolicy {
    pub fn new(block_third_party: bool, exceptions: impl IntoIterator<Item = String>) -> Self {
        Self {
            block_third_party,
            exceptions: exceptions
                .into_iter()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }

    pub fn is_cookie_allowed(&self, request_url: &str, first_party_url: &str) -> bool {
        if !self.block_third_party {
            return true;
        }
        let Ok(req) = Url::parse(request_url) else {
            return false;
        };
        let Ok(fp) = Url::parse(first_party_url) else {
            return true;
        };
        let Some(req_host) = req.host_str().map(|h| h.to_ascii_lowercase()) else {
            return false;
        };
        let Some(fp_host) = fp.host_str().map(|h| h.to_ascii_lowercase()) else {
            return true;
        };

        if self.exceptions.contains(&fp_host) || self.exceptions.contains(&req_host) {
            return true;
        }
        if same_site(&req_host, &fp_host) {
            return true;
        }
        is_compatible_auth_or_media(&req_host, &fp_host)
    }
}

fn is_compatible_auth_or_media(req_host: &str, fp_host: &str) -> bool {
    let req_reg = registrable_domain(req_host);
    let fp_reg = registrable_domain(fp_host);

    // Federated auth / OAuth endpoints need session cookies across login flows
    // regardless of which search engine or app initiated the sign-in.
    if matches!(
        req_host,
        "accounts.google.com"
            | "accounts.youtube.com"
            | "ogs.google.com"
            | "login.microsoftonline.com"
            | "login.live.com"
            | "appleid.apple.com"
    ) || matches!(
        fp_host,
        "accounts.google.com" | "accounts.youtube.com" | "login.microsoftonline.com"
    ) {
        return true;
    }

    // Video/audio streaming CDNs paired with their first-party platform.
    matches!(
        (fp_reg.as_str(), req_reg.as_str()),
        ("youtube.com" | "youtu.be" | "youtube-nocookie.com", "googlevideo.com" | "ytimg.com" | "ggpht.com")
            | ("tiktok.com", "tiktokcdn.com" | "tiktokv.com" | "ttwstatic.com" | "byteoversea.com")
            | ("instagram.com", "cdninstagram.com" | "fbcdn.net")
            | ("x.com" | "twitter.com", "twimg.com")
    )
}

pub fn same_site(a: &str, b: &str) -> bool {
    registrable_domain(a) == registrable_domain(b)
}

fn registrable_domain(host: &str) -> String {
    let clean = host.trim_end_matches('.').to_ascii_lowercase();
    if clean == "localhost" || clean.parse::<std::net::IpAddr>().is_ok() {
        return clean;
    }
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() <= 2 {
        return clean;
    }
    let is_cc_second_level = matches!(
        (parts[parts.len() - 2], parts[parts.len() - 1]),
        (
            "co" | "ac" | "sch" | "or" | "go" | "web" | "net" | "org" | "com" | "edu" | "gov" | "mil" | "ne",
            cc
        ) if cc.len() == 2
    );
    if is_cc_second_level && parts.len() >= 3 {
        return format!(
            "{}.{}.{}",
            parts[parts.len() - 3],
            parts[parts.len() - 2],
            parts[parts.len() - 1]
        );
    }
    format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

#[derive(Debug, Clone, Default)]
pub struct HttpsFirstPolicy {
    pub enabled: bool,
    pub bypassed_hosts: HashSet<String>,
}

impl HttpsFirstPolicy {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            bypassed_hosts: HashSet::new(),
        }
    }

    pub fn allow_http_for_session(&mut self, host: &str) {
        let clean = host.trim().to_ascii_lowercase();
        if !clean.is_empty() {
            self.bypassed_hosts.insert(clean);
        }
    }

    /// Returns `Some(upgraded_https_url)` if an `http://` navigation should be upgraded.
    pub fn maybe_upgrade_url(&self, raw_url: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let parsed = Url::parse(raw_url).ok()?;
        if parsed.scheme() != "http" {
            return None;
        }
        let host = parsed.host_str()?.to_ascii_lowercase();
        if host == "localhost"
            || host == "127.0.0.1"
            || host == "[::1]"
            || host == "::1"
            || self.bypassed_hosts.contains(&host)
        {
            return None;
        }
        let mut upgraded = parsed;
        upgraded.set_scheme("https").ok()?;
        Some(upgraded.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_party_cookie_blocking_and_exceptions() {
        let policy = CookiePolicy::new(true, ["trusted.example".to_string()]);
        assert!(policy.is_cookie_allowed(
            "https://sub.example.com/a",
            "https://www.example.com/b"
        ));
        assert!(!policy.is_cookie_allowed(
            "https://tracker.net/pixel",
            "https://www.example.com/b"
        ));
        assert!(policy.is_cookie_allowed(
            "https://tracker.net/pixel",
            "https://trusted.example/page"
        ));
        assert!(policy.is_cookie_allowed(
            "https://portal.sman1.sch.id/auth",
            "https://sso.sman1.sch.id/login"
        ));
        assert!(!policy.is_cookie_allowed(
            "https://tracker.co.id/pixel",
            "https://portal.sman1.sch.id/home"
        ));
        assert!(policy.is_cookie_allowed(
            "https://accounts.google.com/ListAccounts",
            "https://github.com/login"
        ));
        assert!(policy.is_cookie_allowed(
            "https://rr1---sn.googlevideo.com/videoplayback",
            "https://www.youtube.com/watch?v=abc"
        ));
        assert!(policy.is_cookie_allowed(
            "https://v16.tiktokcdn.com/stream.mp4",
            "https://www.tiktok.com/@user/video/1"
        ));
    }

    #[test]
    fn https_first_upgrade_and_bypass() {
        let mut policy = HttpsFirstPolicy::new(true);
        assert_eq!(
            policy.maybe_upgrade_url("http://example.com/path?q=1"),
            Some("https://example.com/path?q=1".to_string())
        );
        assert_eq!(policy.maybe_upgrade_url("http://127.0.0.1:43192/"), None);
        assert_eq!(policy.maybe_upgrade_url("http://localhost:8080/"), None);

        policy.allow_http_for_session("example.com");
        assert_eq!(policy.maybe_upgrade_url("http://example.com/path"), None);
    }
}
