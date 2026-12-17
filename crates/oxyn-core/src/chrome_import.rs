use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bookmarks::BookmarksStore;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChromeProfileInfo {
    pub id: String,
    pub name: String,
    pub email: String,
    pub bookmark_count: usize,
}

/// Returns `%LOCALAPPDATA%\Google\Chrome\User Data` if present on Windows.
pub fn default_chrome_user_data_dir() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(local)
        .join("Google")
        .join("Chrome")
        .join("User Data");
    if p.is_dir() { Some(p) } else { None }
}

pub fn discover_chrome_profiles() -> Vec<ChromeProfileInfo> {
    let Some(root) = default_chrome_user_data_dir() else {
        return Vec::new();
    };
    discover_chrome_profiles_in(&root)
}

pub fn is_safe_profile_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-' || b == b'_')
}

pub fn discover_chrome_profiles_in(user_data_dir: &Path) -> Vec<ChromeProfileInfo> {
    let mut profiles = Vec::new();
    let local_state_path = user_data_dir.join("Local State");
    if let Ok(raw) = fs::read_to_string(&local_state_path)
        && let Ok(json) = serde_json::from_str::<Value>(&raw)
        && let Some(cache) = json
            .get("profile")
            .and_then(|p| p.get("info_cache"))
            .and_then(Value::as_object)
    {
        for (dir_name, meta) in cache {
            if !is_safe_profile_id(dir_name) {
                continue;
            }
            let profile_dir = user_data_dir.join(dir_name);
            if !profile_dir.is_dir() {
                continue;
            }
            let name = meta
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(dir_name)
                .to_string();
            let email = meta
                .get("user_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let bookmark_count = count_chrome_bookmarks(&profile_dir);
            profiles.push(ChromeProfileInfo {
                id: dir_name.clone(),
                name,
                email,
                bookmark_count,
            });
        }
    }

    if profiles.is_empty() {
        let def_dir = user_data_dir.join("Default");
        if def_dir.is_dir() {
            profiles.push(ChromeProfileInfo {
                id: "Default".to_string(),
                name: "Default".to_string(),
                email: String::new(),
                bookmark_count: count_chrome_bookmarks(&def_dir),
            });
        }
    }

    profiles.sort_by(|a, b| a.id.cmp(&b.id));
    profiles
}

fn count_chrome_bookmarks(profile_dir: &Path) -> usize {
    let path = profile_dir.join("Bookmarks");
    let Ok(raw) = fs::read_to_string(path) else {
        return 0;
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return 0;
    };
    let mut tmp = BookmarksStore::default();
    collect_from_chrome_json(&json, &mut tmp)
}

pub fn import_chrome_bookmarks(
    user_data_dir: &Path,
    profile_id: &str,
    store: &mut BookmarksStore,
) -> Result<usize, String> {
    if !is_safe_profile_id(profile_id) {
        return Err("invalid Chrome profile id".to_string());
    }
    let bookmarks_path = user_data_dir.join(profile_id).join("Bookmarks");
    if !bookmarks_path.is_file() {
        return Ok(0);
    }
    let raw = fs::read_to_string(&bookmarks_path)
        .map_err(|e| format!("failed to read Chrome Bookmarks: {e}"))?;
    let json: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid Chrome Bookmarks JSON: {e}"))?;
    Ok(collect_from_chrome_json(&json, store))
}

fn collect_from_chrome_json(json: &Value, store: &mut BookmarksStore) -> usize {
    let Some(roots) = json.get("roots").and_then(Value::as_object) else {
        return 0;
    };
    let mut added = 0;
    for (key, label) in [
        ("bookmark_bar", "Bookmarks Bar"),
        ("other", "Other Bookmarks"),
        ("synced", "Mobile Bookmarks"),
    ] {
        if let Some(node) = roots.get(key) {
            added += walk_bookmark_node(node, label, store);
        }
    }
    added
}

fn walk_bookmark_node(node: &Value, folder: &str, store: &mut BookmarksStore) -> usize {
    let mut added = 0;
    let node_type = node.get("type").and_then(Value::as_str).unwrap_or("");
    if node_type == "url" {
        let url = node.get("url").and_then(Value::as_str).unwrap_or("").trim();
        let lower = url.to_ascii_lowercase();
        if (lower.starts_with("http://") || lower.starts_with("https://"))
            && !store.is_bookmarked(url)
            && let Some(title) = node.get("name").and_then(Value::as_str).or(Some(""))
            && store.add_with_folder(url, title, folder).is_some()
        {
            added += 1;
        }
    }
    let next_folder = if node_type == "folder" {
        let name = node.get("name").and_then(Value::as_str).unwrap_or("").trim();
        if name.is_empty() {
            folder.to_string()
        } else if folder.is_empty() {
            name.to_string()
        } else {
            format!("{folder} / {name}")
        }
    } else {
        folder.to_string()
    };
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            added += walk_bookmark_node(child, &next_folder, store);
        }
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_profiles_and_imports_bookmarks_safely() {
        let root = std::env::temp_dir().join(format!("vela-chrome-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let prof = root.join("Profile 1");
        fs::create_dir_all(&prof).unwrap();

        fs::write(
            root.join("Local State"),
            r#"{"profile":{"info_cache":{"Profile 1":{"name":"Work","user_name":"user@example.com"},"../bad":{"name":"Evil"}}}}"#,
        )
        .unwrap();

        fs::write(
            prof.join("Bookmarks"),
            r#"{
              "roots": {
                "bookmark_bar": {
                  "type": "folder",
                  "children": [
                    {"type": "url", "name": "Rust", "url": "https://www.rust-lang.org/"},
                    {"type": "url", "name": "XSS", "url": "javascript:alert(1)"},
                    {"type": "folder", "name": "Sub", "children": [
                      {"type": "url", "name": "Docs", "url": "https://docs.rs/"}
                    ]}
                  ]
                },
                "other": {"type": "folder", "children": []}
              }
            }"#,
        )
        .unwrap();

        let profiles = discover_chrome_profiles_in(&root);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "Profile 1");
        assert_eq!(profiles[0].name, "Work");
        assert_eq!(profiles[0].email, "user@example.com");
        assert_eq!(profiles[0].bookmark_count, 2);

        let mut store = BookmarksStore::default();
        let added = import_chrome_bookmarks(&root, "Profile 1", &mut store).unwrap();
        assert_eq!(added, 2);
        assert_eq!(store.items[0].folder, "Bookmarks Bar");
        assert_eq!(store.items[1].folder, "Bookmarks Bar / Sub");
        assert!(import_chrome_bookmarks(&root, "../bad", &mut store).is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
