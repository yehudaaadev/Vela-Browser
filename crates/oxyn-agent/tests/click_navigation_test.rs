use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use oxyn_agent::{
    AgentServerConfig, AgentTabInfo, BrowserBridge, ConfirmDecision, ElementMetadata,
    SnapshotResult, format_ax_tree, start_agent_server,
};
use serde_json::{Value, json};

struct LocalPageBridge {
    base_url: String,
    current_url: Mutex<String>,
    current_title: Mutex<String>,
}

impl LocalPageBridge {
    fn new(base_url: String) -> Self {
        Self {
            current_url: Mutex::new(base_url.clone()),
            current_title: Mutex::new("Home".to_string()),
            base_url,
        }
    }

    fn fetch_local(&self, url: &str) -> Result<String, String> {
        let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let port = parsed.port().unwrap_or(80);
        let path = parsed.path();
        let mut stream =
            TcpStream::connect((host, port)).map_err(|e| format!("connect failed: {e}"))?;
        let req = format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("write failed: {e}"))?;
        let mut resp = String::new();
        stream
            .read_to_string(&mut resp)
            .map_err(|e| format!("read failed: {e}"))?;
        Ok(resp)
    }
}

impl BrowserBridge for LocalPageBridge {
    fn list_tabs(&self) -> Result<Vec<AgentTabInfo>, String> {
        Ok(vec![AgentTabInfo {
            tab_id: 1,
            title: self.current_title.lock().unwrap().clone(),
            url: self.current_url.lock().unwrap().clone(),
            active: true,
            slept: false,
            pinned: false,
        }])
    }

    fn open_tab(&self, url: &str) -> Result<AgentTabInfo, String> {
        let body = self.fetch_local(url)?;
        let title = if body.contains("Destination Reached") {
            "Destination"
        } else {
            "Home"
        };
        *self.current_url.lock().unwrap() = url.to_string();
        *self.current_title.lock().unwrap() = title.to_string();
        Ok(AgentTabInfo {
            tab_id: 1,
            title: title.to_string(),
            url: url.to_string(),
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

    fn navigate_tab(&self, _tab_id: u32, url: &str) -> Result<AgentTabInfo, String> {
        self.open_tab(url)
    }

    fn snapshot_tab(&self, _tab_id: u32) -> Result<SnapshotResult, String> {
        let url = self.current_url.lock().unwrap().clone();
        let title = self.current_title.lock().unwrap().clone();
        let nodes = if url.ends_with("/destination") {
            vec![json!({
                "nodeId": "1",
                "backendDOMNodeId": 200,
                "role": { "value": "heading" },
                "name": { "value": "Destination Reached" }
            })]
        } else {
            vec![
                json!({
                    "nodeId": "1",
                    "backendDOMNodeId": 100,
                    "role": { "value": "link" },
                    "name": { "value": "Go to destination" }
                }),
                json!({
                    "nodeId": "2",
                    "backendDOMNodeId": 101,
                    "role": { "value": "link" },
                    "name": { "value": "Hidden zero-sized link" }
                }),
            ]
        };
        Ok(format_ax_tree(&json!({ "nodes": nodes }), &url, &title))
    }

    fn inspect_element(&self, _tab_id: u32, element_id: &str) -> Result<ElementMetadata, String> {
        let url = self.current_url.lock().unwrap().clone();
        let (label, href) = match element_id {
            "e1" => ("Go to destination", "/destination"),
            "e2" => ("Hidden zero-sized link", "/hidden"),
            _ => return Err(format!("Unknown element '{element_id}'")),
        };
        Ok(ElementMetadata {
            tag: "a".into(),
            role: "link".into(),
            label: label.into(),
            href: href.into(),
            page_url: url,
            inside_form: false,
            can_submit_form: false,
            ..ElementMetadata::default()
        })
    }

    fn click_element(&self, _tab_id: u32, element_id: &str) -> Result<String, String> {
        match element_id {
            "e1" => {
                let before = self.current_url.lock().unwrap().clone();
                let dest = format!("{}/destination", self.base_url);
                let body = self.fetch_local(&dest)?;
                assert!(body.contains("Destination Reached"));
                *self.current_url.lock().unwrap() = dest.clone();
                *self.current_title.lock().unwrap() = "Destination".to_string();
                Ok(format!(
                    "Clicked e1 (link: \"Go to destination\") at (120, 48); navigated from {before} to {dest}"
                ))
            }
            "e2" => Err("Refusing to click 'e2': bounding box is zero-sized (0.0x0.0)".into()),
            _ => Err(format!("Unknown element '{element_id}'")),
        }
    }

    fn type_text(&self, _tab_id: u32, _element_id: &str, _text: &str) -> Result<String, String> {
        Ok("Typed".into())
    }

    fn scroll_tab(&self, _tab_id: u32, _dx: i32, _dy: i32) -> Result<(), String> {
        Ok(())
    }

    fn screenshot_tab(&self, _tab_id: u32) -> Result<String, String> {
        Ok(String::new())
    }

    fn get_tab_url(&self, _tab_id: u32) -> Result<String, String> {
        Ok(self.current_url.lock().unwrap().clone())
    }

    fn confirm_sensitive_action(
        &self,
        _title: &str,
        _prompt: &str,
        _domain: &str,
    ) -> ConfirmDecision {
        ConfirmDecision::Deny
    }

    fn on_domain_approved(&self, _domain: &str) {}
}

fn spawn_test_http_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test page");
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let mut buf = [0u8; 1024];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let body = if req.starts_with("GET /destination ") {
                "<!doctype html><html><head><title>Destination</title></head><body><h1>Destination Reached</h1></body></html>"
            } else {
                "<!doctype html><html><head><title>Home</title></head><body><a href=\"/destination\">Go to destination</a></body></html>"
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://{addr}")
}

fn mcp_post(
    addr: std::net::SocketAddr,
    token: &str,
    session_id: Option<&str>,
    payload: &Value,
) -> (String, Option<String>) {
    let body = serde_json::to_string(payload).unwrap();
    let mut headers = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: {addr}\r\n\
         Authorization: Bearer {token}\r\n\
         Content-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\n\
         Content-Length: {}\r\n",
        body.len()
    );
    if let Some(sid) = session_id {
        headers.push_str(&format!("mcp-session-id: {sid}\r\n"));
    }
    headers.push_str("Connection: close\r\n\r\n");
    headers.push_str(&body);

    let mut stream = TcpStream::connect(addr).expect("connect MCP server");
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    stream.write_all(headers.as_bytes()).unwrap();
    stream.flush().ok();

    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    let sid = raw.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        lower
            .strip_prefix("mcp-session-id:")
            .map(|v| line[line.len() - v.len()..].trim().to_string())
    });
    let resp_body = raw
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or(raw);
    (resp_body, sid)
}

#[test]
fn page_click_navigates_on_local_test_page_and_rejects_zero_sized_element() {
    let base_url = spawn_test_http_server();
    let audit_path = std::env::temp_dir().join(format!(
        "oxyn-click-nav-test-{}.log",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&audit_path);

    let cfg = AgentServerConfig {
        port: 0,
        allow_screenshot: false,
        audit_log_path: audit_path.clone(),
        allowed_domains: vec!["127.0.0.1".into()],
        denied_domains: Vec::new(),
        ..AgentServerConfig::default()
    };
    let bridge = Arc::new(LocalPageBridge::new(base_url.clone()));
    let handle = start_agent_server(cfg, bridge).expect("start agent server");
    let addr = handle.addr();
    let token = handle.reveal_token_for_ui().expect("session token");

    let (init_resp, sid) = mcp_post(
        addr,
        &token,
        None,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "click-test", "version": "1.0" }
            }
        }),
    );
    assert!(
        init_resp.contains("protocolVersion"),
        "initialize failed: {init_resp}"
    );

    let _ = mcp_post(
        addr,
        &token,
        sid.as_deref(),
        &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );

    let (open_resp, _) = mcp_post(
        addr,
        &token,
        sid.as_deref(),
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "tabs.open", "arguments": { "url": base_url } }
        }),
    );
    assert!(open_resp.contains("Home"), "open_tab failed: {open_resp}");

    let (click_resp, _) = mcp_post(
        addr,
        &token,
        sid.as_deref(),
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "page.click", "arguments": { "tab_id": 1, "element_id": "e1" } }
        }),
    );
    assert!(
        click_resp.contains("navigated from") && click_resp.contains("/destination"),
        "expected navigation confirmation, got: {click_resp}"
    );

    let (snap_resp, _) = mcp_post(
        addr,
        &token,
        sid.as_deref(),
        &json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "page.snapshot", "arguments": { "tab_id": 1 } }
        }),
    );
    assert!(
        snap_resp.contains("Destination Reached") && snap_resp.contains("/destination"),
        "expected destination page after click, got: {snap_resp}"
    );

    let (zero_resp, _) = mcp_post(
        addr,
        &token,
        sid.as_deref(),
        &json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "page.click", "arguments": { "tab_id": 1, "element_id": "e2" } }
        }),
    );
    assert!(
        zero_resp.contains("zero-sized") || zero_resp.contains("error"),
        "expected zero-sized click refusal, got: {zero_resp}"
    );

    handle.kill();
    let _ = std::fs::remove_file(&audit_path);
}
