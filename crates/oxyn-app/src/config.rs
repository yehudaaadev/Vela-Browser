use std::{env, fs, path::PathBuf};

use oxyn_agent::{DEFAULT_AGENT_PORT, DEFAULT_ALLOW_ONCE_TTL_SECS};
use oxyn_core::session::SessionRestoreMode;
use oxyn_tabs::DEFAULT_SLEEP_TIMEOUT_SECS;

use crate::theme::ThemeMode;

pub const DEFAULT_SEARCH_TEMPLATE: &str = "https://search.brave.com/search?q={query}";
pub const NEWTAB_URL: &str = "vela://newtab";

/// Offline start page served via trusted vela:// scheme so startup performs zero network calls.
pub const START_PAGE_URL: &str = NEWTAB_URL;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub search_engine_template: String,
    pub start_urls: Vec<String>,
    pub sleep_timeout_secs: u64,
    /// System RAM load % at which Vela proactively sleeps the oldest idle background tab.
    /// `0` disables memory-pressure sleeping.
    pub memory_pressure_sleep_pct: u32,
    pub adblock_enabled: bool,
    pub allowlist: Vec<String>,
    pub update_filters: bool,
    pub agent_enabled: bool,
    pub agent_port: u16,
    pub agent_allow_screenshot: bool,
    pub agent_allowed_domains: Vec<String>,
    pub agent_denied_domains: Vec<String>,
    pub agent_allow_once_ttl_secs: u64,
    pub show_audit_log: bool,
    pub no_sandbox: bool,
    pub theme: ThemeMode,
    pub history_enabled: bool,
    pub developer_mode: bool,
    pub session_restore: SessionRestoreMode,
    pub block_third_party_cookies: bool,
    pub cookie_exceptions: Vec<String>,
    pub https_first: bool,
    pub clear_on_exit: bool,
    pub first_run_completed: bool,
    pub locale: String,
    pub auto_update_notify: bool,
    pub dismissed_update_version: String,
    pub doh_provider: String,
    pub proxy_mode: String,
    pub proxy_server: String,
    pub password_manager_enabled: bool,
    pub private_window: bool,
    /// Troubleshooting mode: ignore persisted settings, use bundled filter lists only,
    /// and never start the agent server.
    pub safe_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedConfig {
    pub search_engine: String,
    pub sleep_timeout_secs: u64,
    /// System RAM load % at which Vela proactively sleeps the oldest idle background tab.
    /// `0` disables memory-pressure sleeping.
    pub memory_pressure_sleep_pct: u32,
    pub adblock_enabled: bool,
    pub allowlist: Vec<String>,
    pub agent_enabled: bool,
    pub agent_port: u16,
    pub agent_allow_screenshot: bool,
    pub agent_allowed_domains: Vec<String>,
    pub agent_denied_domains: Vec<String>,
    pub agent_allow_once_ttl_secs: u64,
    pub theme: ThemeMode,
    pub history_enabled: bool,
    pub developer_mode: bool,
    pub session_restore: SessionRestoreMode,
    pub block_third_party_cookies: bool,
    pub cookie_exceptions: Vec<String>,
    pub https_first: bool,
    pub clear_on_exit: bool,
    pub first_run_completed: bool,
    pub locale: String,
    pub auto_update_notify: bool,
    pub dismissed_update_version: String,
    pub doh_provider: String,
    pub proxy_mode: String,
    pub proxy_server: String,
    pub password_manager_enabled: bool,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            search_engine: DEFAULT_SEARCH_TEMPLATE.to_string(),
            sleep_timeout_secs: DEFAULT_SLEEP_TIMEOUT_SECS,
            memory_pressure_sleep_pct: 80,
            adblock_enabled: true,
            allowlist: Vec::new(),
            agent_enabled: true,
            agent_port: DEFAULT_AGENT_PORT,
            agent_allow_screenshot: false,
            agent_allowed_domains: Vec::new(),
            agent_denied_domains: Vec::new(),
            agent_allow_once_ttl_secs: DEFAULT_ALLOW_ONCE_TTL_SECS,
            theme: ThemeMode::System,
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
        }
    }
}

impl AppConfig {
    pub fn from_env_and_args() -> Self {
        let raw_args: Vec<String> = env::args().skip(1).collect();
        let safe_mode = raw_args.iter().any(|a| a == "--safe-mode");
        let persisted = if safe_mode {
            PersistedConfig::default()
        } else {
            load_persisted_config(&config_file_path())
        };
        Self::parse_cli_args(&raw_args, persisted, env::var("OXYN_SEARCH_URL").ok())
    }

    pub fn parse_cli_args(
        raw_args: &[String],
        persisted: PersistedConfig,
        env_search_url: Option<String>,
    ) -> Self {
        let safe_mode = raw_args.iter().any(|a| a == "--safe-mode");
        let mut search_engine_template = env_search_url
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(persisted.search_engine);
        let mut sleep_timeout_secs = persisted.sleep_timeout_secs;
        let memory_pressure_sleep_pct = persisted.memory_pressure_sleep_pct;
        let mut adblock_enabled = persisted.adblock_enabled;
        let allowlist = persisted.allowlist;
        let mut agent_enabled = persisted.agent_enabled;
        let mut agent_port = persisted.agent_port;
        let mut agent_allow_screenshot = persisted.agent_allow_screenshot;
        let agent_allowed_domains = persisted.agent_allowed_domains;
        let agent_denied_domains = persisted.agent_denied_domains;
        let mut agent_allow_once_ttl_secs = persisted.agent_allow_once_ttl_secs;
        let theme = persisted.theme;
        let history_enabled = persisted.history_enabled;
        let developer_mode = persisted.developer_mode;
        let session_restore = persisted.session_restore;
        let block_third_party_cookies = persisted.block_third_party_cookies;
        let cookie_exceptions = persisted.cookie_exceptions;
        let https_first = persisted.https_first;
        let clear_on_exit = persisted.clear_on_exit;
        let password_manager_enabled = persisted.password_manager_enabled;
        let mut private_window = false;
        let mut start_urls: Vec<String> = Vec::new();
        let mut update_filters = false;
        let mut show_audit_log = false;
        let mut no_sandbox = false;
        let mut positional_only = false;

        let mut args = raw_args.iter().cloned();
        while let Some(arg) = args.next() {
            if !positional_only && arg == "--" {
                positional_only = true;
                continue;
            }
            if !positional_only && let Some(val) = arg.strip_prefix("--search-engine=") {
                if !val.trim().is_empty() {
                    search_engine_template = val.trim().to_string();
                }
            } else if !positional_only && arg == "--search-engine" {
                if let Some(val) = args.next()
                    && !val.trim().is_empty()
                {
                    search_engine_template = val.trim().to_string();
                }
            } else if !positional_only && let Some(val) = arg.strip_prefix("--url=") {
                if !val.trim().is_empty() {
                    start_urls.push(resolve_cli_target(val, &search_engine_template));
                }
            } else if !positional_only && arg == "--url"
                && let Some(val) = args.next()
                && !val.trim().is_empty()
            {
                start_urls.push(resolve_cli_target(&val, &search_engine_template));
            } else if !positional_only && arg == "--no-adblock" {
                adblock_enabled = false;
            } else if !positional_only && let Some(val) = arg.strip_prefix("--sleep-timeout=") {
                if let Ok(secs) = val.trim().parse::<u64>() {
                    sleep_timeout_secs = secs;
                }
            } else if !positional_only && arg == "--sleep-timeout"
                && let Some(val) = args.next()
                && let Ok(secs) = val.trim().parse::<u64>()
            {
                sleep_timeout_secs = secs;
            } else if !positional_only && arg == "--update-filters" {
                update_filters = true;
            } else if !positional_only && arg == "--enable-agent" {
                agent_enabled = true;
            } else if !positional_only && let Some(val) = arg.strip_prefix("--agent-port=") {
                if let Ok(p) = val.trim().parse::<u16>() {
                    agent_port = p;
                }
            } else if !positional_only && arg == "--agent-port"
                && let Some(val) = args.next()
                && let Ok(p) = val.trim().parse::<u16>()
            {
                agent_port = p;
            } else if !positional_only && arg == "--agent-allow-screenshot" {
                agent_allow_screenshot = true;
            } else if !positional_only && let Some(val) = arg.strip_prefix("--agent-allow-once-ttl=") {
                if let Ok(secs) = val.trim().parse::<u64>() {
                    agent_allow_once_ttl_secs = secs;
                }
            } else if !positional_only && arg == "--agent-allow-once-ttl"
                && let Some(val) = args.next()
                && let Ok(secs) = val.trim().parse::<u64>()
            {
                agent_allow_once_ttl_secs = secs;
            } else if !positional_only && arg == "--show-audit-log" {
                show_audit_log = true;
            } else if !positional_only && arg == "--no-sandbox" {
                no_sandbox = true;
            } else if !positional_only && arg == "--private-window" {
                private_window = true;
            } else if positional_only || !arg.starts_with('-') {
                let trimmed = arg.trim();
                if !trimmed.is_empty() {
                    start_urls.push(resolve_cli_target(trimmed, &search_engine_template));
                }
            }
        }

        if safe_mode {
            // Safe mode: defaults only, hermetic filter set, and never the agent server.
            agent_enabled = false;
            agent_allow_screenshot = false;
            update_filters = false;
        }

        Self {
            search_engine_template,
            start_urls,
            sleep_timeout_secs,
            memory_pressure_sleep_pct,
            adblock_enabled,
            allowlist,
            update_filters,
            agent_enabled,
            agent_port,
            agent_allow_screenshot,
            agent_allowed_domains,
            agent_denied_domains,
            agent_allow_once_ttl_secs,
            show_audit_log,
            no_sandbox,
            theme,
            history_enabled: if private_window { false } else { history_enabled },
            developer_mode,
            session_restore: if private_window { SessionRestoreMode::Off } else { session_restore },
            block_third_party_cookies,
            cookie_exceptions,
            https_first,
            clear_on_exit,
            first_run_completed: persisted.first_run_completed,
            locale: persisted.locale,
            auto_update_notify: persisted.auto_update_notify,
            dismissed_update_version: persisted.dismissed_update_version,
            doh_provider: normalize_doh_provider(&persisted.doh_provider),
            proxy_mode: normalize_proxy_mode(&persisted.proxy_mode),
            proxy_server: sanitize_proxy_server(&persisted.proxy_server),
            password_manager_enabled,
            private_window,
            safe_mode,
        }
    }

    pub fn to_persisted(&self) -> PersistedConfig {
        PersistedConfig {
            search_engine: self.search_engine_template.clone(),
            sleep_timeout_secs: self.sleep_timeout_secs,
            memory_pressure_sleep_pct: self.memory_pressure_sleep_pct,
            adblock_enabled: self.adblock_enabled,
            allowlist: self.allowlist.clone(),
            agent_enabled: self.agent_enabled,
            agent_port: self.agent_port,
            agent_allow_screenshot: self.agent_allow_screenshot,
            agent_allowed_domains: self.agent_allowed_domains.clone(),
            agent_denied_domains: self.agent_denied_domains.clone(),
            agent_allow_once_ttl_secs: self.agent_allow_once_ttl_secs,
            theme: self.theme,
            history_enabled: self.history_enabled,
            developer_mode: self.developer_mode,
            session_restore: self.session_restore,
            block_third_party_cookies: self.block_third_party_cookies,
            cookie_exceptions: self.cookie_exceptions.clone(),
            https_first: self.https_first,
            clear_on_exit: self.clear_on_exit,
            first_run_completed: self.first_run_completed,
            locale: self.locale.clone(),
            auto_update_notify: self.auto_update_notify,
            dismissed_update_version: self.dismissed_update_version.clone(),
            doh_provider: self.doh_provider.clone(),
            proxy_mode: self.proxy_mode.clone(),
            proxy_server: self.proxy_server.clone(),
            password_manager_enabled: self.password_manager_enabled,
        }
    }
}

pub fn oxyn_data_root() -> PathBuf {
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("Vela");
        }
    }
    env::temp_dir().join("Vela")
}

pub fn user_data_dir() -> PathBuf {
    for key in ["VELA_USER_DATA_DIR", "OXYN_USER_DATA_DIR"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    oxyn_data_root().join("User Data")
}

pub fn config_file_path() -> PathBuf {
    for key in ["VELA_CONFIG_PATH", "OXYN_CONFIG_PATH"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    oxyn_data_root().join("config.toml")
}

pub fn filters_dir() -> PathBuf {
    oxyn_data_root().join("filters")
}

pub fn bookmarks_path() -> PathBuf {
    oxyn_data_root().join("bookmarks.json")
}

pub fn history_path() -> PathBuf {
    oxyn_data_root().join("history.json")
}

pub fn permissions_path() -> PathBuf {
    oxyn_data_root().join("permissions.json")
}

pub fn passwords_path() -> PathBuf {
    oxyn_data_root().join("passwords.json")
}

pub fn session_path() -> PathBuf {
    oxyn_data_root().join("session.json")
}

pub fn audit_log_path() -> PathBuf {
    for key in ["VELA_AUDIT_LOG_PATH", "OXYN_AUDIT_LOG_PATH"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    oxyn_data_root().join("agent-audit.log")
}

pub fn agent_token_file_path() -> PathBuf {
    for key in ["VELA_AGENT_TOKEN_PATH", "OXYN_AGENT_TOKEN_PATH"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    for key in ["VELA_USER_DATA_DIR", "OXYN_USER_DATA_DIR"] {
        if let Ok(val) = env::var(key)
            && !val.trim().is_empty()
        {
            return PathBuf::from(val.trim()).join("agent-session.token");
        }
    }
    oxyn_data_root().join("agent-session.token")
}

pub fn load_persisted_config(path: &std::path::Path) -> PersistedConfig {
    // Refuse to parse absurdly large files (a corrupted or hostile config must not
    // stall startup); fall back to defaults instead of crashing.
    match fs::metadata(path) {
        Ok(meta) if meta.len() > 4 * 1024 * 1024 => return PersistedConfig::default(),
        Ok(_) => {}
        Err(_) => return PersistedConfig::default(),
    }
    match fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => parse_config_toml(&text),
            Err(_) => PersistedConfig::default(),
        },
        Err(_) => PersistedConfig::default(),
    }
}

pub fn save_persisted_config(path: &std::path::Path, cfg: &PersistedConfig) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let text = serialize_config_toml(cfg);
    let _ = oxyn_core::atomic::atomic_write(path, text.as_bytes());
}

pub fn parse_config_toml(input: &str) -> PersistedConfig {
    let mut cfg = PersistedConfig::default();
    for raw_line in input.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, raw_val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = raw_val.trim();
        match key {
            "search_engine" => {
                if let Some(s) = parse_toml_string(val)
                    && !s.is_empty()
                {
                    cfg.search_engine = s;
                }
            }
            "sleep_timeout_secs" => {
                if let Ok(n) = val.parse::<u64>() {
                    cfg.sleep_timeout_secs = n;
                }
            }
            "memory_pressure_sleep_pct" => {
                if let Ok(n) = val.parse::<u32>() {
                    cfg.memory_pressure_sleep_pct = n.min(99);
                }
            }
            "adblock_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.adblock_enabled = b;
                }
            }
            "allowlist" => {
                if let Some(list) = parse_toml_string_array(val) {
                    cfg.allowlist = list;
                }
            }
            "agent_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.agent_enabled = b;
                }
            }
            "agent_port" => {
                if let Ok(p) = val.parse::<u16>() {
                    cfg.agent_port = p;
                }
            }
            "agent_allow_screenshot" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.agent_allow_screenshot = b;
                }
            }
            "agent_allowed_domains" => {
                if let Some(list) = parse_toml_string_array(val) {
                    cfg.agent_allowed_domains = list;
                }
            }
            "agent_denied_domains" => {
                if let Some(list) = parse_toml_string_array(val) {
                    cfg.agent_denied_domains = list;
                }
            }
            "agent_allow_once_ttl_secs" => {
                if let Ok(secs) = val.parse::<u64>() {
                    cfg.agent_allow_once_ttl_secs = secs;
                }
            }
            "theme" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.theme = ThemeMode::parse(&s);
                }
            }
            "history_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.history_enabled = b;
                }
            }
            "developer_mode" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.developer_mode = b;
                }
            }
            "session_restore" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.session_restore = SessionRestoreMode::parse(&s);
                }
            }
            "block_third_party_cookies" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.block_third_party_cookies = b;
                }
            }
            "cookie_exceptions" => {
                if let Some(list) = parse_toml_string_array(val) {
                    cfg.cookie_exceptions = list;
                }
            }
            "https_first" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.https_first = b;
                }
            }
            "clear_on_exit" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.clear_on_exit = b;
                }
            }
            "first_run_completed" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.first_run_completed = b;
                }
            }
            "locale" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.locale = crate::i18n::Locale::parse(&s).as_str().to_string();
                }
            }
            "auto_update_notify" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.auto_update_notify = b;
                }
            }
            "dismissed_update_version" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.dismissed_update_version = s;
                }
            }
            "doh_provider" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.doh_provider = normalize_doh_provider(&s);
                }
            }
            "proxy_mode" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.proxy_mode = normalize_proxy_mode(&s);
                }
            }
            "proxy_server" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.proxy_server = sanitize_proxy_server(&s);
                }
            }
            "password_manager_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.password_manager_enabled = b;
                }
            }
            _ => {}
        }
    }
    cfg
}

pub fn serialize_config_toml(cfg: &PersistedConfig) -> String {
    format!(
        "# Vela browser configuration\n\
         search_engine = \"{}\"\n\
         sleep_timeout_secs = {}\n\
         memory_pressure_sleep_pct = {}\n\
         adblock_enabled = {}\n\
         allowlist = [{}]\n\
         agent_enabled = {}\n\
         agent_port = {}\n\
         agent_allow_screenshot = {}\n\
         agent_allowed_domains = [{}]\n\
         agent_denied_domains = [{}]\n\
         agent_allow_once_ttl_secs = {}\n\
         theme = \"{}\"\n\
         history_enabled = {}\n\
         developer_mode = {}\n\
         session_restore = \"{}\"\n\
         block_third_party_cookies = {}\n\
         cookie_exceptions = [{}]\n\
         https_first = {}\n\
         clear_on_exit = {}\n\
         first_run_completed = {}\n\
         locale = \"{}\"\n\
         auto_update_notify = {}\n\
         dismissed_update_version = \"{}\"\n\
         doh_provider = \"{}\"\n\
         proxy_mode = \"{}\"\n\
         proxy_server = \"{}\"\n\
         password_manager_enabled = {}\n",
        escape_toml_str(&cfg.search_engine),
        cfg.sleep_timeout_secs,
        cfg.memory_pressure_sleep_pct,
        cfg.adblock_enabled,
        format_toml_array(&cfg.allowlist),
        cfg.agent_enabled,
        cfg.agent_port,
        cfg.agent_allow_screenshot,
        format_toml_array(&cfg.agent_allowed_domains),
        format_toml_array(&cfg.agent_denied_domains),
        cfg.agent_allow_once_ttl_secs,
        cfg.theme.as_str(),
        cfg.history_enabled,
        cfg.developer_mode,
        cfg.session_restore.as_str(),
        cfg.block_third_party_cookies,
        format_toml_array(&cfg.cookie_exceptions),
        cfg.https_first,
        cfg.clear_on_exit,
        cfg.first_run_completed,
        escape_toml_str(&cfg.locale),
        cfg.auto_update_notify,
        escape_toml_str(&cfg.dismissed_update_version),
        escape_toml_str(&cfg.doh_provider),
        escape_toml_str(&cfg.proxy_mode),
        escape_toml_str(&cfg.proxy_server),
        cfg.password_manager_enabled,
    )
}

pub fn normalize_doh_provider(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "none" | "disabled" => "off".to_string(),
        "quad9" => "quad9".to_string(),
        "google" => "google".to_string(),
        _ => "cloudflare".to_string(),
    }
}

pub fn normalize_proxy_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "direct" => "direct".to_string(),
        "custom" | "fixed_servers" => "custom".to_string(),
        "pac" | "pac_script" => "pac".to_string(),
        _ => "system".to_string(),
    }
}

pub fn sanitize_proxy_server(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed.bytes().any(|b| b <= 0x20 || b == b'"' || b == b'\\')
    {
        return String::new();
    }
    trimmed.to_string()
}

pub fn doh_template_for_provider(provider: &str) -> Option<&'static str> {
    match provider {
        "cloudflare" => Some("https://cloudflare-dns.com/dns-query"),
        "quad9" => Some("https://dns.quad9.net/dns-query"),
        "google" => Some("https://dns.google/dns-query"),
        _ => None,
    }
}

fn format_toml_array(items: &[String]) -> String {
    items
        .iter()
        .map(|h| format!("\"{}\"", escape_toml_str(h)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn escape_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn unescape_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Ok(code) = u32::from_str_radix(&hex, 16)
                    && let Some(c) = char::from_u32(code)
                {
                    out.push(c);
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn parse_toml_string(val: &str) -> Option<String> {
    let inner = val.strip_prefix('"')?.strip_suffix('"')?;
    Some(unescape_toml_str(inner))
}

fn parse_toml_string_array(val: &str) -> Option<Vec<String>> {
    let inner = val.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    // Scan quoted strings so embedded commas/escaped quotes do not split entries.
    let mut out = Vec::new();
    let mut rest = inner;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let Some(after_quote) = rest.strip_prefix('"') else {
            // Not a quoted entry; skip to the next comma to stay forgiving.
            match rest.find(',') {
                Some(idx) => {
                    rest = &rest[idx + 1..];
                    continue;
                }
                None => break,
            }
        };
        let mut escaped = false;
        let mut end = None;
        for (idx, ch) in after_quote.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                end = Some(idx);
                break;
            }
        }
        let end = end?;
        let s = unescape_toml_str(&after_quote[..end]);
        if !s.is_empty() {
            out.push(s);
        }
        rest = &after_quote[end + 1..];
    }
    Some(out)
}

pub fn is_start_page_url(url: &str) -> bool {
    url == START_PAGE_URL || url.eq_ignore_ascii_case(NEWTAB_URL)
}

pub fn display_url_for_address_bar(url: &str) -> &str {
    if is_start_page_url(url) { "" } else { url }
}

pub fn compact_url_for_unfocused_bar(url: &str) -> String {
    let trimmed = url.trim();
    if is_start_page_url(trimmed) || trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("vela://") {
        return trimmed.trim_end_matches('/').to_string();
    }
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && let Ok(parsed) = url::Url::parse(trimmed)
        && let Some(host) = parsed.host_str()
    {
        return host.strip_prefix("www.").unwrap_or(host).to_string();
    }
    trimmed.to_string()
}

pub fn resolve_cli_target(input: &str, search_template: &str) -> String {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    let looks_like_win_path = trimmed.len() >= 3
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':'
        && (trimmed.as_bytes()[2] == b'\\' || trimmed.as_bytes()[2] == b'/');
    if ((looks_like_win_path
        && (lower.ends_with(".htm")
            || lower.ends_with(".html")
            || lower.ends_with(".pdf")
            || lower.ends_with(".svg")
            || lower.ends_with(".txt")))
        || (looks_like_win_path && std::path::Path::new(trimmed).is_file()))
        && let Ok(file_url) = url::Url::from_file_path(trimmed)
    {
        return file_url.to_string();
    }
    resolve_address_input(trimmed, search_template)
}

pub fn resolve_address_input(input: &str, search_template: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(NEWTAB_URL) {
        return START_PAGE_URL.to_string();
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("vela://")
        || lower.starts_with("about:")
        || lower.starts_with("file://")
        || lower.starts_with("data:")
    {
        return trimmed.to_string();
    }

    if !trimmed.chars().any(char::is_whitespace) {
        let host_part = trimmed.split('/').next().unwrap_or(trimmed);
        let host_only = host_part.split(':').next().unwrap_or(host_part);
        let is_localhost = host_only.eq_ignore_ascii_case("localhost");
        let is_ipv4 = host_only.split('.').count() == 4
            && host_only.split('.').all(|oct| oct.parse::<u8>().is_ok());

        if is_localhost || is_ipv4 {
            return format!("http://{trimmed}");
        }

        if host_only.contains('.') && !host_only.starts_with('.') && !host_only.ends_with('.') {
            return format!("https://{trimmed}");
        }
    }

    let (effective_template, query_text) = if let Some(rest) = trimmed.strip_prefix("!d ") {
        ("https://duckduckgo.com/?q={query}", rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("!g ") {
        ("https://www.google.com/search?q={query}", rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("!b ") {
        ("https://search.brave.com/search?q={query}", rest.trim())
    } else {
        (search_template, trimmed)
    };

    let encoded = percent_encode_query(query_text);
    if effective_template.contains("{query}") {
        effective_template.replace("{query}", &encoded)
    } else {
        format!("{effective_template}{encoded}")
    }
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(hex_digit(byte >> 4));
                out.push(hex_digit(byte & 0x0F));
            }
        }
    }
    out
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_explicit_urls() {
        assert_eq!(
            resolve_address_input("  https://example.com/path?a=1 ", DEFAULT_SEARCH_TEMPLATE),
            "https://example.com/path?a=1"
        );
        assert_eq!(
            resolve_address_input("about:blank", DEFAULT_SEARCH_TEMPLATE),
            "about:blank"
        );
    }

    #[test]
    fn parses_positional_and_flag_cli_urls() {
        let args = vec![
            "--no-sandbox".to_string(),
            "--url=https://a.example".to_string(),
            "https://b.example/path".to_string(),
            r"C:\docs\manual.html".to_string(),
        ];
        let cfg = AppConfig::parse_cli_args(&args, PersistedConfig::default(), None);
        assert!(cfg.no_sandbox);
        assert_eq!(
            cfg.start_urls,
            vec![
                "https://a.example".to_string(),
                "https://b.example/path".to_string(),
                "file:///C:/docs/manual.html".to_string(),
            ]
        );
    }

    #[test]
    fn upgrades_bare_domains_and_localhost() {
        assert_eq!(
            resolve_address_input("example.org/docs", DEFAULT_SEARCH_TEMPLATE),
            "https://example.org/docs"
        );
        assert_eq!(
            resolve_address_input("localhost:8080/api", DEFAULT_SEARCH_TEMPLATE),
            "http://localhost:8080/api"
        );
        assert_eq!(
            resolve_address_input("127.0.0.1:3000", DEFAULT_SEARCH_TEMPLATE),
            "http://127.0.0.1:3000"
        );
    }

    #[test]
    fn formats_search_queries_with_custom_engine() {
        assert_eq!(
            resolve_address_input("rust cef browser", DEFAULT_SEARCH_TEMPLATE),
            "https://search.brave.com/search?q=rust+cef+browser"
        );
        assert_eq!(
            resolve_address_input("!d rust cef", DEFAULT_SEARCH_TEMPLATE),
            "https://duckduckgo.com/?q=rust+cef"
        );
        assert_eq!(
            resolve_address_input("!g rust cef", DEFAULT_SEARCH_TEMPLATE),
            "https://www.google.com/search?q=rust+cef"
        );
        assert_eq!(
            resolve_address_input("c++ & rust", "https://kagi.com/search?q={query}"),
            "https://kagi.com/search?q=c%2B%2B+%26+rust"
        );
    }

    #[test]
    fn empty_input_returns_start_page() {
        assert_eq!(
            resolve_address_input("   ", DEFAULT_SEARCH_TEMPLATE),
            START_PAGE_URL
        );
    }

    #[test]
    fn hides_start_page_data_url_in_address_bar() {
        assert_eq!(display_url_for_address_bar(START_PAGE_URL), "");
        assert_eq!(display_url_for_address_bar("vela://newtab"), "");
        assert_eq!(
            display_url_for_address_bar("https://en.wikipedia.org"),
            "https://en.wikipedia.org"
        );
    }

    #[test]
    fn resolves_newtab_alias() {
        assert_eq!(
            resolve_address_input("vela://newtab", DEFAULT_SEARCH_TEMPLATE),
            START_PAGE_URL
        );
    }

    #[test]
    fn round_trips_persisted_config_toml() {
        let cfg = PersistedConfig {
            search_engine: "https://kagi.com/search?q={query}".to_string(),
            sleep_timeout_secs: 180,
            memory_pressure_sleep_pct: 75,
            adblock_enabled: false,
            allowlist: vec!["example.com".to_string()],
            agent_enabled: true,
            agent_port: 43200,
            agent_allow_screenshot: true,
            agent_allowed_domains: vec!["en.wikipedia.org".to_string()],
            agent_denied_domains: vec!["bank.example".to_string()],
            agent_allow_once_ttl_secs: 45,
            theme: ThemeMode::Dark,
            history_enabled: true,
            developer_mode: false,
            session_restore: SessionRestoreMode::Ask,
            block_third_party_cookies: true,
            cookie_exceptions: vec!["auth.example".to_string()],
            https_first: true,
            clear_on_exit: true,
            first_run_completed: true,
            locale: "id".to_string(),
            auto_update_notify: false,
            dismissed_update_version: "v0.4.1".to_string(),
            doh_provider: "quad9".to_string(),
            proxy_mode: "custom".to_string(),
            proxy_server: "socks5://127.0.0.1:1080".to_string(),
            password_manager_enabled: true,
        };
        let serialized = serialize_config_toml(&cfg);
        assert_eq!(parse_config_toml(&serialized), cfg);
    }

    fn temp_config_path(tag: &str) -> std::path::PathBuf {
        let dir = env::temp_dir().join(format!("oxyn-cfg-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    #[test]
    fn missing_or_corrupt_config_falls_back_to_defaults() {
        let path = temp_config_path("missing");
        assert_eq!(load_persisted_config(&path), PersistedConfig::default());

        // Truncated TOML: unknown partial line is ignored, rest defaults.
        fs::write(&path, "search_engine = \"https://exa").unwrap();
        assert_eq!(load_persisted_config(&path), PersistedConfig::default());

        // Binary garbage must not panic.
        fs::write(&path, [0xff, 0xfe, 0x00, 0x01, 0x80]).unwrap();
        assert_eq!(load_persisted_config(&path), PersistedConfig::default());

        // Valid key plus junk keeps the valid key.
        fs::write(
            &path,
            "adblock_enabled = false\n\u{0}\u{1}not toml at all\nallowlist = [\"a.example\",\n",
        )
        .unwrap();
        let parsed = load_persisted_config(&path);
        assert!(!parsed.adblock_enabled);
        assert_eq!(
            parsed.search_engine,
            PersistedConfig::default().search_engine
        );

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn config_save_is_atomic_and_round_trips_hostile_strings() {
        let path = temp_config_path("hostile");
        let cfg = PersistedConfig {
            search_engine: "https://ex.com/?q={query}&x=\"y\"\\z\nnewline\ttab".to_string(),
            allowlist: vec![
                "a.example".to_string(),
                "comma,inside.example".to_string(),
                "quote\"inside.example".to_string(),
            ],
            ..PersistedConfig::default()
        };
        save_persisted_config(&path, &cfg);
        assert_eq!(load_persisted_config(&path), cfg);

        // Overwriting an existing config still yields a single readable file.
        let cfg2 = PersistedConfig {
            sleep_timeout_secs: 42,
            ..PersistedConfig::default()
        };
        save_persisted_config(&path, &cfg2);
        assert_eq!(load_persisted_config(&path), cfg2);
        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn oversized_config_falls_back_to_defaults() {
        let path = temp_config_path("oversize");
        let big = vec![b'#'; 4 * 1024 * 1024 + 16];
        fs::write(&path, big).unwrap();
        assert_eq!(load_persisted_config(&path), PersistedConfig::default());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn config_parser_survives_seeded_mutations() {
        let seed = "search_engine = \"https://kagi.com/search?q={query}\"\n\
                     sleep_timeout_secs = 180\n\
                     allowlist = [\"a.example\", \"b.example\"]\n\
                     agent_enabled = true\n\
                     # comment\n";
        for (i, mutant) in oxyn_fuzz::mutate(seed, 0x5EED_0003, 512).into_iter().enumerate() {
            // Parsing any mangled config must not panic.
            let cfg = parse_config_toml(&mutant);
            // And the result must still serialize and re-parse to the same thing.
            let text = serialize_config_toml(&cfg);
            assert_eq!(parse_config_toml(&text), cfg, "mutant {i} did not round-trip");
        }
    }
}
