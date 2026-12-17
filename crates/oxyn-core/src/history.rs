use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visited_at_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryRange {
    LastHour,
    Last24Hours,
    Last7Days,
    AllTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryStore {
    pub enabled: bool,
    pub entries: Vec<HistoryEntry>,
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self {
            enabled: true,
            entries: Vec::new(),
        }
    }
}

impl HistoryStore {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize history failed: {e}"))?;
        crate::atomic::atomic_write(path, json.as_bytes())
            .map_err(|e| format!("write history failed: {e}"))
    }

    pub fn record(&mut self, url: &str, title: &str) {
        self.record_at(url, title, now_unix());
    }

    pub fn record_at(&mut self, url: &str, title: &str, timestamp: u64) {
        if !self.enabled {
            return;
        }
        let trimmed = url.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || lower.starts_with("vela://")
            || lower.starts_with("oxyn://")
            || lower.starts_with("about:")
            || lower.starts_with("data:")
            || lower.starts_with("javascript:")
            || lower.starts_with("blob:")
            || lower.starts_with("file:")
        {
            return;
        }
        // Collapse consecutive duplicate visits to the same URL within 5 seconds.
        if let Some(last) = self.entries.last_mut()
            && last.url == trimmed
            && timestamp.saturating_sub(last.visited_at_unix) < 5
        {
            if !title.trim().is_empty() {
                last.title = title.trim().to_string();
            }
            return;
        }
        self.entries.push(HistoryEntry {
            url: trimmed.to_string(),
            title: if title.trim().is_empty() {
                trimmed.to_string()
            } else {
                title.trim().to_string()
            },
            visited_at_unix: timestamp,
        });
        if self.entries.len() > 5000 {
            let overflow = self.entries.len() - 5000;
            self.entries.drain(0..overflow);
        }
    }

    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .rev()
            .filter(|e| {
                q.is_empty()
                    || e.url.to_ascii_lowercase().contains(&q)
                    || e.title.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn clear_range(&mut self, range: HistoryRange, now: u64) -> usize {
        let before = self.entries.len();
        let cutoff = match range {
            HistoryRange::LastHour => now.saturating_sub(3600),
            HistoryRange::Last24Hours => now.saturating_sub(86_400),
            HistoryRange::Last7Days => now.saturating_sub(7 * 86_400),
            HistoryRange::AllTime => {
                self.entries.clear();
                return before;
            }
        };
        self.entries.retain(|e| e.visited_at_unix < cutoff);
        before - self.entries.len()
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_record_search_and_clear_range() {
        let mut store = HistoryStore::default();
        store.record_at("https://a.example", "Site A", 10_000);
        store.record_at("https://b.example/docs", "Rust Docs", 19_000);
        store.record_at("vela://settings", "Settings", 19_500);
        store.record_at("vela://newtab", "New Tab", 19_600);
        store.record_at("OXYN://internal", "Internal", 19_700);
        store.record_at("DATA:text/html,hi", "Data", 19_800);

        assert_eq!(store.entries.len(), 2);
        assert_eq!(store.search("rust").len(), 1);

        let removed = store.clear_range(HistoryRange::LastHour, 20_000);
        assert_eq!(removed, 1);
        assert_eq!(store.entries.len(), 1);
        assert_eq!(store.entries[0].url, "https://a.example");

        store.enabled = false;
        store.record_at("https://c.example", "Site C", 21_000);
        assert_eq!(store.entries.len(), 1);
    }
}
