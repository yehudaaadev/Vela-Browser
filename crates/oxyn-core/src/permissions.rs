use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
}

impl PermissionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Microphone => "Microphone",
            Self::Geolocation => "Geolocation",
            Self::Notifications => "Notifications",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PermissionStore {
    pub entries: BTreeMap<String, BTreeMap<PermissionKind, PermissionDecision>>,
}

impl PermissionStore {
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
            .map_err(|e| format!("serialize permissions failed: {e}"))?;
        crate::atomic::atomic_write(path, json.as_bytes())
            .map_err(|e| format!("write permissions failed: {e}"))
    }

    pub fn origin_key(raw_url: &str) -> Option<String> {
        let parsed = Url::parse(raw_url).ok()?;
        let host = parsed.host_str()?;
        let scheme = parsed.scheme();
        if let Some(port) = parsed.port() {
            Some(format!("{scheme}://{host}:{port}"))
        } else {
            Some(format!("{scheme}://{host}"))
        }
    }

    pub fn get(&self, origin: &str, kind: PermissionKind) -> Option<PermissionDecision> {
        self.entries.get(origin)?.get(&kind).copied()
    }

    pub fn set(&mut self, origin: &str, kind: PermissionKind, decision: PermissionDecision) {
        self.entries
            .entry(origin.to_string())
            .or_default()
            .insert(kind, decision);
    }

    pub fn remove(&mut self, origin: &str, kind: PermissionKind) -> bool {
        let Some(map) = self.entries.get_mut(origin) else {
            return false;
        };
        let removed = map.remove(&kind).is_some();
        if map.is_empty() {
            self.entries.remove(origin);
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_store_set_get_remove() {
        let mut store = PermissionStore::default();
        let origin = PermissionStore::origin_key("https://meet.example.com/room/1").unwrap();
        assert_eq!(origin, "https://meet.example.com");
        assert_eq!(store.get(&origin, PermissionKind::Camera), None);

        store.set(&origin, PermissionKind::Camera, PermissionDecision::Allow);
        store.set(&origin, PermissionKind::Notifications, PermissionDecision::Deny);
        assert_eq!(
            store.get(&origin, PermissionKind::Camera),
            Some(PermissionDecision::Allow)
        );

        assert!(store.remove(&origin, PermissionKind::Camera));
        assert_eq!(store.get(&origin, PermissionKind::Camera), None);
        assert!(store.remove(&origin, PermissionKind::Notifications));
        assert!(store.entries.is_empty());
    }
}
