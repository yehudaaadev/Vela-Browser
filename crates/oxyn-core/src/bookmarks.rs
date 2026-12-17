use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub added_at_unix: u64,
    #[serde(default)]
    pub folder: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BookmarksStore {
    next_id: u64,
    pub items: Vec<Bookmark>,
}

impl BookmarksStore {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self {
                next_id: 1,
                items: Vec::new(),
            };
        };
        let mut store: Self = serde_json::from_str(&raw).unwrap_or_default();
        if store.next_id == 0 {
            store.next_id = store.items.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        }
        store
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize bookmarks failed: {e}"))?;
        crate::atomic::atomic_write(path, json.as_bytes())
            .map_err(|e| format!("write bookmarks failed: {e}"))
    }

    pub fn add(&mut self, url: &str, title: &str) -> Option<Bookmark> {
        self.add_with_folder(url, title, "")
    }

    pub fn add_with_folder(&mut self, url: &str, title: &str, folder: &str) -> Option<Bookmark> {
        let trimmed_url = url.trim();
        if trimmed_url.is_empty() {
            return None;
        }
        let clean_folder = folder.trim().to_string();
        if let Some(existing) = self.items.iter_mut().find(|b| b.url == trimmed_url) {
            if existing.folder.is_empty() && !clean_folder.is_empty() {
                existing.folder = clean_folder;
            }
            return Some(existing.clone());
        }
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let id = self.next_id;
        self.next_id += 1;
        let clean_title = if title.trim().is_empty() {
            trimmed_url.to_string()
        } else {
            title.trim().to_string()
        };
        let item = Bookmark {
            id,
            url: trimmed_url.to_string(),
            title: clean_title,
            added_at_unix: now_unix(),
            folder: clean_folder,
        };
        self.items.push(item.clone());
        Some(item)
    }

    pub fn remove_by_url(&mut self, url: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|b| b.url != url);
        self.items.len() != before
    }

    pub fn remove_by_id(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|b| b.id != id);
        self.items.len() != before
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.items.iter().any(|b| b.url == url)
    }

    /// Parses standard Netscape Bookmark HTML (`<A HREF="...">Title</A>`) and adds new entries.
    pub fn import_netscape_html(&mut self, html: &str) -> usize {
        let mut added = 0;
        let lower = html.to_ascii_lowercase();
        let mut cursor = 0;
        while cursor < lower.len() {
            let Some(rel) = lower[cursor..].find("<a") else {
                break;
            };
            let tag_start = cursor + rel;
            let after_a = tag_start + 2;
            let Some(next_byte) = lower.as_bytes().get(after_a) else {
                break;
            };
            if !next_byte.is_ascii_whitespace() && *next_byte != b'>' {
                cursor = after_a;
                continue;
            }
            let Some(rel_end) = lower[tag_start..].find('>') else {
                break;
            };
            let tag_end = tag_start + rel_end;
            let attrs = &html[tag_start..tag_end];
            let attrs_lower = &lower[tag_start..tag_end];

            let href = extract_attr(attrs, attrs_lower, "href");
            let Some(rel_close) = lower[tag_end + 1..].find("</a>") else {
                cursor = tag_end + 1;
                continue;
            };
            let title_raw = &html[tag_end + 1..tag_end + 1 + rel_close];
            let title = decode_basic_entities(title_raw.trim());

            if let Some(url) = href {
                let url_lower = url.to_ascii_lowercase();
                let normalized = if url_lower.starts_with("http://") {
                    format!("http://{}", &url[7..])
                } else if url_lower.starts_with("https://") {
                    format!("https://{}", &url[8..])
                } else {
                    String::new()
                };
                if !normalized.is_empty()
                    && !self.is_bookmarked(&normalized)
                    && self.add(&normalized, &title).is_some()
                {
                    added += 1;
                }
            }
            cursor = tag_end + 1 + rel_close + 4;
        }
        added
    }
}

fn extract_attr(orig: &str, lower: &str, name: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(rel) = lower[search_from..].find(name) {
        let pos = search_from + rel;
        let after = pos + name.len();
        let before_ok = pos == 0 || lower.as_bytes()[pos - 1].is_ascii_whitespace();
        let after_ok = after >= lower.len()
            || !(lower.as_bytes()[after].is_ascii_alphanumeric()
                || lower.as_bytes()[after] == b'-'
                || lower.as_bytes()[after] == b'_');
        if before_ok && after_ok {
            let rest = orig[after..].trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let rest = after_eq.trim_start();
                if let Some(stripped) = rest.strip_prefix('"') {
                    if let Some(end) = stripped.find('"') {
                        return Some(decode_basic_entities(&stripped[..end]));
                    }
                } else if let Some(stripped) = rest.strip_prefix('\'')
                    && let Some(end) = stripped.find('\'')
                {
                    return Some(decode_basic_entities(&stripped[..end]));
                }
            }
        }
        search_from = pos + name.len();
    }
    None
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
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
    fn add_remove_and_import_html() {
        let mut store = BookmarksStore::default();
        assert!(store.add("https://example.com", "Example").is_some());
        assert!(store.is_bookmarked("https://example.com"));
        // Duplicate URL does not add twice.
        assert_eq!(store.items.len(), 1);

        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <DL><p>
            <DT><A HREF="https://rust-lang.org" ADD_DATE="1700000000">Rust &amp; Cargo</A>
            <DT><A HREF="javascript:alert(1)">Bad</A>
            <DT><A HREF="https://example.com">Duplicate</A>
        </DL><p>"#;
        let imported = store.import_netscape_html(html);
        assert_eq!(imported, 1);
        assert_eq!(store.items.len(), 2);
        assert_eq!(store.items[1].title, "Rust & Cargo");

        assert!(store.remove_by_url("https://example.com"));
        assert!(!store.is_bookmarked("https://example.com"));

        // Attribute matching must ignore `data-href=`, allow whitespace around
        // `=`, allow tabs/newlines after `<a`, and accept uppercase schemes.
        let edge = "<A\nHREF = \"HTTPS://Upper.Example/Path\" data-href=\"https://wrong.example\">Upper</A>\
                    <a data-href=\"https://wrong2.example\" href='https://ok.example'>Ok</a>";
        let edge_imported = store.import_netscape_html(edge);
        assert_eq!(edge_imported, 2);
        assert!(store.is_bookmarked("https://Upper.Example/Path"));
        assert!(store.is_bookmarked("https://ok.example"));
        assert!(!store.is_bookmarked("https://wrong.example"));
        assert!(!store.is_bookmarked("https://wrong2.example"));
    }

    #[test]
    fn bookmark_import_survives_seeded_mutations() {
        let seed_html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <DL><p>
            <DT><A HREF="https://rust-lang.org" ADD_DATE="1700000000">Rust &amp; Cargo</A>
            <DT><A HREF="javascript:alert(1)">Bad</A>
            <DT><A HREF="https://example.com?q=&amp;x=1">Query</A>
            <DT><A HREF='https://single-quoted.example'>Single</A>
        </DL><p>"#;

        for (i, mutant) in oxyn_fuzz::mutate(seed_html, 0x5EED_0001, 512).into_iter().enumerate() {
            let mut store = BookmarksStore::default();
            // Must not panic and must not import anything that is not http(s).
            let added = store.import_netscape_html(&mutant);
            assert!(added <= store.items.len(), "mutant {i} reported {added}");
            for b in &store.items {
                assert!(
                    b.url.starts_with("http://") || b.url.starts_with("https://"),
                    "mutant {i} imported a non-http URL: {}",
                    b.url
                );
            }
        }
    }
}
