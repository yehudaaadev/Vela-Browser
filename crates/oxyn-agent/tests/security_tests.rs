use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use oxyn_agent::{
    AgentServerConfig, AgentTabInfo, BrowserBridge, ConfirmDecision, ElementMetadata,
    SnapshotResult, format_ax_tree, start_agent_server,
};
use serde_json::json;

struct MockBridge {
    confirm_result: AtomicBool,
}

impl MockBridge {
    fn new(confirm: bool) -> Self {
        Self {
            confirm_result: AtomicBool::new(confirm),
        }
    }
}

impl BrowserBridge for MockBridge {
    fn list_tabs(&self) -> Result<Vec<AgentTabInfo>, String> {
        Ok(vec![AgentTabInfo {
            tab_id: 1,
            title: "Example".into(),
            url: "https://example.org".into(),
            active: true,
            slept: false,
            pinned: false,
        }])
    }

    fn open_tab(&self, url: &str) -> Result<AgentTabInfo, String> {
        Ok(AgentTabInfo {
            tab_id: 2,
            title: "Opened".into(),
            url: url.into(),
            active: true,
            slept: false,
            pinned: false,
        })
    }

    fn close_tab(&self, _tab_id: u32) -> Result<(), String> {
        Ok(())
    }

    fn switch_tab(&self, _tab_id: u32) -> Result<(), String> {
        Ok(())
    }

    fn navigate_tab(&self, tab_id: u32, url: &str) -> Result<AgentTabInfo, String> {
        Ok(AgentTabInfo {
            tab_id,
            title: "Navigated".into(),
            url: url.into(),
            active: true,
            slept: false,
            pinned: false,
        })
    }

    fn snapshot_tab(&self, _tab_id: u32) -> Result<SnapshotResult, String> {
        let tree = json!({
            "nodes": [
                { "ignored": false, "role": { "value": "heading" }, "name": { "value": "Hello World" } },
                { "ignored": false, "role": { "value": "link" }, "name": { "value": "More info" }, "backendDOMNodeId": 7 }
            ]
        });
        Ok(format_ax_tree(&tree, "https://example.org", "Example"))
    }

    fn inspect_element(&self, _tab_id: u32, _element_id: &str) -> Result<ElementMetadata, String> {
        Ok(ElementMetadata {
            tag: "input".into(),
            role: "textbox".into(),
            input_type: "password".into(),
            autocomplete: "current-password".into(),
            name: "password".into(),
            id: "pw".into(),
            label: "Password".into(),
            href: String::new(),
            page_url: "https://example.org/login".into(),
            inside_form: true,
            can_submit_form: false,
        })
    }

    fn click_element(&self, _tab_id: u32, element_id: &str) -> Result<String, String> {
        Ok(format!("Clicked {element_id}"))
    }

    fn type_text(&self, _tab_id: u32, element_id: &str, _text: &str) -> Result<String, String> {
        Ok(format!("Typed into {element_id}"))
    }

    fn scroll_tab(&self, _tab_id: u32, _dx: i32, _dy: i32) -> Result<(), String> {
        Ok(())
    }

    fn screenshot_tab(&self, _tab_id: u32) -> Result<String, String> {
        Ok("iVBORw0KGgo=".into())
    }

    fn get_tab_url(&self, _tab_id: u32) -> Result<String, String> {
        Ok("https://example.org".into())
    }

    fn confirm_sensitive_action(&self, _title: &str, _prompt: &str, _domain: &str) -> ConfirmDecision {
        if self.confirm_result.load(Ordering::SeqCst) {
            ConfirmDecision::AllowOnce
        } else {
            ConfirmDecision::Deny
        }
    }

    fn on_domain_approved(&self, _domain: &str) {}
}

fn send_raw_http(addr: std::net::SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(addr).expect("connect to agent server");
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();
    stream.write_all(request.as_bytes()).expect("write request");
    stream.flush().ok();
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    resp
}

#[test]
fn blocks_unauthenticated_dns_rebinding_and_web_page_cors_requests() {
    let audit_path = std::env::temp_dir().join(format!(
        "oxyn-agent-sec-test-{}.log",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&audit_path);

    let cfg = AgentServerConfig {
        port: 0,
        allow_screenshot: false,
        audit_log_path: audit_path.clone(),
        allowed_domains: vec!["example.org".into()],
        denied_domains: vec!["denied.example".into()],
        ..AgentServerConfig::default()
    };
    let handle = start_agent_server(cfg, Arc::new(MockBridge::new(false)))
        .expect("start agent server on ephemeral loopback port");
    let addr = handle.addr();
    let token = handle.reveal_token_for_ui().expect("active session token");

    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;

    // 1. Missing bearer token -> 401
    let r_unauth = send_raw_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            body.len(),
            body
        ),
    );
    assert!(r_unauth.starts_with("HTTP/1.1 401"), "expected 401, got: {r_unauth}");

    // 2. DNS rebinding Host header -> 403
    let r_rebind = send_raw_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: evil.attacker.com:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            token,
            body.len(),
            body
        ),
    );
    assert!(r_rebind.starts_with("HTTP/1.1 403"), "expected 403, got: {r_rebind}");

    // 3. External web page Origin header -> 403 and no CORS headers
    let r_origin = send_raw_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: https://evil.com\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            token,
            body.len(),
            body
        ),
    );
    assert!(r_origin.starts_with("HTTP/1.1 403"), "expected 403, got: {r_origin}");
    assert!(!r_origin.to_ascii_lowercase().contains("access-control-allow-origin"));

    // 4. Local test web server CORS preflight (OPTIONS from http://127.0.0.1:8080) -> 403
    let r_preflight = send_raw_http(
        addr,
        &format!(
            "OPTIONS /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:8080\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: authorization,content-type\r\nConnection: close\r\n\r\n",
            addr.port()
        ),
    );
    assert!(
        r_preflight.starts_with("HTTP/1.1 403"),
        "expected 403 on browser CORS preflight, got: {r_preflight}"
    );
    assert!(!r_preflight.to_ascii_lowercase().contains("access-control-allow-origin"));

    // 5. Valid authenticated MCP tools/call (page.snapshot) -> 200 with UNTRUSTED wrapper
    let call_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"page.snapshot","arguments":{"tab_id":1}}}"#;
    let r_ok = send_raw_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            token,
            call_body.len(),
            call_body
        ),
    );
    assert!(r_ok.starts_with("HTTP/1.1 200"), "expected 200, got: {r_ok}");
    assert!(r_ok.contains("UNTRUSTED_PAGE_CONTENT"), "missing untrusted wrapper: {r_ok}");
    assert!(r_ok.contains("[e1] link"), "missing element id: {r_ok}");

    // 6. Kill switch revokes token and stops server
    handle.kill();
    assert!(!handle.is_running());
    assert!(handle.reveal_token_for_ui().is_none());

    let _ = std::fs::remove_file(&audit_path);
}

#[test]
fn token_file_lifecycle_and_never_logged_in_audit_or_debug() {
    let pid = std::process::id();
    let audit_path = std::env::temp_dir().join(format!("oxyn-token-audit-{pid}.log"));
    let token_path = std::env::temp_dir().join(format!("oxyn-token-file-{pid}.token"));
    let _ = std::fs::remove_file(&audit_path);
    let _ = std::fs::remove_file(&token_path);

    let cfg = AgentServerConfig {
        port: 0,
        allow_screenshot: false,
        audit_log_path: audit_path.clone(),
        allowed_domains: vec!["example.org".into()],
        denied_domains: Vec::new(),
        token_file_path: Some(token_path.clone()),
        ..AgentServerConfig::default()
    };
    let handle = start_agent_server(cfg, Arc::new(MockBridge::new(false)))
        .expect("start agent server with token file");
    let addr = handle.addr();
    let token = handle.reveal_token_for_ui().expect("active token");

    // Token file must exist and contain the exact session token.
    let file_contents = std::fs::read_to_string(&token_path).expect("read restricted token file");
    assert_eq!(file_contents.trim(), token);

    // SessionToken Debug formatting must never leak the raw token.
    let debug_out = format!("{:?}", oxyn_agent::SessionToken::from_raw(token.clone()));
    assert!(!debug_out.contains(&token), "Debug output leaked token");

    // Exercise authenticated request so audit entries are written.
    let call_body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"tabs.list","arguments":{}}}"#;
    let resp = send_raw_http(
        addr,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            token,
            call_body.len(),
            call_body
        ),
    );
    assert!(resp.starts_with("HTTP/1.1 200"), "expected 200, got: {resp}");

    // Kill switch must delete the token file.
    handle.kill();
    assert!(
        !token_path.exists(),
        "token file must be deleted on kill switch"
    );

    // Audit log must never contain the token.
    let audit_contents = std::fs::read_to_string(&audit_path).unwrap_or_default();
    assert!(
        !audit_contents.contains(&token),
        "audit log leaked session token"
    );

    // Second session must regenerate a different token and delete it on Drop.
    let cfg2 = AgentServerConfig {
        port: 0,
        allow_screenshot: false,
        audit_log_path: audit_path.clone(),
        token_file_path: Some(token_path.clone()),
        ..AgentServerConfig::default()
    };
    let token2 = {
        let h2 = start_agent_server(cfg2, Arc::new(MockBridge::new(false)))
            .expect("start second agent server");
        let t2 = h2.reveal_token_for_ui().expect("second session token");
        assert_ne!(t2, token, "token must be regenerated every session");
        assert!(token_path.exists());
        t2
    };
    assert!(
        !token_path.exists(),
        "token file must be deleted on shutdown/Drop"
    );
    let audit_after = std::fs::read_to_string(&audit_path).unwrap_or_default();
    assert!(!audit_after.contains(&token2), "audit log leaked token2");

    let _ = std::fs::remove_file(&audit_path);
}
