use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, OnceLock, RwLock},
    time::{Duration, Instant},
};

use cef::{
    Browser, CefString, ImplBrowser, ImplBrowserHost, ImplCookieManager, ImplFrame,
    ImplPreferenceManager, ImplRequestContext, ImplTask, ImplValue, Registration, Task, ThreadId,
    WrapTask, currently_on, post_task, rc::Rc, wrap_task,
};
use oxyn_agent::{AgentServerConfig, AgentServerHandle, AgentTabInfo, AuditLogger, ElementRef};
use oxyn_core::{
    bookmarks::{Bookmark, BookmarksStore},
    downloads::{DownloadRecord, DownloadStatus},
    history::{HistoryEntry, HistoryRange, HistoryStore},
    passwords::{MaskedPasswordEntry, PasswordStore},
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

#[derive(Clone)]
pub struct FaviconBitmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Arc<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedTabEntry {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabSearchEntry {
    Open {
        id: TabId,
        title: String,
        url: String,
        is_active: bool,
        pinned: bool,
        slept: bool,
        is_ai: bool,
    },
    Closed {
        closed_index: usize,
        title: String,
        url: String,
    },
}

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
    pub favicon_bitmap: Option<FaviconBitmap>,
    pub load_progress: f32,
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
    pub passwords: PasswordStore,
    pub downloads: Vec<DownloadRecord>,
    pub cancelled_downloads: HashSet<u32>,
    pub closed_tabs: Vec<ClosedTabEntry>,
    pub favicon_cache: HashMap<String, FaviconBitmap>,
    pub unclean_exit_detected: bool,
    pub pending_restore_tabs: Vec<SessionTab>,
    pub pending_restore_active_index: usize,
    pub next_pdf_download_id: u32,
    pub https_first: HttpsFirstPolicy,
    pub pending_http_upgrade: HashMap<TabId, (String, String)>,
    pub load_waiters: HashMap<TabId, Vec<std::sync::mpsc::SyncSender<()>>>,
    pub last_agent_activity: Option<Instant>,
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
                auto_update_notify: true,
                dismissed_update_version: String::new(),
                doh_provider: "cloudflare".to_string(),
                proxy_mode: "system".to_string(),
                proxy_server: String::new(),
                password_manager_enabled: true,
                private_window: false,
                safe_mode: false,
            },
            agent_handle: None,
            sandbox_active: false,
            closing_window: false,
            bookmarks: BookmarksStore::default(),
            history: HistoryStore::default(),
            permissions: PermissionStore::default(),
            passwords: PasswordStore::default(),
            downloads: Vec::new(),
            cancelled_downloads: HashSet::new(),
            closed_tabs: Vec::new(),
            favicon_cache: HashMap::new(),
            unclean_exit_detected: false,
            pending_restore_tabs: Vec::new(),
            pending_restore_active_index: 0,
            next_pdf_download_id: 900_000,
            https_first: HttpsFirstPolicy::new(true),
            pending_http_upgrade: HashMap::new(),
            load_waiters: HashMap::new(),
            last_agent_activity: None,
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
    pub default_browser_registered: bool,
    pub default_browser_active: bool,
    pub auto_update_notify: bool,
    pub doh_provider: String,
    pub proxy_mode: String,
    pub proxy_server: String,
    pub password_manager_enabled: bool,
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
            default_browser_registered: false,
            default_browser_active: false,
            auto_update_notify: true,
            doh_provider: "cloudflare".to_string(),
            proxy_mode: "system".to_string(),
            proxy_server: String::new(),
            password_manager_enabled: true,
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
            default_browser_registered: crate::default_browser::is_registered_hkcu(),
            default_browser_active: crate::default_browser::is_default_browser_hkcu(),
            auto_update_notify: s.config.auto_update_notify,
            doh_provider: s.config.doh_provider.clone(),
            proxy_mode: s.config.proxy_mode.clone(),
            proxy_server: s.config.proxy_server.clone(),
            password_manager_enabled: s.config.password_manager_enabled,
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

fn dispatch_to_ui_wait(f: impl FnOnce() + Send + 'static) {
    if currently_on(ThreadId::UI) != 0 {
        f();
        return;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<()>(1);
    let mut task = UiClosureTask::new(Arc::new(std::sync::Mutex::new(Some(Box::new(move || {
        f();
        let _ = tx.send(());
    })))));
    if post_task(ThreadId::UI, Some(&mut task)) != 0 {
        let _ = rx.recv_timeout(Duration::from_millis(500));
    }
}

pub fn recent_audit_entries(limit: usize) -> Vec<String> {
    AuditLogger::new(config::audit_log_path()).read_recent(limit)
}

fn parse_bool_setting(value: &str) -> Result<bool, String> {
    match value {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err("expected true or false".to_string()),
    }
}

pub fn apply_setting_api(key: String, value: String) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let mut theme_changed = false;
        let mut net_changed = false;
        let mut adblock_changed = false;
        let mut cookie_changed = false;
        let result = with_state_mut(|s| -> Result<(), String> {
            match key.as_str() {
                "theme" => {
                    let parsed = crate::theme::ThemeMode::parse(&value);
                    s.config.theme = parsed;
                    theme_changed = true;
                }
                "locale" => {
                    if !matches!(value.as_str(), "en" | "id") {
                        return Err("unsupported locale".to_string());
                    }
                    s.config.locale = crate::i18n::Locale::parse(&value).as_str().to_string();
                }
                "search_engine" => {
                    let trimmed = value.trim();
                    if !(trimmed.starts_with("https://") && trimmed.contains("{query}")) {
                        return Err("search engine template must be an https URL containing {query}".to_string());
                    }
                    s.config.search_engine_template = trimmed.to_string();
                }
                "adblock_enabled" => {
                    let on = parse_bool_setting(&value)?;
                    s.config.adblock_enabled = on;
                    adblock_changed = true;
                }
                "https_first" => {
                    let on = parse_bool_setting(&value)?;
                    s.config.https_first = on;
                    s.https_first = HttpsFirstPolicy::new(on);
                }
                "block_third_party_cookies" => {
                    let on = parse_bool_setting(&value)?;
                    s.config.block_third_party_cookies = on;
                    cookie_changed = true;
                }
                "clear_on_exit" => {
                    s.config.clear_on_exit = parse_bool_setting(&value)?;
                }
                "history_enabled" => {
                    let on = parse_bool_setting(&value)?;
                    s.config.history_enabled = on;
                    s.history.enabled = on && !s.config.private_window;
                }
                "sleep_timeout_secs" => {
                    let secs = value
                        .parse::<u64>()
                        .map_err(|_| "invalid sleep timeout".to_string())?;
                    // 0 explicitly disables tab sleeping; other values are clamped.
                    let clamped = if secs == 0 { 0 } else { secs.clamp(30, 86_400) };
                    s.config.sleep_timeout_secs = clamped;
                    s.manager.set_sleep_timeout(Duration::from_secs(clamped));
                }
                "memory_pressure_sleep_pct" => {
                    let pct = value
                        .parse::<u32>()
                        .map_err(|_| "invalid memory pressure threshold".to_string())?;
                    s.config.memory_pressure_sleep_pct = pct.min(99);
                }
                "auto_update_notify" => {
                    s.config.auto_update_notify = parse_bool_setting(&value)?;
                }
                "doh_provider" => {
                    s.config.doh_provider = config::normalize_doh_provider(&value);
                    net_changed = true;
                }
                "proxy_mode" => {
                    s.config.proxy_mode = config::normalize_proxy_mode(&value);
                    net_changed = true;
                }
                "proxy_server" => {
                    s.config.proxy_server = config::sanitize_proxy_server(&value);
                    net_changed = true;
                }
                "password_manager_enabled" => {
                    s.config.password_manager_enabled = parse_bool_setting(&value)?;
                }
                _ => return Err("unknown setting".to_string()),
            }
            save_config_if_allowed(&s.config);
            Ok(())
        });
        if result.is_ok() {
            if adblock_changed
                && let Some(lock) = cef_app::adblock_engine()
                && let Ok(mut engine) = lock.write()
            {
                let on = with_state(|s| s.config.adblock_enabled);
                engine.set_enabled(on);
            }
            if cookie_changed {
                let (block, exceptions) = with_state(|s| {
                    (
                        s.config.block_third_party_cookies,
                        s.config.cookie_exceptions.clone(),
                    )
                });
                cef_app::init_cookie_policy(block, exceptions);
            }
        }
        let _ = tx.send(result);
        sync_shared_ui_snapshot();
        if theme_changed {
            window::refresh_theme_ui();
        }
        if net_changed {
            sync_network_privacy_prefs();
        }
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err("UI thread unavailable".to_string()))
}

pub fn reset_settings_section_api(section: String) {
    dispatch_to_ui_wait(move || {
        let def = config::PersistedConfig::default();
        let mut theme_changed = false;
        let mut net_changed = false;
        let mut adblock_changed = false;
        let mut cookie_changed = false;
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
                    s.config.cookie_exceptions = def.cookie_exceptions.clone();
                    s.config.clear_on_exit = def.clear_on_exit;
                    s.config.history_enabled = def.history_enabled;
                    s.history.enabled = def.history_enabled && !s.config.private_window;
                    s.config.doh_provider = def.doh_provider;
                    s.config.proxy_mode = def.proxy_mode;
                    s.config.proxy_server = def.proxy_server;
                    s.config.password_manager_enabled = def.password_manager_enabled;
                    net_changed = true;
                    cookie_changed = true;
                }
                "adblock" => {
                    s.config.adblock_enabled = def.adblock_enabled;
                    s.config.allowlist = def.allowlist.clone();
                    adblock_changed = true;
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
        if adblock_changed
            && let Some(lock) = cef_app::adblock_engine()
            && let Ok(mut engine) = lock.write()
        {
            let (on, allowlist) = with_state(|s| {
                (s.config.adblock_enabled, s.config.allowlist.clone())
            });
            engine.set_enabled(on);
            engine.set_allowlist(allowlist);
        }
        if cookie_changed {
            let (block, exceptions) = with_state(|s| {
                (
                    s.config.block_third_party_cookies,
                    s.config.cookie_exceptions.clone(),
                )
            });
            cef_app::init_cookie_policy(block, exceptions);
        }
        sync_shared_ui_snapshot();
        if theme_changed {
            window::refresh_theme_ui();
        }
        if net_changed {
            sync_network_privacy_prefs();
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
            "register_mcp" => register_mcp_clients(),
            _ => {}
        }
        sync_shared_ui_snapshot();
    });
}

fn register_mcp_clients() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let stdio_exe = dir.join("oxyn-mcp-stdio.exe");
    let cmd_str = if stdio_exe.is_file() {
        stdio_exe.to_string_lossy().into_owned()
    } else {
        "oxyn-mcp-stdio.exe".to_string()
    };
    let Some(home) = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from) else {
        return;
    };
    let targets = [
        home.join(".claude.json"),
        home.join(".cursor").join("mcp.json"),
        home.join(".gemini").join("antigravity").join("mcp_config.json"),
    ];
    for path in targets {
        let should_write = path.is_file() || path.parent().is_some_and(|p| p.is_dir());
        if !should_write {
            continue;
        }
        let mut root: serde_json::Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|v: &serde_json::Value| v.is_object())
            .unwrap_or_else(|| serde_json::json!({}));
        let Some(obj) = root.as_object_mut() else {
            continue;
        };
        let servers = obj
            .entry("mcpServers")
            .or_insert_with(|| serde_json::json!({}));
        if let Some(map) = servers.as_object_mut() {
            map.insert(
                "oxyn".to_string(),
                serde_json::json!({ "command": cmd_str }),
            );
        }
        if let Ok(pretty) = serde_json::to_string_pretty(&root) {
            let _ = std::fs::write(&path, pretty);
        }
    }
}

pub fn init_config(cfg: AppConfig) {
    let bookmarks = if cfg.private_window {
        BookmarksStore::default()
    } else {
        BookmarksStore::load(&config::bookmarks_path())
    };
    let mut history = if cfg.private_window {
        HistoryStore::default()
    } else {
        HistoryStore::load(&config::history_path())
    };
    history.enabled = cfg.history_enabled && !cfg.private_window;
    let permissions = if cfg.private_window {
        PermissionStore::default()
    } else {
        PermissionStore::load(&config::permissions_path())
    };
    let passwords = if cfg.private_window {
        PasswordStore::default()
    } else {
        PasswordStore::load(&config::passwords_path())
    };
    let https_first = HttpsFirstPolicy::new(cfg.https_first);
    with_state_mut(|s| {
        s.manager
            .set_sleep_timeout(Duration::from_secs(cfg.sleep_timeout_secs));
        s.config = cfg;
        s.bookmarks = bookmarks;
        s.history = history;
        s.permissions = permissions;
        s.passwords = passwords;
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

pub fn set_unclean_exit_detected(unclean: bool) {
    with_state_mut(|s| s.unclean_exit_detected = unclean);
}

pub fn pending_restore_info() -> Option<(usize, bool)> {
    with_state(|s| {
        if s.pending_restore_tabs.is_empty() {
            None
        } else {
            Some((s.pending_restore_tabs.len(), s.unclean_exit_detected))
        }
    })
}

pub fn restore_pending_session() {
    let (tabs_to_restore, active_index) = with_state_mut(|s| {
        (
            std::mem::take(&mut s.pending_restore_tabs),
            s.pending_restore_active_index,
        )
    });
    if tabs_to_restore.is_empty() {
        window::sync_recovery_banner();
        return;
    }
    let single_newtab = with_state(|s| {
        let list = s.manager.tabs();
        if list.len() == 1 && config::is_start_page_url(&list[0].url) {
            Some(list[0].id)
        } else {
            None
        }
    });

    let mut opened_ids = Vec::new();
    for st in &tabs_to_restore {
        if !is_restorable_url(&st.url) {
            continue;
        }
        let tid = open_tab_internal(Some(&st.url), false);
        opened_ids.push(tid);
        if st.pinned {
            with_state_mut(|s| {
                if let Some(t) = s.manager.get_mut(tid) {
                    t.pinned = true;
                }
            });
        }
    }
    let opened_any = !opened_ids.is_empty();
    if opened_any && let Some(blank_id) = single_newtab {
        close_tab(blank_id);
    }
    if let Some(tid) = opened_ids
        .get(active_index.min(opened_ids.len().saturating_sub(1)))
        .copied()
    {
        switch_to_tab(tid);
    }
    save_session();
    window::sync_recovery_banner();
    window::sync_chrome_ui();
}

pub fn dismiss_pending_session() {
    with_state_mut(|s| s.pending_restore_tabs.clear());
    save_session();
    window::sync_recovery_banner();
}

pub fn apply_emulated_color_scheme_to_browser(browser: &Browser) {
    let mode = with_state(|s| s.config.theme);
    let scheme_str = if mode.is_dark() { "dark" } else { "light" };
    let params_json = format!(
        "{{\"media\":\"\",\"features\":[{{\"name\":\"prefers-color-scheme\",\"value\":\"{scheme_str}\"}}]}}"
    );
    let method = CefString::from("Emulation.setEmulatedMedia");
    let params_cef = CefString::from(params_json.as_str());
    let mut dict = cef::parse_json(Some(&params_cef), cef::JsonParserOptions::default())
        .and_then(|v| v.dictionary());
    if let Some(host) = browser.host() {
        let _ = host.execute_dev_tools_method(0, Some(&method), dict.as_mut());
    }
}

pub fn sync_network_privacy_prefs() {
    let (doh_provider, proxy_mode, proxy_server) = with_state(|s| {
        (
            s.config.doh_provider.clone(),
            s.config.proxy_mode.clone(),
            s.config.proxy_server.clone(),
        )
    });
    let Some(ctx) = cef::request_context_get_global_context() else {
        return;
    };

    if let Some(template) = config::doh_template_for_provider(&doh_provider) {
        if let Some(mut mode_val) = cef::value_create() {
            let s = CefString::from("secure");
            mode_val.set_string(Some(&s));
            let name = CefString::from("dns_over_https.mode");
            let mut err = CefString::default();
            let _ = ctx.set_preference(Some(&name), Some(&mut mode_val), Some(&mut err));
        }
        if let Some(mut tpl_val) = cef::value_create() {
            let s = CefString::from(template);
            tpl_val.set_string(Some(&s));
            let name = CefString::from("dns_over_https.templates");
            let mut err = CefString::default();
            let _ = ctx.set_preference(Some(&name), Some(&mut tpl_val), Some(&mut err));
        }
    } else if let Some(mut mode_val) = cef::value_create() {
        let s = CefString::from("off");
        mode_val.set_string(Some(&s));
        let name = CefString::from("dns_over_https.mode");
        let mut err = CefString::default();
        let _ = ctx.set_preference(Some(&name), Some(&mut mode_val), Some(&mut err));
    }

    let proxy_json = match proxy_mode.as_str() {
        "direct" => serde_json::json!({ "mode": "direct" }),
        "custom" if !proxy_server.is_empty() => serde_json::json!({
            "mode": "fixed_servers",
            "server": proxy_server,
            "bypass_list": "localhost,127.0.0.1,<local>"
        }),
        "pac" if proxy_server.starts_with("https://") || proxy_server.starts_with("http://") => {
            serde_json::json!({
                "mode": "pac_script",
                "pac_url": proxy_server
            })
        }
        _ => serde_json::json!({ "mode": "system" }),
    };
    let proxy_cef = CefString::from(proxy_json.to_string().as_str());
    if let Some(mut val) = cef::parse_json(Some(&proxy_cef), cef::JsonParserOptions::default()) {
        let name = CefString::from("proxy");
        let mut err = CefString::default();
        let _ = ctx.set_preference(Some(&name), Some(&mut val), Some(&mut err));
    }
}

pub fn sync_web_color_scheme() {
    let mode = with_state(|s| s.config.theme);
    let variant = match mode {
        crate::theme::ThemeMode::Light => cef::ColorVariant::LIGHT,
        crate::theme::ThemeMode::Dark => cef::ColorVariant::DARK,
        crate::theme::ThemeMode::System => cef::ColorVariant::SYSTEM,
    };
    if let Some(ctx) = cef::request_context_get_global_context() {
        ctx.set_chrome_color_scheme(variant, 0);
    }
    let scheme_str = if mode.is_dark() { "dark" } else { "light" };
    let params_json = format!(
        "{{\"media\":\"\",\"features\":[{{\"name\":\"prefers-color-scheme\",\"value\":\"{scheme_str}\"}}]}}"
    );
    let browsers: Vec<Browser> = with_state(|s| {
        s.runtime
            .values()
            .filter_map(|r| r.browser.clone())
            .collect()
    });
    let method = CefString::from("Emulation.setEmulatedMedia");
    let params_cef = CefString::from(params_json.as_str());
    let mut dict = cef::parse_json(Some(&params_cef), cef::JsonParserOptions::default())
        .and_then(|v| v.dictionary());
    for b in browsers {
        if let Some(host) = b.host() {
            let _ = host.execute_dev_tools_method(0, Some(&method), dict.as_mut());
        }
    }
}

pub fn register_default_browser_api() {
    dispatch_to_ui(|| {
        let _ = crate::default_browser::register_capabilities_hkcu();
        crate::default_browser::open_windows_default_apps_settings();
        sync_shared_ui_snapshot();
    });
}

pub fn unregister_default_browser_api() {
    dispatch_to_ui(|| {
        let _ = crate::default_browser::unregister_capabilities_hkcu();
        sync_shared_ui_snapshot();
    });
}

pub fn set_tab_content_fullscreen(tab_id: TabId, fullscreen: bool) {
    let is_active = with_state(|s| s.manager.active_tab() == Some(tab_id));
    if fullscreen {
        if is_active {
            window::set_content_fullscreen(true);
        }
    } else {
        window::set_content_fullscreen(false);
    }
}

pub fn exit_active_dom_fullscreen() {
    let browser = with_state(|s| {
        let active = s.manager.active_tab()?;
        s.runtime.get(&active).and_then(|r| r.browser.clone())
    });
    if let Some(b) = browser
        && let Some(frame) = b.main_frame()
    {
        let code = CefString::from(
            "if(document.fullscreenElement){document.exitFullscreen().catch(function(){});}",
        );
        let url = CefString::from("");
        frame.execute_java_script(Some(&code), Some(&url), 0);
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

pub fn save_active_tab_as_pdf() {
    let Some((main_hwnd, browser, url, title, download_id)) = with_state_mut(|s| {
        let active = s.manager.active_tab()?;
        let browser = s.runtime.get(&active).and_then(|r| r.browser.clone())?;
        let tab = s.manager.get(active)?;
        s.next_pdf_download_id = s.next_pdf_download_id.saturating_add(1);
        Some((
            s.main_hwnd,
            browser,
            tab.url.clone(),
            tab.title.clone(),
            s.next_pdf_download_id,
        ))
    }) else {
        return;
    };

    let Some(target_path) = window::prompt_save_pdf_path(main_hwnd, &title) else {
        return;
    };
    let full_path = target_path.to_string_lossy().into_owned();
    let file_name = target_path
        .file_name()
        .map(|n| sanitize_display_name(&n.to_string_lossy()))
        .unwrap_or_else(|| "page.pdf".to_string());

    upsert_download(
        download_id,
        &url,
        &file_name,
        &full_path,
        0,
        0,
        DownloadStatus::InProgress,
    );

    if let Some(host) = browser.host() {
        let settings = cef::PdfPrintSettings {
            size: std::mem::size_of::<cef::PdfPrintSettings>(),
            print_background: 1,
            prefer_css_page_size: 1,
            ..Default::default()
        };
        let cef_path = CefString::from(full_path.as_str());
        let mut cb = cef_app::OxynPdfPrintCallback::new(download_id, url, file_name, full_path);
        host.print_to_pdf(Some(&cef_path), Some(&settings), Some(&mut cb));
    }
}

const INTERNAL_SUGGESTIONS: &[(&str, &str)] = &[
    ("Settings - Vela", "vela://settings"),
    ("Bookmarks - Vela", "vela://bookmarks"),
    ("History - Vela", "vela://history"),
    ("Downloads - Vela", "vela://downloads"),
    ("AI Agent - Vela", "vela://agent"),
    ("Keyboard Shortcuts - Vela", "vela://shortcuts"),
    ("About Vela", "vela://about"),
];

pub fn filter_url_suggestions(
    query: &str,
    max_items: usize,
    open_tabs: &[(String, String)],
    bookmarks: &[(String, String)],
    history_rev: &[(String, String)],
) -> Vec<(String, String)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() || max_items == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push_if_match = |title: &str, url: &str| -> bool {
        if (url.to_ascii_lowercase().contains(&q) || title.to_ascii_lowercase().contains(&q))
            && seen.insert(url.to_string())
        {
            out.push((title.to_string(), url.to_string()));
            if out.len() >= max_items {
                return true;
            }
        }
        false
    };

    for (title, url) in bookmarks {
        if push_if_match(title, url) {
            return out;
        }
    }
    for (title, url) in open_tabs {
        if !config::is_start_page_url(url) && push_if_match(title, url) {
            return out;
        }
    }
    for (title, url) in history_rev {
        if push_if_match(title, url) {
            return out;
        }
    }
    for (title, url) in INTERNAL_SUGGESTIONS {
        if push_if_match(title, url) {
            return out;
        }
    }
    out
}

/// Local-only bookmark + open-tab + history + internal URL suggestions (zero network calls).
pub fn suggest_local_urls(query: &str, max_items: usize) -> Vec<(String, String)> {
    with_state(|s| {
        let open_tabs: Vec<(String, String)> = s
            .manager
            .tabs()
            .iter()
            .map(|t| (t.title.clone(), t.url.clone()))
            .collect();
        let bookmarks: Vec<(String, String)> = s
            .bookmarks
            .items
            .iter()
            .map(|b| (b.title.clone(), b.url.clone()))
            .collect();
        let history_rev: Vec<(String, String)> = s
            .history
            .entries
            .iter()
            .rev()
            .map(|h| (h.title.clone(), h.url.clone()))
            .collect();
        filter_url_suggestions(query, max_items, &open_tabs, &bookmarks, &history_rev)
    })
}

pub fn filter_tab_search_entries(
    query: &str,
    open_entries: &[TabSearchEntry],
    closed_entries: &[ClosedTabEntry],
    max_closed: usize,
) -> Vec<TabSearchEntry> {
    let q = query.trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for entry in open_entries {
        if let TabSearchEntry::Open { title, url, .. } = entry
            && (q.is_empty()
                || title.to_ascii_lowercase().contains(&q)
                || url.to_ascii_lowercase().contains(&q))
        {
            out.push(entry.clone());
        }
    }
    let mut added_closed = 0;
    for (rev_idx, c) in closed_entries.iter().rev().enumerate() {
        if added_closed >= max_closed {
            break;
        }
        if q.is_empty()
            || c.title.to_ascii_lowercase().contains(&q)
            || c.url.to_ascii_lowercase().contains(&q)
        {
            out.push(TabSearchEntry::Closed {
                closed_index: rev_idx,
                title: c.title.clone(),
                url: c.url.clone(),
            });
            added_closed += 1;
        }
    }
    out
}

pub fn search_tabs_and_closed(query: &str) -> Vec<TabSearchEntry> {
    with_state(|s| {
        let active = s.manager.active_tab();
        let open_entries: Vec<TabSearchEntry> = s
            .manager
            .tabs()
            .iter()
            .map(|t| TabSearchEntry::Open {
                id: t.id,
                title: t.title.clone(),
                url: t.url.clone(),
                is_active: active == Some(t.id),
                pinned: t.pinned,
                slept: t.sleep_state == TabSleepState::Slept,
                is_ai: s.runtime.get(&t.id).is_some_and(|r| r.agent_controlled),
            })
            .collect();
        filter_tab_search_entries(query, &open_entries, &s.closed_tabs, 5)
    })
}

pub fn recently_closed_tabs(limit: usize) -> Vec<ClosedTabEntry> {
    with_state(|s| s.closed_tabs.iter().rev().take(limit).cloned().collect())
}

pub fn reopen_closed_tab_at(most_recent_idx: usize) {
    let entry = with_state_mut(|s| {
        let len = s.closed_tabs.len();
        if most_recent_idx >= len {
            return None;
        }
        let pos = len - 1 - most_recent_idx;
        Some(s.closed_tabs.remove(pos))
    });
    if let Some(e) = entry {
        open_new_tab(Some(&e.url));
    }
}

pub fn has_cached_favicon(url: &str) -> bool {
    with_state(|s| s.favicon_cache.contains_key(url))
}

pub fn store_tab_favicon_bitmap(
    tab_id: TabId,
    url: String,
    width: u32,
    height: u32,
    bgra: Vec<u8>,
) {
    let bmp = FaviconBitmap {
        width,
        height,
        bgra: Arc::new(bgra),
    };
    with_state_mut(|s| {
        if s.favicon_cache.len() >= 128
            && !s.favicon_cache.contains_key(&url)
            && let Some(first_key) = s.favicon_cache.keys().next().cloned()
        {
            s.favicon_cache.remove(&first_key);
        }
        s.favicon_cache.insert(url.clone(), bmp.clone());
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.favicon_bitmap = Some(bmp);
        }
    });
    window::invalidate_tab_button(tab_id);
}

pub fn favicon_bitmap_for_tab(tab_id: TabId) -> Option<FaviconBitmap> {
    with_state(|s| {
        if let Some(bmp) = s.runtime.get(&tab_id).and_then(|r| r.favicon_bitmap.clone()) {
            return Some(bmp);
        }
        let fav_url = s.manager.get(tab_id)?.favicon_url.as_deref()?;
        s.favicon_cache.get(fav_url).cloned()
    })
}

pub fn open_startup_tabs() {
    let (urls, start_agent, restore_mode, unclean_exit, private_window, safe_mode) =
        with_state(|s| {
            (
                s.config.start_urls.clone(),
                s.config.agent_enabled,
                s.config.session_restore,
                s.unclean_exit_detected,
                s.config.private_window,
                s.config.safe_mode,
            )
        });
    let mut restored = false;
    let mut show_banner = false;
    if !private_window && !safe_mode {
        let session = SessionState::load(&config::session_path());
        let active_orig = session.active_index;
        let indexed: Vec<(usize, SessionTab)> = session
            .tabs
            .into_iter()
            .enumerate()
            .filter(|(_, st)| is_restorable_url(&st.url))
            .collect();
        let active_restorable = indexed
            .iter()
            .position(|(orig, _)| *orig == active_orig)
            .unwrap_or_else(|| indexed.len().saturating_sub(1));
        let restorable: Vec<SessionTab> = indexed.into_iter().map(|(_, st)| st).collect();
        if !restorable.is_empty() {
            if urls.is_empty() && restore_mode == SessionRestoreMode::On {
                let mut opened = 0;
                for (idx, st) in restorable.iter().enumerate() {
                    if idx == active_restorable {
                        let tid = open_tab_internal(Some(&st.url), false);
                        if st.pinned {
                            with_state_mut(|s| {
                                if let Some(t) = s.manager.get_mut(tid) {
                                    t.pinned = true;
                                }
                            });
                        }
                    } else {
                        with_state_mut(|s| {
                            let title = if st.title.trim().is_empty() {
                                st.url.clone()
                            } else {
                                st.title.clone()
                            };
                            let tid = s.manager.open_tab(st.url.clone(), title, Instant::now());
                            if let Some(t) = s.manager.get_mut(tid) {
                                t.pinned = st.pinned;
                            }
                            s.runtime.insert(tid, TabRuntime::default());
                            s.manager.mark_slept(tid, 0);
                        });
                    }
                    opened += 1;
                }
                window::sync_tab_bar();
                restored = opened > 0;
            } else if unclean_exit || (urls.is_empty() && restore_mode == SessionRestoreMode::Ask) {
                with_state_mut(|s| {
                    s.pending_restore_tabs = restorable;
                    s.pending_restore_active_index = active_restorable;
                });
                show_banner = true;
            }
        }
    }
    if !restored {
        if urls.is_empty() {
            let show_welcome = with_state(|s| {
                !s.config.first_run_completed && !s.config.private_window && !s.config.safe_mode
            });
            if show_welcome {
                open_new_tab(Some("vela://welcome"));
            } else {
                open_new_tab(None);
            }
        } else {
            for url in urls {
                open_new_tab(Some(&url));
            }
        }
    }
    if show_banner {
        window::sync_recovery_banner();
    }
    if start_agent {
        start_agent_server();
    }
}

pub fn open_new_tab(url: Option<&str>) {
    let _ = open_tab_internal(url, false);
}

pub fn complete_first_run(search_template: Option<&str>, locale: Option<&str>) {
    let search_owned = search_template.map(ToOwned::to_owned);
    let locale_owned = locale.map(ToOwned::to_owned);
    dispatch_to_ui(move || {
        let persisted = with_state_mut(|s| {
            s.config.first_run_completed = true;
            if let Some(tmpl) = search_owned.as_deref() {
                let trimmed = tmpl.trim();
                if trimmed.starts_with("https://") && trimmed.contains("{query}") {
                    s.config.search_engine_template = trimmed.to_string();
                }
            }
            if let Some(loc) = locale_owned.as_deref() {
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
        sync_shared_ui_snapshot();
        window::refresh_theme_ui();
        window::sync_tab_bar();
        window::relayout();
        window::sync_address_bar(true);
    });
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

    window::set_content_fullscreen(false);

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
    let (browser, closed_entry) = with_state_mut(|s| {
        let is_ai = s.runtime.get(&tab_id).is_some_and(|r| r.agent_controlled);
        let entry = if !is_ai {
            s.manager.get(tab_id).and_then(|t| {
                if !t.url.is_empty() && !config::is_start_page_url(&t.url) {
                    Some(ClosedTabEntry {
                        title: t.title.clone(),
                        url: t.url.clone(),
                    })
                } else {
                    None
                }
            })
        } else {
            None
        };
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.crash_recreate_url = None;
        }
        (s.runtime.get(&tab_id).and_then(|r| r.browser.clone()), entry)
    });
    if let Some(e) = closed_entry {
        with_state_mut(|s| {
            s.closed_tabs.push(e);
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
            window::show_info_dialog("Vela Agent Error", &err);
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
    window::show_info_dialog("Vela Agent Audit Log", &body);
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
    if cfg.safe_mode || cfg.private_window {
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
    window::invalidate_chrome();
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
    let logger = with_state_mut(|s| {
        s.last_agent_activity = Some(Instant::now());
        s.agent_handle.as_ref().map(|h| h.audit_logger())
    });
    window::invalidate_chrome();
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
    apply_emulated_color_scheme_to_browser(&browser);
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
    if with_state(|s| s.pending_restore_tabs.is_empty()) {
        save_session();
    }
}

pub fn update_tab_title(tab_id: TabId, title: String) {
    let updated = with_state_mut(|s| {
        if let Some(tab) = s.manager.get_mut(tab_id) {
            tab.title = if title.trim().is_empty() {
                "New Tab".to_string()
            } else {
                title
            };
            true
        } else {
            false
        }
    });
    if updated {
        window::sync_chrome_ui();
    }
}

pub fn update_tab_favicon(tab_id: TabId, favicon: Option<String>) {
    let cached = with_state_mut(|s| {
        s.manager.set_favicon(tab_id, favicon.clone());
        let bmp = favicon
            .as_deref()
            .and_then(|u| s.favicon_cache.get(u).cloned());
        if let Some(rt) = s.runtime.get_mut(&tab_id) {
            rt.favicon_bitmap = bmp.clone();
        }
        bmp.is_some()
    });
    if cached {
        window::invalidate_tab_button(tab_id);
    }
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
    url.trim_start().to_ascii_lowercase().starts_with("vela://crash")
}

fn crash_page_url(original: &str, reason: &str) -> String {
    format!(
        "vela://crash?url={}&reason={}",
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
    window::set_content_fullscreen(false);
    if with_state(|s| s.pending_restore_tabs.is_empty()) {
        save_session();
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

    let mut all_ready = crate::cef_app::close_all_popups();
    if browsers.is_empty() {
        return all_ready;
    }

    for browser in browsers {
        if let Some(host) = browser.host()
            && host.try_close_browser() == 0
        {
            all_ready = false;
        }
    }
    if !all_ready {
        // A `beforeunload` handler deferred the close; keep the window usable
        // and allow future close attempts.
        with_state_mut(|s| s.closing_window = false);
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
    if is_private_window() {
        return false;
    }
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
    if is_private_window() {
        return false;
    }
    with_state_mut(|s| {
        let ok = s.bookmarks.remove_by_id(id);
        if ok {
            let _ = s.bookmarks.save(&config::bookmarks_path());
        }
        ok
    })
}

pub fn import_bookmarks_html(html: &str) -> usize {
    if is_private_window() {
        return 0;
    }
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
        if !s.config.private_window {
            let _ = s.history.save(&config::history_path());
        }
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
        s.history.enabled = enabled && !s.config.private_window;
        if !s.config.private_window {
            let _ = s.history.save(&config::history_path());
            save_config_if_allowed(&s.config);
        }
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
    let entry = with_state_mut(|s| s.closed_tabs.pop());
    if let Some(e) = entry {
        open_new_tab(Some(&e.url));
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
        if !s.config.private_window {
            let _ = s.permissions.save(&config::permissions_path());
        }
    });
}

pub fn remove_permission(origin: &str, kind: PermissionKind) {
    with_state_mut(|s| {
        if s.permissions.remove(origin, kind) && !s.config.private_window {
            let _ = s.permissions.save(&config::permissions_path());
        }
    });
}

pub fn permissions_snapshot() -> PermissionStore {
    with_state(|s| s.permissions.clone())
}

pub fn clear_all_permissions() {
    with_state_mut(|s| {
        let had_entries = !s.permissions.entries.is_empty();
        s.permissions.entries.clear();
        if had_entries && !s.config.private_window {
            let _ = s.permissions.save(&config::permissions_path());
        }
    });
}

pub fn set_tab_load_progress(id: TabId, progress: f32) {
    let clamped = progress.clamp(0.0, 1.0);
    with_state_mut(|s| {
        if let Some(rt) = s.runtime.get_mut(&id) {
            rt.load_progress = if clamped >= 0.99 { 0.0 } else { clamped };
        }
    });
    window::invalidate_chrome();
}

pub fn active_tab_load_progress() -> f32 {
    with_state(|s| {
        s.manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .map(|rt| rt.load_progress)
            .unwrap_or(0.0)
    })
}

pub fn is_tab_muted(id: TabId) -> bool {
    with_state(|s| s.manager.get(id).is_some_and(|t| t.muted))
}

pub fn is_tab_audio_playing(id: TabId) -> bool {
    with_state(|s| s.manager.get(id).is_some_and(|t| t.is_audible))
}

pub fn is_agent_recently_active() -> bool {
    with_state(|s| {
        s.agent_handle.is_some()
            && s.last_agent_activity
                .is_some_and(|t| t.elapsed() < Duration::from_secs(6))
    })
}

pub fn tick_agent_idle_timeout() {
    let Ok(raw) = std::env::var("VELA_AGENT_IDLE_SECS") else {
        return;
    };
    let Ok(secs) = raw.trim().parse::<u64>() else {
        return;
    };
    if secs == 0 {
        return;
    }
    let should_stop = with_state(|s| {
        s.agent_handle.is_some()
            && s.last_agent_activity
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(secs))
    });
    if should_stop {
        kill_agent_server();
    }
}

pub fn toggle_mute_active() {
    if let Some(id) = with_state(|s| s.manager.active_tab()) {
        toggle_mute_tab(id);
    }
}

pub fn active_download_toast() -> Option<(String, Option<u8>)> {
    with_state(|s| {
        s.downloads
            .iter()
            .find(|d| d.status == DownloadStatus::InProgress)
            .map(|d| {
                let pct = if d.total_bytes > 0 {
                    Some(((d.received_bytes.max(0) * 100) / d.total_bytes).min(100) as u8)
                } else {
                    None
                };
                (d.file_name.clone(), pct)
            })
    })
}

pub fn is_restorable_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() {
        return false;
    }
    // Only http(s) URLs from a saved session may be reopened at startup.
    // This rejects file://, data:, javascript:, and any vela:// internal pages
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
    if let Some(ctx) = cef::request_context_get_global_context() {
        if let Some(cm) = ctx.cookie_manager(None) {
            let _ = cm.delete_cookies(None, None, None);
        }
        ctx.clear_http_cache(None);
    }
    // Clear cache and web storage in every live browser, then drop the
    // in-memory history/downloads lists as well.
    let browsers: Vec<Browser> = with_state(|s| {
        s.runtime
            .values()
            .filter_map(|r| r.browser.clone())
            .collect()
    });
    let clear_js = r#"(function(){try{localStorage.clear()}catch(_){}try{sessionStorage.clear()}catch(_){}try{if(window.indexedDB&&indexedDB.databases){indexedDB.databases().then(function(ds){ds.forEach(function(d){try{indexedDB.deleteDatabase(d.name)}catch(_){}})})}}catch(_){}try{if(window.caches){caches.keys().then(function(ks){ks.forEach(function(k){try{caches.delete(k)}catch(_){}})})}}catch(_){}})();"#;
    for b in browsers {
        if let Some(host) = b.host() {
            for method in [
                "Network.clearBrowserCache",
                "Network.clearBrowserCookies",
            ] {
                let m = cef::CefString::from(method);
                let _ = host.execute_dev_tools_method(0, Some(&m), None);
            }
        }
        if let Some(frame) = b.main_frame() {
            let js = cef::CefString::from(clear_js);
            let script_url = cef::CefString::from("vela://clear-storage");
            frame.execute_java_script(Some(&js), Some(&script_url), 0);
        }
    }
    with_state_mut(|s| {
        if !s.config.private_window {
            // Re-persist the now-empty history so the on-disk copy is cleared too.
            let _ = s.history.save(&config::history_path());
        }
        s.downloads.clear();
    });
    sync_shared_ui_snapshot();
}

pub fn spawn_private_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--private-window")
            .spawn();
    }
}

pub fn notify_update_check_done() {
    dispatch_to_ui(|| {
        window::sync_update_banner();
    });
}

pub fn trigger_startup_update_check() {
    let should = with_state(|s| {
        !s.config.private_window && !s.config.safe_mode && s.config.auto_update_notify
    });
    if should {
        crate::update::start_background_check_if_idle();
    }
}

pub fn pending_update_notification() -> Option<crate::update::UpdateInfo> {
    let info = crate::update::available_update()?;
    let show = with_state(|s| {
        !s.config.private_window
            && !s.config.safe_mode
            && s.config.auto_update_notify
            && s.config.dismissed_update_version != info.latest_version
    });
    if show { Some(info) } else { None }
}

pub fn open_update_release_page() {
    let target = pending_update_notification()
        .and_then(|info| {
            let url = info
                .windows_asset_url
                .filter(|u| u.starts_with("https://"))
                .unwrap_or(info.release_url);
            if url.starts_with("https://") {
                Some(url)
            } else {
                None
            }
        })
        .unwrap_or_else(|| "vela://about".to_string());
    open_new_tab(Some(&target));
}

pub fn dismiss_update_notification() {
    let Some(info) = crate::update::available_update() else {
        return;
    };
    with_state_mut(|s| {
        s.config.dismissed_update_version = info.latest_version;
        save_config_if_allowed(&s.config);
    });
    sync_shared_ui_snapshot();
    window::sync_update_banner();
}

pub fn chrome_profiles_snapshot() -> Vec<oxyn_core::chrome_import::ChromeProfileInfo> {
    oxyn_core::chrome_import::discover_chrome_profiles()
}

pub fn import_from_chrome_profile(
    profile_id: &str,
    import_bookmarks: bool,
    open_google_signin: bool,
) -> Result<usize, String> {
    if !oxyn_core::chrome_import::is_safe_profile_id(profile_id) {
        return Err("invalid Chrome profile".to_string());
    }
    let Some(chrome_root) = oxyn_core::chrome_import::default_chrome_user_data_dir() else {
        return Err("Google Chrome profile directory not found".to_string());
    };
    let mut added = 0usize;
    if import_bookmarks {
        let mut tmp = oxyn_core::bookmarks::BookmarksStore::default();
        let _ = oxyn_core::chrome_import::import_chrome_bookmarks(&chrome_root, profile_id, &mut tmp)?;
        let to_add: Vec<(String, String, String)> = tmp
            .items
            .into_iter()
            .map(|b| (b.url, b.title, b.folder))
            .collect();
        let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter_ui = counter.clone();
        dispatch_to_ui_wait(move || {
            with_state_mut(|s| {
                if !s.config.private_window {
                    let mut new_count = 0usize;
                    for (u, t, f) in to_add {
                        if !s.bookmarks.is_bookmarked(&u)
                            && s.bookmarks.add_with_folder(&u, &t, &f).is_some()
                        {
                            new_count += 1;
                        }
                    }
                    if new_count > 0 {
                        let _ = s.bookmarks.save(&config::bookmarks_path());
                    }
                    counter_ui.store(new_count, std::sync::atomic::Ordering::Relaxed);
                }
            });
        });
        added = counter.load(std::sync::atomic::Ordering::Relaxed);
    }
    if open_google_signin {
        open_new_tab(Some("https://accounts.google.com"));
    }
    Ok(added)
}

pub fn passwords_list_api() -> Vec<MaskedPasswordEntry> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let list = with_state(|s| s.passwords.list_masked());
        let _ = tx.send(list);
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
}

pub fn passwords_save_api(origin: String, username: String, password: String) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let res = with_state_mut(|s| {
            let id = s.passwords.upsert(&origin, &username, &password)?;
            if !s.config.private_window {
                let _ = s.passwords.save(&config::passwords_path());
            }
            Ok(id)
        });
        let _ = tx.send(res);
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err("UI thread unavailable".to_string()))
}

pub fn passwords_delete_api(id: String) -> bool {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let deleted = with_state_mut(|s| {
            let ok = s.passwords.delete(&id);
            if ok && !s.config.private_window {
                let _ = s.passwords.save(&config::passwords_path());
            }
            ok
        });
        let _ = tx.send(deleted);
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
}

pub fn passwords_reveal_api(id: String) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let res = with_state(|s| s.passwords.reveal(&id));
        let _ = tx.send(res);
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err("UI thread unavailable".to_string()))
}

pub fn passwords_import_csv_api(csv: String) -> Result<usize, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    dispatch_to_ui(move || {
        let res = with_state_mut(|s| {
            let count = s.passwords.import_chrome_csv(&csv)?;
            if count > 0 && !s.config.private_window {
                let _ = s.passwords.save(&config::passwords_path());
            }
            Ok(count)
        });
        let _ = tx.send(res);
    });
    rx.recv_timeout(Duration::from_secs(5))
        .unwrap_or_else(|_| Err("UI thread unavailable".to_string()))
}

pub fn credentials_for_origin(origin: &str) -> Vec<(String, String)> {
    with_state(|s| {
        if !s.config.password_manager_enabled || s.config.private_window {
            return Vec::new();
        }
        s.passwords.credentials_for_origin(origin)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_page_url_round_trips_and_is_recognized() {
        let original = "https://example.com/a?b=1&c='quoted'#frag";
        let url = crash_page_url(original, "Renderer process crashed");
        assert!(is_crash_page_url(&url));
        assert!(url.starts_with("vela://crash?url=https%3A%2F%2Fexample.com"));
        // No raw quotes/newlines can break out of the query parameter.
        assert!(!url.contains('\''));
        assert!(!url.contains('\n'));
        assert!(!is_crash_page_url("https://example.com/vela://crash"));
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
        assert!(!is_restorable_url("vela://settings"));
        assert!(!is_restorable_url(""));
    }

    #[test]
    fn filter_url_suggestions_prioritizes_and_deduplicates() {
        let bookmarks = vec![("Rust Lang".to_string(), "https://rust-lang.org".to_string())];
        let open_tabs = vec![
            ("Rust Lang".to_string(), "https://rust-lang.org".to_string()),
            ("Crates".to_string(), "https://crates.io".to_string()),
        ];
        let history = vec![("Rust Docs".to_string(), "https://doc.rust-lang.org".to_string())];
        let res = filter_url_suggestions("rust", 5, &open_tabs, &bookmarks, &history);
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].1, "https://rust-lang.org");
        assert_eq!(res[1].1, "https://doc.rust-lang.org");

        let internal = filter_url_suggestions("settings", 5, &[], &[], &[]);
        assert!(internal.iter().any(|(_, u)| u == "vela://settings"));
    }

    #[test]
    fn filter_tab_search_matches_open_and_closed() {
        let open = vec![
            TabSearchEntry::Open {
                id: TabId(1),
                title: "GitHub".to_string(),
                url: "https://github.com".to_string(),
                is_active: true,
                pinned: false,
                slept: false,
                is_ai: false,
            },
            TabSearchEntry::Open {
                id: TabId(2),
                title: "Rust".to_string(),
                url: "https://rust-lang.org".to_string(),
                is_active: false,
                pinned: true,
                slept: false,
                is_ai: false,
            },
        ];
        let closed = vec![ClosedTabEntry {
            title: "Rust Book".to_string(),
            url: "https://doc.rust-lang.org/book/".to_string(),
        }];
        let res = filter_tab_search_entries("rust", &open, &closed, 5);
        assert_eq!(res.len(), 2);
        assert!(matches!(res[0], TabSearchEntry::Open { id: TabId(2), .. }));
        assert!(matches!(res[1], TabSearchEntry::Closed { closed_index: 0, .. }));
    }
}
