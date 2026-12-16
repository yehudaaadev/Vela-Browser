//! Local-only crash reporting.
//!
//! Writes minimal, human-readable reports to `%LOCALAPPDATA%\Vela\crashes\`.
//! Nothing is ever uploaded automatically and no browsing history is included.
//! A user can attach a report to a GitHub issue manually (see docs/crash-reports.md).

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{
        Once,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_REPORTS: usize = 50;
const SESSION_MARKER_PREFIX: &str = "session-";

static REPORT_COUNTER: AtomicU64 = AtomicU64::new(0);
static PANIC_HOOK: Once = Once::new();

pub fn crashes_dir() -> PathBuf {
    if let Ok(val) = env::var("OXYN_CRASH_DIR") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(val) = env::var("OXYN_USER_DATA_DIR") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("crashes");
        }
    }
    crate::config::oxyn_data_root().join("crashes")
}

pub fn open_crash_folder() {
    let dir = crashes_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOW;
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = dir
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOW,
            );
        }
    }
}

/// One-off panic hook: records Rust panics locally and still runs the default hook.
pub fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let location = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_else(|| "unknown location".to_string());
            let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = info.payload().downcast_ref::<String>() {
                s.clone()
            } else {
                "non-string panic payload".to_string()
            };
            let _ = write_report(
                "rust_panic",
                "",
                &format!("location={location}\nmessage={message}\nthread={:?}", std::thread::current().name()),
            );
            previous(info);
        }));
    });
}

/// Writes a crash report. Returns the path on success; never panics.
pub fn record_event(kind: &str, url: &str, details: &str) -> Option<PathBuf> {
    write_report(kind, url, details).ok()
}

fn write_report(kind: &str, url: &str, details: &str) -> io::Result<PathBuf> {
    let dir = crashes_dir();
    fs::create_dir_all(&dir)?;
    let stamp = timestamp_compact();
    let n = REPORT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = format!(
        "oxyn-{kind}-{stamp}-p{}-{n}.log",
        std::process::id()
    );
    let path = dir.join(sanitize_file_name(&name));
    let report = format_report(kind, url, details, &stamp);
    // Reports are append-only single writes; atomic_write keeps a torn report impossible.
    oxyn_core::atomic::atomic_write(&path, report.as_bytes())?;
    prune_old_reports(&dir, MAX_REPORTS);
    Ok(path)
}

fn format_report(kind: &str, url: &str, details: &str, stamp: &str) -> String {
    let sandbox = crate::tabs::is_sandbox_active();
    format!(
        "Vela local crash report\n\
         =======================\n\
         This file is stored on this PC only. Vela never uploads it.\n\
         To report the problem, open a GitHub issue and attach this file manually.\n\n\
         kind={kind}\n\
         recorded_utc={stamp}\n\
         oxyn_version={oxyn}\n\
         cef_version={cef}.{cef_minor}.{cef_patch}\n\
         chromium_version={c}.{c_min}.{c_build}.{c_patch}\n\
         sandbox={sandbox}\n\
         process_id={pid}\n\
         url={url}\n\
         ---- details ----\n\
         {details}\n",
        oxyn = env!("CARGO_PKG_VERSION"),
        cef = cef::sys::CEF_VERSION_MAJOR,
        cef_minor = cef::sys::CEF_VERSION_MINOR,
        cef_patch = cef::sys::CEF_VERSION_PATCH,
        c = cef::sys::CHROME_VERSION_MAJOR,
        c_min = cef::sys::CHROME_VERSION_MINOR,
        c_build = cef::sys::CHROME_VERSION_BUILD,
        c_patch = cef::sys::CHROME_VERSION_PATCH,
        sandbox = if sandbox { "active" } else { "off" },
        pid = std::process::id(),
        url = url.replace('\n', "%0A"),
        details = details,
    )
}

fn timestamp_compact() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // UTC YYYYMMDD-HHMMSS without extra dependencies.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => c,
            _ => '_',
        })
        .collect()
}

fn prune_old_reports(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut reports: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with("oxyn-") && name.ends_with(".log")
        })
        .filter_map(|e| {
            let modified = e.metadata().ok().and_then(|m| m.modified().ok())?;
            Some((modified, e.path()))
        })
        .collect();
    if reports.len() <= keep {
        return;
    }
    reports.sort_by_key(|(t, _)| *t);
    let remove_count = reports.len() - keep;
    for (_, path) in reports.into_iter().take(remove_count) {
        let _ = fs::remove_file(path);
    }
}

/// Called once at startup. Any session marker left by a process that is no longer
/// running means the previous session ended without a clean shutdown.
/// Returns `true` when at least one unclean shutdown marker was detected.
pub fn begin_session() -> bool {
    begin_session_in(&crashes_dir())
}

fn begin_session_in(dir: &Path) -> bool {
    let _ = fs::create_dir_all(dir);
    let mut detected_unclean = false;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with(SESSION_MARKER_PREFIX) || !name.ends_with(".marker") {
                continue;
            }
            let Some(pid) = name
                .trim_start_matches(SESSION_MARKER_PREFIX)
                .trim_end_matches(".marker")
                .parse::<u32>()
                .ok()
            else {
                let _ = fs::remove_file(entry.path());
                continue;
            };
            if pid == std::process::id() {
                continue;
            }
            if process_is_running(pid) {
                continue;
            }
            detected_unclean = true;
            let marker = fs::read_to_string(entry.path()).unwrap_or_default();
            let _ = write_report(
                "unclean_shutdown",
                "",
                &format!(
                    "A previous Vela process (pid {pid}) did not shut down cleanly.\n\
                     marker={}\n\
                     possible_causes=hard crash, kill, power loss, or debugger stop\n\
                     note=no dump exists for hard libcef/browser-process aborts in this build",
                    marker.trim()
                ),
            );
            let _ = fs::remove_file(entry.path());
        }
    }
    let marker = dir.join(format!(
        "{SESSION_MARKER_PREFIX}{}.marker",
        std::process::id()
    ));
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = oxyn_core::atomic::atomic_write(
        &marker,
        format!("pid={}\nstarted_unix={started}\n", std::process::id()).as_bytes(),
    );
    detected_unclean
}

pub fn end_session() {
    end_session_in(&crashes_dir());
}

fn end_session_in(dir: &Path) {
    let marker = dir.join(format!(
        "{SESSION_MARKER_PREFIX}{}.marker",
        std::process::id()
    ));
    let _ = fs::remove_file(marker);
}

#[cfg(target_os = "windows")]
fn process_is_running(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE as u32
    }
}

#[cfg(not(target_os = "windows"))]
fn process_is_running(_pid: u32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_matches_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }

    #[test]
    fn report_contains_no_newline_in_url_field_and_names_are_sane() {
        let report = format_report("test", "https://a.example/\nsecond", "detail", "20260101-000000Z");
        assert!(report.contains("url=https://a.example/%0Asecond"));
        assert!(report.contains("never uploads"));
        assert_eq!(sanitize_file_name("oxyn-a/../b*.log"), "oxyn-a_.._b_.log");
    }

    #[test]
    fn reports_rotate_and_stay_local() {
        let dir = std::env::temp_dir().join(format!("oxyn-crash-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        unsafe {
            env::set_var("OXYN_CRASH_DIR", &dir);
        }
        for i in 0..MAX_REPORTS + 5 {
            record_event("test", "", &format!("iteration {i}")).unwrap();
        }
        let count = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
            .count();
        assert!(count <= MAX_REPORTS, "expected rotation, found {count}");
        unsafe {
            env::remove_var("OXYN_CRASH_DIR");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn begin_session_detects_stale_unclean_marker() {
        let dir = std::env::temp_dir().join(format!("oxyn-unclean-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(!begin_session_in(&dir));
        end_session_in(&dir);

        let fake_marker = dir.join("session-99999999.marker");
        fs::write(&fake_marker, "pid=99999999\nstarted_unix=1\n").unwrap();
        assert!(begin_session_in(&dir));
        assert!(!fake_marker.exists());
        end_session_in(&dir);

        let _ = fs::remove_dir_all(&dir);
    }
}
