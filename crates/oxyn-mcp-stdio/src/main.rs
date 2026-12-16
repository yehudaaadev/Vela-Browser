use std::{env, fs, path::PathBuf};

use oxyn_mcp_stdio::decode_chunked;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

const DEFAULT_PORT: u16 = 43117;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port: u16 = env::var("OXYN_AGENT_PORT")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let token_path = resolve_token_path();

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();
    let mut session_id: Option<String> = None;
    let mut launched_oxyn = false;

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut token = read_non_empty_token(&token_path);
        if token.is_none() && !launched_oxyn {
            launched_oxyn = try_launch_oxyn_browser();
            if launched_oxyn {
                token = wait_for_token(&token_path, std::time::Duration::from_secs(10)).await;
            }
        }
        let Some(token) = token else {
            let err = json_rpc_error(trimmed, -32001, "Oxyn agent session token file not found. Start Oxyn Browser first.");
            let _ = stdout.write_all(format!("{err}\n").as_bytes()).await;
            let _ = stdout.flush().await;
            continue;
        };

        let mut resp = post_mcp_http(port, &token, session_id.as_deref(), trimmed).await;
        if resp.is_err() && !launched_oxyn {
            launched_oxyn = try_launch_oxyn_browser();
            if launched_oxyn
                && let Some(fresh) = wait_for_token(&token_path, std::time::Duration::from_secs(10)).await
            {
                resp = post_mcp_http(port, &fresh, session_id.as_deref(), trimmed).await;
            }
        }
        match resp {
            Ok((new_sid, payloads)) => {
                if let Some(sid) = new_sid {
                    session_id = Some(sid);
                }
                for payload in payloads {
                    let _ = stdout.write_all(format!("{payload}\n").as_bytes()).await;
                }
                let _ = stdout.flush().await;
            }
            Err(e) => {
                let err = json_rpc_error(trimmed, -32002, &format!("Failed to reach Oxyn MCP server on 127.0.0.1:{port}: {e}"));
                let _ = stdout.write_all(format!("{err}\n").as_bytes()).await;
                let _ = stdout.flush().await;
            }
        }
    }
}

fn read_non_empty_token(path: &PathBuf) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

async fn wait_for_token(path: &PathBuf, timeout: std::time::Duration) -> Option<String> {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        if let Some(tok) = read_non_empty_token(path) {
            return Some(tok);
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    None
}

fn try_launch_oxyn_browser() -> bool {
    let Ok(self_exe) = env::current_exe() else {
        return false;
    };
    let Some(dir) = self_exe.parent() else {
        return false;
    };
    let oxyn_exe = dir.join("vela.exe");
    if !oxyn_exe.is_file() {
        return false;
    }
    std::process::Command::new(oxyn_exe)
        .arg("--enable-agent")
        .spawn()
        .is_ok()
}

fn resolve_token_path() -> PathBuf {
    if let Ok(p) = env::var("OXYN_AGENT_TOKEN_PATH")
        && !p.trim().is_empty()
    {
        return PathBuf::from(p.trim());
    }
    if let Ok(local) = env::var("LOCALAPPDATA")
        && !local.trim().is_empty()
    {
        return PathBuf::from(local.trim())
            .join("Oxyn")
            .join("agent-session.token");
    }
    env::temp_dir().join("Oxyn").join("agent-session.token")
}

fn json_rpc_error(req_line: &str, code: i64, message: &str) -> String {
    let id = serde_json::from_str::<serde_json::Value>(req_line)
        .ok()
        .and_then(|v| v.get("id").cloned())
        .unwrap_or(serde_json::Value::Null);
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
    .to_string()
}

async fn post_mcp_http(
    port: u16,
    token: &str,
    session_id: Option<&str>,
    body: &str,
) -> Result<(Option<String>, Vec<String>), String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;

    let mut req = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         Authorization: Bearer {token}\r\n\
         Accept: application/json, text/event-stream\r\n\
         Content-Type: application/json\r\n\
         Connection: close\r\n\
         Content-Length: {}\r\n",
        body.len()
    );
    if let Some(sid) = session_id {
        req.push_str(&format!("Mcp-Session-Id: {sid}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);

    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .await
        .map_err(|e| e.to_string())?;

    let raw_str = String::from_utf8_lossy(&raw);
    let Some((head, resp_body)) = raw_str.split_once("\r\n\r\n") else {
        return Err("Invalid HTTP response".to_string());
    };

    let mut new_sid = None;
    let mut is_chunked = false;
    let mut is_sse = false;
    let mut status_ok = false;
    for (i, line) in head.split("\r\n").enumerate() {
        if i == 0 {
            status_ok = line.contains(" 200 ") || line.contains(" 202 ");
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("mcp-session-id") {
                new_sid = Some(v.trim().to_string());
            } else if k.eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            } else if k.eq_ignore_ascii_case("content-type")
                && v.to_ascii_lowercase().contains("text/event-stream")
            {
                is_sse = true;
            }
        }
    }

    let decoded = if is_chunked {
        decode_chunked(resp_body)
    } else {
        resp_body.to_string()
    };

    if !status_ok {
        return Err(format!("HTTP error: {}", decoded.trim()));
    }

    let mut out = Vec::new();
    if is_sse {
        for line in decoded.lines() {
            if let Some(data) = line.strip_prefix("data:") {
                let d = data.trim();
                if !d.is_empty() {
                    out.push(d.to_string());
                }
            }
        }
    } else {
        let t = decoded.trim();
        if !t.is_empty() {
            out.push(t.to_string());
        }
    }
    Ok((new_sid, out))
}


