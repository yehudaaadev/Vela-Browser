//! Per-profile single-instance Named Mutex and `WM_COPYDATA` CLI URL forwarding.

use std::{path::Path, ptr, thread, time::Duration};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM},
    System::{DataExchange::COPYDATASTRUCT, Threading::CreateMutexW},
    UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowExW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG,
        SendMessageTimeoutW, WM_COPYDATA,
    },
};

pub const OXYN_COPYDATA_MAGIC: usize = 0x4F58_594E;
pub const MAX_IPC_PAYLOAD_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IpcForwardPayload {
    pub profile_hash: String,
    pub urls: Vec<String>,
}

pub fn profile_hash_for_dir(dir: &Path) -> String {
    let normalized = dir
        .to_string_lossy()
        .trim()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();
    let digest = ring::digest::digest(&ring::digest::SHA256, normalized.as_bytes());
    let mut hex = String::with_capacity(16);
    for b in digest.as_ref().iter().take(8) {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn current_profile_hash() -> String {
    profile_hash_for_dir(&crate::config::user_data_dir())
}

pub fn mutex_name_for_hash(hash: &str) -> String {
    format!("Local\\VelaSingleInstance_{hash}")
}

/// Filters external IPC URLs so a local process cannot inject `javascript:` or `data:` URLs.
pub fn is_safe_forwarded_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 8192 || trimmed.chars().any(char::is_control) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("vela://")
        || lower.starts_with("file://")
        || lower == "about:blank"
}

pub struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
            self.0 = ptr::null_mut();
        }
    }
}

pub enum InstanceAcquire {
    Primary(SingleInstanceGuard),
    ForwardedToExisting,
}

pub fn acquire_or_forward(urls: &[String]) -> InstanceAcquire {
    let hash = current_profile_hash();
    let mutex_wide: Vec<u16> = mutex_name_for_hash(&hash)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let handle = unsafe { CreateMutexW(ptr::null(), 0, mutex_wide.as_ptr()) };
    if handle.is_null() {
        return InstanceAcquire::Primary(SingleInstanceGuard(ptr::null_mut()));
    }
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if !already_exists {
        return InstanceAcquire::Primary(SingleInstanceGuard(handle));
    }

    unsafe {
        CloseHandle(handle);
    }

    let payload = IpcForwardPayload {
        profile_hash: hash,
        urls: urls
            .iter()
            .filter(|u| is_safe_forwarded_url(u))
            .cloned()
            .collect(),
    };
    if let Ok(json) = serde_json::to_vec(&payload)
        && json.len() <= MAX_IPC_PAYLOAD_BYTES
    {
        for _ in 0..12 {
            if forward_to_existing_window(&json) {
                return InstanceAcquire::ForwardedToExisting;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    let retry = unsafe { CreateMutexW(ptr::null(), 0, mutex_wide.as_ptr()) };
    InstanceAcquire::Primary(SingleInstanceGuard(retry))
}

fn forward_to_existing_window(json_bytes: &[u8]) -> bool {
    let class_wide: Vec<u16> = "VelaMainWindow\0".encode_utf16().collect();
    let mut prev: HWND = ptr::null_mut();
    loop {
        let hwnd = unsafe {
            FindWindowExW(
                ptr::null_mut(),
                prev,
                class_wide.as_ptr(),
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return false;
        }
        prev = hwnd;

        let mut target_pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut target_pid);
            if target_pid != 0 {
                AllowSetForegroundWindow(target_pid);
            }
        }
        let cds = COPYDATASTRUCT {
            dwData: OXYN_COPYDATA_MAGIC,
            cbData: json_bytes.len() as u32,
            lpData: json_bytes.as_ptr().cast_mut().cast(),
        };
        let mut ack: usize = 0;
        let sent = unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_COPYDATA,
                0,
                (&cds as *const COPYDATASTRUCT) as LPARAM,
                SMTO_ABORTIFHUNG,
                1500,
                &mut ack,
            )
        };
        if sent != 0 && ack == 1 {
            return true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn profile_hash_is_deterministic_and_case_insensitive() {
        let a = profile_hash_for_dir(&PathBuf::from(r"C:\Users\Test\AppData\Local\Oxyn\User Data"));
        let b = profile_hash_for_dir(&PathBuf::from(r"c:\users\test\appdata\local\oxyn\user data\"));
        let c = profile_hash_for_dir(&PathBuf::from(r"C:\Users\Other\Vela"));
        assert_eq!(a.len(), 16);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(
            mutex_name_for_hash(&a),
            format!("Local\\VelaSingleInstance_{a}")
        );
    }

    #[test]
    fn payload_roundtrips_and_filters_unsafe_schemes() {
        let p = IpcForwardPayload {
            profile_hash: "0123456789abcdef".to_string(),
            urls: vec!["https://example.com".to_string()],
        };
        let bytes = serde_json::to_vec(&p).unwrap();
        let decoded: IpcForwardPayload = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded, p);

        assert!(is_safe_forwarded_url("https://example.com/a?b=1"));
        assert!(is_safe_forwarded_url("http://localhost:8080"));
        assert!(is_safe_forwarded_url("vela://settings"));
        assert!(is_safe_forwarded_url("file:///C:/test.html"));
        assert!(is_safe_forwarded_url("about:blank"));
        assert!(!is_safe_forwarded_url("javascript:alert(1)"));
        assert!(!is_safe_forwarded_url("data:text/html,hi"));
        assert!(!is_safe_forwarded_url(""));
        assert!(!is_safe_forwarded_url("https://example.com/\nfoo"));
    }
}
