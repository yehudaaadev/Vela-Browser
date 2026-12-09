use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

#[derive(Debug, Serialize)]
struct AuditEntry<'a> {
    ts_unix: u64,
    tool: &'a str,
    tab_id: Option<u32>,
    domain: &'a str,
    decision: &'a str,
    ok: bool,
}

/// Append-only local JSON Lines audit log for agent actions.
///
/// Never logs bearer tokens or typed secrets.
pub struct AuditLogger {
    path: PathBuf,
    lock: Mutex<()>,
}

impl AuditLogger {
    pub fn new(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn record(
        &self,
        tool: &str,
        tab_id: Option<u32>,
        domain: &str,
        decision: &str,
        ok: bool,
    ) {
        let _guard = self.lock.lock();
        let ts_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let entry = AuditEntry {
            ts_unix,
            tool,
            tab_id,
            domain,
            decision,
            ok,
        };
        let Ok(line) = serde_json::to_string(&entry) else {
            return;
        };
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    pub fn read_recent(&self, max_lines: usize) -> Vec<String> {
        let Ok(content) = fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        let lines: Vec<String> = content.lines().map(ToOwned::to_owned).collect();
        let start = lines.len().saturating_sub(max_lines);
        lines[start..].to_vec()
    }
}
