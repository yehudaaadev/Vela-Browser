//! Local AI-agent MCP server and security/permission guardrails for Oxyn.
//!
//! Exposes a localhost-only (`127.0.0.1`) MCP Streamable HTTP server protected by
//! per-session bearer auth, strict `Host`/`Origin` validation, rate limiting,
//! per-domain allow/deny policies, sensitive-action confirmation hooks, prompt-injection
//! framing, a kill switch, and an append-only local audit log.

pub mod audit;
pub mod bridge;
pub mod policy;
pub mod security;
pub mod server;
pub mod snapshot;
pub mod task;

pub use audit::AuditLogger;
pub use bridge::{AgentTabInfo, BrowserBridge, ConfirmDecision, ElementMetadata};
pub use policy::{
    BLOCKED_AGENT_DOWNLOAD_EXTENSIONS, DEFAULT_ALLOW_ONCE_TTL_SECS, DomainPolicy,
    PermissionDecision, classify_sensitive_click, classify_sensitive_input,
    extract_domain_from_url, format_download_size, is_blocked_agent_download,
    is_forbidden_agent_url, sanitize_dialog_text,
};
pub use security::{
    RateLimiter, SessionToken, delete_token_file, validate_host_header, validate_origin_header,
    write_restricted_token_file,
};
pub use server::{AgentServerConfig, AgentServerHandle, DEFAULT_AGENT_PORT, start_agent_server};
pub use snapshot::{ElementRef, SnapshotResult, format_ax_tree};
pub use task::{TaskManager, TaskStatusInfo, format_action_preview};
