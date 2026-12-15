use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, OnceLock, RwLock},
    time::{Duration, Instant},
};

use cef::{
    Browser, CefString, ImplBrowser, ImplBrowserHost, ImplCookieManager, ImplFrame,
    ImplRequestContext, ImplTask, Registration, Task, ThreadId, WrapTask, currently_on, post_task,
    rc::Rc, wrap_task,
};
use oxyn_agent::{AgentServerConfig, AgentServerHandle, AgentTabInfo, AuditLogger, ElementRef};
use oxyn_core::{
    bookmarks::{Bookmark, BookmarksStore},
    downloads::{DownloadRecord, DownloadStatus},
    history::{HistoryEntry, HistoryRange, HistoryStore},
    permissions::{PermissionDecision, PermissionKind, PermissionStore},
    privacy::HttpsFirstPolicy,
    session::{SessionRestoreMode, SessionState, SessionTab},
};
pub use oxyn_tabs::{TabId, TabSleepState};
use oxyn_tabs::TabManager;
use windows_sys::Win32::Foundation::HWND;

use crate::{
    agent_bridge::OxynBrowserBridge,
    cdp, cef_app,
    config::{self, AppConfig},
    window,
};

#[derive(Default)]
pub struct TabRuntime {
    pub browser: Option<Browser>,
    pub hwnd: Option<HWND>,
    pub dev_tools_reg: Option<Registration>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub pending_restore_scroll_y: Option<u32>,
    pub sleeping_in_progress: bool,
    pub probe_sent_at: Option<Instant>,
    pub agent_controlled: bool,
    pub snapshot_elements: HashMap<String, ElementRef>,
    pub zoom_level: f64,
    /// Renderer died for this tab; the tab shows a local crash page until reloaded.
    pub crashed: bool,
    /// Set when the browser must be recreated with the crash page for this tab.
    pub crash_recreate_url: Option<String>,
}

#[derive(Default)]
pub struct ToolbarHandles {
    pub back: HWND,
    pub forward: HWND,
    pub reload: HWND,
    pub security: HWND,
    pub address: HWND,
    pub pin: HWND,
    pub shield: HWND,
    pub share_ai: HWND,
    pub agent: HWND,
    pub copy_token: HWND,
    pub audit: HWND,
    pub sandbox: HWND,
    pub settings: HWND,
    pub menu: HWND,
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
    pub agent_handle: Option<AgentServerHandle>,
    pub sandbox_active: bool,
    pub closing_window: bool,
    pub bookmarks: BookmarksStore,
    pub history: HistoryStore,
    pub permissions: PermissionStore,
    pub downloads: Vec<DownloadRecord>,
    pub cancelled_downloads: HashSet<u32>,
    pub closed_tabs: Vec<String>,
    pub https_first: HttpsFirstPolicy,
    pub pending_http_upgrade: HashMap<TabId, (String, String)>,
    pub load_waiters: HashMap<TabId, Vec<std::sync::mpsc::SyncSender<()>>>,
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
                memory_pressure_sleep_pct: 80,
                adblock_enabled: true,
                allowlist: Vec::new(),
                update_filters: false,
                agent_enabled: false,
                agent_port: oxyn_agent::DEFAULT_AGENT_PORT,
                agent_allow_screenshot: false,
                agent_allowed_domains: Vec::new(),
                agent_denied_domains: Vec::new(),
                agent_allow_once_ttl_secs: oxyn_agent::DEFAULT_ALLOW_ONCE_TTL_SECS,
                show_audit_log: false,
                no_sandbox: false,
                theme: crate::theme::ThemeMode::System,
                history_enabled: true,
                developer_mode: false,
                session_restore: SessionRestoreMode::Ask,
                block_third_party_cookies: true,
                cookie_exceptions: Vec::new(),
                https_first: true,
                clear_on_exit: false,
                first_run_completed: false,
                locale: "en".to_string(),
                private_window: false,
                safe_mode: false,
            },
            agent_handle: None,
            sandbox_active: false,
            closing_window: false,
            bookmarks: BookmarksStore::default(),
            history: HistoryStore::default(),
            permissions: PermissionStore::default(),
            downloads: Vec::new(),
            cancelled_downloads: HashSet::new(),
            closed_tabs: Vec::new(),
            https_first: HttpsFirstPolicy::new(true),
            pending_http_upgrade: HashMap::new(),
            load_waiters: HashMap::new(),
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

#[derive(Debug, Clone)]
pub struct SharedUiSnapshot {
    pub is_dark: bool,
    pub theme_mode: String,
    pub sandbox_active: bool,
    pub agent_on: bool,
    pub agent_port: u16,
    pub agent_task_paused: bool,
    pub agent_allowed_domains: Vec<String>,
    pub safe_mode: bool,
    pub locale: String,
    pub search_engine: String,
    pub adblock_enabled: bool,
    pub allowlist: Vec<String>,
    pub https_first: bool,
    pub block_third_party_cookies: bool,
    pub clear_on_exit: bool,
    pub history_enabled: bool,
    pub sleep_timeout_secs: u64,
    pub memory_pressure_sleep_pct: u32,
    pub total_blocked_session: u64,
    pub data_dir: String,
}

impl Default for SharedUiSnapshot {
    fn default() -> Self {
        Self {
            is_dark: crate::theme::ThemeMode::System.is_dark(),
            theme_mode: "system".to_string(),
            sandbox_active: false,
            agent_on: false,
            agent_port: oxyn_agent::DEFAULT_AGENT_PORT,
            agent_task_paused: false,
            agent_allowed_domains: Vec::new(),
            safe_mode: false,
            locale: "en".to_string(),
            search_engine: config::DEFAULT_SEARCH_TEMPLATE.to_string(),
            adblock_enabled: true,
            allowlist: Vec::new(),
            https_first: true,
            block_third_party_cookies: true,
            clear_on_exit: false,
            history_enabled: true,
            sleep_timeout_secs: oxyn_tabs::DEFAULT_SLEEP_TIMEOUT_SECS,
            memory_pressure_sleep_pct: 80,
            total_blocked_session: 0,
            data_dir: config::user_data_dir().display().to_string(),
        }
    }
}

static SHARED_UI_SNAPSHOT: OnceLock<RwLock<SharedUiSnapshot>> = OnceLock::new();

fn shared_ui_lock() -> &'static RwLock<SharedUiSnapshot> {
    SHARED_UI_SNAPSHOT.get_or_init(|| RwLock::new(SharedUiSnapshot::default()))
}

/// Thread-safe snapshot for CEF IO-thread scheme handlers (`scheme.rs`).
pub fn shared_ui_snapshot() -> SharedUiSnapshot {
    shared_ui_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// Pushes current UI-thread state into the cross-thread snapshot read by `scheme.rs`.
pub fn sync_shared_ui_snapshot() {
    let snap = with_state(|s| {
        let total_blocked: u64 = s.manager.tabs().iter().map(|t| t.blocked_count as u64).sum();
        SharedUiSnapshot {
            is_dark: s.config.theme.is_dark(),
            theme_mode: s.config.theme.as_str().to_string(),
            sandbox_active: s.sandbox_active,
            agent_on: s.agent_handle.is_some(),
            agent_port: s.config.agent_port,
            agent_task_paused: is_agent_task_paused(),
            agent_allowed_domains: s.config.agent_allowed_domains.clone(),
            safe_mode: s.config.safe_mode,
            locale: s.config.locale.clone(),
            search_engine: s.config.search_engine_template.clone(),
            adblock_enabled: s.config.adblock_enabled,
            allowlist: s.config.allowlist.clone(),
            https_first: s.config.https_first,
            block_third_party_cookies: s.config.block_third_party_cookies,
            clear_on_exit: s.config.clear_on_exit,
            history_enabled: s.config.history_enabled,
            sleep_timeout_secs: s.config.sleep_timeout_secs,
            memory_pressure_sleep_pct: s.config.memory_pressure_sleep_pct,
            total_blocked_session: total_blocked,
            data_dir: config::user_data_dir().display().to_string(),
        }
    });
    if let Ok(mut g) = shared_ui_lock().write() {
        *g = snap;
    }
}

type UiClosure = Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send + 'static>>>>;

wrap_task! {
    struct UiClosureTask {
        func: UiClosure,
    }

    impl Task {
        fn execute(&self) {
            if let Ok(mut guard) = self.func.lock()
                && let Some(f) = guard.take()
            {
                f();
            }
        }
    }
}

fn dispatch_to_ui(f: impl FnOnce() + Send + 'static) {
    if currently_on(ThreadId::UI) != 0 {
        f();
        return;
    }
    let mut task = UiClosureTask::new(Arc::new(std::sync::Mutex::new(Some(Box::new(f)))));
    let _ = post_task(ThreadId::UI, Some(&mut task));
}

pub fn recent_audit_entries(limit: usize) -> Vec<String> {
    AuditLogger::new(config::audit_log_path()).read_recent(limit)
}

pub fn apply_setting_api(key: String, value: String) {
    dispatch_to_ui(move || {
        let mut theme_changed = false;
        with_state_mut(|s| {
            match key.as_str() {
                "theme" => {
                    s.config.theme = crate::theme::ThemeMode::parse(&value);
                    theme_changed = true;
                }
                "locale" => {
                    s.config.locale = crate::i18n::Locale::parse(&value).as_str().to_string();
                }
                "search_engine" => {
                    if value.starts_with("https://") && value.contains("{query}") {
                        s.config.search_engine_template = value;
                    }
                }
                "adblock_enabled" => {
                    s.config.adblock_enabled = value == "true" || value == "1";
                }
                "https_first" => {
                    let on = value == "true" || value == "1";
                    s.config.https_first = on;
                    s.https_first = HttpsFirstPolicy::new(on);
                }
                "block_third_party_cookies" => {
                    s.config.block_third_party_cookies = value == "true" || value == "1";
                }
                "clear_on_exit" => {
                    s.config.clear_on_exit = value == "true" || value == "1";
                }
                "history_enabled" => {
                    let on = value == "true" || value == "1";
                    s.config.history_enabled = on;
                    s.history.enabled = on && !s.config.private_window;
                }
                "sleep_timeout_secs" => {
                    if let Ok(secs) = value.parse::<u64>() {
                        let clamped = secs.clamp(30, 86_400);
                        s.config.sleep_timeout_secs = clamped;
                        s.manager.set_sleep_timeout(Duration::from_secs(clamped));
                    }
                }
                "memory_pressure_sleep_pct" => {
                    if let Ok(pct) = value.parse::<u32>() {
                        s.config.memory_pressure_sleep_pct = pct.min(99);
                    }
                }
                _ => {}
            }
            save_config_if_allowed(&s.config);
        });
        sync_shared_ui_snapshot();
        if theme_changed {
            window::refresh_theme_ui();
        }
    });
}

pub fn reset_settings_section_api(section: String) {
    dispatch_to_ui(move || {
        let def = config::PersistedConfig::default();
        let mut theme_changed = false;
        with_state_mut(|s| {
            match section.as_str() {
                "general" => {
                    s.config.search_engine_template = def.search_engine;
                    s.config.locale = def.locale;
                    s.config.session_restore = def.session_restore;
                }
                "privacy" => {
                    s.config.https_first = def.https_first;
                    s.https_first = HttpsFirstPolicy::new(def.https_first);
                    s.config.block_third_party_cookies = def.block_third_party_cookies;
                    s.config.clear_on_exit = def.clear_on_exit;
                    s.config.history_enabled = def.history_enabled;
                    s.history.enabled = def.history_enabled && !s.config.private_window;
                }
                "adblock" => {
                    s.config.adblock_enabled = def.adblock_enabled;
                    s.config.allowlist = def.allowlist;
                }
                "tabs" => {
                    s.config.sleep_timeout_secs = def.sleep_timeout_secs;
                    s.manager
                        .set_sleep_timeout(Duration::from_secs(def.sleep_timeout_secs));
                    s.config.memory_pressure_sleep_pct = def.memory_pressure_sleep_pct;
                }
                "appearance" => {
                    s.config.theme = def.theme;
                    theme_changed = true;
                }
                "agent" => {
                    s.config.agent_allowed_domains = def.agent_allowed_domains;
                    s.config.agent_denied_domains = def.agent_denied_domains;
                }
                _ => {}
            }
            save_config_if_allowed(&s.config);
        });
        sync_shared_ui_snapshot();
        if theme_changed {
            window::refresh_theme_ui();
        }
    });
}

pub fn agent_action_api(action: String) {
    dispatch_to_ui(move || {
        match action.as_str() {
            "toggle" => toggle_agent_server(),
            "kill" => {
                if is_agent_running() {
                    toggle_agent_server();
                }
            }
            "pause" => {
                let _ = toggle_pause_agent_task();
            }
            "stop" => {
                let _ = stop_agent_task();
            }
            "copy_token" => copy_agent_token_to_clipboard(),
            _ => {}
        }
        sync_shared_ui_snapshot();
    });
}

pub fn init_config(cfg: AppConfig) {
    let bookmarks = BookmarksStore::load(&config::bookmarks_path());
    let mut history = if cfg.private_window {
        HistoryStore::default()
    } else {
        HistoryStore::load(&config::history_path())
    };
    history.enabled = cfg.history_enabled && !cfg.private_window;
    let permissions = PermissionStore::load(&config::permissions_path());
    let https_first = HttpsFirstPolicy::new(cfg.https_first);
    with_state_mut(|s| {
        s.manager
            .set_sleep_timeout(Duration::from_secs(cfg.sleep_timeout_secs));
        s.config = cfg;
        s.bookmarks = bookmarks;
        s.history = history;
        s.permissions = permissions;
        s.https_first = https_first;
    });
    sync_shared_ui_snapshot();
}

pub fn set_sandbox_active(active: bool) {
    with_state_mut(|s| s.sandbox_active = active);
    sync_shared_ui_snapshot();
}

pub fn is_sandbox_active() -> bool {
    shared_ui_snapshot().sandbox_active
}

pub fn toggle_pin_tab(id: TabId) {
    with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(id) {
            tab.pinned = !tab.pinned;
        }
    });
    window::sync_chrome_ui();
}

pub fn duplicate_tab(id: TabId) {
    let url = with_state(|s| s.manager.get(id).map(|t| t.url.clone()));
    if let Some(u) = url {
        open_new_tab(Some(&u));
    }
}

pub fn close_other_tabs(keep_id: TabId) {
    let others: Vec<TabId> = with_state(|s| {
        s.manager
            .tabs()
            .iter()
            .filter(|t| t.id != keep_id && !t.pinned)
            .map(|t| t.id)
            .collect()
    });
    for tid in others {
        close_tab(tid);
    }
}

pub fn toggle_mute_tab(id: TabId) {
    let next_muted = with_state_mut(|s| {
        let tab = s.manager.get_mut(id)?;
        tab.muted = !tab.muted;
        let m = tab.muted;
        if let Some(browser) = s.runtime.get(&id).and_then(|r| r.browser.as_ref())
            && let Some(host) = browser.host()
        {
            host.set_audio_muted(if m { 1 } else { 0 });
        }
        Some(m)
    });
    if next_muted.is_some() {
        window::sync_chrome_ui();
    }
}

pub fn move_tab_by(id: TabId, delta: isize) {
    let moved = with_state_mut(|s| s.manager.move_tab(id, delta));
    if moved {
        window::sync_tab_bar();
    }
}

pub fn print_active_tab() {
    let browser = with_state(|s| {
        let active = s.manager.active_tab()?;
        s.runtime.get(&active).and_then(|r| r.browser.clone())
    });
    if let Some(b) = browser
        && let Some(host) = b.host()
    {
        host.print();
    }
}

/// Local-only bookmark + history URL suggestions for the address bar (zero network calls).
pub fn suggest_local_urls(query: &str, max_items: usize) -> Vec<(String, String)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() || max_items == 0 {
        return Vec::new();
    }
    with_state(|s| {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for b in &s.bookmarks.items {
            if (b.url.to_ascii_lowercase().contains(&q)
                || b.title.to_ascii_lowercase().contains(&q))
                && seen.insert(b.url.clone())
            {
                out.push((b.title.clone(), b.url.clone()));
                if out.len() >= max_items {
                    return out;
                }
            }
        }
        for h in s.history.entries.iter().rev() {
            if (h.url.to_ascii_lowercase().contains(&q)
                || h.title.to_ascii_lowercase().contains(&q))
                && seen.insert(h.url.clone())
            {
                out.push((h.title.clone(), h.url.clone()));
                if out.len() >= max_items {
                    return out;
                }
            }
        }
        out
    })
}

pub fn open_startup_tabs() {
    let (urls, start_agent, restore_mode) = with_state(|s| {
        (
            s.config.start_urls.clone(),
            s.config.agent_enabled,
            s.config.session_restore,
        )
    });
    let mut restored = false;
    if urls.is_empty() && restore_mode != SessionRestoreMode::Off {
        let session = SessionState::load(&config::session_path());
        if !session.tabs.is_empty() {
            let should_restore = match restore_mode {
                SessionRestoreMode::On => true,
                SessionRestoreMode::Ask => window::confirm_yes_no(
                    "Restore Previous Session",
                    &format!("Reopen {} tab(s) from your last session?", session.tabs.len()),
                ),
                SessionRestoreMode::Off => false,
            };
            if should_restore {
                let mut opened = 0;
                for st in &session.tabs {
                    // A tampered session file must not launch file://, data: or
                    // javascript: URLs at startup.
                    if !is_restorable_url(&st.url) {
                        continue;
                    }
                    let tid = open_tab_internal(Some(&st.url), false);
                    opened += 1;
                    if st.pinned {
                        with_state_mut(|s| {
                            if let Some(t) = s.manager.get_mut(tid) {
                                t.pinned = true;
                            }
                        });
                    }
                }
                restored = opened > 0;
            }
        }
    }
    if !restored {
        if urls.is_empty() {
            let show_welcome = with_state(|s| {
                !s.config.first_run_completed && !s.config.private_window && !s.config.safe_mode
            });
            if show_welcome {
                open_new_tab(Some("oxyn://welcome"));
            } else {
                open_new_tab(None);
            }
        } else {
            for url in urls {
                open_new_tab(Some(&url));
            }
        }
    }
    if start_agent {
        start_agent_server();
    }
}

pub fn open_new_tab(url: Option<&str>) {
    let _ = open_tab_internal(url, false);
}

pub fn complete_first_run(search_template: Option<&str>, locale: Option<&str>) {
    let persisted = with_state_mut(|s| {
        s.config.first_run_completed = true;
        if let Some(tmpl) = search_template {
            let trimmed = tmpl.trim();
            if trimmed.starts_with("https://") && trimmed.contains("{query}") {
                s.config.search_engine_template = trimmed.to_string();
            }
        }
        if let Some(loc) = locale {
            s.config.locale = crate::i18n::Locale::parse(loc).as_str().to_string();
        }
        if s.config.private_window || s.config.safe_mode {
            None
        } else {
            Some(s.config.to_persisted())
        }
    });
    if let Some(p) = persisted {
        config::save_persisted_config(&config::config_file_path(), &p);
    }
}

fn open_tab_internal(url: Option<&str>, agent_controlled: bool) -> TabId {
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
                agent_controlled,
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
    if !agent_controlled && config::is_start_page_url(&target_url) {
        window::focus_address_bar();
    }

    if !parent_hwnd.is_null() {
        let bounds = window::browser_bounds(parent_hwnd);
        cef_app::create_browser_for_tab(tab_id, parent_hwnd, &bounds, &target_url);
    }

    tab_id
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
            rt.dev_tools_reg = None;
            rt.is_loading = true;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.sleeping_in_progress = false;
            rt.probe_sent_at = None;
            rt.pending_restore_scroll_y = (wake.scroll_y > 0).then_some(wake.scroll_y);
            return (true, prev_hwnd, None, Some(wake.url), s.main_hwnd);
        }

        // A crashed background tab has no browser; rebuild it with its crash page.
        let pending_crash = s
            .runtime
            .get(&tab_id)
            .filter(|r| r.browser.is_none())
            .and_then(|r| r.crash_recreate_url.clone());
        if let Some(url) = pending_crash {
            let rt = s.runtime.entry(tab_id).or_default();
            rt.browser = None;
            rt.hwnd = None;
            rt.dev_tools_reg = None;
            rt.is_loading = true;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.sleeping_in_progress = false;
            rt.probe_sent_at = None;
            return (true, prev_hwnd, None, Some(url), s.main_hwnd);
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
    let (browser, closed_url) = with_state_mut(|s| {
        let is_ai = s.runtime.get(&tab_id).is_some_and(|r| r.agent_controlled);
        let url = if !is_ai {
            s.manager
                .get(tab_id)
                .map(|t| t.url.clone())
                .filter(|u| !u.is_empty() && !config::is_start_page_url(u))
        } else {
            None
        };
        // An explicit close wins over crash recovery: do not rebuild the tab.
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.crash_recreate_url = None;
        }
        (s.runtime.get(&tab_id).and_then(|r| r.browser.clone()), url)
    });
    if let Some(u) = closed_url {
        with_state_mut(|s| {
            s.closed_tabs.push(u);
            if s.closed_tabs.len() > 25 {
                s.closed_tabs.remove(0);
            }
        });
    }

    if let Some(browser) = browser {
        if let Some(host) = browser.host() {
            host.close_browser(0);
        }
        return;
    }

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

pub fn toggle_share_active_tab() {
    let changed = with_state_mut(|s| {
        let active = s.manager.active_tab()?;
        let rt = s.runtime.entry(active).or_default();
        rt.agent_controlled = !rt.agent_controlled;
        Some(rt.agent_controlled)
    });
    if changed.is_some() {
        window::sync_chrome_ui();
    }
}

pub fn start_agent_server() {
    let (already_running, is_private) = with_state(|s| {
        (
            s.agent_handle.as_ref().is_some_and(|h| h.is_running()),
            s.config.private_window,
        )
    });
    if already_running || is_private {
        return;
    }

    let server_cfg = with_state(|s| AgentServerConfig {
        port: s.config.agent_port,
        allow_screenshot: s.config.agent_allow_screenshot,
        audit_log_path: config::audit_log_path(),
        allowed_domains: s.config.agent_allowed_domains.clone(),
        denied_domains: s.config.agent_denied_domains.clone(),
        allow_once_ttl_secs: s.config.agent_allow_once_ttl_secs,
        token_file_path: Some(config::agent_token_file_path()),
    });

    match oxyn_agent::start_agent_server(server_cfg, Arc::new(OxynBrowserBridge)) {
        Ok(handle) => {
            with_state_mut(|s| {
                s.agent_handle = Some(handle);
            });
            window::sync_nav_buttons();
        }
        Err(err) => {
            window::show_info_dialog("Oxyn Agent Error", &err);
        }
    }
}

pub fn kill_agent_server() {
    let handle = with_state_mut(|s| s.agent_handle.take());
    if let Some(h) = handle {
        h.kill();
    }
    window::clear_clipboard_if_token();
    window::sync_nav_buttons();
}

pub fn toggle_agent_server() {
    let running = with_state(|s| s.agent_handle.as_ref().is_some_and(|h| h.is_running()));
    if running {
        kill_agent_server();
    } else {
        start_agent_server();
    }
}

pub fn copy_agent_token_to_clipboard() {
    let token_and_url = with_state(|s| {
        let h = s.agent_handle.as_ref()?;
        let tok = h.reveal_token_for_ui()?;
        Some((tok, h.endpoint_url()))
    });
    if let Some((token, _url)) = token_and_url {
        window::copy_token_to_clipboard_with_auto_clear(&token);
    }
}

#[derive(Debug, Clone)]
pub struct SettingsSnapshot {
    pub adblock_enabled: bool,
    pub allowlist: Vec<String>,
    pub sleep_timeout_secs: u64,
    pub agent_enabled: bool,
    pub agent_allowed_domains: Vec<String>,
}

pub fn get_settings_snapshot() -> SettingsSnapshot {
    with_state(|s| SettingsSnapshot {
        adblock_enabled: s.config.adblock_enabled,
        allowlist: s.config.allowlist.clone(),
        sleep_timeout_secs: s.config.sleep_timeout_secs,
        agent_enabled: s.agent_handle.as_ref().is_some_and(|h| h.is_running()),
        agent_allowed_domains: s.config.agent_allowed_domains.clone(),
    })
}

pub fn apply_settings_update(next: SettingsSnapshot) {
    let prev_allowed = with_state(|s| s.config.agent_allowed_domains.clone());
    let was_running = with_state(|s| s.agent_handle.as_ref().is_some_and(|h| h.is_running()));

    with_state_mut(|s| {
        s.config.adblock_enabled = next.adblock_enabled;
        s.config.allowlist = next.allowlist.clone();
        s.config.sleep_timeout_secs = next.sleep_timeout_secs;
        s.config.agent_enabled = next.agent_enabled;
        s.config.agent_allowed_domains = next.agent_allowed_domains.clone();
        s.manager
            .set_sleep_timeout(Duration::from_secs(next.sleep_timeout_secs));
        if let Some(handle) = s.agent_handle.as_ref()
            && let Ok(mut policy) = handle.policy().write()
        {
            for old in &prev_allowed {
                if !next.agent_allowed_domains.iter().any(|d| d == old) {
                    policy.remove_allowed_domain(old);
                }
            }
            for dom in &next.agent_allowed_domains {
                policy.allow_domain(dom);
            }
        }
        save_config_if_allowed(&s.config);
    });
    if let Some(lock) = cef_app::adblock_engine()
        && let Ok(mut eng) = lock.write()
    {
        eng.set_enabled(next.adblock_enabled);
        eng.set_allowlist(next.allowlist.iter().cloned());
    }

    if next.agent_enabled && !was_running {
        start_agent_server();
    } else if !next.agent_enabled && was_running {
        kill_agent_server();
    }

    window::sync_chrome_ui();
}

pub fn show_audit_log_dialog() {
    let logger = AuditLogger::new(config::audit_log_path());
    let lines = logger.read_recent(25);
    let body = if lines.is_empty() {
        format!(
            "No agent actions recorded yet.\n\nLog file: {}",
            logger.path().display()
        )
    } else {
        format!(
            "Recent agent actions ({}):\n\n{}",
            logger.path().display(),
            lines.join("\n")
        )
    };
    window::show_info_dialog("Oxyn Agent Audit Log", &body);
}

pub fn is_agent_running() -> bool {
    with_state(|s| s.agent_handle.as_ref().is_some_and(|h| h.is_running()))
}

pub fn is_agent_task_paused() -> bool {
    with_state(|s| {
        s.agent_handle
            .as_ref()
            .and_then(|h| h.task_status())
            .is_some_and(|st| st.paused)
    })
}

pub fn toggle_pause_agent_task() -> bool {
    with_state(|s| {
        let Some(h) = s.agent_handle.as_ref() else {
            return false;
        };
        if h.task_status().is_some_and(|st| st.paused) {
            h.resume_task()
        } else {
            h.pause_task()
        }
    })
}

pub fn stop_agent_task() -> bool {
    with_state(|s| s.agent_handle.as_ref().is_some_and(|h| h.stop_task()))
}

/// Persists the current config unless running in `--safe-mode` (which must not
/// overwrite the user's real settings with its defaults).
fn save_config_if_allowed(cfg: &config::AppConfig) {
    if cfg.safe_mode {
        return;
    }
    config::save_persisted_config(&config::config_file_path(), &cfg.to_persisted());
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
        with_state_mut(|s| {
            s.config.allowlist = allowlist;
            save_config_if_allowed(&s.config);
        });
        window::sync_nav_buttons();
        reload_active();
    }
}

pub fn persist_agent_allowed_domain(domain: &str) {
    with_state_mut(|s| {
        if !s
            .config
            .agent_allowed_domains
            .iter()
            .any(|d| d.eq_ignore_ascii_case(domain))
        {
            s.config.agent_allowed_domains.push(domain.to_string());
            s.config.agent_allowed_domains.sort();
        }
        save_config_if_allowed(&s.config);
    });
}

pub fn list_agent_tabs() -> Vec<AgentTabInfo> {
    with_state(|s| {
        let active = s.manager.active_tab();
        s.manager
            .tabs()
            .iter()
            .filter(|t| {
                s.runtime
                    .get(&t.id)
                    .is_some_and(|r| r.agent_controlled)
            })
            .map(|t| AgentTabInfo {
                tab_id: t.id.0,
                title: t.title.clone(),
                url: t.url.clone(),
                active: active == Some(t.id),
                slept: t.sleep_state == TabSleepState::Slept,
                pinned: t.pinned,
            })
            .collect()
    })
}

pub fn open_agent_tab(url: &str) -> Result<AgentTabInfo, String> {
    if oxyn_agent::is_forbidden_agent_url(url) {
        return Err(format!(
            "Refusing to open '{url}': the agent may only open http/https pages"
        ));
    }
    if is_private_window() {
        return Err("The AI agent is not available in private windows".to_string());
    }
    let id = open_tab_internal(Some(url), true);
    with_state(|s| {
        let tab = s
            .manager
            .get(id)
            .ok_or_else(|| "Failed to create agent tab".to_string())?;
        Ok(AgentTabInfo {
            tab_id: tab.id.0,
            title: tab.title.clone(),
            url: tab.url.clone(),
            active: s.manager.active_tab() == Some(id),
            slept: tab.sleep_state == TabSleepState::Slept,
            pinned: tab.pinned,
        })
    })
}

pub fn close_agent_tab(tab_id: TabId) -> Result<(), String> {
    ensure_agent_controlled(tab_id)?;
    close_tab(tab_id);
    Ok(())
}

pub fn switch_agent_tab(tab_id: TabId) -> Result<(), String> {
    ensure_agent_controlled(tab_id)?;
    switch_to_tab(tab_id);
    Ok(())
}

pub fn navigate_agent_tab(tab_id: TabId, url: &str) -> Result<AgentTabInfo, String> {
    if oxyn_agent::is_forbidden_agent_url(url) {
        return Err(format!(
            "Refusing to navigate to '{url}': the agent may only use http/https URLs"
        ));
    }
    ensure_agent_controlled(tab_id)?;
    let browser = with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(tab_id) {
            tab.url = url.to_string();
        }
        s.runtime.get(&tab_id).and_then(|r| r.browser.clone())
    });

    if let Some(b) = browser
        && let Some(frame) = b.main_frame()
    {
        let cef_url = cef::CefString::from(url);
        frame.load_url(Some(&cef_url));
    }

    with_state(|s| {
        let tab = s
            .manager
            .get(tab_id)
            .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
        Ok(AgentTabInfo {
            tab_id: tab.id.0,
            title: tab.title.clone(),
            url: tab.url.clone(),
            active: s.manager.active_tab() == Some(tab_id),
            slept: tab.sleep_state == TabSleepState::Slept,
            pinned: tab.pinned,
        })
    })
}

pub fn require_agent_browser(tab_id: TabId) -> Result<Browser, String> {
    ensure_agent_controlled(tab_id)?;
    with_state(|s| {
        s.runtime
            .get(&tab_id)
            .and_then(|r| r.browser.clone())
            .ok_or_else(|| format!("Tab {} has no active browser (slept or loading)", tab_id.0))
    })
}

pub fn get_agent_tab_meta(tab_id: TabId) -> Result<(String, String), String> {
    ensure_agent_controlled(tab_id)?;
    with_state(|s| {
        let tab = s
            .manager
            .get(tab_id)
            .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
        Ok((tab.url.clone(), tab.title.clone()))
    })
}

pub fn store_snapshot_elements(tab_id: TabId, elements: Vec<ElementRef>) {
    with_state_mut(|s| {
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.snapshot_elements.clear();
            for elem in elements {
                rt.snapshot_elements.insert(elem.id.clone(), elem);
            }
        }
    });
}

pub fn resolve_snapshot_element(
    tab_id: TabId,
    element_id: &str,
) -> Result<(ElementRef, String), String> {
    ensure_agent_controlled(tab_id)?;
    with_state(|s| {
        let url = s
            .manager
            .get(tab_id)
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let elem = s
            .runtime
            .get(&tab_id)
            .and_then(|r| r.snapshot_elements.get(element_id))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Element '{}' not found in latest snapshot for tab {} (run page.snapshot first)",
                    element_id, tab_id.0
                )
            })?;
        Ok((elem, url))
    })
}

pub fn is_tab_agent_controlled(tab_id: TabId) -> bool {
    with_state(|s| {
        s.runtime
            .get(&tab_id)
            .is_some_and(|r| r.agent_controlled)
    })
}

pub fn record_agent_audit(
    tool: &str,
    tab_id: Option<TabId>,
    domain: &str,
    decision: &str,
    allowed: bool,
) {
    let logger = with_state(|s| s.agent_handle.as_ref().map(|h| h.audit_logger()));
    let id_num = tab_id.map(|t| t.0);
    if let Some(log) = logger {
        log.record(tool, id_num, domain, decision, allowed);
    } else {
        AuditLogger::new(config::audit_log_path()).record(tool, id_num, domain, decision, allowed);
    }
}

fn ensure_agent_controlled(tab_id: TabId) -> Result<(), String> {
    with_state(|s| {
        if s.config.private_window {
            return Err("The AI agent is not available in private windows".to_string());
        }
        let tab = s
            .manager
            .get(tab_id)
            .ok_or_else(|| format!("Tab {} does not exist", tab_id.0))?;
        let allowed = s
            .runtime
            .get(&tab_id)
            .is_some_and(|r| r.agent_controlled);
        if !allowed {
            return Err(format!(
                "Tab {} is not agent-controlled or shared by the user",
                tab_id.0
            ));
        }
        if oxyn_agent::is_forbidden_agent_url(&tab.url) {
            return Err(format!(
                "Tab {} is on an internal/non-http(s) URL; the agent cannot operate on it",
                tab_id.0
            ));
        }
        Ok(())
    })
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
        let browser = active
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.browser.clone());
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
    let (browser, is_loading, crashed_url) = with_state(|s| {
        let active = s.manager.active_tab();
        let rt = active.and_then(|id| s.runtime.get(&id));
        let crashed_url = rt
            .filter(|r| r.crashed)
            .and(active)
            .and_then(|id| s.manager.get(id))
            .map(|t| t.url.clone())
            .filter(|u| !u.is_empty());
        rt.map(|r| (r.browser.clone(), r.is_loading, crashed_url))
            .unwrap_or((None, false, None))
    });
    if let Some(b) = browser {
        if let Some(url) = crashed_url {
            // Reload after a renderer crash goes back to the original page,
            // not to the local crash page.
            if let Some(frame) = b.main_frame() {
                let cef_url = CefString::from(url.as_str());
                frame.load_url(Some(&cef_url));
                return;
            }
        }
        if is_loading {
            b.stop_load();
        } else {
            b.reload();
        }
    }
}

pub fn attach_browser(tab_id: TabId, browser: Browser, child_hwnd: HWND) {
    let reg = cdp::attach_observer(tab_id, &browser);
    let (is_active, parent_hwnd) = with_state_mut(|s| {
        let rt = s.runtime.entry(tab_id).or_default();
        rt.browser = Some(browser);
        rt.hwnd = Some(child_hwnd);
        rt.dev_tools_reg = reg;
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
    // The local crash page must not replace the tab's real URL (Reload needs it).
    if is_crash_page_url(&url) {
        return;
    }
    let is_active = with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(tab_id) {
            tab.url = url;
        }
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            // Navigation away from a crash page clears the crashed state.
            rt.crashed = false;
            rt.crash_recreate_url = None;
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
    let (is_active, waiters) = with_state_mut(|s| {
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.is_loading = is_loading;
            rt.can_go_back = can_go_back;
            rt.can_go_forward = can_go_forward;
        }
        let waiters = if !is_loading {
            s.load_waiters.remove(&tab_id).unwrap_or_default()
        } else {
            Vec::new()
        };
        (s.manager.active_tab() == Some(tab_id), waiters)
    });
    for tx in waiters {
        let _ = tx.try_send(());
    }
    if is_active {
        window::sync_nav_buttons();
    }
}

pub fn register_agent_load_waiter(
    tab_id: TabId,
) -> Result<Result<AgentTabInfo, std::sync::mpsc::Receiver<()>>, String> {
    with_state_mut(|s| {
        let rt = s
            .runtime
            .get(&tab_id)
            .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
        if !rt.agent_controlled {
            return Err(format!("Tab {} is not shared with the agent", tab_id.0));
        }
        if !rt.is_loading {
            let tab = s
                .manager
                .get(tab_id)
                .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
            let info = AgentTabInfo {
                tab_id: tab.id.0,
                title: tab.title.clone(),
                url: tab.url.clone(),
                active: s.manager.active_tab() == Some(tab.id),
                slept: tab.sleep_state == TabSleepState::Slept,
                pinned: tab.pinned,
            };
            return Ok(Ok(info));
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        s.load_waiters.entry(tab_id).or_default().push(tx);
        Ok(Err(rx))
    })
}

pub fn get_agent_tab_info(tab_id: TabId) -> Result<AgentTabInfo, String> {
    with_state(|s| {
        let rt = s
            .runtime
            .get(&tab_id)
            .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
        if !rt.agent_controlled {
            return Err(format!("Tab {} is not shared with the agent", tab_id.0));
        }
        let tab = s
            .manager
            .get(tab_id)
            .ok_or_else(|| format!("Tab {} not found", tab_id.0))?;
        Ok(AgentTabInfo {
            tab_id: tab.id.0,
            title: tab.title.clone(),
            url: tab.url.clone(),
            active: s.manager.active_tab() == Some(tab.id),
            slept: tab.sleep_state == TabSleepState::Slept,
            pinned: tab.pinned,
        })
    })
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

fn system_memory_load_pct() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut st = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut st) };
    if ok != 0 {
        Some(st.dwMemoryLoad)
    } else {
        None
    }
}

const PRESSURE_SLEEP_MIN_IDLE: Duration = Duration::from_secs(30);

pub fn tick_sleep_check() {
    let now = Instant::now();
    let mem_load = system_memory_load_pct();
    let (to_probe, to_sleep_now) = with_state_mut(|s| {
        if s.closing_window {
            return (Vec::new(), Vec::new());
        }
        let mut eligible = s.manager.tabs_eligible_for_sleep(now);
        let threshold = s.config.memory_pressure_sleep_pct;
        if threshold > 0
            && mem_load.is_some_and(|pct| pct >= threshold)
            && let Some(oldest) = s
                .manager
                .tabs_eligible_for_pressure_sleep(now, PRESSURE_SLEEP_MIN_IDLE)
                .into_iter()
                .find(|id| {
                    !s.runtime
                        .get(id)
                        .is_some_and(|r| r.agent_controlled || r.sleeping_in_progress)
                })
            && !eligible.contains(&oldest)
        {
            eligible.push(oldest);
        }

        let mut to_probe = Vec::new();
        let mut to_sleep_now = Vec::new();

        for id in eligible {
            let Some(rt) = s.runtime.get_mut(&id) else {
                continue;
            };
            if rt.sleeping_in_progress || rt.agent_controlled {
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
    let mem_load = system_memory_load_pct();
    let should_sleep = with_state_mut(|s| {
        s.manager.set_audio_playing(tab_id, audible);
        s.manager.set_scroll_y(tab_id, scroll_y);
        let is_agent = s
            .runtime
            .get(&tab_id)
            .is_some_and(|r| r.agent_controlled);
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.probe_sent_at = None;
        }
        if audible || s.closing_window || is_agent {
            return false;
        }
        let now = Instant::now();
        let normal_eligible = s.manager.tabs_eligible_for_sleep(now).contains(&tab_id);
        let threshold = s.config.memory_pressure_sleep_pct;
        let pressure_eligible = threshold > 0
            && mem_load.is_some_and(|pct| pct >= threshold)
            && s.manager
                .tabs_eligible_for_pressure_sleep(now, PRESSURE_SLEEP_MIN_IDLE)
                .contains(&tab_id);
        normal_eligible || pressure_eligible
    });

    if should_sleep {
        sleep_tab_now(tab_id, scroll_y);
    }
}

/// Handles a terminated renderer for one tab: never takes down the whole app.
///
/// The tab is marked crashed and its browser is rebuilt with a local crash page
/// (no network). If the tab is in the background it is rebuilt on activation.
pub fn handle_renderer_crash(tab_id: TabId, reason: &str, error_code: i32, error_string: &str) {
    let mut info: Option<(String, bool, Option<Browser>)> = None;
    with_state_mut(|s| {
        if s.closing_window || !s.runtime.contains_key(&tab_id) {
            return;
        }
        let is_active = s.manager.active_tab() == Some(tab_id);
        let Some(tab) = s.manager.get_mut(tab_id) else {
            return;
        };
        let original_url = tab.url.clone();
        tab.title = "Tab crashed".to_string();
        let crash_url = crash_page_url(&original_url, reason);
        let browser = s.runtime.get_mut(&tab_id).and_then(|rt| {
            rt.crashed = true;
            rt.is_loading = false;
            rt.probe_sent_at = None;
            rt.snapshot_elements.clear();
            rt.crash_recreate_url = Some(crash_url);
            rt.browser.clone()
        });
        info = Some((original_url, is_active, browser));
    });

    let Some((url, is_active, browser)) = info else {
        return;
    };
    eprintln!(
        "[oxyn] Renderer terminated for tab {} ({url}): {reason} (error {error_code}: {error_string}); tab isolated, other tabs unaffected",
        tab_id.0
    );
    crate::crash::record_event(
        "renderer_terminated",
        &url,
        &format!(
            "tab_id={}\nactive={}\nreason={reason}\nerror_code={error_code}\nerror_string={error_string}",
            tab_id.0, is_active
        ),
    );

    if let Some(browser) = browser
        && let Some(host) = browser.host()
    {
        // Rebuild happens in handle_browser_closed (active) or on activation (background).
        host.close_browser(1);
    } else if is_active {
        recreate_crashed_tab_now(tab_id);
    }

    window::sync_chrome_ui();
}

fn recreate_crashed_tab_now(tab_id: TabId) {
    let (crash_url, parent_hwnd) = with_state_mut(|s| {
        let url = s
            .runtime
            .get_mut(&tab_id)
            .and_then(|rt| rt.crash_recreate_url.take());
        (url, s.main_hwnd)
    });
    if let Some(url) = crash_url
        && !parent_hwnd.is_null()
    {
        let bounds = window::browser_bounds(parent_hwnd);
        cef_app::create_browser_for_tab(tab_id, parent_hwnd, &bounds, &url);
    }
}

pub fn is_crash_page_url(url: &str) -> bool {
    url.trim_start().to_ascii_lowercase().starts_with("oxyn://crash")
}

fn crash_page_url(original: &str, reason: &str) -> String {
    format!(
        "oxyn://crash?url={}&reason={}",
        pct_encode(original),
        pct_encode(reason)
    )
}

fn pct_encode(input: &str) -> String {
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

fn sleep_tab_now(tab_id: TabId, scroll_y: u32) {    let (browser_opt, child_hwnd_opt) = with_state_mut(|s| {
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
    enum AfterClose {
        Sleeping,
        RecreateCrash(String, HWND),
        PendingCrash,
        Remove,
    }

    let action = with_state_mut(|s| {
        let closing = s.closing_window;
        let is_active = s.manager.active_tab() == Some(tab_id);
        let parent = s.main_hwnd;
        let Some(rt) = s.runtime.get_mut(&tab_id) else {
            return AfterClose::Remove;
        };
        if rt.sleeping_in_progress {
            rt.browser = None;
            rt.hwnd = None;
            rt.dev_tools_reg = None;
            rt.is_loading = false;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.sleeping_in_progress = false;
            rt.probe_sent_at = None;
            return AfterClose::Sleeping;
        }
        if let Some(url) = rt.crash_recreate_url.take() {
            rt.browser = None;
            rt.hwnd = None;
            rt.dev_tools_reg = None;
            rt.is_loading = false;
            rt.can_go_back = false;
            rt.can_go_forward = false;
            rt.probe_sent_at = None;
            if is_active && !closing {
                return AfterClose::RecreateCrash(url, parent);
            }
            // Background crashed tabs are rebuilt when activated.
            rt.crash_recreate_url = Some(url);
            return AfterClose::PendingCrash;
        }
        AfterClose::Remove
    });

    match action {
        AfterClose::Sleeping => {
            window::sync_chrome_ui();
            return;
        }
        AfterClose::RecreateCrash(url, parent) => {
            if !parent.is_null() {
                let bounds = window::browser_bounds(parent);
                cef_app::create_browser_for_tab(tab_id, parent, &bounds, &url);
            }
            window::sync_chrome_ui();
            return;
        }
        AfterClose::PendingCrash => {
            window::sync_chrome_ui();
            return;
        }
        AfterClose::Remove => {}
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

    let child_hwnd: HWND = browser
        .and_then(|b| b.host())
        .map(|h| h.window_handle().0.cast())
        .or(fallback_hwnd)
        .unwrap_or(std::ptr::null_mut());
    window::destroy_child_window(child_hwnd);
    1
}

pub fn request_close_all() -> bool {
    save_session();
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

pub fn save_session() {
    if with_state(|s| s.config.private_window) {
        return;
    }
    let session = with_state(|s| {
        let mut tabs = Vec::new();
        let mut active_index = 0;
        let active_id = s.manager.active_tab();
        for t in s.manager.tabs() {
            if s.runtime.get(&t.id).is_some_and(|r| r.agent_controlled) {
                continue;
            }
            if t.url.is_empty() || config::is_start_page_url(&t.url) {
                continue;
            }
            if active_id == Some(t.id) {
                active_index = tabs.len();
            }
            tabs.push(SessionTab {
                url: t.url.clone(),
                title: t.title.clone(),
                pinned: t.pinned,
            });
        }
        SessionState { tabs, active_index }
    });
    if session.tabs.is_empty() {
        SessionState::clear(&config::session_path());
    } else {
        let _ = session.save(&config::session_path());
    }
}

pub fn toggle_bookmark_active() -> bool {
    let Some((url, title)) = with_state(|s| {
        let id = s.manager.active_tab()?;
        let tab = s.manager.get(id)?;
        Some((tab.url.clone(), tab.title.clone()))
    }) else {
        return false;
    };
    if url.is_empty() || config::is_start_page_url(&url) {
        return false;
    }
    with_state_mut(|s| {
        let now_added = if s.bookmarks.is_bookmarked(&url) {
            s.bookmarks.remove_by_url(&url);
            false
        } else {
            s.bookmarks.add(&url, &title).is_some()
        };
        let _ = s.bookmarks.save(&config::bookmarks_path());
        now_added
    })
}

pub fn remove_bookmark_by_id(id: u64) -> bool {
    with_state_mut(|s| {
        let ok = s.bookmarks.remove_by_id(id);
        if ok {
            let _ = s.bookmarks.save(&config::bookmarks_path());
        }
        ok
    })
}

pub fn import_bookmarks_html(html: &str) -> usize {
    with_state_mut(|s| {
        let n = s.bookmarks.import_netscape_html(html);
        if n > 0 {
            let _ = s.bookmarks.save(&config::bookmarks_path());
        }
        n
    })
}

pub fn bookmarks_snapshot() -> Vec<Bookmark> {
    with_state(|s| s.bookmarks.items.clone())
}

pub fn record_history(url: &str, title: &str) {
    with_state_mut(|s| {
        if s.config.private_window || !s.history.enabled {
            return;
        }
        s.history.record(url, title);
        let _ = s.history.save(&config::history_path());
    });
}

pub fn clear_history(range: HistoryRange) -> usize {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    with_state_mut(|s| {
        let n = s.history.clear_range(range, now);
        let _ = s.history.save(&config::history_path());
        n
    })
}

pub fn history_snapshot(query: &str) -> (bool, Vec<HistoryEntry>) {
    with_state(|s| {
        let entries = s
            .history
            .search(query)
            .into_iter()
            .take(200)
            .cloned()
            .collect();
        (s.history.enabled, entries)
    })
}

pub fn set_history_enabled(enabled: bool) {
    with_state_mut(|s| {
        s.config.history_enabled = enabled;
        s.history.enabled = enabled;
        let _ = s.history.save(&config::history_path());
        save_config_if_allowed(&s.config);
    });
}

pub fn upsert_download(
    id: u32,
    url: &str,
    file_name: &str,
    full_path: &str,
    received_bytes: i64,
    total_bytes: i64,
    status: DownloadStatus,
) {
    with_state_mut(|s| {
        if let Some(existing) = s.downloads.iter_mut().find(|d| d.id == id) {
            if !url.is_empty() {
                existing.url = url.to_string();
            }
            if !file_name.is_empty() {
                existing.file_name = file_name.to_string();
            }
            if !full_path.is_empty() {
                existing.full_path = full_path.to_string();
            }
            existing.received_bytes = received_bytes;
            existing.total_bytes = total_bytes;
            existing.status = status;
        } else {
            s.downloads.insert(
                0,
                DownloadRecord {
                    id,
                    url: url.to_string(),
                    file_name: file_name.to_string(),
                    full_path: full_path.to_string(),
                    received_bytes,
                    total_bytes,
                    status,
                },
            );
        }
    });
}

pub fn cancel_download(id: u32) {
    with_state_mut(|s| {
        s.cancelled_downloads.insert(id);
        if let Some(d) = s.downloads.iter_mut().find(|d| d.id == id) {
            d.status = DownloadStatus::Cancelled;
        }
    });
}

pub fn is_download_cancelled(id: u32) -> bool {
    with_state(|s| s.cancelled_downloads.contains(&id))
}

pub fn downloads_snapshot() -> Vec<DownloadRecord> {
    with_state(|s| s.downloads.clone())
}

pub fn open_download_file(id: u32) {
    let path = with_state(|s| {
        s.downloads
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.full_path.clone())
    });
    if let Some(p) = path
        && !p.is_empty()
    {
        shell_open_path(&p);
    }
}

pub fn open_download_folder(id: u32) {
    let path = with_state(|s| {
        s.downloads
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.full_path.clone())
    });
    if let Some(p) = path
        && let Some(parent) = Path::new(&p).parent()
    {
        shell_open_path(&parent.to_string_lossy());
    }
}

/// Sanitizes a filename for display and storage.
/// Strips path separators, control chars, and ".." sequences so a hostile
/// Content-Disposition header cannot inject paths into the download list.
pub fn sanitize_display_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_control() || ch == '/' || ch == '\\' || ch == ':' || ch == '*' || ch == '?' || ch == '"' || ch == '<' || ch == '>' || ch == '|' {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    // Collapse ".." sequences (any number of dots followed by a separator or end)
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    if out.len() > 255 {
        out.truncate(255);
    }
    out
}

fn shell_open_path(target: &str) {
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW,
        );
    }
}

pub fn reopen_closed_tab() {
    let url = with_state_mut(|s| s.closed_tabs.pop());
    if let Some(u) = url {
        open_new_tab(Some(&u));
    }
}

pub fn cycle_tab(forward: bool) {
    let target = with_state(|s| {
        let list = s.manager.tabs();
        if list.len() <= 1 {
            return None;
        }
        let active = s.manager.active_tab()?;
        let pos = list.iter().position(|t| t.id == active)?;
        let next = if forward {
            (pos + 1) % list.len()
        } else {
            (pos + list.len() - 1) % list.len()
        };
        Some(list[next].id)
    });
    if let Some(id) = target {
        switch_to_tab(id);
    }
}

pub fn switch_to_tab_index(one_based: usize) {
    let target = with_state(|s| {
        let list = s.manager.tabs();
        if list.is_empty() || one_based == 0 {
            return None;
        }
        let idx = if one_based >= 9 {
            list.len() - 1
        } else {
            (one_based - 1).min(list.len() - 1)
        };
        Some(list[idx].id)
    });
    if let Some(id) = target {
        switch_to_tab(id);
    }
}

pub fn adjust_zoom_active(delta: f64) {
    with_state_mut(|s| {
        let Some(id) = s.manager.active_tab() else {
            return;
        };
        let Some(rt) = s.runtime.get_mut(&id) else {
            return;
        };
        rt.zoom_level = (rt.zoom_level + delta).clamp(-3.0, 5.0);
        if let Some(host) = rt.browser.as_ref().and_then(|b| b.host()) {
            host.set_zoom_level(rt.zoom_level);
        }
    });
}

pub fn reset_zoom_active() {
    with_state_mut(|s| {
        let Some(id) = s.manager.active_tab() else {
            return;
        };
        let Some(rt) = s.runtime.get_mut(&id) else {
            return;
        };
        rt.zoom_level = 0.0;
        if let Some(host) = rt.browser.as_ref().and_then(|b| b.host()) {
            host.set_zoom_level(0.0);
        }
    });
}

pub fn find_in_active_tab(text: &str, forward: bool, match_case: bool, find_next: bool) {
    let browser = with_state(|s| {
        let id = s.manager.active_tab()?;
        s.runtime.get(&id)?.browser.clone()
    });
    if let Some(b) = browser
        && let Some(host) = b.host()
    {
        if text.is_empty() {
            host.stop_finding(1);
        } else {
            let query = cef::CefString::from(text);
            host.find(
                Some(&query),
                i32::from(forward),
                i32::from(match_case),
                i32::from(find_next),
            );
        }
    }
}

pub fn stop_find_active_tab() {
    let browser = with_state(|s| {
        let id = s.manager.active_tab()?;
        s.runtime.get(&id)?.browser.clone()
    });
    if let Some(b) = browser
        && let Some(host) = b.host()
    {
        host.stop_finding(1);
    }
}

pub fn get_permission(origin: &str, kind: PermissionKind) -> Option<PermissionDecision> {
    with_state(|s| s.permissions.get(origin, kind))
}

pub fn set_permission(origin: &str, kind: PermissionKind, decision: PermissionDecision) {
    with_state_mut(|s| {
        s.permissions.set(origin, kind, decision);
        let _ = s.permissions.save(&config::permissions_path());
    });
}

pub fn remove_permission(origin: &str, kind: PermissionKind) {
    with_state_mut(|s| {
        if s.permissions.remove(origin, kind) {
            let _ = s.permissions.save(&config::permissions_path());
        }
    });
}

pub fn permissions_snapshot() -> PermissionStore {
    with_state(|s| s.permissions.clone())
}

pub fn is_restorable_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() {
        return false;
    }
    // Only http(s) URLs from a saved session may be reopened at startup.
    // This rejects file://, data:, javascript:, and any oxyn:// internal pages
    // that could trigger state changes.
    u.starts_with("http://") || u.starts_with("https://")
}

pub fn is_private_window() -> bool {
    with_state(|s| s.config.private_window)
}

pub fn maybe_upgrade_http_url(tab_id: TabId, raw_url: &str) -> Option<String> {
    with_state_mut(|s| {
        let upgraded = s.https_first.maybe_upgrade_url(raw_url)?;
        if let Ok(parsed) = url::Url::parse(raw_url)
            && let Some(host) = parsed.host_str()
        {
            s.pending_http_upgrade
                .insert(tab_id, (raw_url.to_string(), host.to_ascii_lowercase()));
        }
        Some(upgraded)
    })
}

pub fn take_pending_http_upgrade(tab_id: TabId) -> Option<(String, String)> {
    with_state_mut(|s| s.pending_http_upgrade.remove(&tab_id))
}

pub fn allow_http_for_session(host: &str) {
    with_state_mut(|s| s.https_first.allow_http_for_session(host));
}

pub fn clear_browsing_data() {
    let _ = clear_history(HistoryRange::AllTime);
    if let Some(ctx) = cef::request_context_get_global_context()
        && let Some(cm) = ctx.cookie_manager(None)
    {
        let _ = cm.delete_cookies(None, None, None);
    }
    let browser = with_state(|s| {
        s.manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.browser.clone())
    });
    if let Some(b) = browser
        && let Some(host) = b.host()
    {
        let method = cef::CefString::from("Network.clearBrowserCache");
        let _ = host.execute_dev_tools_method(0, Some(&method), None);
    }
}

pub fn spawn_private_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--private-window")
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_page_url_round_trips_and_is_recognized() {
        let original = "https://example.com/a?b=1&c='quoted'#frag";
        let url = crash_page_url(original, "Renderer process crashed");
        assert!(is_crash_page_url(&url));
        assert!(url.starts_with("oxyn://crash?url=https%3A%2F%2Fexample.com"));
        // No raw quotes/newlines can break out of the query parameter.
        assert!(!url.contains('\''));
        assert!(!url.contains('\n'));
        assert!(!is_crash_page_url("https://example.com/oxyn://crash"));
    }

    #[test]
    fn sanitize_display_name_strips_paths_and_controls() {
        // Path separators and drive-colons must not reach the UI or the disk record.
        assert_eq!(sanitize_display_name("a/b/c.txt"), "a_b_c.txt");
        assert_eq!(sanitize_display_name("a\\b\\c.txt"), "a_b_c.txt");
        assert_eq!(sanitize_display_name("C:evil.txt"), "C_evil.txt");
        assert_eq!(sanitize_display_name("evil.exe"), "evil.exe");
        // Control characters are replaced with underscores.
        assert_eq!(sanitize_display_name("a\u{0}b\n"), "a_b_");
        // Traversal dot sequences collapse, so no ".." survives.
        let trav = sanitize_display_name("..\\..\\..\\x");
        assert!(!trav.contains(".."), "{trav}");
        // Over-long names are truncated.
        let long = "a".repeat(400);
        assert_eq!(sanitize_display_name(&long).len(), 255);
    }

    #[test]
    fn is_restorable_url_only_allows_http_and_https() {
        assert!(is_restorable_url("https://a.example/x"));
        assert!(is_restorable_url("http://a.example"));
        assert!(is_restorable_url("  https://a.example  "));
        assert!(!is_restorable_url("file:///C:/Windows"));
        assert!(!is_restorable_url("javascript:alert(1)"));
        assert!(!is_restorable_url("data:text/html,hi"));
        assert!(!is_restorable_url("oxyn://settings"));
        assert!(!is_restorable_url(""));
    }
}
