use serde::Serialize;

use crate::snapshot::SnapshotResult;

#[derive(Debug, Clone, Serialize)]
pub struct AgentTabInfo {
    pub tab_id: u32,
    pub title: String,
    pub url: String,
    pub active: bool,
    pub slept: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ElementMetadata {
    pub tag: String,
    pub role: String,
    pub input_type: String,
    pub autocomplete: String,
    pub name: String,
    pub id: String,
    pub label: String,
    pub href: String,
    pub page_url: String,
    pub inside_form: bool,
    pub can_submit_form: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmDecision {
    AllowOnce,
    AlwaysAllowDomain,
    Deny,
}

/// Host browser operations implemented by `oxyn-app` via CEF `post_task(ThreadId::UI, ...)`
/// and `std::sync::mpsc::sync_channel(1)` so `BrowserState` stays strictly single-threaded.
pub trait BrowserBridge: Send + Sync + 'static {
    /// Lists only tabs opened by the agent or explicitly shared by the user.
    fn list_tabs(&self) -> Result<Vec<AgentTabInfo>, String>;
    fn open_tab(&self, url: &str) -> Result<AgentTabInfo, String>;
    fn close_tab(&self, tab_id: u32) -> Result<(), String>;
    fn switch_tab(&self, tab_id: u32) -> Result<(), String>;
    fn navigate_tab(&self, tab_id: u32, url: &str) -> Result<AgentTabInfo, String>;
    fn wait_for_load(&self, _tab_id: u32, _timeout_ms: u64) -> Result<AgentTabInfo, String> {
        Err("wait_for_load is not supported by this bridge".to_string())
    }
    fn snapshot_tab(&self, tab_id: u32) -> Result<SnapshotResult, String>;
    fn inspect_element(&self, tab_id: u32, element_id: &str) -> Result<ElementMetadata, String>;
    fn click_element(&self, tab_id: u32, element_id: &str) -> Result<String, String>;
    fn type_text(&self, tab_id: u32, element_id: &str, text: &str) -> Result<String, String>;
    fn scroll_tab(&self, tab_id: u32, dx: i32, dy: i32) -> Result<(), String>;
    fn screenshot_tab(&self, tab_id: u32) -> Result<String, String>;
    fn get_tab_url(&self, tab_id: u32) -> Result<String, String>;
    /// Displays an unspoofable native OS confirmation dialog on the UI thread with
    /// Allow once, Always allow this domain, and Deny (default).
    fn confirm_sensitive_action(&self, title: &str, prompt: &str, domain: &str) -> ConfirmDecision;
    /// Persists a user-approved domain to config.
    fn on_domain_approved(&self, domain: &str);
}
