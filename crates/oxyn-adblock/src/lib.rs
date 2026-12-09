//! Ad and tracker blocking subsystem for Oxyn.
//!
//! Wraps Brave's `adblock` (`adblock-rust`) engine with bundled EasyList and
//! EasyPrivacy filter lists, per-site allowlisting, URL tracking-parameter
//! stripping, and manual (user-triggered) filter list updates.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions},
    request::Request,
};
use url::Url;

pub const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
pub const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";

pub const BUNDLED_EASYLIST: &str = include_str!("../../../assets/filters/easylist.txt");
pub const BUNDLED_EASYPRIVACY: &str = include_str!("../../../assets/filters/easyprivacy.txt");

const EXACT_TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gbraid",
    "wbraid",
    "dclid",
    "msclkid",
    "mc_cid",
    "mc_eid",
    "yclid",
    "igshid",
    "ref_src",
    "ref_url",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
];

#[derive(Debug, Clone)]
pub struct FilterUpdateReport {
    pub easylist_path: PathBuf,
    pub easylist_bytes: u64,
    pub easyprivacy_path: PathBuf,
    pub easyprivacy_bytes: u64,
}

pub struct AdblockEngine {
    engine: Engine,
    enabled: bool,
    allowlist: HashSet<String>,
}

impl AdblockEngine {
    pub fn from_filter_lists(lists: &[&str]) -> Self {
        let mut filter_set = FilterSet::new(false);
        let opts = ParseOptions::default();
        for raw in lists {
            filter_set.add_filter_list((*raw).to_string(), opts);
        }
        let engine = Engine::new_with_filter_set(filter_set);
        Self {
            engine,
            enabled: true,
            allowlist: HashSet::new(),
        }
    }

    /// Loads user-updated filter lists from `override_dir` when present and non-empty,
    /// falling back per file to the locally bundled EasyList and EasyPrivacy lists.
    pub fn from_bundled_and_override(override_dir: Option<&Path>) -> Self {
        let easylist_override = override_dir
            .and_then(|d| fs::read_to_string(d.join("easylist.txt")).ok())
            .filter(|s| !s.trim().is_empty());
        let easyprivacy_override = override_dir
            .and_then(|d| fs::read_to_string(d.join("easyprivacy.txt")).ok())
            .filter(|s| !s.trim().is_empty());

        let easylist = easylist_override.as_deref().unwrap_or(BUNDLED_EASYLIST);
        let easyprivacy = easyprivacy_override
            .as_deref()
            .unwrap_or(BUNDLED_EASYPRIVACY);

        Self::from_filter_lists(&[easylist, easyprivacy])
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_allowlist<I, S>(&mut self, hosts: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.allowlist.clear();
        for host in hosts {
            let normalized = normalize_host(host.as_ref());
            if !normalized.is_empty() {
                self.allowlist.insert(normalized);
            }
        }
    }

    pub fn allowlisted_hosts(&self) -> Vec<String> {
        let mut hosts: Vec<String> = self.allowlist.iter().cloned().collect();
        hosts.sort();
        hosts
    }

    pub fn is_allowlisted(&self, host: &str) -> bool {
        let normalized = normalize_host(host);
        if normalized.is_empty() {
            return false;
        }
        self.allowlist.contains(&normalized)
    }

    /// Toggles allowlist status for `host` and returns `true` if `host` is now allowlisted.
    pub fn toggle_allowlist(&mut self, host: &str) -> bool {
        let normalized = normalize_host(host);
        if normalized.is_empty() {
            return false;
        }
        if self.allowlist.remove(&normalized) {
            false
        } else {
            self.allowlist.insert(normalized);
            true
        }
    }

    /// Evaluates whether `request_url` initiated by `source_url` should be blocked.
    ///
    /// Never blocks top-level document navigations (`main_frame`), internal schemes,
    /// or requests originating from an allowlisted host.
    pub fn should_block(&self, request_url: &str, source_url: &str, resource_type: &str) -> bool {
        self.should_block_with_method(request_url, source_url, resource_type, "GET")
    }

    pub fn should_block_with_method(
        &self,
        request_url: &str,
        source_url: &str,
        resource_type: &str,
        method: &str,
    ) -> bool {
        if !self.enabled || resource_type == "main_frame" {
            return false;
        }

        let lower = request_url.trim().to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return false;
        }

        if let Some(source_host) = extract_host(source_url)
            && self.is_allowlisted(&source_host)
        {
            return false;
        }

        let Ok(req) = Request::new(request_url, source_url, resource_type, method) else {
            return false;
        };
        self.engine.check_network_request(&req).should_block()
    }
}

pub fn extract_host(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url).ok()?;
    let host = parsed.host_str()?;
    let normalized = normalize_host(host);
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Removes common tracking query parameters (`utm_*`, `fbclid`, `gclid`, etc.)
/// from `raw_url`. Returns `Some(cleaned)` only when at least one parameter was
/// removed, preserving all other parameters and URL fragments.
pub fn strip_tracking_params(raw_url: &str) -> Option<String> {
    let mut parsed = Url::parse(raw_url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }

    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.is_empty() {
        return None;
    }

    let mut kept = Vec::with_capacity(pairs.len());
    let mut removed_any = false;
    for (k, v) in pairs {
        if is_tracking_param(&k) {
            removed_any = true;
        } else {
            kept.push((k, v));
        }
    }

    if !removed_any {
        return None;
    }

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut serializer = parsed.query_pairs_mut();
        serializer.clear();
        for (k, v) in kept {
            serializer.append_pair(&k, &v);
        }
    }

    Some(parsed.into())
}

/// Manually downloads official EasyList and EasyPrivacy filter lists into `dest_dir`.
///
/// Only called on explicit user request (`--update-filters`); performs no background
/// or third-party requests beyond the two official EasyList URLs.
pub fn update_filter_lists(dest_dir: &Path) -> Result<FilterUpdateReport, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create filter directory {}: {e}", dest_dir.display()))?;

    let easylist_path = dest_dir.join("easylist.txt");
    let easyprivacy_path = dest_dir.join("easyprivacy.txt");

    let easylist_bytes = download_to_file(EASYLIST_URL, &easylist_path)?;
    let easyprivacy_bytes = download_to_file(EASYPRIVACY_URL, &easyprivacy_path)?;

    Ok(FilterUpdateReport {
        easylist_path,
        easylist_bytes,
        easyprivacy_path,
        easyprivacy_bytes,
    })
}

fn download_to_file(url: &str, dest: &Path) -> Result<u64, String> {
    let tmp = dest.with_extension("txt.tmp");
    let status = Command::new("curl.exe")
        .args(["-fsSL", "--retry", "3", url, "-o"])
        .arg(&tmp)
        .status()
        .map_err(|e| format!("Failed to invoke curl.exe for {url}: {e}"))?;

    if !status.success() {
        let _ = fs::remove_file(&tmp);
        return Err(format!("curl.exe exited with {status} downloading {url}"));
    }

    let meta = fs::metadata(&tmp)
        .map_err(|e| format!("Failed to inspect downloaded file {}: {e}", tmp.display()))?;
    if meta.len() == 0 {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Downloaded empty filter list from {url}"));
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| {
        format!(
            "Failed to move {} to {}: {e}",
            tmp.display(),
            dest.display()
        )
    })?;

    Ok(meta.len())
}

fn normalize_host(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn is_tracking_param(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.starts_with("utm_") || EXACT_TRACKING_PARAMS.contains(&lower.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_ad_and_tracker_requests_with_bundled_lists() {
        let engine = AdblockEngine::from_bundled_and_override(None);

        assert!(engine.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://www.theguardian.com/international",
            "script",
        ));
        assert!(engine.should_block(
            "https://www.google-analytics.com/analytics.js",
            "https://example.org/article",
            "script",
        ));
        assert!(!engine.should_block(
            "https://en.wikipedia.org/static/images/icons/wikipedia.png",
            "https://en.wikipedia.org/wiki/Rust",
            "image",
        ));
    }

    #[test]
    fn never_blocks_main_frame_or_internal_schemes() {
        let engine = AdblockEngine::from_filter_lists(&["||doubleclick.net^"]);
        assert!(!engine.should_block(
            "https://doubleclick.net/",
            "https://doubleclick.net/",
            "main_frame",
        ));
        assert!(!engine.should_block(
            "data:text/html,<h1>Oxyn</h1>",
            "https://example.com/",
            "script",
        ));
    }

    #[test]
    fn per_site_allowlist_and_global_toggle_work() {
        let mut engine = AdblockEngine::from_filter_lists(&["||ads.example.net^"]);
        assert!(engine.should_block(
            "https://ads.example.net/banner.js",
            "https://news.example.org/story",
            "script",
        ));

        assert!(engine.toggle_allowlist("news.example.org"));
        assert!(engine.is_allowlisted("NEWS.EXAMPLE.ORG"));
        assert!(!engine.should_block(
            "https://ads.example.net/banner.js",
            "https://news.example.org/story",
            "script",
        ));

        // Other sites remain blocked.
        assert!(engine.should_block(
            "https://ads.example.net/banner.js",
            "https://other.example.org/story",
            "script",
        ));

        assert!(!engine.toggle_allowlist("news.example.org"));
        assert!(engine.should_block(
            "https://ads.example.net/banner.js",
            "https://news.example.org/story",
            "script",
        ));

        engine.set_enabled(false);
        assert!(!engine.should_block(
            "https://ads.example.net/banner.js",
            "https://other.example.org/story",
            "script",
        ));
    }

    #[test]
    fn strips_tracking_params_and_preserves_legitimate_query_and_fragment() {
        assert_eq!(
            strip_tracking_params(
                "https://example.com/post?utm_source=newsletter&id=42&fbclid=abc123&gclid=xyz#section"
            )
            .as_deref(),
            Some("https://example.com/post?id=42#section")
        );
        assert_eq!(
            strip_tracking_params("https://example.com/post?utm_medium=social").as_deref(),
            Some("https://example.com/post")
        );
        assert_eq!(
            strip_tracking_params("https://example.com/post?id=42&lang=en"),
            None
        );
        assert_eq!(strip_tracking_params("data:text/html,hi"), None);
    }
}
