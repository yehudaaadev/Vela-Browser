use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicU32, Ordering},
    },
};

use cef::*;
use oxyn_adblock::AdblockEngine;
use oxyn_tabs::TabId;
use windows_sys::Win32::Foundation::HWND;

use crate::{tabs, window};

const SLEEP_PROBE_PREFIX: &str = "__OXYN_SLEEP_PROBE__:";

static ADBLOCK: OnceLock<Arc<RwLock<AdblockEngine>>> = OnceLock::new();
static COOKIE_POLICY: OnceLock<Arc<RwLock<oxyn_core::privacy::CookiePolicy>>> = OnceLock::new();

pub fn init_adblock(engine: AdblockEngine) {
    if let Some(lock) = ADBLOCK.get() {
        if let Ok(mut guard) = lock.write() {
            *guard = engine;
        }
    } else {
        let _ = ADBLOCK.set(Arc::new(RwLock::new(engine)));
    }
}

/// Downloads updated filter lists and swaps the compiled engine on a background thread
/// so the UI and CEF network threads never block.
pub fn spawn_adblock_update(filters_dir: std::path::PathBuf) {
    std::thread::Builder::new()
        .name("oxyn-adblock-update".to_string())
        .spawn(move || {
            match oxyn_adblock::update_filter_lists(&filters_dir) {
                Ok(report) => {
                    let (mut fresh, _) =
                        AdblockEngine::from_bundled_and_override_cached(
                            Some(&filters_dir),
                            Some(&filters_dir),
                        );
                    if let Some(lock) = ADBLOCK.get()
                        && let Ok(current) = lock.read()
                    {
                        fresh.set_enabled(current.is_enabled());
                        fresh.set_allowlist(current.allowlisted_hosts());
                    }
                    init_adblock(fresh);
                    eprintln!(
                        "[oxyn] Filter lists updated in background (EasyList {} B, EasyPrivacy {} B).",
                        report.easylist_bytes, report.easyprivacy_bytes
                    );
                }
                Err(err) => {
                    eprintln!("[oxyn] Background filter list update failed: {err}");
                }
            }
        })
        .ok();
}

pub fn init_cookie_policy(block_third_party: bool, exceptions: Vec<String>) {
    let policy = oxyn_core::privacy::CookiePolicy::new(block_third_party, exceptions);
    if let Some(lock) = COOKIE_POLICY.get() {
        if let Ok(mut guard) = lock.write() {
            *guard = policy;
        }
    } else {
        let _ = COOKIE_POLICY.set(Arc::new(RwLock::new(policy)));
    }
}

pub fn adblock_engine() -> Option<&'static Arc<RwLock<AdblockEngine>>> {
    ADBLOCK.get()
}

wrap_app! {
    pub struct OxynApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else {
                return;
            };
            let enable_switch = CefString::from("enable-direct-composition");
            let disable_switch = CefString::from("disable-direct-composition");
            if cmd.has_switch(Some(&enable_switch)) == 0
                && cmd.has_switch(Some(&disable_switch)) == 0
            {
                // Avoid Windows DirectComposition GPU process breakpoint crashes (0x80000003)
                // on certain display/virtual-adapter stacks while keeping D3D11 hardware GPU.
                cmd.append_switch(Some(&disable_switch));
            }
            // GPU fallback path: no GPU-process crash callback exists in this cef-rs
            // version, so --safe-mode (or OXYN_DISABLE_GPU=1) forces software rendering
            // when a broken GPU stack is suspected. Chromium itself falls back to
            // software compositing if the GPU process dies mid-session.
            let safe_mode_switch = CefString::from("safe-mode");
            let disable_gpu_switch = CefString::from("disable-gpu");
            let gpu_fallback_requested = cmd.has_switch(Some(&safe_mode_switch)) != 0
                || std::env::var("OXYN_DISABLE_GPU").is_ok_and(|v| v.trim() == "1");
            if gpu_fallback_requested && cmd.has_switch(Some(&disable_gpu_switch)) == 0 {
                cmd.append_switch(Some(&disable_gpu_switch));
            }
            for sw in [
                "disable-background-networking",
                "disable-component-update",
                "disable-sync",
                "no-pings",
                "disable-domain-reliability",
            ] {
                let s = CefString::from(sw);
                if cmd.has_switch(Some(&s)) == 0 {
                    cmd.append_switch(Some(&s));
                }
            }
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            crate::scheme::register_oxyn_scheme(registrar);
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(OxynBrowserProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct OxynBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            disable_builtin_password_manager();
            crate::scheme::register_oxyn_scheme_factory();
            tabs::sync_web_color_scheme();
            tabs::sync_network_privacy_prefs();
            window::create_main_window();
            tabs::open_startup_tabs();
        }
    }
}

fn disable_builtin_password_manager() {
    let Some(ctx) = request_context_get_global_context() else {
        return;
    };
    let mut val = value_create();
    if let Some(ref mut v) = val {
        v.set_bool(0);
        for pref in ["credentials_enable_service", "profile.password_manager_enabled"] {
            let name = CefString::from(pref);
            let mut err = CefString::default();
            let _ = ctx.set_preference(Some(&name), Some(v), Some(&mut err));
        }
    }
}

wrap_client! {
    struct OxynClient {
        tab_id: TabId,
        popup: bool,
    }

    impl Client {
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(OxynContextMenuHandler::new(self.tab_id))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(OxynDisplayHandler::new(self.tab_id))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(OxynDownloadHandler::new(self.tab_id))
        }

        fn find_handler(&self) -> Option<FindHandler> {
            Some(OxynFindHandler::new(self.tab_id))
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(OxynLifeSpanHandler::new(self.tab_id, self.popup))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(OxynLoadHandler::new(self.tab_id))
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(OxynPermissionHandler::new(self.tab_id))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(OxynRequestHandler::new(self.tab_id))
        }
    }
}

thread_local! {
    static CANCELLED_DOWNLOAD_IDS: RefCell<HashSet<u32>> = RefCell::new(HashSet::new());
}

wrap_download_handler! {
    struct OxynDownloadHandler {
        tab_id: TabId,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            if !tabs::is_tab_agent_controlled(self.tab_id) {
                // User-initiated download: let CEF handle it silently (default downloads folder).
                // We still record the download with a sanitized display name.
                if let Some(item) = download_item {
                    let id = item.id();
                    let name = suggested_name
                        .map(|s| s.to_string())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| CefString::from(&item.suggested_file_name()).to_string());
                    let url = CefString::from(&item.url()).to_string();
                    tabs::upsert_download(
                        id,
                        &url,
                        &crate::tabs::sanitize_display_name(&name),
                        "",
                        item.received_bytes(),
                        item.total_bytes(),
                        oxyn_core::downloads::DownloadStatus::InProgress,
                    );
                }
                return 0;
            }

            let Some(item) = download_item else {
                tabs::record_agent_audit(
                    "download.intercept",
                    Some(self.tab_id),
                    "",
                    "cancelled_missing_item",
                    false,
                );
                return 1;
            };

            let download_id = item.id();
            let raw_suggested = suggested_name
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| CefString::from(&item.suggested_file_name()).to_string());
            let file_name = if raw_suggested.trim().is_empty() {
                "download".to_string()
            } else {
                crate::tabs::sanitize_display_name(&raw_suggested)
            };
            let url = {
                let u = CefString::from(&item.url()).to_string();
                if u.is_empty() {
                    CefString::from(&item.original_url()).to_string()
                } else {
                    u
                }
            };
            let domain = oxyn_agent::extract_domain_from_url(&url);
            let size_label = oxyn_agent::format_download_size(item.total_bytes());

            if let Some(ext) = oxyn_agent::is_blocked_agent_download(&file_name, &url) {
                CANCELLED_DOWNLOAD_IDS.with(|set| {
                    set.borrow_mut().insert(download_id);
                });
                tabs::record_agent_audit(
                    "download.intercept",
                    Some(self.tab_id),
                    &domain,
                    &format!("blocked_executable:{ext}:{file_name}"),
                    false,
                );
                window::show_info_dialog(
                    "Vela Download Blocked",
                    &format!(
                        "Blocked executable/installer download from AI-controlled tab.\n\n\
                         File: {file_name}\n\
                         Source domain: {domain}\n\
                         Reason: '{ext}' files are blocked for agent-triggered downloads."
                    ),
                );
                return 1;
            }

            if window::show_download_confirm_dialog(&file_name, &size_label, &domain) {
                tabs::record_agent_audit(
                    "download.intercept",
                    Some(self.tab_id),
                    &domain,
                    &format!("confirmed_allow:{file_name}"),
                    true,
                );
                if let Some(cb) = callback {
                    let suggested = CefString::from(file_name.as_str());
                    cb.cont(Some(&suggested), 1);
                }
            } else {
                CANCELLED_DOWNLOAD_IDS.with(|set| {
                    set.borrow_mut().insert(download_id);
                });
                tabs::record_agent_audit(
                    "download.intercept",
                    Some(self.tab_id),
                    &domain,
                    &format!("confirmed_deny:{file_name}"),
                    false,
                );
            }
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else {
                return;
            };
            let id = item.id();
            let should_cancel = CANCELLED_DOWNLOAD_IDS.with(|set| set.borrow().contains(&id))
                || tabs::is_download_cancelled(id);
            if should_cancel {
                if let Some(cb) = callback {
                    cb.cancel();
                }
                if item.is_canceled() != 0 || item.is_complete() != 0 {
                    CANCELLED_DOWNLOAD_IDS.with(|set| {
                        set.borrow_mut().remove(&id);
                    });
                }
            }
            if !tabs::is_tab_agent_controlled(self.tab_id) {
                let status = if item.is_canceled() != 0 {
                    oxyn_core::downloads::DownloadStatus::Cancelled
                } else if item.is_complete() != 0 {
                    oxyn_core::downloads::DownloadStatus::Completed
                } else {
                    oxyn_core::downloads::DownloadStatus::InProgress
                };
                let full_path = CefString::from(&item.full_path()).to_string();
                let name = CefString::from(&item.suggested_file_name()).to_string();
                let url = CefString::from(&item.url()).to_string();
                tabs::upsert_download(
                    id,
                    &url,
                    &name,
                    &full_path,
                    item.received_bytes(),
                    item.total_bytes(),
                    status,
                );
            }
        }
    }
}

wrap_task! {
    struct IncrementBlockedTask {
        tab_id: TabId,
    }

    impl Task {
        fn execute(&self) {
            tabs::increment_tab_blocked(self.tab_id);
        }
    }
}

wrap_request_handler! {
    struct OxynRequestHandler {
        tab_id: TabId,
    }

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let Some(frame) = frame else {
                return 0;
            };
            if let Some(ref req) = request {
                let raw_url = CefString::from(&req.url()).to_string();
                let referrer = CefString::from(&req.referrer_url()).to_string();
                if crate::scheme::is_internal_oxyn_url(&raw_url)
                    && (frame.is_main() == 0
                        || (!referrer.is_empty() && !crate::scheme::is_internal_oxyn_url(&referrer)))
                {
                    return 1;
                }
            }
            if frame.is_main() == 0 {
                return 0;
            }
            if let Some(req) = request {
                let raw_url = CefString::from(&req.url()).to_string();
                if let Some(cleaned) = oxyn_adblock::strip_tracking_params(&raw_url) {
                    let cef_url = CefString::from(cleaned.as_str());
                    frame.load_url(Some(&cef_url));
                    return 1;
                }
                if let Some(upgraded) = tabs::maybe_upgrade_http_url(self.tab_id, &raw_url) {
                    let cef_url = CefString::from(upgraded.as_str());
                    frame.load_url(Some(&cef_url));
                    return 1;
                }
            }
            tabs::reset_tab_blocked(self.tab_id);
            0
        }

        fn on_certificate_error(
            &self,
            _browser: Option<&mut Browser>,
            _cert_error: Errorcode,
            _request_url: Option<&CefString>,
            _ssl_info: Option<&mut Sslinfo>,
            _callback: Option<&mut Callback>,
        ) -> ::std::os::raw::c_int {
            // Never silently bypass certificate errors.
            0
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            status: TerminationStatus,
            error_code: ::std::os::raw::c_int,
            error_string: Option<&CefString>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let reason = if status == TerminationStatus::PROCESS_OOM {
                "Renderer ran out of memory"
            } else if status == TerminationStatus::PROCESS_WAS_KILLED {
                "Renderer process was killed"
            } else if status == TerminationStatus::LAUNCH_FAILED {
                "Renderer process failed to launch"
            } else if status == TerminationStatus::INTEGRITY_FAILURE {
                "Renderer process failed an integrity check"
            } else if status == TerminationStatus::EVICTED_FOR_MEMORY {
                "Renderer was evicted to free memory"
            } else {
                "Renderer process crashed"
            };
            let err = error_string.map(CefString::to_string).unwrap_or_default();
            tabs::handle_renderer_crash(self.tab_id, reason, error_code, &err);
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _is_navigation: ::std::os::raw::c_int,
            _is_download: ::std::os::raw::c_int,
            request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut ::std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            let mut source_url = request_initiator
                .map(CefString::to_string)
                .unwrap_or_default();
            if source_url.is_empty()
                && let Some(req) = request
            {
                let first_party = CefString::from(&req.first_party_for_cookies()).to_string();
                if !first_party.is_empty() {
                    source_url = first_party;
                } else {
                    source_url = CefString::from(&req.referrer_url()).to_string();
                }
            }
            Some(OxynResourceRequestHandler::new(self.tab_id, source_url))
        }
    }
}

wrap_resource_request_handler! {
    struct OxynResourceRequestHandler {
        tab_id: TabId,
        source_url: String,
    }

    impl ResourceRequestHandler {
        fn cookie_access_filter(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
        ) -> Option<CookieAccessFilter> {
            Some(OxynCookieAccessFilter::new())
        }

        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(req) = request else {
                return ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE);
            };
            let req_url = CefString::from(&req.url()).to_string();
            if crate::scheme::is_internal_oxyn_url(&req_url) {
                return ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE);
            }
            let referrer = CefString::from(&req.referrer_url()).to_string();
            if !referrer.is_empty() && !same_origin_url(&referrer, &req_url) {
                let ref_cef = CefString::from(referrer.as_str());
                req.set_referrer(
                    Some(&ref_cef),
                    ReferrerPolicy::from(
                        sys::cef_referrer_policy_t::REFERRER_POLICY_ORIGIN_ONLY_ON_TRANSITION_CROSS_ORIGIN,
                    ),
                );
            }
            let x_client_data = CefString::from("X-Client-Data");
            req.set_header_by_name(Some(&x_client_data), None, 1);

            let Some(engine_lock) = adblock_engine() else {
                return ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE);
            };

            let method = CefString::from(&req.method()).to_string();
            let res_type = map_resource_type(req.resource_type());

            // Never block primary video/audio media streams on streaming CDNs.
            if res_type == "media" && is_trusted_media_cdn(&req_url) {
                return ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE);
            }
            // Playback manifests/segments on trusted CDNs are often mislabeled
            // as xhr/fetch by MSE players; never cancel those either.
            if matches!(res_type, "xhr" | "fetch" | "other")
                && is_trusted_media_cdn(&req_url)
                && (req_url.contains(".m3u8")
                    || req_url.contains(".mpd")
                    || req_url.contains("videoplayback")
                    || req_url.contains(".mp4")
                    || req_url.contains(".webm")
                    || req_url.contains(".m4s")
                    || req_url.contains("/segment"))
            {
                return ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE);
            }

            let source = if !self.source_url.is_empty() {
                self.source_url.as_str()
            } else {
                ""
            };

            let blocked = engine_lock
                .read()
                .map(|engine| {
                    engine.should_block_with_method(
                        &req_url,
                        source,
                        res_type,
                        if method.is_empty() { "GET" } else { &method },
                    )
                })
                .unwrap_or(false);

            if blocked {
                let mut task = IncrementBlockedTask::new(self.tab_id);
                post_task(ThreadId::UI, Some(&mut task));
                return ReturnValue::from(sys::cef_return_value_t::RV_CANCEL);
            }

            ReturnValue::from(sys::cef_return_value_t::RV_CONTINUE)
        }
    }
}

wrap_display_handler! {
    struct OxynDisplayHandler {
        tab_id: TabId,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let is_main = frame.is_some_and(|f| f.is_main() != 0);
            if !is_main {
                return;
            }
            let url = url.map(CefString::to_string).unwrap_or_default();
            tabs::update_tab_address(self.tab_id, url);
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let title = title.map(CefString::to_string).unwrap_or_default();
            tabs::update_tab_title(self.tab_id, title);
        }

        fn on_favicon_urlchange(
            &self,
            browser: Option<&mut Browser>,
            icon_urls: Option<&mut CefStringList>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let first = icon_urls.and_then(|list| {
                list.clone().into_iter().find(|u| {
                    let lower = u.to_ascii_lowercase();
                    lower.starts_with("https://") || lower.starts_with("http://")
                })
            });
            tabs::update_tab_favicon(self.tab_id, first.clone());
            if let Some(url) = first
                && !tabs::has_cached_favicon(&url)
                && let Some(b) = browser
                && let Some(host) = b.host()
            {
                let cef_url = CefString::from(url.as_str());
                let mut cb = OxynFaviconCallback::new(self.tab_id, url);
                host.download_image(Some(&cef_url), 1, 32, 0, Some(&mut cb));
            }
        }

        fn on_fullscreen_mode_change(
            &self,
            _browser: Option<&mut Browser>,
            fullscreen: ::std::os::raw::c_int,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::set_tab_content_fullscreen(self.tab_id, fullscreen != 0);
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let msg = message.map(CefString::to_string).unwrap_or_default();
            if let Some(payload) = msg.strip_prefix(SLEEP_PROBE_PREFIX) {
                let mut parts = payload.split(':');
                let audible = parts.next() == Some("1");
                let scroll_y = parts
                    .next()
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                tabs::handle_sleep_probe_result(self.tab_id, audible, scroll_y);
                return 1;
            }
            0
        }

        fn on_loading_progress_change(&self, _browser: Option<&mut Browser>, progress: f64) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::set_tab_load_progress(self.tab_id, progress as f32);
        }
    }
}

fn inject_cosmetic_css(frame: &mut Frame, page_url: &str) {
    let css = adblock_engine()
        .and_then(|lock| lock.read().ok())
        .and_then(|eng| eng.cosmetic_css_for_url(page_url));
    let Some(css) = css else {
        return;
    };
    let Ok(css_json) = serde_json::to_string(&css) else {
        return;
    };
    let script = format!(
        "(function(){{\
            var id='oxyn-cosmetic-filter';\
            var apply=function(){{\
                var root=document.head||document.documentElement;\
                if(!root)return;\
                var el=document.getElementById(id);\
                if(!el){{el=document.createElement('style');el.id=id;root.appendChild(el);}}\
                el.textContent={css_json};\
            }};\
            if(document.head||document.documentElement)apply();\
            else document.addEventListener('DOMContentLoaded',apply,{{once:true}});\
        }})();"
    );
    let js = CefString::from(script.as_str());
    let script_url = CefString::from("vela://cosmetic-filter");
    frame.execute_java_script(Some(&js), Some(&script_url), 0);
}

wrap_load_handler! {
    struct OxynLoadHandler {
        tab_id: TabId,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            tabs::update_tab_loading(
                self.tab_id,
                is_loading != 0,
                can_go_back != 0,
                can_go_forward != 0,
            );
            if is_loading == 0 {
                let (url, title) = tabs::with_state(|s| {
                    s.manager
                        .get(self.tab_id)
                        .map(|t| (t.url.clone(), t.title.clone()))
                        .unwrap_or_default()
                });
                tabs::record_history(&url, &title);
            }
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            if let Some(frame) = frame {
                let frame_url = CefString::from(&frame.url()).to_string();
                inject_cosmetic_css(frame, &frame_url);
            }
        }

        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: ::std::os::raw::c_int,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let Some(frame) = frame else {
                return;
            };
            let frame_url = CefString::from(&frame.url()).to_string();
            inject_cosmetic_css(frame, &frame_url);

            // Saved-password autofill works in the main frame and in login
            // iframes (SPA/multi-step forms re-render after load, so the
            // injected script observes DOM mutations for a short window).
            if (frame_url.starts_with("https://") || frame_url.starts_with("http://"))
                && let Some((user, pass)) = tabs::credentials_for_origin(&frame_url).first()
                && let Ok(user_json) = serde_json::to_string(user)
                && let Ok(pass_json) = serde_json::to_string(pass)
            {
                    let template = r#"(function(){
                        if(window.__velaAutofillActive)return;
                        window.__velaAutofillActive=true;
                        var u=__USER_JSON__,p=__PASS_JSON__;
                        var observer=null,timer=null,deadline=Date.now()+20000;
                        function stop(){window.__velaAutofillActive=false;if(observer){try{observer.disconnect();}catch(_){}}observer=null;if(timer){clearInterval(timer);timer=null;}}
                        function fill(el,val){
                            if(!el||el.value||el.disabled||el.readOnly)return false;
                            try{
                                var proto=(el.tagName==='TEXTAREA')?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;
                                var d=Object.getOwnPropertyDescriptor(proto,'value');
                                if(d&&d.set)d.set.call(el,val);else el.value=val;
                                el.dispatchEvent(new Event('input',{bubbles:true}));
                                el.dispatchEvent(new Event('change',{bubbles:true}));
                                return true;
                            }catch(_){return false;}
                        }
                        function pickPassword(){
                            var list=document.querySelectorAll('input[type="password"]:not([disabled]):not([readonly])');
                            var fallback=null;
                            for(var i=0;i<list.length;i++){
                                var el=list[i];
                                if(el.getClientRects().length){return el;}
                                if(!fallback)fallback=el;
                            }
                            return fallback;
                        }
                        function tryFill(){
                            if(Date.now()>deadline){stop();return;}
                            var pw=pickPassword();
                            if(pw&&pw.value){stop();return;}
                            var em=document.querySelector('input[type="email"]:not([disabled]):not([readonly]),input[autocomplete*="username"]:not([disabled]):not([readonly]),input[name*="user" i]:not([type="hidden"]):not([disabled]),input[name*="email" i]:not([type="hidden"]):not([disabled]),input[name*="login" i]:not([type="hidden"]):not([disabled])');
                            var looksLogin=/login|signin|sign-in|auth|account|sso|oauth/i.test(location.pathname+location.hostname);
                            if(em&&(pw||looksLogin)){fill(em,u);}
                            if(pw){fill(pw,p);if(pw.value){stop();}}
                        }
                        function boot(){
                            tryFill();
                            if(!window.__velaAutofillActive)return;
                            try{
                                observer=new MutationObserver(function(){tryFill();});
                                observer.observe(document.documentElement||document,{childList:true,subtree:true});
                            }catch(_){}
                            timer=setInterval(tryFill,500);
                        }
                        if(document.readyState==='loading'){document.addEventListener('DOMContentLoaded',boot,{once:true});}
                        else{boot();}
                    })();"#;
                    let js = template
                        .replace("__USER_JSON__", &user_json)
                        .replace("__PASS_JSON__", &pass_json);
                    let cef_js = CefString::from(js.as_str());
                    let script_url = CefString::from("vela://autofill");
                    frame.execute_java_script(Some(&cef_js), Some(&script_url), 0);
            }

            if frame.is_main() == 0 {
                return;
            }
            if let Some(scroll_y) = tabs::take_pending_scroll_y(self.tab_id)
                && scroll_y > 0
            {
                let js = CefString::from(format!("window.scrollTo(0, {scroll_y});").as_str());
                let script_url = CefString::from("vela://restore-scroll");
                frame.execute_java_script(Some(&js), Some(&script_url), 0);
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let code = sys::cef_errorcode_t::from(error_code);
            if code == sys::cef_errorcode_t::ERR_ABORTED {
                return;
            }

            let Some(frame) = frame else {
                return;
            };
            // Only show a friendly error page for the main frame; sub-frame
            // errors (e.g. a broken ad iframe) should not replace the iframe
            // content with a full-page error.
            if frame.is_main() == 0 {
                return;
            }

            if let Some((http_url, host)) = tabs::take_pending_http_upgrade(self.tab_id) {
                let warn_url = format!(
                    "vela://https-warning?url={}&host={}",
                    percent_encode_component(&http_url),
                    percent_encode_component(&host)
                );
                let cef_warn = CefString::from(warn_url.as_str());
                frame.load_url(Some(&cef_warn));
                return;
            }

            let error_text = error_text.map(CefString::to_string).unwrap_or_default();
            let failed_url = failed_url.map(CefString::to_string).unwrap_or_default();
            if failed_url.is_empty() {
                // No URL available (e.g. about:blank navigation failure); do nothing.
                return;
            }
            let html = format!(
                "<html><body style='font-family:Segoe UI,sans-serif;background:#14171c;color:#e6edf3;padding:32px;'>\
                <h2>Failed to load page</h2>\
                <p><b>URL:</b> {}</p>\
                <p><b>Error:</b> {} ({})</p>\
                </body></html>",
                escape_html(&failed_url),
                escape_html(&error_text),
                code as i32
            );
            let encoded = CefString::from(&base64_encode(Some(html.as_bytes())));
            let uri = CefString::from(&uriencode(Some(&encoded), 0)).to_string();
            let data_url = CefString::from(format!("data:text/html;base64,{uri}").as_str());
            frame.load_url(Some(&data_url));
        }
    }
}

wrap_task! {
    struct OpenTabTask {
        url: String,
    }

    impl Task {
        fn execute(&self) {
            tabs::open_new_tab(Some(&self.url));
        }
    }
}

/// Synthetic ids for OAuth/SSO popup windows. They live in a separate range so
/// they can never collide with `TabManager` tab ids.
static NEXT_POPUP_ID: AtomicU32 = AtomicU32::new(0x8000_0000);

thread_local! {
    static POPUP_BROWSERS: RefCell<HashMap<u64, Browser>> = RefCell::new(HashMap::new());
}

fn allocate_popup_id() -> TabId {
    TabId(NEXT_POPUP_ID.fetch_add(1, Ordering::Relaxed))
}

fn track_popup_browser(browser: &Browser) {
    let id = browser.identifier() as u64;
    POPUP_BROWSERS.with(|m| {
        m.borrow_mut().insert(id, browser.clone());
    });
}

fn untrack_popup_browser(browser: Option<&mut Browser>) {
    if let Some(b) = browser {
        let id = b.identifier() as u64;
        POPUP_BROWSERS.with(|m| {
            m.borrow_mut().remove(&id);
        });
    } else {
        POPUP_BROWSERS.with(|m| m.borrow_mut().clear());
    }
}

/// Requests all open native popups (OAuth/SSO windows) to close when the main
/// window exits. Returns `true` when every popup accepted the close request.
pub fn close_all_popups() -> bool {
    let browsers: Vec<Browser> = POPUP_BROWSERS.with(|m| {
        let borrowed = m.borrow();
        borrowed.values().cloned().collect()
    });
    let mut all_ready = true;
    for browser in browsers {
        if let Some(host) = browser.host()
            && host.try_close_browser() == 0
        {
            all_ready = false;
        }
    }
    all_ready
}

wrap_life_span_handler! {
    struct OxynLifeSpanHandler {
        tab_id: TabId,
        popup: bool,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            let Some(browser) = browser.cloned() else {
                return;
            };
            let child_hwnd: HWND = browser
                .host()
                .map(|h| {
                    if crate::theme::detect_screen_reader_active() {
                        h.set_accessibility_state(cef::State::ENABLED);
                    }
                    h.window_handle().0.cast()
                })
                .unwrap_or(std::ptr::null_mut());
            if self.popup {
                // Native popup window (OAuth/SSO). Do not attach it to any tab
                // runtime; it owns its own top-level window and opener relationship.
                track_popup_browser(&browser);
                return;
            }
            tabs::attach_browser(self.tab_id, browser, child_hwnd);
        }

        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let url = target_url.map(CefString::to_string).unwrap_or_default();
            let lower = url.trim_start().to_ascii_lowercase();
            // A web page must not be able to open internal pages in a new tab
            // (spoofing / forced state changes) or script URLs through a popup.
            if !url.is_empty()
                && (crate::scheme::is_internal_oxyn_url(&url)
                    || lower.starts_with("javascript:")
                    || lower.starts_with("data:"))
            {
                eprintln!("[oxyn] Blocked popup to disallowed scheme/URL");
                return 1;
            }
            // Preserve native popup windows for OAuth/SSO flows (`window.opener`)
            // when the page explicitly requests `WindowOpenDisposition::NEW_POPUP`.
            // Give the popup a dedicated client so its lifecycle handlers never
            // overwrite the opener tab's browser/HWND.
            if target_disposition == WindowOpenDisposition::NEW_POPUP
                && (url.is_empty()
                    || lower.starts_with("https://")
                    || lower.starts_with("http://")
                    || lower == "about:blank")
            {
                if let Some(slot) = client {
                    *slot = Some(OxynClient::new(allocate_popup_id(), true));
                }
                return 0;
            }
            if !url.is_empty() {
                // on_before_popup runs on the CEF IO thread; marshal UI state mutation to the UI thread.
                let mut task = OpenTabTask::new(url);
                post_task(ThreadId::UI, Some(&mut task));
            }
            // Cancel the standalone popup window because we opened a tab instead.
            1
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            if self.popup {
                // Let CEF destroy the standalone popup window.
                return 1;
            }
            tabs::handle_do_close(self.tab_id, browser)
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            debug_assert_ne!(currently_on(ThreadId::UI), 0);
            if self.popup {
                untrack_popup_browser(browser);
                return;
            }
            tabs::handle_browser_closed(self.tab_id);
        }
    }
}

pub fn create_browser_for_tab(tab_id: TabId, parent_hwnd: HWND, bounds: &Rect, url: &str) {
    let parent_handle = sys::HWND(parent_hwnd.cast());
    let window_info = WindowInfo {
        runtime_style: RuntimeStyle::ALLOY,
        ..Default::default()
    }
    .set_as_child(parent_handle, bounds);

    let settings = BrowserSettings::default();
    let mut client = OxynClient::new(tab_id, false);
    let cef_url = CefString::from(url);

    browser_host_create_browser(
        Some(&window_info),
        Some(&mut client),
        Some(&cef_url),
        Some(&settings),
        None,
        None,
    );
}

pub fn run_sleep_probe(browser: &Browser) {
    if let Some(frame) = browser.main_frame() {
        let js = CefString::from(
            "(function(){try{var m=Array.from(document.querySelectorAll('audio,video')).some(function(e){return !e.paused&&!e.ended&&!e.muted&&e.readyState>2;});console.log('__OXYN_SLEEP_PROBE__:'+(m?1:0)+':'+Math.round(window.scrollY||0));}catch(_){console.log('__OXYN_SLEEP_PROBE__:0:0');}})();",
        );
        let script_url = CefString::from("vela://sleep-probe");
        frame.execute_java_script(Some(&js), Some(&script_url), 0);
    }
}

fn map_resource_type(resource_type: ResourceType) -> &'static str {
    match sys::cef_resource_type_t::from(resource_type) {
        sys::cef_resource_type_t::RT_MAIN_FRAME => "main_frame",
        sys::cef_resource_type_t::RT_SUB_FRAME => "sub_frame",
        sys::cef_resource_type_t::RT_STYLESHEET => "stylesheet",
        sys::cef_resource_type_t::RT_SCRIPT => "script",
        sys::cef_resource_type_t::RT_IMAGE => "image",
        sys::cef_resource_type_t::RT_FONT_RESOURCE => "font",
        sys::cef_resource_type_t::RT_OBJECT => "object",
        sys::cef_resource_type_t::RT_MEDIA => "media",
        sys::cef_resource_type_t::RT_XHR => "xmlhttprequest",
        sys::cef_resource_type_t::RT_PING => "ping",
        sys::cef_resource_type_t::RT_CSP_REPORT => "csp_report",
        _ => "other",
    }
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}


wrap_find_handler! {
    struct OxynFindHandler {
        tab_id: TabId,
    }

    impl FindHandler {
        fn on_find_result(
            &self,
            _browser: Option<&mut Browser>,
            _identifier: ::std::os::raw::c_int,
            count: ::std::os::raw::c_int,
            _selection_rect: Option<&Rect>,
            active_match_ordinal: ::std::os::raw::c_int,
            _final_update: ::std::os::raw::c_int,
        ) {
            window::update_find_status(self.tab_id, active_match_ordinal, count);
        }
    }
}

wrap_permission_handler! {
    struct OxynPermissionHandler {
        tab_id: TabId,
    }

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback else {
                return 0;
            };
            let origin_raw = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            let Some(origin) = oxyn_core::permissions::PermissionStore::origin_key(&origin_raw) else {
                cb.cont(0);
                return 1;
            };
            let mut kinds = Vec::new();
            if (requested_permissions & (sys::cef_media_access_permission_types_t::CEF_MEDIA_PERMISSION_DEVICE_VIDEO_CAPTURE as u32)) != 0 {
                kinds.push(oxyn_core::permissions::PermissionKind::Camera);
            }
            if (requested_permissions & (sys::cef_media_access_permission_types_t::CEF_MEDIA_PERMISSION_DEVICE_AUDIO_CAPTURE as u32)) != 0 {
                kinds.push(oxyn_core::permissions::PermissionKind::Microphone);
            }
            if kinds.is_empty() {
                cb.cont(0);
                return 1;
            }
            for kind in kinds {
                let allowed = resolve_site_permission(&origin, kind);
                if !allowed {
                    cb.cont(0);
                    return 1;
                }
            }
            cb.cont(requested_permissions);
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback else {
                return 0;
            };
            let origin_raw = requesting_origin.map(|s| s.to_string()).unwrap_or_default();
            let Some(origin) = oxyn_core::permissions::PermissionStore::origin_key(&origin_raw) else {
                cb.cont(PermissionRequestResult::from(
                    sys::cef_permission_request_result_t::CEF_PERMISSION_RESULT_DENY,
                ));
                return 1;
            };

            let kind = if (requested_permissions
                & (sys::cef_permission_request_types_t::CEF_PERMISSION_TYPE_GEOLOCATION as u32))
                != 0
            {
                Some(oxyn_core::permissions::PermissionKind::Geolocation)
            } else if (requested_permissions
                & (sys::cef_permission_request_types_t::CEF_PERMISSION_TYPE_NOTIFICATIONS as u32))
                != 0
            {
                Some(oxyn_core::permissions::PermissionKind::Notifications)
            } else if (requested_permissions
                & (sys::cef_permission_request_types_t::CEF_PERMISSION_TYPE_CAMERA_STREAM as u32))
                != 0
            {
                Some(oxyn_core::permissions::PermissionKind::Camera)
            } else if (requested_permissions
                & (sys::cef_permission_request_types_t::CEF_PERMISSION_TYPE_MIC_STREAM as u32))
                != 0
            {
                Some(oxyn_core::permissions::PermissionKind::Microphone)
            } else {
                None
            };

            let Some(k) = kind else {
                cb.cont(PermissionRequestResult::from(
                    sys::cef_permission_request_result_t::CEF_PERMISSION_RESULT_DENY,
                ));
                return 1;
            };

            let allowed = resolve_site_permission(&origin, k);
            let res = if allowed {
                sys::cef_permission_request_result_t::CEF_PERMISSION_RESULT_ACCEPT
            } else {
                sys::cef_permission_request_result_t::CEF_PERMISSION_RESULT_DENY
            };
            cb.cont(PermissionRequestResult::from(res));
            1
        }
    }
}

fn resolve_site_permission(origin: &str, kind: oxyn_core::permissions::PermissionKind) -> bool {
    if let Some(decision) = tabs::get_permission(origin, kind) {
        return decision == oxyn_core::permissions::PermissionDecision::Allow;
    }
    let allowed = window::confirm_yes_no(
        "Site Permission Request",
        &format!(
            "Allow {origin} to access {}?\n\nYour choice will be remembered for this site (editable in Settings).",
            kind.label()
        ),
    );
    tabs::set_permission(
        origin,
        kind,
        if allowed {
            oxyn_core::permissions::PermissionDecision::Allow
        } else {
            oxyn_core::permissions::PermissionDecision::Deny
        },
    );
    allowed
}

const CTX_BACK: i32 = 26500;
const CTX_RELOAD: i32 = 26501;
const CTX_COPY_LINK: i32 = 26502;
const CTX_OPEN_NEW_TAB: i32 = 26503;
const CTX_INSPECT: i32 = 26504;
const CTX_SAVE_PDF: i32 = 26505;

wrap_download_image_callback! {
    struct OxynFaviconCallback {
        tab_id: TabId,
        url: String,
    }

    impl DownloadImageCallback {
        fn on_download_image_finished(
            &self,
            _image_url: Option<&CefString>,
            _http_status_code: ::std::os::raw::c_int,
            image: Option<&mut Image>,
        ) {
            let Some(img) = image else {
                return;
            };
            if img.is_empty() != 0 {
                return;
            }
            let mut w: ::std::os::raw::c_int = 0;
            let mut h: ::std::os::raw::c_int = 0;
            let Some(bin) = img.as_bitmap(
                1.0,
                ColorType::from(sys::cef_color_type_t::CEF_COLOR_TYPE_BGRA_8888),
                AlphaType::from(sys::cef_alpha_type_t::CEF_ALPHA_TYPE_PREMULTIPLIED),
                Some(&mut w),
                Some(&mut h),
            ) else {
                return;
            };
            if !(1..=128).contains(&w) || !(1..=128).contains(&h) {
                return;
            }
            let expected = (w as usize) * (h as usize) * 4;
            if bin.size() < expected {
                return;
            }
            let mut buf = vec![0u8; expected];
            let copied = bin.data(Some(&mut buf), 0);
            if copied == expected {
                tabs::store_tab_favicon_bitmap(
                    self.tab_id,
                    self.url.clone(),
                    w as u32,
                    h as u32,
                    buf,
                );
            }
        }
    }
}

wrap_pdf_print_callback! {
    pub struct OxynPdfPrintCallback {
        download_id: u32,
        url: String,
        file_name: String,
        full_path: String,
    }

    impl PdfPrintCallback {
        fn on_pdf_print_finished(&self, _path: Option<&CefString>, ok: ::std::os::raw::c_int) {
            if ok != 0 {
                let size = std::fs::metadata(&self.full_path)
                    .map(|m| m.len() as i64)
                    .unwrap_or(0);
                tabs::upsert_download(
                    self.download_id,
                    &self.url,
                    &self.file_name,
                    &self.full_path,
                    size,
                    size,
                    oxyn_core::downloads::DownloadStatus::Completed,
                );
            } else {
                tabs::upsert_download(
                    self.download_id,
                    &self.url,
                    &self.file_name,
                    &self.full_path,
                    0,
                    0,
                    oxyn_core::downloads::DownloadStatus::Cancelled,
                );
                window::show_info_dialog(
                    "Save as PDF",
                    "Could not write the PDF file to the selected location.",
                );
            }
        }
    }
}

wrap_context_menu_handler! {
    struct OxynContextMenuHandler {
        tab_id: TabId,
    }

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let Some(m) = model else {
                return;
            };
            let _ = m.clear();
            let back = CefString::from("Back");
            let reload = CefString::from("Reload");
            let save_pdf = CefString::from("Save as PDF...");
            let _ = m.add_item(CTX_BACK, Some(&back));
            let _ = m.add_item(CTX_RELOAD, Some(&reload));
            let _ = m.add_item(CTX_SAVE_PDF, Some(&save_pdf));

            if let Some(p) = params {
                let link = CefString::from(&p.link_url()).to_string();
                if !link.is_empty() {
                    let _ = m.add_separator();
                    let open_new = CefString::from("Open Link in New Tab");
                    let copy_link = CefString::from("Copy Link Address");
                    let _ = m.add_item(CTX_OPEN_NEW_TAB, Some(&open_new));
                    let _ = m.add_item(CTX_COPY_LINK, Some(&copy_link));
                }
            }

            if tabs::with_state(|s| s.config.developer_mode) {
                let _ = m.add_separator();
                let inspect = CefString::from("Inspect Element");
                let _ = m.add_item(CTX_INSPECT, Some(&inspect));
            }
        }

        fn on_context_menu_command(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            command_id: ::std::os::raw::c_int,
            _event_flags: EventFlags,
        ) -> ::std::os::raw::c_int {
            match command_id {
                CTX_BACK => {
                    tabs::go_back_active();
                    1
                }
                CTX_RELOAD => {
                    tabs::reload_active();
                    1
                }
                CTX_SAVE_PDF => {
                    tabs::save_active_tab_as_pdf();
                    1
                }
                CTX_COPY_LINK => {
                    if let Some(p) = params {
                        let link = CefString::from(&p.link_url()).to_string();
                        if !link.is_empty() {
                            window::copy_text_to_clipboard(&link);
                        }
                    }
                    1
                }
                CTX_OPEN_NEW_TAB => {
                    if let Some(p) = params {
                        let link = CefString::from(&p.link_url()).to_string();
                        if !link.is_empty() {
                            tabs::open_new_tab(Some(&link));
                        }
                    }
                    1
                }
                CTX_INSPECT => {
                    if tabs::with_state(|s| s.config.developer_mode)
                        && let Some(b) = browser
                        && let Some(host) = b.host()
                    {
                        let wi = WindowInfo {
                            style: 0x10CF_0000, // WS_OVERLAPPEDWINDOW | WS_VISIBLE
                            bounds: Rect {
                                x: 100,
                                y: 100,
                                width: 900,
                                height: 640,
                            },
                            ..Default::default()
                        };
                        let settings = BrowserSettings::default();
                        let inspect_pt = params
                            .map(|p| Point {
                                x: p.xcoord(),
                                y: p.ycoord(),
                            })
                            .unwrap_or_default();
                        host.show_dev_tools(Some(&wi), None, Some(&settings), Some(&inspect_pt));
                    }
                    1
                }
                _ => 0,
            }
        }
    }
}

wrap_cookie_access_filter! {
    struct OxynCookieAccessFilter;

    impl CookieAccessFilter {
        fn can_send_cookie(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _cookie: Option<&Cookie>,
        ) -> ::std::os::raw::c_int {
            cookie_allowed_for_request(request)
        }

        fn can_save_cookie(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _response: Option<&mut Response>,
            _cookie: Option<&Cookie>,
        ) -> ::std::os::raw::c_int {
            cookie_allowed_for_request(request)
        }
    }
}

fn cookie_allowed_for_request(request: Option<&mut Request>) -> ::std::os::raw::c_int {
    let Some(req) = request else {
        return 1;
    };
    let req_url = CefString::from(&req.url()).to_string();
    let fp_url = CefString::from(&req.first_party_for_cookies()).to_string();
    let Some(lock) = COOKIE_POLICY.get() else {
        return 1;
    };
    let allowed = lock
        .read()
        .map(|p| p.is_cookie_allowed(&req_url, &fp_url))
        .unwrap_or(true);
    i32::from(allowed)
}

fn is_trusted_media_cdn(raw_url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    oxyn_core::privacy::is_trusted_media_cdn_host(host)
}

fn same_origin_url(a: &str, b: &str) -> bool {
    let (Ok(ua), Ok(ub)) = (url::Url::parse(a), url::Url::parse(b)) else {
        return false;
    };
    ua.scheme() == ub.scheme()
        && ua.host_str() == ub.host_str()
        && ua.port_or_known_default() == ub.port_or_known_default()
}

fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
