use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionRestoreMode {
    On,
    #[default]
    Ask,
    Off,
}

impl SessionRestoreMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "on" | "always" => Self::On,
            "off" | "never" => Self::Off,
            _ => Self::Ask,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Ask => "ask",
            Self::Off => "off",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTab {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub active_index: usize,
}

impl SessionState {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut state: Self = serde_json::from_str(&raw).unwrap_or_default();
        state.sanitize();
        state
    }

    /// Clamps `active_index` into range so malformed session files cannot
    /// panic later when restoring the active tab.
    pub fn sanitize(&mut self) {
        if self.tabs.is_empty() {
            self.active_index = 0;
        } else if self.active_index >= self.tabs.len() {
            self.active_index = self.tabs.len() - 1;
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize session failed: {e}"))?;
        crate::atomic::atomic_write(path, json.as_bytes())
            .map_err(|e| format!("write session failed: {e}"))
    }

    pub fn clear(path: &Path) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("oxyn-session-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn session_load_tolerates_missing_and_corrupt_files() {
        let dir = temp_dir("corrupt");
        let path = dir.join("session.json");

        assert!(SessionState::load(&path).tabs.is_empty());

        fs::write(&path, b"{\"tabs\":[{\"url\":\"https://a.example\"").unwrap();
        assert!(SessionState::load(&path).tabs.is_empty());

        fs::write(&path, [0xff, 0x00, 0xfe]).unwrap();
        assert!(SessionState::load(&path).tabs.is_empty());

        let state = SessionState {
            tabs: vec![SessionTab {
                url: "https://a.example".into(),
                title: "A".into(),
                pinned: true,
            }],
            active_index: 0,
        };
        state.save(&path).unwrap();
        let loaded = SessionState::load(&path);
        assert_eq!(loaded.tabs.len(), 1);
        assert!(loaded.tabs[0].pinned);
        assert_eq!(loaded.active_index, 0);

        // Partial/legacy session files load with defaults and clamp active_index.
        fs::write(&path, b"{\"tabs\":[{\"url\":\"https://a.example\"}],\"active_index\":99}").unwrap();
        let partial = SessionState::load(&path);
        assert_eq!(partial.tabs.len(), 1);
        assert_eq!(partial.tabs[0].title, "");
        assert_eq!(partial.active_index, 0);
        fs::write(&path, b"{}").unwrap();
        let empty = SessionState::load(&path);
        assert!(empty.tabs.is_empty());
        assert_eq!(empty.active_index, 0);

        SessionState::clear(&path);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
