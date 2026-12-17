use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::atomic::atomic_write;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasswordEntry {
    pub id: String,
    pub origin: String,
    pub username: String,
    pub encrypted_password_b64: String,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaskedPasswordEntry {
    pub id: String,
    pub origin: String,
    pub username: String,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PasswordStore {
    pub entries: Vec<PasswordEntry>,
}

impl PasswordStore {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        atomic_write(path, &bytes)
    }

    pub fn list_masked(&self) -> Vec<MaskedPasswordEntry> {
        self.entries
            .iter()
            .map(|e| MaskedPasswordEntry {
                id: e.id.clone(),
                origin: e.origin.clone(),
                username: e.username.clone(),
                updated_at_unix: e.updated_at_unix,
            })
            .collect()
    }

    pub fn upsert(&mut self, raw_origin: &str, username: &str, plaintext_password: &str) -> Result<String, String> {
        let origin = normalize_origin(raw_origin)
            .ok_or_else(|| "Invalid site origin or URL".to_string())?;
        let user = username.trim().to_string();
        if user.is_empty() || plaintext_password.is_empty() {
            return Err("Username and password must not be empty".to_string());
        }
        let encrypted = dpapi_encrypt(plaintext_password.as_bytes())?;
        let encrypted_b64 = b64_encode(&encrypted);
        let now = now_unix();

        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.origin.eq_ignore_ascii_case(&origin) && e.username == user)
        {
            existing.encrypted_password_b64 = encrypted_b64;
            existing.updated_at_unix = now;
            return Ok(existing.id.clone());
        }

        // Generate a collision-free id: after deletions `entries.len()` can repeat,
        // so probe until an unused suffix is found.
        let mut suffix = self.entries.len();
        let id = loop {
            let candidate = format!("{:016x}-{:04x}", now, suffix);
            if !self.entries.iter().any(|e| e.id == candidate) {
                break candidate;
            }
            suffix = suffix.wrapping_add(1);
        };
        self.entries.push(PasswordEntry {
            id: id.clone(),
            origin,
            username: user,
            encrypted_password_b64: encrypted_b64,
            updated_at_unix: now,
        });
        Ok(id)
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    pub fn reveal(&self, id: &str) -> Result<Option<String>, String> {
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return Ok(None);
        };
        let raw = b64_decode(&entry.encrypted_password_b64)?;
        let plain = dpapi_decrypt(&raw)?;
        String::from_utf8(plain)
            .map(Some)
            .map_err(|_| "Decrypted password is not valid UTF-8".to_string())
    }

    pub fn credentials_for_origin(&self, raw_origin: &str) -> Vec<(String, String)> {
        let Some(origin) = normalize_origin(raw_origin) else {
            return Vec::new();
        };
        self.entries
            .iter()
            .filter(|e| e.origin.eq_ignore_ascii_case(&origin))
            .filter_map(|e| {
                let raw = b64_decode(&e.encrypted_password_b64).ok()?;
                let plain = dpapi_decrypt(&raw).ok()?;
                let pw = String::from_utf8(plain).ok()?;
                Some((e.username.clone(), pw))
            })
            .collect()
    }

    pub fn import_chrome_csv(&mut self, csv_text: &str) -> Result<usize, String> {
        let rows = parse_csv(csv_text);
        if rows.is_empty() {
            return Ok(0);
        }
        let header: Vec<String> = rows[0]
            .iter()
            .map(|c| c.trim().trim_start_matches('\u{feff}').to_ascii_lowercase())
            .collect();
        let url_idx = header.iter().position(|h| h == "url" || h == "origin");
        let user_idx = header.iter().position(|h| h == "username" || h == "user");
        let pass_idx = header.iter().position(|h| h == "password");

        let (Some(ui), Some(xi), Some(pi)) = (url_idx, user_idx, pass_idx) else {
            return Err("CSV header must contain url, username, and password columns".to_string());
        };

        let mut imported = 0usize;
        for row in rows.into_iter().skip(1) {
            let Some(url) = row.get(ui) else { continue };
            let Some(user) = row.get(xi) else { continue };
            let Some(pass) = row.get(pi) else { continue };
            if self.upsert(url, user, pass).is_ok() {
                imported += 1;
            }
        }
        Ok(imported)
    }
}

pub fn normalize_origin(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = Url::parse(&with_scheme).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    // `Url::port()` returns `None` for the scheme's default port, so
    // `https://x:443` and `https://x` normalize to the same origin.
    let host_for_url = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };
    match parsed.port() {
        Some(port) => Some(format!("{}://{host_for_url}:{port}", parsed.scheme())),
        None => Some(format!("{}://{host_for_url}", parsed.scheme())),
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(target_os = "windows")]
fn dpapi_encrypt(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB, CryptProtectData},
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plaintext.len()).map_err(|_| "Password too long".to_string())?,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI CryptProtectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Ok(out)
}

#[cfg(target_os = "windows")]
fn dpapi_decrypt(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB, CryptUnprotectData},
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ciphertext.len()).map_err(|_| "Ciphertext too long".to_string())?,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI CryptUnprotectData failed".to_string());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let out = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn dpapi_encrypt(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    Ok(plaintext.to_vec())
}

#[cfg(not(target_os = "windows"))]
fn dpapi_decrypt(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    Ok(ciphertext.to_vec())
}

fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|cell| !cell.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|cell| !cell.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { B64_TABLE[((n >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64_TABLE[(n & 0x3f) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("Invalid base64 length".to_string());
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                pad += 1;
                vals[i] = 0;
            } else if let Some(pos) = B64_TABLE.iter().position(|&t| t == b) {
                vals[i] = pos as u32;
            } else {
                return Err("Invalid base64 character".to_string());
            }
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push(((n >> 16) & 0xff) as u8);
        if pad < 2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if pad < 1 {
            out.push((n & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_and_multi_tld_origins() {
        let mut store = PasswordStore::default();
        let id1 = store
            .upsert("https://accounts.google.com/v3/signin", "user@gmail.com", "secret-123")
            .unwrap();
        let id2 = store
            .upsert("portal.sman1.sch.id", "nisn12345", "sekolah-pass!")
            .unwrap();
        let id3 = store
            .upsert("https://www.amazon.com:8443/ap/signin", "shopper@amazon.com", "amz,pass")
            .unwrap();

        assert_eq!(store.reveal(&id1).unwrap().as_deref(), Some("secret-123"));
        assert_eq!(store.reveal(&id2).unwrap().as_deref(), Some("sekolah-pass!"));
        assert_eq!(store.reveal(&id3).unwrap().as_deref(), Some("amz,pass"));

        assert_eq!(
            store.credentials_for_origin("https://portal.sman1.sch.id/dashboard"),
            vec![("nisn12345".to_string(), "sekolah-pass!".to_string())]
        );
        assert_eq!(
            normalize_origin("https://example.com:443/login").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            normalize_origin("http://example.com:80/login").as_deref(),
            Some("http://example.com")
        );
        assert_eq!(
            store.credentials_for_origin("https://www.amazon.com:8443/other"),
            vec![("shopper@amazon.com".to_string(), "amz,pass".to_string())]
        );
        assert!(store.delete(&id1));
        assert_eq!(store.reveal(&id1).unwrap(), None);

        // Inserting after a delete must never reuse an existing id.
        let id4 = store
            .upsert("https://example.org", "u1", "p1")
            .unwrap();
        let id5 = store
            .upsert("https://example.net", "u2", "p2")
            .unwrap();
        assert_ne!(id4, id5);
        assert_eq!(store.reveal(&id4).unwrap().as_deref(), Some("p1"));
        assert_eq!(store.reveal(&id5).unwrap().as_deref(), Some("p2"));
    }

    #[test]
    fn chrome_csv_import_handles_quotes() {
        let csv = "\u{feff}name,url,username,password\r\nSchool,https://sso.univ.ac.id/login,mhs01,\"p@ss,word\"\"1\"\r\nAmazon,https://amazon.com/login,buyer,hunter2\r\n";
        let mut store = PasswordStore::default();
        let count = store.import_chrome_csv(csv).unwrap();
        assert_eq!(count, 2);
        let creds = store.credentials_for_origin("https://sso.univ.ac.id");
        assert_eq!(creds, vec![("mhs01".to_string(), "p@ss,word\"1".to_string())]);
    }
}
