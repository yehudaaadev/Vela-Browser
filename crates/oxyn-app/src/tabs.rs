use std::cell::RefCell;

use cef::{Browser, ImplBrowser, ImplBrowserHost, ImplFrame};
use windows_sys::Win32::Foundation::HWND;

use crate::{cef_app, config::AppConfig, window};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u32);

pub struct TabState {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub browser: Option<Browser>,
    pub hwnd: Option<HWND>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
}

#[derive(Default)]
pub struct ToolbarHandles {
    pub back: HWND,
    pub forward: HWND,
    pub reload: HWND,
    pub address: HWND,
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
    pub tabs: Vec<TabState>,
    pub active_tab: Option<TabId>,
    pub next_tab_id: u32,
    pub config: AppConfig,
    pub closing_window: bool,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            main_hwnd: std::ptr::null_mut(),
            toolbar: ToolbarHandles::default(),
            tab_widgets: Vec::new(),
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            config: AppConfig {
                search_engine_template: crate::config::DEFAULT_SEARCH_TEMPLATE.to_string(),
                start_url: crate::config::START_PAGE_URL.to_string(),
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

pub fn init_config(config: AppConfig) {
    with_state_mut(|s| s.config = config);
}

pub fn open_new_tab(url: Option<&str>) {
    let (tab_id, parent_hwnd, target_url, prev_hwnd) = with_state_mut(|s| {
        let id = TabId(s.next_tab_id);
        s.next_tab_id += 1;

        let target_url = url
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| s.config.start_url.clone());

        let prev_hwnd = s
            .active_tab
            .and_then(|active| s.tabs.iter().find(|t| t.id == active))
            .and_then(|t| t.hwnd);

        s.tabs.push(TabState {
            id,
            title: "New Tab".to_string(),
            url: target_url.clone(),
            browser: None,
            hwnd: None,
            can_go_back: false,
            can_go_forward: false,
            is_loading: true,
        });
        s.active_tab = Some(id);

        (id, s.main_hwnd, target_url, prev_hwnd)
    });

    if !prev_hwnd.is_null_opt()
        && let Some(h) = prev_hwnd
    {
        window::set_child_visible(h, false);
    }

    window::sync_chrome_ui();
    if crate::config::is_start_page_url(&target_url) {
        window::focus_address_bar();
    }

    if !parent_hwnd.is_null() {
        let bounds = window::browser_bounds(parent_hwnd);
        cef_app::create_browser_for_tab(tab_id, parent_hwnd, &bounds, &target_url);
    }
}

pub fn switch_to_tab(tab_id: TabId) {
    let (changed, hide_hwnd, show_hwnd, parent_hwnd) = with_state_mut(|s| {
        if s.active_tab == Some(tab_id) || !s.tabs.iter().any(|t| t.id == tab_id) {
            return (false, None, None, std::ptr::null_mut());
        }

        let prev_hwnd = s
            .active_tab
            .and_then(|active| s.tabs.iter().find(|t| t.id == active))
            .and_then(|t| t.hwnd);

        s.active_tab = Some(tab_id);
        let next_hwnd = s.tabs.iter().find(|t| t.id == tab_id).and_then(|t| t.hwnd);

        (true, prev_hwnd, next_hwnd, s.main_hwnd)
    });

    if !changed {
        return;
    }

    if let Some(h) = hide_hwnd {
        window::set_child_visible(h, false);
    }
    if let Some(h) = show_hwnd {
        window::resize_and_show_child(parent_hwnd, h);
    }

    window::sync_chrome_ui();
}

pub fn close_tab(tab_id: TabId) {
    let browser = with_state(|s| {
        s.tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.browser.clone())
    });

    if let Some(browser) = browser {
        if let Some(host) = browser.host() {
            host.close_browser(0);
        }
        return;
    }

    // Tab had no attached CEF browser yet (closed before on_after_created).
    remove_tab_record(tab_id);
}

pub fn close_active_tab() {
    let active = with_state(|s| s.active_tab);
    if let Some(id) = active {
        close_tab(id);
    }
}

pub fn navigate_active_tab(raw_input: &str) {
    let (browser, url) = with_state_mut(|s| {
        let url = crate::config::resolve_address_input(raw_input, &s.config.search_engine_template);
        let browser = s
            .active_tab
            .and_then(|active| s.tabs.iter_mut().find(|t| t.id == active))
            .and_then(|t| {
                t.url = url.clone();
                t.browser.clone()
            });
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
        s.active_tab
            .and_then(|active| s.tabs.iter().find(|t| t.id == active))
            .and_then(|t| t.browser.clone())
    });
    if let Some(b) = browser
        && b.can_go_back() != 0
    {
        b.go_back();
    }
}

pub fn go_forward_active() {
    let browser = with_state(|s| {
        s.active_tab
            .and_then(|active| s.tabs.iter().find(|t| t.id == active))
            .and_then(|t| t.browser.clone())
    });
    if let Some(b) = browser
        && b.can_go_forward() != 0
    {
        b.go_forward();
    }
}

pub fn reload_active() {
    let (browser, is_loading) = with_state(|s| {
        s.active_tab
            .and_then(|active| s.tabs.iter().find(|t| t.id == active))
            .map(|t| (t.browser.clone(), t.is_loading))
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
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.browser = Some(browser);
            tab.hwnd = Some(child_hwnd);
        }
        (s.active_tab == Some(tab_id), s.main_hwnd)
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
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.url = url;
        }
        s.active_tab == Some(tab_id)
    });
    if is_active {
        window::sync_address_bar(false);
    }
}

pub fn update_tab_title(tab_id: TabId, title: String) {
    with_state_mut(|s| {
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.title = if title.trim().is_empty() {
                "New Tab".to_string()
            } else {
                title
            };
        }
    });
    window::sync_chrome_ui();
}

pub fn update_tab_loading(tab_id: TabId, is_loading: bool, can_go_back: bool, can_go_forward: bool) {
    let is_active = with_state_mut(|s| {
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.is_loading = is_loading;
            tab.can_go_back = can_go_back;
            tab.can_go_forward = can_go_forward;
        }
        s.active_tab == Some(tab_id)
    });
    if is_active {
        window::sync_nav_buttons();
    }
}

pub fn remove_tab_record(tab_id: TabId) {
    let (main_hwnd, remaining_empty, next_show_hwnd) = with_state_mut(|s| {
        let Some(pos) = s.tabs.iter().position(|t| t.id == tab_id) else {
            return (s.main_hwnd, s.tabs.is_empty(), None);
        };

        let was_active = s.active_tab == Some(tab_id);
        s.tabs.remove(pos);

        if s.tabs.is_empty() {
            s.active_tab = None;
            return (s.main_hwnd, true, None);
        }

        if was_active {
            let next_idx = pos.min(s.tabs.len() - 1);
            s.active_tab = Some(s.tabs[next_idx].id);
            let show_hwnd = s.tabs[next_idx].hwnd;
            return (s.main_hwnd, false, show_hwnd);
        }

        (s.main_hwnd, false, None)
    });

    if remaining_empty {
        if !main_hwnd.is_null() {
            window::destroy_main_window(main_hwnd);
        }
        cef::quit_message_loop();
        return;
    }

    if let Some(h) = next_show_hwnd {
        window::resize_and_show_child(main_hwnd, h);
    }
    window::sync_chrome_ui();
}

pub fn has_tabs() -> bool {
    with_state(|s| !s.tabs.is_empty())
}

pub fn handle_do_close(tab_id: TabId, browser: Option<&mut Browser>) -> i32 {
    let (closing_window, fallback_hwnd) = with_state(|s| {
        let hwnd = s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.hwnd);
        (s.closing_window, hwnd)
    });

    if closing_window {
        return 0;
    }

    // Closing an individual tab: destroy only its child HWND so CEF does not
    // send WM_CLOSE to the main top-level window.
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
        s.tabs.iter().filter_map(|t| t.browser.clone()).collect()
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

trait NullOptExt {
    fn is_null_opt(&self) -> bool;
}

impl NullOptExt for Option<HWND> {
    fn is_null_opt(&self) -> bool {
        matches!(self, None) || matches!(self, Some(h) if h.is_null())
    }
}
