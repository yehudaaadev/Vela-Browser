use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Duration, Instant},
};

use cef::{Browser, ImplBrowser, ImplBrowserHost, ImplFrame};
pub use oxyn_tabs::{TabId, TabSleepState};
use oxyn_tabs::TabManager;
use windows_sys::Win32::Foundation::HWND;

use crate::{cef_app, config::{self, AppConfig}, window};

#[derive(Default)]
pub struct TabRuntime {
    pub browser: Option<Browser>,
    pub hwnd: Option<HWND>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub pending_restore_scroll_y: Option<u32>,
    pub sleeping_in_progress: bool,
    pub probe_sent_at: Option<Instant>,
}

#[derive(Default)]
pub struct ToolbarHandles {
    pub back: HWND,
    pub forward: HWND,
    pub reload: HWND,
    pub address: HWND,
    pub pin: HWND,
    pub shield: HWND,
    pub new_tab: HWND,
    pub font: isize,
}

pub struct TabStripWidgets {
    pub id: TabId,
    pub select_btn: HWND,
    pub close_btn: HWND,
}

pub struct BrowserState {
    pub main_hwnd: HWND,
    pub toolbar: ToolbarHandles,
    pub tab_widgets: Vec<TabStripWidgets>,
    pub manager: TabManager,
    pub runtime: HashMap<TabId, TabRuntime>,
    pub config: AppConfig,
    pub closing_window: bool,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            main_hwnd: std::ptr::null_mut(),
            toolbar: ToolbarHandles::default(),
            tab_widgets: Vec::new(),
            manager: TabManager::new(Duration::from_secs(oxyn_tabs::DEFAULT_SLEEP_TIMEOUT_SECS)),
            runtime: HashMap::new(),
            config: AppConfig {
                search_engine_template: config::DEFAULT_SEARCH_TEMPLATE.to_string(),
                start_urls: Vec::new(),
                sleep_timeout_secs: oxyn_tabs::DEFAULT_SLEEP_TIMEOUT_SECS,
                adblock_enabled: true,
                allowlist: Vec::new(),
                update_filters: false,
            },
            closing_window: false,
        }
    }
}

thread_local! {
    static STATE: RefCell<BrowserState> = RefCell::new(BrowserState::default());
}

pub fn with_state<R>(f: impl FnOnce(&BrowserState) -> R) -> R {
    STATE.with(|s| f(&s.borrow()))
}

pub fn with_state_mut<R>(f: impl FnOnce(&mut BrowserState) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

pub fn init_config(cfg: AppConfig) {
    with_state_mut(|s| {
        s.manager
            .set_sleep_timeout(Duration::from_secs(cfg.sleep_timeout_secs));
        s.config = cfg;
    });
}

pub fn open_startup_tabs() {
    let urls = with_state(|s| s.config.start_urls.clone());
    if urls.is_empty() {
        open_new_tab(None);
    } else {
        for url in urls {
            open_new_tab(Some(&url));
        }
    }
}

pub fn open_new_tab(url: Option<&str>) {
    let now = Instant::now();
    let (tab_id, parent_hwnd, target_url, prev_hwnd) = with_state_mut(|s| {
        let target_url = url
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| config::START_PAGE_URL.to_string());

        let prev_hwnd = s
            .manager
            .active_tab()
            .and_then(|active| s.runtime.get(&active))
            .and_then(|r| r.hwnd);

        let id = s
            .manager
            .open_tab(target_url.clone(), "New Tab".to_string(), now);
        s.runtime.insert(
            id,
            TabRuntime {
                is_loading: true,
                ..Default::default()
            },
        );

        (id, s.main_hwnd, target_url, prev_hwnd)
    });

    if let Some(h) = prev_hwnd
        && !h.is_null()
    {
        window::set_child_visible(h, false);
    }

    window::sync_chrome_ui();
    if config::is_start_page_url(&target_url) {
        window::focus_address_bar();
    }

    if !parent_hwnd.is_null() {
        let bounds = window::browser_bounds(parent_hwnd);
        cef_app::create_browser_for_tab(tab_id, parent_hwnd, &bounds, &target_url);
    }
}

pub fn switch_to_tab(tab_id: TabId) {
    let now = Instant::now();
    let (changed, hide_hwnd, show_hwnd, wake_url, parent_hwnd) = with_state_mut(|s| {
        let prev_hwnd = s
            .manager
            .active_tab()
            .and_then(|active| s.runtime.get(&active))
            .and_then(|r| r.hwnd);

        let Some(wake_opt) = s.manager.activate_tab(tab_id, now) else {
            return (false, None, None, None, std::ptr::null_mut());
        };

        if let Some(wake) = wake_opt {
            let rt = s.runtime.entry(tab_id).or_default();
            rt.browser = None;
            rt.hwnd = None;
            rt.is_loading = true;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.sleeping_in_progress = false;
            rt.probe_sent_at = None;
            rt.pending_restore_scroll_y = (wake.scroll_y > 0).then_some(wake.scroll_y);
            return (true, prev_hwnd, None, Some(wake.url), s.main_hwnd);
        }

        let next_hwnd = s.runtime.get(&tab_id).and_then(|r| r.hwnd);
        (true, prev_hwnd, next_hwnd, None, s.main_hwnd)
    });

    if !changed {
        return;
    }

    if let Some(h) = hide_hwnd
        && !h.is_null()
    {
        window::set_child_visible(h, false);
    }

    if let Some(url) = wake_url {
        if !parent_hwnd.is_null() {
            let bounds = window::browser_bounds(parent_hwnd);
            cef_app::create_browser_for_tab(tab_id, parent_hwnd, &bounds, &url);
        }
    } else if let Some(h) = show_hwnd
        && !h.is_null()
    {
        window::resize_and_show_child(parent_hwnd, h);
    }

    window::sync_chrome_ui();
}

pub fn close_tab(tab_id: TabId) {
    let browser = with_state(|s| s.runtime.get(&tab_id).and_then(|r| r.browser.clone()));

    if let Some(browser) = browser {
        if let Some(host) = browser.host() {
            host.close_browser(0);
        }
        return;
    }

    // Slept tab or tab closed before on_after_created has no live CEF browser.
    remove_tab_record(tab_id);
}

pub fn close_active_tab() {
    let active = with_state(|s| s.manager.active_tab());
    if let Some(id) = active {
        close_tab(id);
    }
}

pub fn toggle_pin_active() {
    let changed = with_state_mut(|s| {
        let active = s.manager.active_tab()?;
        s.manager.toggle_pin(active)
    });
    if changed.is_some() {
        window::sync_chrome_ui();
    }
}

pub fn toggle_allowlist_active() {
    let host_opt = with_state(|s| {
        let active = s.manager.active_tab()?;
        let url = &s.manager.get(active)?.url;
        oxyn_adblock::extract_host(url)
    });
    let Some(host) = host_opt else {
        return;
    };
    let Some(engine_lock) = cef_app::adblock_engine() else {
        return;
    };

    let updated_allowlist = if let Ok(mut engine) = engine_lock.write() {
        engine.toggle_allowlist(&host);
        Some(engine.allowlisted_hosts())
    } else {
        None
    };

    if let Some(allowlist) = updated_allowlist {
        let persisted = with_state_mut(|s| {
            s.config.allowlist = allowlist.clone();
            s.config.to_persisted(allowlist)
        });
        config::save_persisted_config(&config::config_file_path(), &persisted);
        window::sync_nav_buttons();
        reload_active();
    }
}

pub fn navigate_active_tab(raw_input: &str) {
    let (browser, url) = with_state_mut(|s| {
        let url = config::resolve_address_input(raw_input, &s.config.search_engine_template);
        let active = s.manager.active_tab();
        if let Some(id) = active
            && let Some(tab) = s.manager.get_mut(id)
        {
            tab.url = url.clone();
        }
        let browser = active.and_then(|id| s.runtime.get(&id)).and_then(|r| r.browser.clone());
        (browser, url)
    });

    if let Some(browser) = browser
        && let Some(frame) = browser.main_frame()
    {
        let cef_url = cef::CefString::from(url.as_str());
        frame.load_url(Some(&cef_url));
    }
}

pub fn go_back_active() {
    let browser = with_state(|s| {
        s.manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.browser.clone())
    });
    if let Some(b) = browser
        && b.can_go_back() != 0
    {
        b.go_back();
    }
}

pub fn go_forward_active() {
    let browser = with_state(|s| {
        s.manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.browser.clone())
    });
    if let Some(b) = browser
        && b.can_go_forward() != 0
    {
        b.go_forward();
    }
}

pub fn reload_active() {
    let (browser, is_loading) = with_state(|s| {
        s.manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .map(|r| (r.browser.clone(), r.is_loading))
            .unwrap_or((None, false))
    });
    if let Some(b) = browser {
        if is_loading {
            b.stop_load();
        } else {
            b.reload();
        }
    }
}

pub fn attach_browser(tab_id: TabId, browser: Browser, child_hwnd: HWND) {
    let (is_active, parent_hwnd) = with_state_mut(|s| {
        let rt = s.runtime.entry(tab_id).or_default();
        rt.browser = Some(browser);
        rt.hwnd = Some(child_hwnd);
        rt.sleeping_in_progress = false;
        rt.probe_sent_at = None;
        (s.manager.active_tab() == Some(tab_id), s.main_hwnd)
    });

    if is_active {
        window::resize_and_show_child(parent_hwnd, child_hwnd);
    } else {
        window::set_child_visible(child_hwnd, false);
    }
    window::sync_chrome_ui();
}

pub fn update_tab_address(tab_id: TabId, url: String) {
    let is_active = with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(tab_id) {
            tab.url = url;
        }
        s.manager.active_tab() == Some(tab_id)
    });
    if is_active {
        window::sync_address_bar(false);
        window::sync_nav_buttons();
    }
}

pub fn update_tab_title(tab_id: TabId, title: String) {
    with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(tab_id) {
            tab.title = if title.trim().is_empty() {
                "New Tab".to_string()
            } else {
                title
            };
        }
    });
    window::sync_chrome_ui();
}

pub fn update_tab_favicon(tab_id: TabId, favicon: Option<String>) {
    with_state_mut(|s| {
        s.manager.set_favicon(tab_id, favicon);
    });
}

pub fn update_tab_loading(tab_id: TabId, is_loading: bool, can_go_back: bool, can_go_forward: bool) {
    let is_active = with_state_mut(|s| {
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.is_loading = is_loading;
            rt.can_go_back = can_go_back;
            rt.can_go_forward = can_go_forward;
        }
        s.manager.active_tab() == Some(tab_id)
    });
    if is_active {
        window::sync_nav_buttons();
    }
}

pub fn increment_tab_blocked(tab_id: TabId) {
    let is_active = with_state_mut(|s| {
        s.manager.increment_blocked(tab_id);
        s.manager.active_tab() == Some(tab_id)
    });
    if is_active {
        window::sync_nav_buttons();
    }
}

pub fn reset_tab_blocked(tab_id: TabId) {
    let is_active = with_state_mut(|s| {
        s.manager.reset_blocked(tab_id);
        s.manager.active_tab() == Some(tab_id)
    });
    if is_active {
        window::sync_nav_buttons();
    }
}

pub fn take_pending_scroll_y(tab_id: TabId) -> Option<u32> {
    with_state_mut(|s| s.runtime.get_mut(&tab_id)?.pending_restore_scroll_y.take())
}

pub fn tick_sleep_check() {
    let now = Instant::now();
    let (to_probe, to_sleep_now) = with_state_mut(|s| {
        if s.closing_window {
            return (Vec::new(), Vec::new());
        }
        let eligible = s.manager.tabs_eligible_for_sleep(now);
        let mut to_probe = Vec::new();
        let mut to_sleep_now = Vec::new();

        for id in eligible {
            let Some(rt) = s.runtime.get_mut(&id) else {
                continue;
            };
            if rt.sleeping_in_progress {
                continue;
            }
            let Some(browser) = rt.browser.clone() else {
                continue;
            };
            match rt.probe_sent_at {
                None => {
                    rt.probe_sent_at = Some(now);
                    to_probe.push(browser);
                }
                Some(sent) if now.saturating_duration_since(sent) >= Duration::from_secs(3) => {
                    // Page did not respond to JS probe (e.g. about:blank or busy); sleep with scroll_y = 0.
                    to_sleep_now.push(id);
                }
                Some(_) => {}
            }
        }
        (to_probe, to_sleep_now)
    });

    for browser in to_probe {
        cef_app::run_sleep_probe(&browser);
    }
    for id in to_sleep_now {
        sleep_tab_now(id, 0);
    }
}

pub fn handle_sleep_probe_result(tab_id: TabId, audible: bool, scroll_y: u32) {
    let should_sleep = with_state_mut(|s| {
        s.manager.set_audio_playing(tab_id, audible);
        s.manager.set_scroll_y(tab_id, scroll_y);
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.probe_sent_at = None;
        }
        !audible
            && !s.closing_window
            && s.manager
                .tabs_eligible_for_sleep(Instant::now())
                .contains(&tab_id)
    });

    if should_sleep {
        sleep_tab_now(tab_id, scroll_y);
    }
}

fn sleep_tab_now(tab_id: TabId, scroll_y: u32) {
    let (browser_opt, child_hwnd_opt) = with_state_mut(|s| {
        if !s.manager.mark_slept(tab_id, scroll_y) {
            return (None, None);
        }
        let rt = s.runtime.entry(tab_id).or_default();
        rt.sleeping_in_progress = true;
        rt.probe_sent_at = None;
        (rt.browser.clone(), rt.hwnd)
    });

    if let Some(h) = child_hwnd_opt
        && !h.is_null()
    {
        window::set_child_visible(h, false);
    }

    if let Some(browser) = browser_opt
        && let Some(host) = browser.host()
    {
        host.close_browser(1);
    }

    window::sync_chrome_ui();
}

pub fn handle_browser_closed(tab_id: TabId) {
    let was_sleeping = with_state_mut(|s| {
        if let Some(rt) = s.runtime.get_mut(&tab_id)
            && rt.sleeping_in_progress
        {
            rt.browser = None;
            rt.hwnd = None;
            rt.is_loading = false;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.sleeping_in_progress = false;
            rt.probe_sent_at = None;
            return true;
        }
        false
    });

    if was_sleeping {
        window::sync_chrome_ui();
        return;
    }

    remove_tab_record(tab_id);
}

pub fn remove_tab_record(tab_id: TabId) {
    let now = Instant::now();
    let (main_hwnd, remaining_empty, next_show_hwnd, next_wake) = with_state_mut(|s| {
        s.runtime.remove(&tab_id);
        let next_active = s.manager.close_tab(tab_id, now);

        if s.manager.is_empty() {
            return (s.main_hwnd, true, None, None);
        }

        if let Some(next_id) = next_active {
            if let Some(tab) = s.manager.get_mut(next_id)
                && tab.sleep_state == TabSleepState::Slept
            {
                tab.sleep_state = TabSleepState::Awake;
                tab.blocked_count = 0;
                let url = tab.url.clone();
                let scroll_y = tab.scroll_y;
                let rt = s.runtime.entry(next_id).or_default();
                rt.pending_restore_scroll_y = (scroll_y > 0).then_some(scroll_y);
                return (s.main_hwnd, false, None, Some((next_id, url)));
            }
            let show_hwnd = s.runtime.get(&next_id).and_then(|r| r.hwnd);
            return (s.main_hwnd, false, show_hwnd, None);
        }

        (s.main_hwnd, false, None, None)
    });

    if remaining_empty {
        if !main_hwnd.is_null() {
            window::destroy_main_window(main_hwnd);
        }
        cef::quit_message_loop();
        return;
    }

    if let Some((wake_id, wake_url)) = next_wake {
        if !main_hwnd.is_null() {
            let bounds = window::browser_bounds(main_hwnd);
            cef_app::create_browser_for_tab(wake_id, main_hwnd, &bounds, &wake_url);
        }
    } else if let Some(h) = next_show_hwnd
        && !h.is_null()
    {
        window::resize_and_show_child(main_hwnd, h);
    }
    window::sync_chrome_ui();
}

pub fn has_live_browsers() -> bool {
    with_state(|s| s.runtime.values().any(|r| r.browser.is_some()))
}

pub fn handle_do_close(tab_id: TabId, browser: Option<&mut Browser>) -> i32 {
    let (closing_window, sleeping, fallback_hwnd) = with_state(|s| {
        let rt = s.runtime.get(&tab_id);
        (
            s.closing_window,
            rt.is_some_and(|r| r.sleeping_in_progress),
            rt.and_then(|r| r.hwnd),
        )
    });

    if closing_window && !sleeping {
        return 0;
    }

    // Closing or sleeping an individual tab: destroy only its child HWND so CEF
    // does not send WM_CLOSE to the main top-level window.
    let child_hwnd: HWND = browser
        .and_then(|b| b.host())
        .map(|h| h.window_handle().0.cast())
        .or(fallback_hwnd)
        .unwrap_or(std::ptr::null_mut());
    window::destroy_child_window(child_hwnd);
    1
}

pub fn request_close_all() -> bool {
    let browsers: Vec<Browser> = with_state_mut(|s| {
        s.closing_window = true;
        s.runtime
            .values()
            .filter_map(|r| r.browser.clone())
            .collect()
    });

    if browsers.is_empty() {
        return true;
    }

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
