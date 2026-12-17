//! Ad and tracker blocking subsystem for Oxyn.
//!
//! Wraps Brave's `adblock` (`adblock-rust`) engine with bundled EasyList and
//! EasyPrivacy filter lists, per-site allowlisting, URL tracking-parameter
//! stripping, and manual (user-triggered) filter list updates.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::Instant,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineLoadStats {
    pub elapsed_ms: u128,
    pub from_cache: bool,
}

const CACHE_FORMAT_VERSION: &str = "oxyn-adblock-v1";

/// Common generic ad class names queried against the engine's generic cosmetic rules
/// when `$generichide` is not active on a page.
const COMMON_GENERIC_AD_CLASSES: &[&str] = &[
    "ad",
    "ads",
    "ad-banner",
    "ad-box",
    "ad-container",
    "ad-slot",
    "ad-wrapper",
    "adsbox",
    "advert",
    "advertisement",
    "banner-ad",
    "google-ad",
    "adsbygoogle",
    "dfp-ad",
    "sponsored",
    "sponsored-content",
    "taboola",
    "outbrain",
];

const COMMON_GENERIC_AD_IDS: &[&str] = &[
    "ad",
    "ads",
    "ad-banner",
    "ad-container",
    "ad-slot",
    "ad-wrapper",
    "google_ads_iframe",
    "top-ad",
    "sidebar-ad",
];

#[derive(Debug, Clone)]
pub struct FilterUpdateReport {
    pub easylist_path: PathBuf,
    pub easylist_bytes: u64,
    pub easyprivacy_path: PathBuf,
    pub easyprivacy_bytes: u64,
}

const COSMETIC_CSS_CACHE_CAP: usize = 256;

pub struct AdblockEngine {
    engine: Engine,
    enabled: bool,
    allowlist: HashSet<String>,
    cosmetic_cache: Mutex<HashMap<String, Option<String>>>,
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
            cosmetic_cache: Mutex::new(HashMap::new()),
        }
    }

    /// Loads user-updated filter lists from `override_dir` when present and non-empty,
    /// falling back per file to the locally bundled EasyList and EasyPrivacy lists.
    pub fn from_bundled_and_override(override_dir: Option<&Path>) -> Self {
        let (engine, _) = Self::from_bundled_and_override_cached(override_dir, None);
        engine
    }

    /// Loads the compiled engine from disk cache in `cache_dir` when the filter-list
    /// fingerprint matches, rebuilding and persisting the serialized `.dat` cache only
    /// when the filter lists change.
    pub fn from_bundled_and_override_cached(
        override_dir: Option<&Path>,
        cache_dir: Option<&Path>,
    ) -> (Self, EngineLoadStats) {
        let start = Instant::now();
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

        let fingerprint = compute_filter_fingerprint(&[easylist, easyprivacy]);
        if let Some(dir) = cache_dir {
            let dat_path = dir.join("engine-cache.dat");
            let meta_path = dir.join("engine-cache.meta");
            if let Ok(saved_fp) = fs::read_to_string(&meta_path)
                && saved_fp.trim() == fingerprint
                && let Ok(bytes) = fs::read(&dat_path)
            {
                let mut engine = Engine::default();
                if engine.deserialize(&bytes).is_ok() {
                    return (
                        Self {
                            engine,
                            enabled: true,
                            allowlist: HashSet::new(),
                            cosmetic_cache: Mutex::new(HashMap::new()),
                        },
                        EngineLoadStats {
                            elapsed_ms: start.elapsed().as_millis(),
                            from_cache: true,
                        },
                    );
                }
            }
        }

        let built = Self::from_filter_lists(&[easylist, easyprivacy]);
        if let Some(dir) = cache_dir {
            let _ = fs::create_dir_all(dir);
            let dat_path = dir.join("engine-cache.dat");
            let meta_path = dir.join("engine-cache.meta");
            let dat_tmp = dir.join("engine-cache.dat.tmp");
            let meta_tmp = dir.join("engine-cache.meta.tmp");
            let serialized = built.engine.serialize();
            if fs::write(&dat_tmp, &serialized).is_ok()
                && fs::write(&meta_tmp, &fingerprint).is_ok()
            {
                let _ = fs::remove_file(&dat_path);
                let _ = fs::remove_file(&meta_path);
                let _ = fs::rename(&dat_tmp, &dat_path);
                let _ = fs::rename(&meta_tmp, &meta_path);
            }
        }

        (
            built,
            EngineLoadStats {
                elapsed_ms: start.elapsed().as_millis(),
                from_cache: false,
            },
        )
    }

    /// Returns a CSS stylesheet implementing element-hiding cosmetic rules for `page_url`,
    /// or `None` when ad blocking is disabled, the URL is non-HTTP(S), or the site is allowlisted.
    pub fn cosmetic_css_for_url(&self, page_url: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let lower = page_url.trim().to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return None;
        }
        let host = extract_host(page_url);
        if let Some(ref h) = host
            && self.is_allowlisted(h)
        {
            return None;
        }
        // adblock-rust's `url_cosmetic_resources` only consults the request
        // hostname (+ generic-hide flag), so the computed stylesheet depends on
        // the host alone; keying the cache by hostname maximizes hits while
        // staying correct for path/query variations of the same host.
        let cache_key = host.clone().unwrap_or_default();
        if !cache_key.is_empty()
            && let Ok(cache) = self.cosmetic_cache.lock()
            && let Some(cached) = cache.get(&cache_key)
        {
            return cached.clone();
        }

        let resources = self.engine.url_cosmetic_resources(page_url);
        let mut selectors: HashSet<String> = resources.hide_selectors;

        if !resources.generichide {
            let generic = self.engine.hidden_class_id_selectors(
                COMMON_GENERIC_AD_CLASSES,
                COMMON_GENERIC_AD_IDS,
                &resources.exceptions,
            );
            for sel in generic {
                selectors.insert(sel);
            }
        }

        let result = if selectors.is_empty() {
            None
        } else {
            let mut sorted: Vec<String> = selectors
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect();
            sorted.sort();
            if sorted.is_empty() {
                None
            } else {
                let mut css = String::new();
                for chunk in sorted.chunks(128) {
                    css.push_str(&chunk.join(","));
                    css.push_str("{display:none !important;}\n");
                }
                Some(css)
            }
        };

        if !cache_key.is_empty()
            && let Ok(mut cache) = self.cosmetic_cache.lock()
        {
            if cache.len() >= COSMETIC_CSS_CACHE_CAP {
                cache.clear();
            }
            cache.insert(cache_key, result.clone());
        }
        result
    }

    pub fn cosmetic_cache_len(&self) -> usize {
        self.cosmetic_cache.lock().map(|c| c.len()).unwrap_or(0)
    }

    fn clear_cosmetic_cache(&self) {
        if let Ok(mut cache) = self.cosmetic_cache.lock() {
            cache.clear();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.clear_cosmetic_cache();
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
        self.clear_cosmetic_cache();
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
        let now_allowed = if self.allowlist.remove(&normalized) {
            false
        } else {
            self.allowlist.insert(normalized);
            true
        };
        self.clear_cosmetic_cache();
        now_allowed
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

    let raw_query = parsed.query()?.to_string();
    if raw_query.is_empty() {
        return None;
    }

    // Filter the raw `&`-separated pairs without re-encoding unrelated values.
    // Re-encoding through `query_pairs_mut()` would turn `+` into `%20`, alter
    // duplicate/empty-value params, and break signed CDN URLs.
    let mut kept: Vec<&str> = Vec::new();
    let mut removed_any = false;
    for pair in raw_query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let raw_key = pair.split_once('=').map(|(k, _)| k).unwrap_or(pair);
        let decoded_key = decode_query_component(raw_key);
        if is_tracking_param(&decoded_key) {
            removed_any = true;
        } else {
            kept.push(pair);
        }
    }

    if !removed_any {
        return None;
    }

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        parsed.set_query(Some(&kept.join("&")));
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
    // Official lists are a few MB. A hostile DNS/TLS path should not be able to fill
    // the disk with a multi-gigabyte "filter list".
    const MAX_FILTER_BYTES: u64 = 64 * 1024 * 1024;
    if meta.len() > MAX_FILTER_BYTES {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Refusing oversized filter list from {url}: {} bytes (limit {MAX_FILTER_BYTES})",
            meta.len()
        ));
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Failed to move {} to {}: {e}",
            tmp.display(),
            dest.display()
        ));
    }

    Ok(meta.len())
}

fn normalize_host(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn compute_filter_fingerprint(lists: &[&str]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut total_len: usize = 0;
    for list in lists {
        total_len += list.len();
        for &b in list.as_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{CACHE_FORMAT_VERSION}:{total_len}:{hash:016x}")
}

fn is_tracking_param(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.starts_with("utm_") || EXACT_TRACKING_PARAMS.contains(&lower.as_str())
}

fn decode_query_component(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = |b: u8| match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                };
                if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
                out.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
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
        // Unrelated params keep their raw encoding (plus signs, duplicate keys, empty values).
        assert_eq!(
            strip_tracking_params(
                "https://example.com/s?q=a+b&tag=x&tag=y&empty=&utm_source=mail&sig=ab%2Bcd"
            )
            .as_deref(),
            Some("https://example.com/s?q=a+b&tag=x&tag=y&empty=&sig=ab%2Bcd")
        );
        assert_eq!(strip_tracking_params("data:text/html,hi"), None);
    }

    #[test]
    fn tracking_stripper_survives_seeded_mutations() {
        let seed = "https://example.com/post?utm_source=newsletter&id=42&fbclid=abc#section";
        for (i, mutant) in oxyn_fuzz::mutate(seed, 0x5EED_0002, 512).into_iter().enumerate() {
            // Must not panic on any mangled input.
            let _ = strip_tracking_params(&mutant);
            let _ = i;
        }
    }

    #[test]
    fn serializes_and_deserializes_cached_engine_and_rebuilds_on_change() {
        let tmp = std::env::temp_dir().join(format!(
            "oxyn-adblock-cache-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("easylist.txt"), "||ads.example.net^\n##.ad-banner\n").unwrap();
        fs::write(tmp.join("easyprivacy.txt"), "||tracker.example.net^\n").unwrap();

        let (eng1, stats1) =
            AdblockEngine::from_bundled_and_override_cached(Some(&tmp), Some(&tmp));
        assert!(!stats1.from_cache);
        assert!(eng1.should_block(
            "https://ads.example.net/a.js",
            "https://news.example.org/",
            "script"
        ));

        let (eng2, stats2) =
            AdblockEngine::from_bundled_and_override_cached(Some(&tmp), Some(&tmp));
        assert!(stats2.from_cache);
        assert!(eng2.should_block(
            "https://ads.example.net/a.js",
            "https://news.example.org/",
            "script"
        ));

        // Changing a filter list must invalidate the cache and rebuild.
        fs::write(
            tmp.join("easylist.txt"),
            "||ads.example.net^\n||newads.example.net^\n",
        )
        .unwrap();
        let (eng3, stats3) =
            AdblockEngine::from_bundled_and_override_cached(Some(&tmp), Some(&tmp));
        assert!(!stats3.from_cache);
        assert!(eng3.should_block(
            "https://newads.example.net/b.js",
            "https://news.example.org/",
            "script"
        ));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cosmetic_filtering_hides_ad_selectors_and_respects_allowlist() {
        let mut engine = AdblockEngine::from_filter_lists(&[
            "##.ad-banner",
            "news.example.org##.promo-slot:has(.sponsor-tag)",
            "news.example.org###hero-ad",
        ]);

        let css = engine
            .cosmetic_css_for_url("https://news.example.org/article")
            .expect("expected cosmetic CSS");
        assert!(css.contains(".ad-banner"));
        assert!(css.contains(".promo-slot:has(.sponsor-tag)"));
        assert!(css.contains("#hero-ad"));
        assert!(css.contains("display:none !important"));

        // Per-site allowlist disables cosmetic filtering for that site only.
        engine.toggle_allowlist("news.example.org");
        assert!(engine
            .cosmetic_css_for_url("https://news.example.org/article")
            .is_none());
        assert!(engine
            .cosmetic_css_for_url("https://other.example.org/")
            .is_some());

        // Global toggle disables cosmetic filtering everywhere.
        engine.set_enabled(false);
        assert!(engine
            .cosmetic_css_for_url("https://other.example.org/")
            .is_none());
    }

    #[test]
    fn bundled_engine_cached_startup_metrics() {
        let tmp = std::env::temp_dir().join(format!(
            "oxyn-adblock-bundled-bench-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);

        let (_, cold) = AdblockEngine::from_bundled_and_override_cached(None, Some(&tmp));
        assert!(!cold.from_cache);

        let (warm_engine, warm) = AdblockEngine::from_bundled_and_override_cached(None, Some(&tmp));
        assert!(warm.from_cache);
        assert!(warm_engine.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://www.theguardian.com/international",
            "script",
        ));

        println!(
            "adblock_startup_ms: cold_compile={}ms warm_cached={}ms",
            cold.elapsed_ms, warm.elapsed_ms
        );
        #[cfg(not(debug_assertions))]
        assert!(
            warm.elapsed_ms < 100,
            "expected cached adblock startup < 100 ms in release, got {} ms",
            warm.elapsed_ms
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cosmetic_css_cache_hits_and_invalidates_on_allowlist_change() {
        let mut engine = AdblockEngine::from_filter_lists(&[
            "example.com##.promo-banner",
            "other.test##.other-only",
        ]);
        assert_eq!(engine.cosmetic_cache_len(), 0);
        let first = engine.cosmetic_css_for_url("https://example.com/article");
        assert!(first.as_deref().is_some_and(|c| c.contains(".promo-banner")));
        assert_eq!(engine.cosmetic_cache_len(), 1);
        // Same host hits the cache (adblock-rust scopes cosmetic rules by host).
        let again = engine.cosmetic_css_for_url("https://example.com/other");
        assert_eq!(first, again);
        assert_eq!(engine.cosmetic_cache_len(), 1);
        // A different host has its own rules and cache entry.
        let second = engine.cosmetic_css_for_url("https://other.test/x");
        assert!(second.as_deref().is_some_and(|c| c.contains(".other-only")));
        assert_eq!(engine.cosmetic_cache_len(), 2);

        engine.toggle_allowlist("example.com");
        assert_eq!(engine.cosmetic_cache_len(), 0);
        assert!(engine.cosmetic_css_for_url("https://example.com/article").is_none());
    }
}
