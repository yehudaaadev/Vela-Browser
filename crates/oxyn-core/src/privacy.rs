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
        is_compatible_auth_or_media(&req, &req_host, &fp_host)
    }
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Hosts of video/audio streaming CDNs. Media requests (`<video>`/`<audio>`/MSE
/// segments) from these hosts must never be cancelled by the adblocker, and
/// their cookies are allowed in the context of a paired streaming site.
pub fn is_trusted_media_cdn_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    [
        "googlevideo.com",
        "ytimg.com",
        "ggpht.com",
        "tiktokcdn.com",
        "tiktokcdn-us.com",
        "tiktokcdn-eu.com",
        "tiktokv.com",
        "ttwstatic.com",
        "byteoversea.com",
        "ibytedtos.com",
        "cdninstagram.com",
        "fbcdn.net",
        "fbsbx.com",
        "twimg.com",
        "licdn.com",
        "redditmedia.com",
        "redditstatic.com",
        "nflxvideo.net",
        "nflximg.net",
        "nflxso.net",
        "dssott.com",
        "bamgrid.com",
        "aiv-cdn.net",
        "media-amazon.com",
        "ttvnw.net",
        "jtvnw.net",
        "twitchcdn.net",
        "scdn.co",
        "spotifycdn.com",
        "vimeocdn.com",
        "dmcdn.net",
        "sndcdn.com",
    ]
    .iter()
    .any(|d| host_matches(&host, d))
}

fn is_compatible_auth_or_media(req: &Url, req_host: &str, fp_host: &str) -> bool {
    let req_reg = registrable_domain(req_host);
    let fp_reg = registrable_domain(fp_host);

    // Federated auth / OAuth / SSO endpoints need session cookies across login
    // flows regardless of which site initiated the sign-in. Restrict generic
    // identity providers to auth-looking paths so their social/content pages
    // remain third-party cookie blocked.
    if req_host.starts_with("accounts.google.")
        || matches!(
            req_host,
            "accounts.youtube.com"
                | "ogs.google.com"
                | "appleid.apple.com"
                | "idmsa.apple.com"
                | "login.live.com"
                | "login.microsoft.com"
                | "login.microsoftonline.com"
        )
        || host_matches(req_host, "microsoftonline.com")
        || matches!(fp_host, "accounts.youtube.com")
        || fp_host.starts_with("accounts.google.")
        || host_matches(fp_host, "microsoftonline.com")
    {
        return true;
    }

    // CAPTCHA / bot-protection widgets embedded in login and checkout forms.
    if matches!(req_host, "challenges.cloudflare.com" | "hcaptcha.com")
        || host_matches(req_host, "hcaptcha.com")
        || matches!(req_host, "recaptcha.net")
        || host_matches(req_host, "recaptcha.net")
        || (req_host == "www.google.com" && req.path().starts_with("/recaptcha"))
    {
        return true;
    }

    // Common identity providers (Auth0/Okta/OneLogin/Ping/Cognito and social
    // login buttons). Only auth paths are exempted on shared social domains.
    if host_matches(req_host, "auth0.com")
        || host_matches(req_host, "okta.com")
        || host_matches(req_host, "okta-emea.com")
        || host_matches(req_host, "onelogin.com")
        || host_matches(req_host, "pingidentity.com")
        || host_matches(req_host, "auth0app.com")
        || (host_matches(req_host, "amazonaws.com") && req_host.contains("cognito-idp"))
    {
        return true;
    }
    let path = req.path().to_ascii_lowercase();
    let auth_path = path.contains("login")
        || path.contains("signin")
        || path.contains("sign-in")
        || path.contains("sign_in")
        || path.contains("oauth")
        || path.contains("authorize")
        || path.contains("/auth")
        || path.contains("/sso")
        || path.contains("/saml")
        || path.contains("/session")
        || path.contains("/accounts");
    if auth_path
        && ["github.com", "gitlab.com", "facebook.com", "x.com", "twitter.com", "discord.com", "linkedin.com"]
            .iter()
            .any(|d| host_matches(req_host, d) || host_matches(fp_host, d))
    {
        return true;
    }

    // Video/audio streaming CDNs paired with their first-party platform.
    matches!(
        (fp_reg.as_str(), req_reg.as_str()),
        ("youtube.com" | "youtu.be" | "youtube-nocookie.com",
            "googlevideo.com" | "ytimg.com" | "ggpht.com" | "googleusercontent.com" | "gstatic.com" | "googleapis.com")
            | ("tiktok.com",
                "tiktokcdn.com" | "tiktokcdn-us.com" | "tiktokcdn-eu.com" | "tiktokv.com"
                    | "ttwstatic.com" | "byteoversea.com" | "ibytedtos.com")
            | ("instagram.com" | "facebook.com" | "fb.com" | "messenger.com" | "whatsapp.com" | "threads.net",
                "cdninstagram.com" | "fbcdn.net" | "fbsbx.com" | "whatsapp.net" | "whatsapp.com")
            | ("x.com" | "twitter.com", "twimg.com")
            | ("linkedin.com", "licdn.com")
            | ("reddit.com", "redditmedia.com" | "redditstatic.com")
            | ("netflix.com", "nflxvideo.net" | "nflximg.net" | "nflxso.net")
            | ("disneyplus.com" | "hotstar.com" | "starplus.com", "dssott.com" | "bamgrid.com" | "disney-plus.net")
            | ("primevideo.com" | "amazon.com", "aiv-cdn.net" | "media-amazon.com")
            | ("twitch.tv", "ttvnw.net" | "jtvnw.net" | "twitchcdn.net")
            | ("spotify.com", "scdn.co" | "spotifycdn.com")
            | ("vimeo.com", "vimeocdn.com")
            | ("dailymotion.com", "dmcdn.net")
            | ("soundcloud.com", "sndcdn.com")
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
        // Modern login flows use Cloudflare Turnstile, Auth0/Okta and social auth paths.
        assert!(policy.is_cookie_allowed(
            "https://challenges.cloudflare.com/cdn-cgi/challenge-platform/x.js",
            "https://shop.example.com/login"
        ));
        assert!(policy.is_cookie_allowed(
            "https://tenant.auth0.com/authorize?client_id=1",
            "https://app.example.com/login"
        ));
        assert!(policy.is_cookie_allowed(
            "https://github.com/login/oauth/authorize",
            "https://app.example.com/login"
        ));
        // Non-auth paths on social domains remain blocked as third-party cookies.
        assert!(!policy.is_cookie_allowed(
            "https://github.com/someone/repo",
            "https://app.example.com/"
        ));
        assert!(policy.is_cookie_allowed(
            "https://video.xx.fbcdn.net/v/t42/xyz.mp4",
            "https://www.instagram.com/reel/abc"
        ));
        assert!(policy.is_cookie_allowed(
            "https://rr1---sn.googlevideo.com/videoplayback",
            "https://www.youtube-nocookie.com/embed/abc"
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
