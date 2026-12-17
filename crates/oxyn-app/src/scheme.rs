use std::{cell::Cell, sync::Arc};

use cef::*;
#[cfg(test)]
use oxyn_core::downloads::DownloadStatus;
use oxyn_core::history::HistoryRange;

use crate::{tabs, update};

const OXYN_CSP: &str = "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'self' vela:";
const OXYN_SPA_CSP: &str = "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self' vela:; font-src 'self'";
const UI_INDEX_HTML: &str = include_str!("../../../ui/dist/index.html");
const UI_APP_JS: &str = include_str!("../../../ui/dist/assets/app.js");
const UI_INDEX_CSS: &str = include_str!("../../../ui/dist/assets/index.css");
const UI_FAVICON_SVG: &str = include_str!("../../../branding/icons/favicon.svg");
const THIRD_PARTY_NOTICES: &str = include_str!("../../../THIRD_PARTY_NOTICES.md");
pub const BUNDLED_CHROMIUM_RELEASE_DATE: &str = "2026-12-01";
pub const DEFAULT_CHROMIUM_STALE_DAYS: u64 = 90;

pub fn chromium_age_days() -> Option<u64> {
    let parts: Vec<i64> = BUNDLED_CHROMIUM_RELEASE_DATE
        .split('-')
        .filter_map(|p| p.parse::<i64>().ok())
        .collect();
    if parts.len() != 3 {
        return None;
    }
    let rel_days = days_from_civil(parts[0], parts[1], parts[2]);
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let now_days = now_secs / 86_400;
    Some((now_days - rel_days).max(0) as u64)
}

pub fn chromium_stale_warning_for_days(days: u64, threshold: u64) -> Option<String> {
    if days > threshold {
        Some(format!(
            "Security warning: bundled Chromium is {days} days old (>{threshold}d). Update CEF."
        ))
    } else {
        None
    }
}

pub fn chromium_stale_warning() -> Option<String> {
    if std::env::var("OXYN_FORCE_STALE_BANNER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        let days = chromium_age_days().unwrap_or(DEFAULT_CHROMIUM_STALE_DAYS + 1);
        return Some(format!(
            "Security warning: bundled Chromium is {days} days old (>{DEFAULT_CHROMIUM_STALE_DAYS}d). Update CEF."
        ));
    }
    chromium_age_days()
        .and_then(|days| chromium_stale_warning_for_days(days, DEFAULT_CHROMIUM_STALE_DAYS))
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn register_oxyn_scheme(registrar: Option<&mut SchemeRegistrar>) {
    let Some(reg) = registrar else {
        return;
    };
    let scheme = CefString::from("vela");
    let options = (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_STANDARD as i32)
        | (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_SECURE as i32)
        | (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_CORS_ENABLED as i32)
        | (sys::cef_scheme_options_t::CEF_SCHEME_OPTION_FETCH_ENABLED as i32);
    reg.add_custom_scheme(Some(&scheme), options as ::std::os::raw::c_int);
}

pub fn register_oxyn_scheme_factory() {
    let scheme = CefString::from("vela");
    let mut factory = OxynSchemeHandlerFactory::new();
    register_scheme_handler_factory(Some(&scheme), None, Some(&mut factory));
}

pub fn is_internal_oxyn_url(url: &str) -> bool {
    url.trim_start().to_ascii_lowercase().starts_with("vela://")
}

/// Pure gate for the scheme factory: decides whether an `vela://` resource may be served.
///
/// * A non-empty referrer must itself be an `vela://` page, so web content cannot
///   embed/fetch internal pages (defence in depth with `on_before_browse`).
/// * Sub-frames may only load `vela://api/` (used by internal pages), never page HTML.
fn may_serve_oxyn(referrer: &str, is_main_frame: bool, url: &str) -> bool {
    let has_vela_referrer = !referrer.is_empty() && is_internal_oxyn_url(referrer);
    if !referrer.is_empty() && !has_vela_referrer {
        return false;
    }
    if is_main_frame {
        // Typed/bookmarked navigation to an internal page has no referrer.
        return true;
    }
    // Sub-resource/sub-frame requests without a vela:// referrer come from a
    // no-referrer web page and must never reach the privileged API.
    if !has_vela_referrer {
        return false;
    }
    url.to_ascii_lowercase().starts_with("vela://api/")
}

/// Internal pages are short. Reject absurd URLs before parsing query parameters.
const MAX_INTERNAL_URL_LEN: usize = 8192;
/// Mutating `vela://api/` calls may carry a bookmark import; cap it at 4 MiB.
const MAX_API_POST_BYTES: usize = 4 * 1024 * 1024;

wrap_scheme_handler_factory! {
    struct OxynSchemeHandlerFactory;

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let scheme = scheme_name.map(|s| s.to_string()).unwrap_or_default();
            if !scheme.eq_ignore_ascii_case("vela") {
                return None;
            }
            let req = request?;
            let url = CefString::from(&req.url()).to_string();
            let referrer = CefString::from(&req.referrer_url()).to_string();
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(false);

            // Prevent external web pages from embedding or fetching vela:// resources.
            if !may_serve_oxyn(&referrer, is_main, &url) {
                return None;
            }

            let method = CefString::from(&req.method()).to_string();
            let is_options = method.eq_ignore_ascii_case("OPTIONS");
            let is_post = method.eq_ignore_ascii_case("POST");
            let is_api = url.to_ascii_lowercase().starts_with("vela://api/");
            let is_spa_asset = is_spa_route(&url);
            let (status, mime, body) = if is_options && is_api {
                (204, "text/plain", String::new())
            } else {
                let body_bytes = if is_post {
                    read_post_bytes(req)
                } else {
                    Vec::new()
                };
                route_oxyn_request(&url, is_post, &body_bytes)
            };
            // Never emit a wildcard CORS origin for the privileged API: only the
            // exact vela:// origin of the referencing internal page is allowed.
            let allow_origin = if is_api {
                oxyn_origin_from_referrer(&referrer)
            } else {
                String::new()
            };
            Some(OxynResourceHandler::new(
                status,
                mime.to_string(),
                allow_origin,
                is_spa_asset,
                is_api,
                Arc::new(body.into_bytes()),
                Cell::new(0),
            ))
        }
    }
}

fn read_post_bytes(req: &mut Request) -> Vec<u8> {
    let Some(post) = req.post_data() else {
        return Vec::new();
    };
    let mut elements: Vec<Option<PostDataElement>> = Vec::new();
    post.elements(Some(&mut elements));
    let mut out = Vec::new();
    for el in elements.into_iter().flatten() {
        let count = el.bytes_count();
        if count > 0 && count <= 4 * 1024 * 1024 {
            let mut buf = vec![0u8; count];
            let read = el.bytes(count, buf.as_mut_ptr());
            buf.truncate(read);
            out.extend_from_slice(&buf);
        }
    }
    out
}

fn oxyn_origin_from_referrer(referrer: &str) -> String {
    let trimmed = referrer.trim();
    if let Some(rest) = trimmed
        .strip_prefix("vela://")
        .or_else(|| trimmed.strip_prefix("VELA://"))
    {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if !host.is_empty() {
            return format!("vela://{host}");
        }
    }
    String::new()
}

wrap_resource_handler! {
    struct OxynResourceHandler {
        status: i32,
        mime: String,
        allow_origin: String,
        strict_csp: bool,
        no_store: bool,
        body: Arc<Vec<u8>>,
        offset: Cell<usize>,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut Callback>,
        ) -> ::std::os::raw::c_int {
            if let Some(h) = handle_request {
                *h = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            if let Some(resp) = response {
                resp.set_status(self.status);
                let mime = CefString::from(self.mime.as_str());
                resp.set_mime_type(Some(&mime));
                let csp_name = CefString::from("Content-Security-Policy");
                let csp_val = CefString::from(if self.strict_csp { OXYN_SPA_CSP } else { OXYN_CSP });
                resp.set_header_by_name(Some(&csp_name), Some(&csp_val), 1);
                let nosniff_name = CefString::from("X-Content-Type-Options");
                let nosniff_val = CefString::from("nosniff");
                resp.set_header_by_name(Some(&nosniff_name), Some(&nosniff_val), 1);
                if self.no_store {
                    let cc_name = CefString::from("Cache-Control");
                    let cc_val = CefString::from("no-store");
                    resp.set_header_by_name(Some(&cc_name), Some(&cc_val), 1);
                }
                if !self.allow_origin.is_empty() {
                    let acao_name = CefString::from("Access-Control-Allow-Origin");
                    let acao_val = CefString::from(self.allow_origin.as_str());
                    resp.set_header_by_name(Some(&acao_name), Some(&acao_val), 1);
                    let vary_name = CefString::from("Vary");
                    let vary_val = CefString::from("Origin");
                    resp.set_header_by_name(Some(&vary_name), Some(&vary_val), 1);
                    let acam_name = CefString::from("Access-Control-Allow-Methods");
                    let acam_val = CefString::from("POST, GET, OPTIONS");
                    resp.set_header_by_name(Some(&acam_name), Some(&acam_val), 1);
                }
            }
            if let Some(len) = response_length {
                *len = self.body.len() as i64;
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: ::std::os::raw::c_int,
            bytes_read: Option<&mut ::std::os::raw::c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> ::std::os::raw::c_int {
            let cur = self.offset.get();
            if cur >= self.body.len() || bytes_to_read <= 0 || data_out.is_null() {
                if let Some(br) = bytes_read {
                    *br = 0;
                }
                return 0;
            }
            let avail = self.body.len() - cur;
            let to_copy = avail.min(bytes_to_read as usize);
            unsafe {
                std::ptr::copy_nonoverlapping(self.body.as_ptr().add(cur), data_out, to_copy);
            }
            self.offset.set(cur + to_copy);
            if let Some(br) = bytes_read {
                *br = to_copy as ::std::os::raw::c_int;
            }
            1
        }
    }
}

fn extract_oxyn_path(raw_url: &str) -> (&str, &str) {
    let trimmed = raw_url.trim();
    let without_scheme = trimmed
        .strip_prefix("vela://")
        .or_else(|| trimmed.strip_prefix("VELA://"))
        .unwrap_or("");
    let (path_raw, query_raw) = without_scheme
        .split_once('?')
        .map(|(p, q)| (p, q.split('#').next().unwrap_or("")))
        .unwrap_or((without_scheme.split('#').next().unwrap_or(""), ""));
    (path_raw.trim_end_matches('/'), query_raw)
}

fn is_spa_page_path(path: &str) -> bool {
    matches!(
        path,
        "" | "newtab"
            | "welcome"
            | "settings"
            | "bookmarks"
            | "history"
            | "downloads"
            | "agent"
            | "about"
            | "licenses"
            | "shortcuts"
            | "error"
            | "https-warning"
            | "crash"
            | "app"
            | "app/index.html"
    )
}

fn is_spa_route(raw_url: &str) -> bool {
    let (path, _) = extract_oxyn_path(raw_url);
    is_spa_page_path(path)
        || path == "assets/app.js"
        || path == "assets/index.css"
        || path == "favicon.svg"
        || path.ends_with("/assets/app.js")
        || path.ends_with("/assets/index.css")
        || path.ends_with("/favicon.svg")
}

fn is_read_only_api(path: &str) -> bool {
    matches!(
        path,
        "api/bootstrap"
            | "api/bookmarks"
            | "api/history"
            | "api/downloads"
            | "api/agent-log"
            | "api/about"
            | "api/licenses"
            | "api/chrome/profiles"
            | "api/permissions"
            | "api/passwords"
    )
}

fn route_oxyn_request(
    raw_url: &str,
    is_post: bool,
    post_body: &[u8],
) -> (i32, &'static str, String) {
    if raw_url.len() > MAX_INTERNAL_URL_LEN {
        return (
            414,
            "application/json",
            "{\"ok\":false,\"error\":\"uri too long\"}".to_string(),
        );
    }
    let (path, query_raw) = extract_oxyn_path(raw_url);

    // Every state-changing route lives under `vela://api/`.
    // Mutating routes require POST; read-only GET routes are allowed for internal vela:// pages.
    if path.starts_with("api/") {
        if !is_post && !is_read_only_api(path) {
            return (
                405,
                "application/json",
                "{\"ok\":false,\"error\":\"method not allowed; use POST\"}".to_string(),
            );
        }
        if post_body.len() > MAX_API_POST_BYTES {
            return (
                413,
                "application/json",
                "{\"ok\":false,\"error\":\"payload too large\"}".to_string(),
            );
        }
    }

    let snap = tabs::shared_ui_snapshot();
    let is_dark = snap.is_dark;

    if path == "assets/app.js" || path.ends_with("/assets/app.js") {
        return (200, "application/javascript", UI_APP_JS.to_string());
    }
    if path == "assets/index.css" || path.ends_with("/assets/index.css") {
        return (200, "text/css", UI_INDEX_CSS.to_string());
    }
    if path == "favicon.svg" || path.ends_with("/favicon.svg") {
        return (200, "image/svg+xml", UI_FAVICON_SVG.to_string());
    }
    if is_spa_page_path(path) {
        return (200, "text/html", UI_INDEX_HTML.to_string());
    }

    match path {
        "api/bootstrap" => {
            let json = serde_json::json!({
                "is_dark": snap.is_dark,
                "theme_mode": snap.theme_mode,
                "sandbox_active": snap.sandbox_active,
                "agent_on": snap.agent_on,
                "agent_port": snap.agent_port,
                "agent_task_paused": snap.agent_task_paused,
                "agent_allowed_domains": snap.agent_allowed_domains,
                "safe_mode": snap.safe_mode,
                "locale": snap.locale,
                "search_engine": snap.search_engine,
                "adblock_enabled": snap.adblock_enabled,
                "allowlist": snap.allowlist,
                "https_first": snap.https_first,
                "block_third_party_cookies": snap.block_third_party_cookies,
                "clear_on_exit": snap.clear_on_exit,
                "history_enabled": snap.history_enabled,
                "sleep_timeout_secs": snap.sleep_timeout_secs,
                "memory_pressure_sleep_pct": snap.memory_pressure_sleep_pct,
                "total_blocked_session": snap.total_blocked_session,
                "data_dir": snap.data_dir,
                "default_browser_registered": snap.default_browser_registered,
                "default_browser_active": snap.default_browser_active,
                "auto_update_notify": snap.auto_update_notify,
                "doh_provider": snap.doh_provider,
                "proxy_mode": snap.proxy_mode,
                "proxy_server": snap.proxy_server,
                "password_manager_enabled": snap.password_manager_enabled,
            });
            (200, "application/json", json.to_string())
        }
        "api/bookmarks" => {
            let items: Vec<serde_json::Value> = if tabs::is_private_window() {
                Vec::new()
            } else {
                tabs::bookmarks_snapshot()
                    .into_iter()
                    .map(|b| {
                        serde_json::json!({
                            "id": b.id,
                            "title": b.title,
                            "url": b.url,
                            "folder": b.folder,
                        })
                    })
                    .collect()
            };
            (200, "application/json", serde_json::json!({ "items": items }).to_string())
        }
        "api/history" => {
            let q = query_param(query_raw, "q").unwrap_or_default();
            let (enabled, entries) = if tabs::is_private_window() {
                (false, Vec::new())
            } else {
                tabs::history_snapshot(&q)
            };
            let items: Vec<serde_json::Value> = entries
                .into_iter()
                .map(|h| {
                    serde_json::json!({
                        "title": h.title,
                        "url": h.url,
                        "visited_at": h.visited_at_unix,
                    })
                })
                .collect();
            (
                200,
                "application/json",
                serde_json::json!({ "enabled": enabled, "items": items }).to_string(),
            )
        }
        "api/downloads" => {
            let items: Vec<serde_json::Value> = tabs::downloads_snapshot()
                .into_iter()
                .map(|d| {
                    serde_json::json!({
                        "id": d.id,
                        "url": d.url,
                        "file_name": d.file_name,
                        "full_path": d.full_path,
                        "received_bytes": d.received_bytes,
                        "total_bytes": d.total_bytes,
                        "status": format!("{:?}", d.status),
                    })
                })
                .collect();
            (200, "application/json", serde_json::json!({ "items": items }).to_string())
        }
        "api/agent-log" => {
            let entries = if tabs::is_private_window() {
                Vec::new()
            } else {
                tabs::recent_audit_entries(50)
            };
            (200, "application/json", serde_json::json!({ "entries": entries }).to_string())
        }
        "api/about" => {
            let cef_ver = format!(
                "{}.{}.{}",
                cef::sys::CEF_VERSION_MAJOR,
                cef::sys::CEF_VERSION_MINOR,
                cef::sys::CEF_VERSION_PATCH
            );
            let chrome_ver = format!(
                "{}.{}.{}.{}",
                cef::sys::CHROME_VERSION_MAJOR,
                cef::sys::CHROME_VERSION_MINOR,
                cef::sys::CHROME_VERSION_BUILD,
                cef::sys::CHROME_VERSION_PATCH
            );
            let json = serde_json::json!({
                "oxyn_version": env!("CARGO_PKG_VERSION"),
                "cef_version": cef_ver,
                "chromium_version": chrome_ver,
                "chromium_release_date": BUNDLED_CHROMIUM_RELEASE_DATE,
                "chromium_age_days": chromium_age_days(),
                "stale_days_threshold": DEFAULT_CHROMIUM_STALE_DAYS,
                "update_enabled": update::configured_repo().is_some(),
            });
            (200, "application/json", json.to_string())
        }
        "api/licenses" => (
            200,
            "application/json",
            serde_json::json!({ "notices": THIRD_PARTY_NOTICES }).to_string(),
        ),
        "api/chrome/profiles" => {
            let profiles = if tabs::is_private_window() {
                Vec::new()
            } else {
                tabs::chrome_profiles_snapshot()
            };
            (
                200,
                "application/json",
                serde_json::json!({ "profiles": profiles }).to_string(),
            )
        }
        "api/chrome/import" => {
            let profile = query_param(query_raw, "profile").unwrap_or_default();
            let bookmarks = query_param(query_raw, "bookmarks").as_deref() != Some("false");
            let google_signin = query_param(query_raw, "google_signin").as_deref() == Some("true");
            match tabs::import_from_chrome_profile(&profile, bookmarks, google_signin) {
                Ok(added) => (
                    200,
                    "application/json",
                    serde_json::json!({ "ok": true, "added": added }).to_string(),
                ),
                Err(err) => (
                    400,
                    "application/json",
                    serde_json::json!({ "ok": false, "error": err }).to_string(),
                ),
            }
        }
        "api/welcome/complete" => {
            let engine = query_param(query_raw, "engine");
            let loc = query_param(query_raw, "locale");
            let tmpl = engine.as_deref().and_then(search_engine_preset_template);
            tabs::complete_first_run(tmpl, loc.as_deref());
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        "api/settings/set" => {
            match (
                query_param(query_raw, "key"),
                query_param(query_raw, "value"),
            ) {
                (Some(k), Some(v)) if !k.is_empty() => match tabs::apply_setting_api(k, v) {
                    Ok(()) => (200, "application/json", "{\"ok\":true}".to_string()),
                    Err(err) => api_error(400, &err),
                },
                _ => api_error(400, "missing key or value"),
            }
        }
        "api/settings/reset" => match query_param(query_raw, "section") {
            Some(sec) if !sec.is_empty() => {
                tabs::reset_settings_section_api(sec);
                (200, "application/json", "{\"ok\":true}".to_string())
            }
            _ => api_error(400, "missing section"),
        },
        "api/agent/action" => match query_param(query_raw, "op") {
            Some(op) if !op.is_empty() => {
                tabs::agent_action_api(op);
                (200, "application/json", "{\"ok\":true}".to_string())
            }
            _ => api_error(400, "missing op"),
        },
        "api/default-browser/register" => {
            tabs::register_default_browser_api();
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        "api/default-browser/unregister" => {
            tabs::unregister_default_browser_api();
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        "api/https/bypass" => match query_param(query_raw, "host") {
            Some(host) if !host.is_empty() => {
                tabs::allow_http_for_session(&host);
                (200, "application/json", "{\"ok\":true}".to_string())
            }
            _ => api_error(400, "missing host"),
        },
        "api/privacy/clear" => {
            tabs::clear_browsing_data();
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        "api/permissions" => {
            let store = tabs::permissions_snapshot();
            let mut entries = Vec::new();
            for (origin, kinds) in store.entries {
                for (kind, decision) in kinds {
                    let kind_id = match kind {
                        oxyn_core::permissions::PermissionKind::Camera => "camera",
                        oxyn_core::permissions::PermissionKind::Microphone => "microphone",
                        oxyn_core::permissions::PermissionKind::Geolocation => "geolocation",
                        oxyn_core::permissions::PermissionKind::Notifications => "notifications",
                    };
                    let dec = match decision {
                        oxyn_core::permissions::PermissionDecision::Allow => "allow",
                        oxyn_core::permissions::PermissionDecision::Deny => "deny",
                    };
                    entries.push(serde_json::json!({
                        "origin": origin,
                        "kind": kind_id,
                        "decision": dec,
                    }));
                }
            }
            (200, "application/json", serde_json::json!({ "entries": entries }).to_string())
        }
        "api/permissions/revoke" | "api/permissions/remove" => {
            let origin = query_param(query_raw, "origin").unwrap_or_default();
            let kind = match query_param(query_raw, "kind").as_deref() {
                Some("camera") => Some(oxyn_core::permissions::PermissionKind::Camera),
                Some("microphone") => Some(oxyn_core::permissions::PermissionKind::Microphone),
                Some("geolocation") => Some(oxyn_core::permissions::PermissionKind::Geolocation),
                Some("notifications") => Some(oxyn_core::permissions::PermissionKind::Notifications),
                _ => None,
            };
            match (origin.is_empty(), kind) {
                (false, Some(k)) => {
                    tabs::remove_permission(&origin, k);
                    (200, "application/json", "{\"ok\":true}".to_string())
                }
                (true, _) => api_error(400, "missing origin"),
                (_, None) => api_error(400, "invalid kind"),
            }
        }
        "api/permissions/clear" => {
            tabs::clear_all_permissions();
            (200, "application/json", "{\"ok\":true}".to_string())
        }
        "api/passwords" => {
            let entries = tabs::passwords_list_api();
            (200, "application/json", serde_json::json!({ "entries": entries }).to_string())
        }
        "api/passwords/save" => {
            let parsed: serde_json::Value = serde_json::from_slice(post_body).unwrap_or_default();
            let origin = parsed.get("origin").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let username = parsed.get("username").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let password = parsed.get("password").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            match tabs::passwords_save_api(origin, username, password) {
                Ok(id) => (200, "application/json", serde_json::json!({ "ok": true, "id": id }).to_string()),
                Err(err) => (400, "application/json", serde_json::json!({ "ok": false, "error": err }).to_string()),
            }
        }
        "api/passwords/delete" => {
            let id = query_param(query_raw, "id").unwrap_or_default();
            if id.is_empty() {
                api_error(400, "missing id")
            } else {
                let ok = tabs::passwords_delete_api(id);
                (200, "application/json", serde_json::json!({ "ok": ok }).to_string())
            }
        }
        "api/passwords/reveal" => {
            let parsed: serde_json::Value = serde_json::from_slice(post_body).unwrap_or_default();
            let id = parsed.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            if id.is_empty() {
                return api_error(400, "missing id");
            }
            match tabs::passwords_reveal_api(id) {
                Ok(Some(pw)) => (200, "application/json", serde_json::json!({ "ok": true, "password": pw }).to_string()),
                Ok(None) => (404, "application/json", "{\"ok\":false,\"error\":\"not found\"}".to_string()),
                Err(err) => (500, "application/json", serde_json::json!({ "ok": false, "error": err }).to_string()),
            }
        }
        "api/passwords/import-csv" => {
            let csv = String::from_utf8_lossy(post_body).into_owned();
            match tabs::passwords_import_csv_api(csv) {
                Ok(imported) => (200, "application/json", serde_json::json!({ "ok": true, "imported": imported }).to_string()),
                Err(err) => (400, "application/json", serde_json::json!({ "ok": false, "error": err }).to_string()),
            }
        }
        "api/bookmarks/remove" => {
            match query_param(query_raw, "id").and_then(|v| v.parse::<u64>().ok()) {
                Some(id) => {
                    tabs::remove_bookmark_by_id(id);
                    (200, "application/json", "{\"ok\":true}".to_string())
                }
                None => api_error(400, "invalid id"),
            }
        }
        "api/bookmarks/import" => {
            let html = String::from_utf8_lossy(post_body);
            let added = tabs::import_bookmarks_html(&html);
            (200, "application/json", format!("{{\"ok\":true,\"added\":{added}}}"))
        }
        "api/history/clear" => {
            let range = match query_param(query_raw, "range").as_deref() {
                Some("1h") => HistoryRange::LastHour,
                Some("24h") => HistoryRange::Last24Hours,
                Some("7d") => HistoryRange::Last7Days,
                _ => HistoryRange::AllTime,
            };
            let removed = tabs::clear_history(range);
            (200, "application/json", format!("{{\"ok\":true,\"removed\":{removed}}}"))
        }
        "api/history/toggle" => match query_param(query_raw, "enabled").as_deref() {
            Some("true") => {
                tabs::set_history_enabled(true);
                (200, "application/json", "{\"ok\":true}".to_string())
            }
            Some("false") => {
                tabs::set_history_enabled(false);
                (200, "application/json", "{\"ok\":true}".to_string())
            }
            _ => api_error(400, "enabled must be true or false"),
        },
        "api/downloads/cancel" => {
            match query_param(query_raw, "id").and_then(|v| v.parse::<u32>().ok()) {
                Some(id) => {
                    tabs::cancel_download(id);
                    (200, "application/json", "{\"ok\":true}".to_string())
                }
                None => api_error(400, "invalid id"),
            }
        }
        "api/downloads/open" => {
            match query_param(query_raw, "id").and_then(|v| v.parse::<u32>().ok()) {
                Some(id) => {
                    tabs::open_download_file(id);
                    (200, "application/json", "{\"ok\":true}".to_string())
                }
                None => api_error(400, "invalid id"),
            }
        }
        "api/downloads/folder" => {
            match query_param(query_raw, "id").and_then(|v| v.parse::<u32>().ok()) {
                Some(id) => {
                    tabs::open_download_folder(id);
                    (200, "application/json", "{\"ok\":true}".to_string())
                }
                None => api_error(400, "invalid id"),
            }
        }
        "api/update/check" => {
            let started = update::start_check();
            (
                200,
                "application/json",
                format!("{{\"ok\":true,\"started\":{started}}}"),
            )
        }
        "api/update/status" => {
            (200, "application/json", update::status().to_string())
        }
        _ if path.starts_with("api/") => api_error(404, "unknown api route"),
        _ => (
            404,
            "text/html",
            render_placeholder_html(is_dark, "Not Found", "Unknown internal Vela page."),
        ),
    }
}

fn api_error(status: i32, message: &str) -> (i32, &'static str, String) {
    (
        status,
        "application/json",
        serde_json::json!({ "ok": false, "error": message }).to_string(),
    )
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k == key {
            return Some(percent_decode(v));
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Escapes a URL for an `href` and refuses anything that is not http(s).
/// Internal pages render stored URLs; a `javascript:`/`data:` value must never
/// become a clickable link inside the `vela://` origin.
#[cfg(test)]
fn safe_href(url: &str) -> String {
    let lower = url.trim_start().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        html_esc(url)
    } else {
        "#".to_string()
    }
}

fn base_css(is_dark: bool) -> String {
    crate::tokens::DesignTokens::for_dark(is_dark).to_css_document_base()
}

fn search_engine_preset_template(id: &str) -> Option<&'static str> {
    match id {
        "duckduckgo" => Some("https://duckduckgo.com/?q={query}"),
        "startpage" => Some("https://www.startpage.com/do/search?q={query}"),
        "brave" => Some("https://search.brave.com/search?q={query}"),
        "ecosia" => Some("https://www.ecosia.org/search?q={query}"),
        "kagi" => Some("https://kagi.com/search?q={query}"),
        "google" => Some("https://www.google.com/search?q={query}"),
        _ => None,
    }
}

#[cfg(test)]
fn render_welcome_html(is_dark: bool, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let en_sel = if locale_code != "id" { "selected" } else { "" };
    let id_sel = if locale_code == "id" { "selected" } else { "" };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{intro}</p>\
         <h2>{search_h}</h2>\
         <p>{search_note}</p>\
         <div id=\"engines\">\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"duckduckgo\"> <strong>DuckDuckGo</strong> — privacy-focused, no account</span></label>\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"startpage\"> <strong>Startpage</strong> — Google results without Google tracking</span></label>\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"brave\"> <strong>Brave Search</strong> — independent search index</span></label>\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"ecosia\"> <strong>Ecosia</strong> — ad revenue funds tree planting</span></label>\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"kagi\"> <strong>Kagi</strong> — ad-free paid search (requires account)</span></label>\
         <label class=\"row\"><span><input type=\"radio\" name=\"eng\" value=\"google\"> <strong>Google</strong> — standard Google Search</span></label>\
         </div>\
         <h2>{lang_h}</h2>\
         <p><select id=\"loc\"><option value=\"en\" {en_sel}>English</option><option value=\"id\" {id_sel}>Bahasa Indonesia</option></select></p>\
         <p><button id=\"save\">{btn}</button></p>\
         <script>\
         document.getElementById('save').addEventListener('click',()=>{{const sel=document.querySelector('input[name=\"eng\"]:checked');const eng=sel?sel.value:'duckduckgo';const loc=document.getElementById('loc').value;fetch('vela://api/welcome/complete?engine='+encodeURIComponent(eng)+'&locale='+encodeURIComponent(loc),{{method:'POST'}}).then(()=>{{location.href='vela://newtab';}});}});\
         </script></div></body></html>",
        title = html_esc(tr.welcome_title),
        css = base_css(is_dark),
        heading = html_esc(tr.welcome_heading),
        intro = html_esc(tr.welcome_intro),
        search_h = html_esc(tr.welcome_search_heading),
        search_note = html_esc(tr.welcome_search_note),
        lang_h = html_esc(tr.welcome_lang_heading),
        en_sel = en_sel,
        id_sel = id_sel,
        btn = html_esc(tr.welcome_continue),
    )
}

#[cfg(test)]
fn render_newtab_html(
    is_dark: bool,
    sandbox_active: bool,
    agent_on: bool,
    safe_mode: bool,
    locale_code: &str,
) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let sbx = if sandbox_active {
        tr.sandbox_active
    } else {
        tr.sandbox_off
    };
    let agent = if agent_on {
        tr.agent_on
    } else {
        tr.agent_off
    };
    let safe = if safe_mode {
        "<span class=\"pill\" style=\"color:#f85149\">SAFE MODE</span>"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>Oxyn</h1>\
         <p>{tagline}</p>\
         <p><span class=\"pill\">{sbx}</span><span class=\"pill\">{agent}</span>{safe}</p>\
         <p>{shortcuts}: <code>Ctrl+T</code>, <code>Ctrl+W</code>, <code>Ctrl+D</code>, <code>Ctrl+F</code>, <code>F6</code>, <code>Ctrl+Shift+K</code>.</p>\
         <p><a href=\"vela://bookmarks\">{bm}</a> · <a href=\"vela://history\">{hist}</a> · <a href=\"vela://downloads\">{dl}</a> · <a href=\"vela://settings\">{set}</a> · <a href=\"vela://about\">{about}</a></p>\
         </div></body></html>",
        title = html_esc(tr.newtab_title),
        css = base_css(is_dark),
        tagline = html_esc(tr.newtab_tagline),
        sbx = html_esc(sbx),
        agent = html_esc(agent),
        safe = safe,
        shortcuts = html_esc(tr.shortcuts_label),
        bm = html_esc(tr.nav_bookmarks),
        hist = html_esc(tr.nav_history),
        dl = html_esc(tr.nav_downloads),
        set = html_esc(tr.nav_settings),
        about = html_esc(tr.nav_about),
    )
}

#[cfg(test)]
fn render_bookmarks_html(is_dark: bool, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let items = tabs::bookmarks_snapshot();
    let mut rows = String::new();
    for b in items {
        rows.push_str(&format!(
            "<div class=\"row\"><div><a href=\"{u}\">{t}</a><div style=\"font-size:12px;opacity:.7\">{u}</div></div>\
             <button onclick=\"fetch('vela://api/bookmarks/remove?id={id}',{{method:'POST'}}).then(()=>location.reload())\">{rm}</button></div>",
            id = b.id,
            u = safe_href(&b.url),
            t = html_esc(&b.title),
            rm = html_esc(tr.btn_remove),
        ));
    }
    if rows.is_empty() {
        rows.push_str(&format!("<p>{}</p>", html_esc(tr.bookmarks_empty)));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{imp_lbl} <input type=\"file\" id=\"imp\" accept=\".html,.htm\"> \
         <button onclick=\"const f=document.getElementById('imp').files[0];if(!f)return;f.text().then(t=>fetch('vela://api/bookmarks/import',{{method:'POST',body:t}}).then(()=>location.reload()))\">{imp_btn}</button></p>\
         {rows}</div></body></html>",
        title = html_esc(tr.bookmarks_title),
        css = base_css(is_dark),
        heading = html_esc(tr.nav_bookmarks),
        imp_lbl = html_esc(tr.bookmarks_import_label),
        imp_btn = html_esc(tr.bookmarks_import_btn),
    )
}

#[cfg(test)]
fn render_history_html(is_dark: bool, query: &str, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let (enabled, entries) = tabs::history_snapshot(query);
    let mut rows = String::new();
    for e in entries {
        rows.push_str(&format!(
            "<div class=\"row\"><div><a href=\"{u}\">{t}</a><div style=\"font-size:12px;opacity:.7\">{u}</div></div></div>",
            u = safe_href(&e.url),
            t = html_esc(&e.title)
        ));
    }
    if rows.is_empty() {
        rows.push_str(&format!("<p>{}</p>", html_esc(tr.history_empty)));
    }
    let toggle_label = if enabled { tr.history_disable } else { tr.history_enable };
    let next_enabled = if enabled { "false" } else { "true" };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p><input type=\"text\" id=\"q\" value=\"{q}\" placeholder=\"{ph}\"> \
         <button onclick=\"location.href='vela://history?q='+encodeURIComponent(document.getElementById('q').value)\">{search}</button> \
         <button onclick=\"fetch('vela://api/history/toggle?enabled={next_enabled}',{{method:'POST'}}).then(()=>location.reload())\">{toggle_label}</button></p>\
         <p>{clear_lbl} <button onclick=\"fetch('vela://api/history/clear?range=1h',{{method:'POST'}}).then(()=>location.reload())\">{c1h}</button> \
         <button onclick=\"fetch('vela://api/history/clear?range=24h',{{method:'POST'}}).then(()=>location.reload())\">{c24h}</button> \
         <button onclick=\"fetch('vela://api/history/clear?range=7d',{{method:'POST'}}).then(()=>location.reload())\">{c7d}</button> \
         <button onclick=\"fetch('vela://api/history/clear?range=all',{{method:'POST'}}).then(()=>location.reload())\">{call}</button></p>\
         {rows}</div></body></html>",
        title = html_esc(tr.history_title),
        css = base_css(is_dark),
        heading = html_esc(tr.nav_history),
        q = html_esc(query),
        ph = html_esc(tr.history_search_placeholder),
        search = html_esc(tr.history_search_btn),
        toggle_label = html_esc(toggle_label),
        clear_lbl = html_esc(tr.history_clear_label),
        c1h = html_esc(tr.history_clear_1h),
        c24h = html_esc(tr.history_clear_24h),
        c7d = html_esc(tr.history_clear_7d),
        call = html_esc(tr.history_clear_all),
    )
}

#[cfg(test)]
fn render_downloads_html(is_dark: bool, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let list = tabs::downloads_snapshot();
    let mut rows = String::new();
    for d in list {
        let status_str = match d.status {
            DownloadStatus::InProgress => d
                .progress_percent()
                .map(|p| format!("{} ({p}%)", tr.downloads_in_progress.trim_end_matches("...")))
                .unwrap_or_else(|| tr.downloads_in_progress.to_string()),
            DownloadStatus::Completed => tr.downloads_completed.to_string(),
            DownloadStatus::Cancelled => tr.downloads_cancelled.to_string(),
            DownloadStatus::Blocked => tr.downloads_blocked.to_string(),
        };
        let actions = match d.status {
            DownloadStatus::InProgress => format!(
                "<button onclick=\"fetch('vela://api/downloads/cancel?id={}',{{method:'POST'}}).then(()=>location.reload())\">{}</button>",
                d.id,
                html_esc(tr.btn_cancel)
            ),
            DownloadStatus::Completed => format!(
                "<button onclick=\"fetch('vela://api/downloads/open?id={}',{{method:'POST'}})\">{}</button> \
                 <button onclick=\"fetch('vela://api/downloads/folder?id={}',{{method:'POST'}})\">{}</button>",
                d.id,
                html_esc(tr.btn_open_file),
                d.id,
                html_esc(tr.btn_show_folder)
            ),
            _ => String::new(),
        };
        rows.push_str(&format!(
            "<div class=\"row\"><div><strong>{}</strong><div style=\"font-size:12px;opacity:.7\">{} · {}</div></div><div>{}</div></div>",
            html_esc(&d.file_name),
            html_esc(&status_str),
            html_esc(&d.url),
            actions
        ));
    }
    if rows.is_empty() {
        rows.push_str(&format!("<p>{}</p>", html_esc(tr.downloads_empty)));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>{rows}</div></body></html>",
        title = html_esc(tr.downloads_title),
        css = base_css(is_dark),
        heading = html_esc(tr.nav_downloads),
    )
}

#[cfg(test)]
fn render_settings_html(is_dark: bool, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let perms = tabs::permissions_snapshot();
    let mut perm_rows = String::new();
    for (origin, map) in perms.entries {
        for (kind, dec) in map {
            let kind_key = match kind {
                oxyn_core::permissions::PermissionKind::Camera => "camera",
                oxyn_core::permissions::PermissionKind::Microphone => "microphone",
                oxyn_core::permissions::PermissionKind::Geolocation => "geolocation",
                oxyn_core::permissions::PermissionKind::Notifications => "notifications",
            };
            perm_rows.push_str(&format!(
                "<div class=\"row\"><div><code>{}</code> · {} ({:?})</div>\
                 <button class=\"oxyn-perm-remove\" data-origin=\"{}\" data-kind=\"{}\">{}</button></div>",
                html_esc(&origin),
                kind.label(),
                dec,
                html_esc(&origin),
                kind_key,
                html_esc(tr.btn_remove)
            ));
        }
    }
    if perm_rows.is_empty() {
        perm_rows.push_str(&format!("<p>{}</p>", html_esc(tr.settings_perms_empty)));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{menu_hint}</p>\
         <h2>{perms_h}</h2>\
         {perm_rows}\
         <h2>{priv_h}</h2>\
         <p><button onclick=\"fetch('vela://api/privacy/clear',{{method:'POST'}}).then(()=>alert('{clear_done}'))\">{clear_btn}</button></p>\
         <p style=\"margin-top:16px\">{pw_note}</p>\
         </div>\
         <script>(function(){{\
            document.querySelectorAll('.oxyn-perm-remove').forEach(function(btn){{\
                btn.addEventListener('click',function(){{\
                    fetch('vela://api/permissions/remove?origin='+encodeURIComponent(btn.dataset.origin)+'&kind='+encodeURIComponent(btn.dataset.kind),{{method:'POST'}}).then(function(){{location.reload();}});\
                }});\
            }});\
         }})();</script></body></html>",
        title = html_esc(tr.settings_title),
        css = base_css(is_dark),
        heading = html_esc(tr.settings_heading),
        menu_hint = html_esc(tr.settings_menu_hint),
        perms_h = html_esc(tr.settings_perms_heading),
        priv_h = html_esc(tr.settings_privacy_heading),
        clear_done = html_esc(tr.settings_clear_done),
        clear_btn = html_esc(tr.settings_clear_btn),
        pw_note = html_esc(tr.settings_passwords_note),
    )
}

#[cfg(test)]
fn render_https_warning_html(is_dark: bool, http_url: &str, host: &str, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let safe_url = html_esc(http_url);
    let safe_host = html_esc(host);
    // Only a plain http(s) target may be resumed. The target is passed through data
    // attributes (never interpolated into a JS string), so quotes in the URL cannot
    // break out of the click handler and run script in the vela:// origin.
    let proceed = if http_url.trim_start().to_ascii_lowercase().starts_with("http://") {
        format!(
            "<button id=\"oxyn-proceed\" data-host=\"{safe_host}\" data-url=\"{safe_url}\">{}</button>",
            html_esc(tr.https_proceed)
        )
    } else {
        String::new()
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{intro} (<code>{safe_host}</code>)</p>\
         <p>{target_lbl} <code>{safe_url}</code></p>\
         <p><button id=\"oxyn-back\">{go_back}</button> {proceed}</p>\
         <script>(function(){{\
            var back=document.getElementById('oxyn-back');\
            if(back)back.addEventListener('click',function(){{history.back();}});\
            var b=document.getElementById('oxyn-proceed');\
            if(b)b.addEventListener('click',function(){{\
                fetch('vela://api/https/bypass?host='+encodeURIComponent(b.dataset.host),{{method:'POST'}}).then(function(){{\
                    location.href=b.dataset.url;\
                }});\
            }});\
         }})();</script>\
         </div></body></html>",
        title = html_esc(tr.https_title),
        css = base_css(is_dark),
        heading = html_esc(tr.https_heading),
        intro = html_esc(tr.https_intro),
        target_lbl = html_esc(tr.https_target_label),
        go_back = html_esc(tr.https_go_back),
    )
}

#[cfg(test)]
fn render_crash_html(is_dark: bool, original_url: &str, reason: &str, locale_code: &str) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let safe_url = html_esc(original_url);
    let safe_reason = html_esc(if reason.trim().is_empty() {
        tr.crash_default_reason
    } else {
        reason
    });
    let reload = if original_url.starts_with("http://") || original_url.starts_with("https://") {
        format!(
            "<a class=\"btn\" href=\"{safe_url}\">{}</a>",
            html_esc(tr.crash_reload)
        )
    } else {
        String::new()
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}\
         .btn{{display:inline-block;padding:8px 14px;border:1px solid #38414e;border-radius:6px;text-decoration:none}}\
         </style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{safe_reason}. {iso_note}</p>\
         <p>{page_lbl} <code>{safe_url}</code></p>\
         <p>{reload} <a class=\"btn\" href=\"vela://newtab\">{open_nt}</a></p>\
         <p style=\"font-size:12px;opacity:.7\">{tips}</p>\
         </div></body></html>",
        title = html_esc(tr.crash_title),
        css = base_css(is_dark),
        heading = html_esc(tr.crash_heading),
        iso_note = html_esc(tr.crash_isolation_note),
        page_lbl = html_esc(tr.crash_page_label),
        open_nt = html_esc(tr.crash_open_newtab),
        tips = html_esc(tr.crash_tips),
    )
}

#[cfg(test)]
fn render_about_html(
    is_dark: bool,
    sandbox_active: bool,
    safe_mode: bool,
    update_enabled: bool,
    locale_code: &str,
) -> String {
    let tr = crate::i18n::strings_for_code(locale_code);
    let oxyn_ver = env!("CARGO_PKG_VERSION");
    let cef_ver = format!(
        "{}.{}.{}",
        cef::sys::CEF_VERSION_MAJOR,
        cef::sys::CEF_VERSION_MINOR,
        cef::sys::CEF_VERSION_PATCH
    );
    let chrome_ver = format!(
        "{}.{}.{}.{}",
        cef::sys::CHROME_VERSION_MAJOR,
        cef::sys::CHROME_VERSION_MINOR,
        cef::sys::CHROME_VERSION_BUILD,
        cef::sys::CHROME_VERSION_PATCH
    );
    let sbx = if sandbox_active { "ACTIVE" } else { "OFF" };
    let mode_note = if safe_mode {
        format!(
            "<p style=\"color:#f85149\"><strong>{}</strong></p>",
            html_esc(tr.about_safe_mode_note)
        )
    } else {
        String::new()
    };
    let age_note = match chromium_age_days() {
        Some(days) if days > DEFAULT_CHROMIUM_STALE_DAYS => format!(
            "<p style=\"color:#f85149\"><strong>Security Warning:</strong> Bundled Chromium is {days} days old (&gt; {DEFAULT_CHROMIUM_STALE_DAYS} days). Update CEF per <code>docs/updating-cef.md</code>.</p>"
        ),
        Some(days) => format!(
            "<p>Bundled Chromium release date: <code>{BUNDLED_CHROMIUM_RELEASE_DATE}</code> ({days} days old)</p>"
        ),
        None => String::new(),
    };
    let updates_ui = if update_enabled {
        format!(
            "<p>{lbl} <button id=\"oxyn-upd-check\">{btn}</button> <span id=\"oxyn-upd-res\" style=\"font-size:12px;opacity:.85\"></span></p>\
         <script>(function(){{\
            var b=document.getElementById('oxyn-upd-check');\
            var r=document.getElementById('oxyn-upd-res');\
            if(b)b.addEventListener('click',function(){{\
               b.disabled=true;r.textContent='Checking…';\
               fetch('vela://api/update/check',{{method:'POST'}}).then(function(){{\
                  var n=0;\
                  var t=setInterval(function(){{\
                     n++;fetch('vela://api/update/status',{{method:'POST'}}).then(function(x){{return x.json();}}).then(function(s){{\
                        if(s.checking||(s.idle&&n<3))return;\
                        clearInterval(t);b.disabled=false;\
                        if(s.disabled)r.textContent='disabled';\
                        else if(s.error)r.textContent='Check failed: '+s.error;\
                        else if(s.update_available)r.textContent='New version '+s.latest_version+' available.';\
                        else r.textContent='Up to date ('+s.latest_version+').';\
                     }});\
                     if(n>=20){{clearInterval(t);b.disabled=false;r.textContent='Check timed out.';}} \
                  }},1000);}});}});}})();</script>",
            lbl = html_esc(tr.about_updates_label),
            btn = html_esc(tr.about_updates_check),
        )
    } else {
        format!(
            "<p>{lbl} {msg}</p>",
            lbl = html_esc(tr.about_updates_label),
            msg = html_esc(tr.about_updates_disabled),
        )
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{heading}</h1>\
         <p>{ver_lbl} <code>{oxyn_ver}</code></p>\
         <p>{cef_lbl} <code>{cef_ver}</code></p>\
         <p>{chr_lbl} <code>{chrome_ver}</code></p>\
         {age_note}\
         {updates_ui}\
         <p>{sbx_lbl} <code>{sbx}</code></p>\
         {mode_note}\
         <p>{lic_lbl} MPL-2.0</p>\
         </div></body></html>",
        title = html_esc(tr.about_title),
        css = base_css(is_dark),
        heading = html_esc(tr.about_heading),
        ver_lbl = html_esc(tr.about_version_label),
        cef_lbl = html_esc(tr.about_cef_label),
        chr_lbl = html_esc(tr.about_chromium_label),
        sbx_lbl = html_esc(tr.about_sandbox_label),
        lic_lbl = html_esc(tr.about_license_label),
    )
}

fn render_placeholder_html(is_dark: bool, title: &str, message: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title} - Vela</title><style>{css}</style></head>\
         <body><div class=\"card\"><h1>{title}</h1><p>{message}</p>\
         <p><a href=\"vela://newtab\">Back to New Tab</a></p></div></body></html>",
        title = html_esc(title),
        css = base_css(is_dark),
        message = html_esc(message)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_epoch_is_zero() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert!(chromium_age_days().is_some());
    }

    #[test]
    fn internal_page_scripts_have_no_format_leftovers() {
        for loc in ["en", "id"] {
            for html in [
                render_settings_html(true, loc),
                render_https_warning_html(false, "http://a.example/", "a.example", loc),
                render_about_html(true, true, false, true, loc),
            ] {
                assert!(!html.contains("{{"), "unformatted brace in {html}");
                assert!(!html.contains("}}"), "unformatted brace in {html}");
            }
        }
        assert!(render_bookmarks_html(true, "id").contains("Markah"));
        assert!(render_history_html(true, "", "id").contains("Riwayat"));
        assert!(render_downloads_html(true, "id").contains("Unduhan"));
        assert!(render_settings_html(true, "id").contains("Pengaturan"));
        assert!(render_about_html(true, true, false, false, "id").contains("Tentang Vela"));
    }

    #[test]
    fn crash_page_escapes_urls_and_only_links_http() {
        let hostile = "https://example.com/\"'><script>alert(1)</script>";
        let html = render_crash_html(true, hostile, "Renderer process crashed", "en");
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;"));

        let js = render_crash_html(false, "javascript:alert(1)", "crash", "id");
        assert!(!js.contains("href=\"javascript:"));
        assert!(js.contains("Tab ini mengalami crash"));
    }

    #[test]
    fn api_routes_refuse_get_and_unknown_api_is_404() {
        let (status, _mime, body) =
            route_oxyn_request("vela://api/downloads/cancel?id=1", false, b"");
        assert_eq!(status, 405);
        assert!(body.contains("method not allowed"));

        let (status, _, _) = route_oxyn_request("vela://api/downloads/cancel?id=1", true, b"");
        assert_eq!(status, 200);

        let (status, mime, _) = route_oxyn_request("vela://api/does-not-exist", true, b"");
        assert_eq!(status, 404);
        assert_eq!(mime, "application/json");

        // Missing/invalid parameters must not report success.
        let (status, _, body) =
            route_oxyn_request("vela://api/settings/set", true, b"");
        assert_eq!(status, 400);
        assert!(body.contains("missing key"));
        let (status, _, _) =
            route_oxyn_request("vela://api/bookmarks/remove?id=abc", true, b"");
        assert_eq!(status, 400);
        let (status, _, _) =
            route_oxyn_request("vela://api/permissions/revoke?origin=a&kind=bogus", true, b"");
        assert_eq!(status, 400);

        let too_long = format!("vela://history?q={}", "a".repeat(MAX_INTERNAL_URL_LEN));
        let (status, _, _) = route_oxyn_request(&too_long, false, b"");
        assert_eq!(status, 414);
    }

    #[test]
    fn scheme_factory_gate_blocks_web_referrers_and_internal_subframes() {
        // Web page embedding/fetching vela:// pages.
        assert!(!may_serve_oxyn("https://evil.example/", true, "vela://bookmarks"));
        assert!(!may_serve_oxyn("https://evil.example/", false, "vela://api/privacy/clear"));
        // Typed navigation has no referrer.
        assert!(may_serve_oxyn("", true, "vela://newtab"));
        // Sub-resource calls with no referrer (e.g. a web page with no-referrer
        // policy) must be rejected.
        assert!(!may_serve_oxyn("", false, "vela://api/history"));
        assert!(!may_serve_oxyn("", false, "vela://api/privacy/clear"));
        // Internal pages may use the api from a subframe, but not render page HTML.
        assert!(may_serve_oxyn("vela://bookmarks", false, "vela://api/bookmarks/remove"));
        assert!(!may_serve_oxyn("vela://bookmarks", false, "vela://settings"));
        // Internal main-frame navigation is fine.
        assert!(may_serve_oxyn("vela://newtab", true, "vela://settings"));
    }

    #[test]
    fn safe_href_only_allows_http_and_https() {
        assert_eq!(safe_href("https://a.example/x?a=1&b=2"), "https://a.example/x?a=1&amp;b=2");
        assert_eq!(safe_href("http://a.example/"), "http://a.example/");
        for bad in [
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///C:/Windows/System32/",
            " \tjavascript:alert(1)",
        ] {
            assert_eq!(safe_href(bad), "#", "should reject {bad}");
        }
    }

    #[test]
    fn https_warning_keeps_target_out_of_script_and_requires_http() {
        let hostile = "http://ex.example/'+alert(1)+'?q=\"x\"";
        let html = render_https_warning_html(true, hostile, "ex.example", "en");
        // The raw quote/plus sequence must not appear unescaped inside the page script.
        assert!(!html.contains("'+alert(1)+'"));
        assert!(html.contains("data-url="));
        assert!(html.contains("&#39;+alert(1)+&#39;"));

        let js = render_https_warning_html(false, "javascript:alert(1)", "x", "en");
        assert!(!js.contains("id=\"oxyn-proceed\""));
        assert!(!js.contains("data-url"));
    }

    #[test]
    fn chromium_stale_warning_triggers_only_above_threshold() {
        assert!(chromium_stale_warning_for_days(0, 90).is_none());
        assert!(chromium_stale_warning_for_days(90, 90).is_none());
        let msg = chromium_stale_warning_for_days(91, 90).expect("91 > 90 should warn");
        assert!(msg.contains("91 days old"));
        assert!(msg.contains(">90d"));
    }

    #[test]
    fn welcome_page_does_not_preselect_search_engine_and_newtab_supports_en_id() {
        let welcome_en = render_welcome_html(true, "en");
        assert!(welcome_en.contains("Welcome to Vela"));
        assert!(!welcome_en.contains(" checked"));
        let welcome_id = render_welcome_html(false, "id");
        assert!(welcome_id.contains("Selamat Datang di Vela"));

        let nt_en = render_newtab_html(true, true, false, false, "en");
        assert!(nt_en.contains("New Tab - Vela"));
        let nt_id = render_newtab_html(true, true, false, false, "id");
        assert!(nt_id.contains("Tab Baru - Vela"));
        assert!(nt_id.contains("Markah"));
    }

    #[test]
    fn spa_routes_enforce_strict_csp_and_serve_embedded_assets() {
        assert!(!OXYN_SPA_CSP.contains("unsafe-inline"));
        assert!(OXYN_SPA_CSP.contains("script-src 'self'"));
        assert!(OXYN_SPA_CSP.contains("style-src 'self'"));
        assert!(OXYN_SPA_CSP.contains("img-src 'self' data:"));

        for url in [
            "vela://newtab",
            "vela://settings",
            "vela://bookmarks",
            "vela://history?q=rust",
            "vela://downloads",
            "vela://agent",
            "vela://about",
            "vela://licenses",
            "vela://shortcuts",
            "vela://welcome",
            "vela://error?kind=cert&url=https://expired.badssl.com/",
            "vela://https-warning?url=http://example.com/&host=example.com",
            "vela://crash?url=https://example.com/&reason=oom",
            "vela://app/",
        ] {
            assert!(is_spa_route(url), "expected strict SPA CSP for {url}");
            let (status, mime, body) = route_oxyn_request(url, false, b"");
            assert_eq!(status, 200, "unexpected status for {url}");
            assert_eq!(mime, "text/html");
            assert!(body.contains("/assets/app.js"));
        }

        for asset_url in [
            "vela://app/assets/app.js",
            "vela://settings/assets/app.js",
            "vela://settings/assets/index.css",
        ] {
            assert!(is_spa_route(asset_url));
            let (status, _, body) = route_oxyn_request(asset_url, false, b"");
            assert_eq!(status, 200);
            assert!(!body.is_empty());
        }
    }

    #[test]
    fn http_origin_cannot_access_oxyn_api_and_read_only_api_allows_get() {
        for origin in ["http://127.0.0.1:8080/", "http://example.com/", "https://evil.example/"] {
            for target in [
                "vela://api/history",
                "vela://api/bookmarks",
                "vela://api/bootstrap",
                "vela://api/downloads",
                "vela://api/agent-log",
                "vela://api/about",
                "vela://api/licenses",
                "vela://api/chrome/profiles",
            ] {
                assert!(
                    !may_serve_oxyn(origin, true, target),
                    "main-frame {origin} -> {target} must be rejected"
                );
                assert!(
                    !may_serve_oxyn(origin, false, target),
                    "sub-frame {origin} -> {target} must be rejected"
                );
            }
        }

        for api_url in [
            "vela://api/bootstrap",
            "vela://api/bookmarks",
            "vela://api/history",
            "vela://api/downloads",
            "vela://api/agent-log",
            "vela://api/about",
            "vela://api/licenses",
            "vela://api/chrome/profiles",
        ] {
            assert!(may_serve_oxyn("vela://settings", false, api_url));
            let (status, mime, body) = route_oxyn_request(api_url, false, b"");
            assert_eq!(status, 200, "GET {api_url} should succeed");
            assert_eq!(mime, "application/json");
            assert!(serde_json::from_str::<serde_json::Value>(&body).is_ok());
        }
        let (status, _, body) = route_oxyn_request(
            "vela://api/chrome/import?profile=../evil&bookmarks=true",
            true,
            b"",
        );
        assert_eq!(status, 400);
        assert!(body.contains("invalid Chrome profile"));
    }
}
