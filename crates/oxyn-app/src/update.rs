//! Manual update checker (Stage 5 item 14, Part 3.1).
//!
//! Oxyn never checks for updates silently. The only network call this module makes is a
//! single GitHub Releases API GET, triggered exclusively when the user clicks
//! "Check for updates" on `oxyn://about`. It reports the latest release; it never
//! downloads, verifies, or installs anything.
//!
//! **Disabled by default:** the checker is active only when the `UPDATE_REPO`
//! environment variable is set to `owner/name`. No release channel exists yet, so beta
//! builds run with it unset and the About page says so instead of calling home.
//!
//! Exactly what is sent (documented, audited): `GET https://api.github.com/repos/
//! {owner}/{name}/releases/latest` via the OS `curl.exe`, with a `User-Agent` header
//! only. No token, no cookies, no identifiers, no browsing data. See `docs/update-check.md`.
//!
//! The check runs on a detached thread (never on the UI or CEF network thread, which
//! would stall every tab); the About page polls `status()` instead of blocking.

use std::{
    process::Command,
    sync::{Mutex, OnceLock},
};

use serde_json::Value;

/// Upper bound on a GitHub releases payload we are willing to parse.
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
/// Whole-request timeout; the manual check must never hang a UI fetch.
const CURL_MAX_TIME_SECS: u64 = 15;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub release_url: String,
    /// Best Windows artifact from the release assets, if any (msi > exe > zip).
    pub windows_asset_url: Option<String>,
    pub published_at: Option<String>,
}

enum CheckOutcome {
    Checking,
    Done(Result<UpdateInfo, String>),
}

#[derive(Default)]
struct Shared {
    state: Mutex<Option<CheckOutcome>>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

fn shared() -> &'static Shared {
    SHARED.get_or_init(Shared::default)
}

/// The release channel `owner/name`. Unset -> the checker is off.
pub fn configured_repo() -> Option<String> {
    let raw = std::env::var("UPDATE_REPO").ok()?;
    sanitize_repo(&raw)
}

/// Accepts exactly `owner/name` with URL-safe segments; rejects anything that could
/// smuggle a different URL or path into the request (defense: the repo string is
/// interpolated into the URL we fetch).
pub fn sanitize_repo(repo: &str) -> Option<String> {
    // Reject control characters (newlines, tabs, NUL) anywhere in the raw value so a
    // hostile `owner/name` cannot smuggle a hidden second line. Spaces are allowed and
    // trimmed per-segment below.
    if repo.bytes().any(|b| b < 0x20) {
        return None;
    }
    let (owner, name) = repo.trim().split_once('/')?;
    let owner = owner.trim();
    let name = name.trim();
    if owner.contains('/') || name.contains('/') {
        return None;
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 39
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if !ok(owner) || !ok(name) {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

fn lock_state() -> std::sync::MutexGuard<'static, Option<CheckOutcome>> {
    match shared().state.lock() {
        Ok(g) => g,
        Err(g) => g.into_inner(),
    }
}

/// Starts the check on a detached thread. Returns false if the channel is unset or a
/// check is already running.
pub fn start_check() -> bool {
    let Some(repo) = configured_repo() else {
        return false;
    };
    {
        let mut st = lock_state();
        match st.take() {
            None => {}
            Some(CheckOutcome::Done(_)) => {
                // A finished result is stale once the user asks again.
            }
            Some(CheckOutcome::Checking) => return false,
        }
        *st = Some(CheckOutcome::Checking);
    }
    std::thread::spawn(move || {
        let res = fetch_latest_release(&repo);
        *lock_state() = Some(CheckOutcome::Done(res));
    });
    true
}

/// JSON status for `oxyn://api/update/status`:
/// disabled / checking / done-with-info-or-error.
pub fn status() -> Value {
    let Some(repo) = configured_repo() else {
        return serde_json::json!({ "disabled": true });
    };
    let st = lock_state();
    match st.as_ref() {
        None => serde_json::json!({ "idle": true, "repo": repo }),
        Some(CheckOutcome::Checking) => serde_json::json!({ "checking": true }),
        Some(CheckOutcome::Done(Ok(info))) => {
            let newer = is_newer(CURRENT_VERSION, &info.latest_version);
            serde_json::json!({
                "latest_version": info.latest_version,
                "release_url": info.release_url,
                "windows_asset_url": info.windows_asset_url,
                "published_at": info.published_at,
                "update_available": newer,
                "current_version": CURRENT_VERSION,
            })
        }
        Some(CheckOutcome::Done(Err(e))) => serde_json::json!({ "error": e }),
    }
}

/// Fetches the latest release from GitHub. This is the ONLY network call the checker
/// makes: one HTTPS GET through the OS curl. It never downloads the artifact.
fn fetch_latest_release(repo: &str) -> Result<UpdateInfo, String> {
    let url = format!(
        "https://api.github.com/repos/{repo}/releases/latest"
    );
    let out = Command::new("curl.exe")
        .args([
            "-sS",
            "--fail",
            "--max-time",
            &CURL_MAX_TIME_SECS.to_string(),
            "-H",
            "User-Agent: oxyn-updater",
            &url,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke curl.exe for update check: {e}"))?;
    if !out.status.success() {
        let code = out.status.code().unwrap_or(-1);
        return Err(format!(
            "GitHub release check failed for {repo} (curl exit {code}). The release may not exist yet."
        ));
    }
    if out.stdout.len() > MAX_RESPONSE_BYTES {
        return Err("GitHub response was larger than expected; refusing to parse it.".to_string());
    }
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("GitHub response was not valid JSON: {e}"))?;
    parse_release_json(&v)
}

/// Pure parse of a GitHub `/releases/latest` payload. Testable offline.
pub fn parse_release_json(v: &Value) -> Result<UpdateInfo, String> {
    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("release payload has no tag_name")?
        .to_string();
    let release_url = v
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let published = v
        .get("published_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let asset = v
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|a| pick_windows_asset(a));
    Ok(UpdateInfo {
        latest_version: tag,
        release_url,
        windows_asset_url: asset,
        published_at: published,
    })
}

fn pick_windows_asset(assets: &[Value]) -> Option<String> {
    let pick = |exts: &[&str]| -> Option<String> {
        assets
            .iter()
            .find(|a| {
                let n = a.get("name").and_then(Value::as_str).unwrap_or("");
                exts.iter().any(|e| n.to_ascii_lowercase().ends_with(e))
            })
            .and_then(|a| a.get("browser_download_url").and_then(Value::as_str))
            .map(str::to_string)
    };
    pick(&[".msi"])
        .or_else(|| pick(&[".exe"]))
        .or_else(|| pick(&[".zip"]))
}

/// Coarse semver-ish comparison. Pre-release suffixes (`-beta.1`) are ignored;
/// equal major.minor.patch counts as "not newer" so users are never nagged about the
/// version they already run.
pub fn is_newer(current: &str, candidate: &str) -> bool {
    let nums = |s: &str| -> [u64; 3] {
        let mut out = [0u64; 3];
        for (i, part) in s
            .trim()
            .trim_start_matches('v')
            .split('.')
            .take(3)
            .enumerate()
        {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            out[i] = digits.parse().unwrap_or(0);
        }
        out
    };
    nums(candidate) > nums(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repo_must_be_owner_name_and_url_safe() {
        assert_eq!(sanitize_repo("acme/oxyn").as_deref(), Some("acme/oxyn"));
        assert_eq!(sanitize_repo(" acme / oxyn ").as_deref(), Some("acme/oxyn"));
        for bad in [
            "",
            "acme",
            "a/b/c",
            "acme//oxyn",
            "acme/../oxyn",
            "acme/oxyn%0A",
            "http://x",
            "acme/oxyn\n",
        ] {
            assert!(sanitize_repo(bad).is_none(), "should reject {bad:?}");
        }
    }

    #[test]
    fn parses_release_payload_and_picks_windows_asset() {
        let v = json!({
            "tag_name": "v0.4.0",
            "html_url": "https://github.com/acme/oxyn/releases/tag/v0.4.0",
            "published_at": "2026-12-01T00:00:00Z",
            "assets": [
                { "name": "oxyn-0.4.0-linux.tar.gz", "browser_download_url": "https://x/l.tar.gz" },
                { "name": "oxyn-0.4.0-windows.msi", "browser_download_url": "https://x/w.msi" },
                { "name": "oxyn-0.4.0-portable.zip", "browser_download_url": "https://x/p.zip" }
            ]
        });
        let info = parse_release_json(&v).unwrap();
        assert_eq!(info.latest_version, "v0.4.0");
        assert_eq!(
            info.windows_asset_url.as_deref(),
            Some("https://x/w.msi")
        );
        assert!(parse_release_json(&json!({})).is_err());
        let no_assets = json!({ "tag_name": "v1", "html_url": "https://x" });
        assert_eq!(parse_release_json(&no_assets).unwrap().windows_asset_url, None);
    }

    #[test]
    fn version_comparison_ignores_prerelease_and_requires_strictly_higher() {
        assert!(is_newer("0.3.0", "0.4.0"));
        assert!(is_newer("0.3.0-beta.1", "0.3.1"));
        assert!(!is_newer("0.4.0", "0.3.9"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.4.0-beta.1", "0.4.0"));
        assert!(!is_newer("10.0.0", "9.9.9"));
        assert!(is_newer("9.9.9", "10.0.0"));
    }

    #[test]
    fn check_is_disabled_without_repo() {
        // UPDATE_REPO is unset in the test environment; the checker must stay off.
        assert!(std::env::var_os("UPDATE_REPO").is_none());
        assert!(!start_check());
        assert_eq!(status(), json!({ "disabled": true }));
    }
}
