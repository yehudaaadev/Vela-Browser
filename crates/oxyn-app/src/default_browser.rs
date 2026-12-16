//! Opt-in Windows default-browser registration (`HKCU` capabilities + `ms-settings:defaultapps`).
//!
//! Strictly follows Windows 10/11 rules: registers `VelaHTM` ProgID and
//! `Software\Clients\StartMenuInternet\Vela\Capabilities` in `HKCU`, never touches
//! hash-protected `UserChoice`, and opens Windows Settings so the user explicitly chooses Vela.

use std::{path::Path, ptr};

use windows_sys::Win32::{
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
        RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW,
        RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    },
    UI::{
        Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW},
        WindowsAndMessaging::SW_SHOW,
    },
};

pub const PROG_ID: &str = "VelaHTM";
pub const CLIENT_KEY: &str = r"Software\Clients\StartMenuInternet\Vela";
pub const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\Vela\Capabilities";
pub const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
pub const PROG_ID_KEY: &str = r"Software\Classes\VelaHTM";
pub const HTTPS_USER_CHOICE_KEY: &str =
    r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";

pub fn format_open_command(exe_path: &Path) -> String {
    format!("\"{}\" \"%1\"", exe_path.to_string_lossy())
}

pub fn format_icon_ref(exe_path: &Path) -> String {
    format!("\"{}\",0", exe_path.to_string_lossy())
}

pub fn is_registered_hkcu() -> bool {
    read_hkcu_string(REGISTERED_APPS_KEY, "Vela")
        .is_some_and(|v| v.eq_ignore_ascii_case(CAPABILITIES_KEY))
}

pub fn is_default_browser_hkcu() -> bool {
    read_hkcu_string(HTTPS_USER_CHOICE_KEY, "ProgId")
        .is_some_and(|v| v.eq_ignore_ascii_case(PROG_ID))
}

pub fn register_capabilities_hkcu() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let exe_quoted = format!("\"{}\"", exe.to_string_lossy());
    let open_cmd = format_open_command(&exe);
    let icon_ref = format_icon_ref(&exe);

    write_hkcu_sz(PROG_ID_KEY, "", "Vela HTML Document")?;
    write_hkcu_sz(PROG_ID_KEY, "FriendlyTypeName", "Vela HTML Document")?;
    write_hkcu_sz(
        &format!(r"{PROG_ID_KEY}\Application"),
        "ApplicationName",
        "Vela",
    )?;
    write_hkcu_sz(
        &format!(r"{PROG_ID_KEY}\Application"),
        "ApplicationDescription",
        "Ad-free, memory-efficient, agent-ready desktop browser",
    )?;
    write_hkcu_sz(
        &format!(r"{PROG_ID_KEY}\Application"),
        "ApplicationCompany",
        "Vela Project",
    )?;
    write_hkcu_sz(
        &format!(r"{PROG_ID_KEY}\Application"),
        "ApplicationIcon",
        &icon_ref,
    )?;
    write_hkcu_sz(&format!(r"{PROG_ID_KEY}\DefaultIcon"), "", &icon_ref)?;
    write_hkcu_sz(
        &format!(r"{PROG_ID_KEY}\shell\open\command"),
        "",
        &open_cmd,
    )?;

    write_hkcu_sz(CLIENT_KEY, "", "Vela")?;
    write_hkcu_sz(CAPABILITIES_KEY, "ApplicationName", "Vela")?;
    write_hkcu_sz(
        CAPABILITIES_KEY,
        "ApplicationDescription",
        "Ad-free, memory-efficient, agent-ready desktop browser",
    )?;
    write_hkcu_sz(CAPABILITIES_KEY, "ApplicationIcon", &icon_ref)?;
    write_hkcu_sz(
        &format!(r"{CAPABILITIES_KEY}\URLAssociations"),
        "http",
        PROG_ID,
    )?;
    write_hkcu_sz(
        &format!(r"{CAPABILITIES_KEY}\URLAssociations"),
        "https",
        PROG_ID,
    )?;
    write_hkcu_sz(
        &format!(r"{CAPABILITIES_KEY}\FileAssociations"),
        ".htm",
        PROG_ID,
    )?;
    write_hkcu_sz(
        &format!(r"{CAPABILITIES_KEY}\FileAssociations"),
        ".html",
        PROG_ID,
    )?;
    write_hkcu_sz(
        &format!(r"{CAPABILITIES_KEY}\StartMenu"),
        "StartMenuInternet",
        "Vela",
    )?;
    write_hkcu_sz(&format!(r"{CLIENT_KEY}\DefaultIcon"), "", &icon_ref)?;
    write_hkcu_sz(
        &format!(r"{CLIENT_KEY}\shell\open\command"),
        "",
        &exe_quoted,
    )?;

    write_hkcu_sz(REGISTERED_APPS_KEY, "Vela", CAPABILITIES_KEY)?;
    notify_shell_assoc_changed();
    Ok(())
}

pub fn unregister_capabilities_hkcu() -> Result<(), String> {
    let _ = delete_hkcu_value(REGISTERED_APPS_KEY, "Vela");
    let _ = delete_hkcu_tree(CLIENT_KEY);
    let _ = delete_hkcu_tree(PROG_ID_KEY);
    notify_shell_assoc_changed();
    Ok(())
}

pub fn open_windows_default_apps_settings() {
    let verb = to_wide("open");
    let target = to_wide("ms-settings:defaultapps");
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOW,
        );
    }
}

fn notify_shell_assoc_changed() {
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            ptr::null(),
            ptr::null(),
        );
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_hkcu_sz(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let subkey_w = to_wide(subkey);
    let name_w = to_wide(name);
    let val_w = to_wide(value);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if status != 0 {
        return Err(format!("RegCreateKeyExW({subkey}) failed: {status}"));
    }
    let set_status = unsafe {
        RegSetValueExW(
            hkey,
            if name.is_empty() {
                ptr::null()
            } else {
                name_w.as_ptr()
            },
            0,
            REG_SZ,
            val_w.as_ptr().cast(),
            (val_w.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if set_status != 0 {
        return Err(format!("RegSetValueExW({subkey}\\{name}) failed: {set_status}"));
    }
    Ok(())
}

fn delete_hkcu_tree(subkey: &str) -> i32 {
    let subkey_w = to_wide(subkey);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, subkey_w.as_ptr()) as i32 }
}

fn delete_hkcu_value(subkey: &str, name: &str) -> i32 {
    let subkey_w = to_wide(subkey);
    let name_w = to_wide(name);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_SET_VALUE, &mut hkey)
    };
    if status != 0 {
        return status as i32;
    }
    let del = unsafe { RegDeleteValueW(hkey, name_w.as_ptr()) as i32 };
    unsafe {
        RegCloseKey(hkey);
    }
    del
}

fn read_hkcu_string(subkey: &str, name: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let name_w = to_wide(name);
    let mut bytes = 0u32;
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            name_w.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut bytes,
        )
    };
    if st != 0 || bytes < 2 {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let st2 = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            name_w.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if st2 != 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn formats_command_and_icon_strings_safely() {
        let exe = PathBuf::from(r"C:\Users\Test\AppData\Local\Programs\Vela\vela.exe");
        assert_eq!(
            format_open_command(&exe),
            "\"C:\\Users\\Test\\AppData\\Local\\Programs\\Vela\\vela.exe\" \"%1\""
        );
        assert_eq!(
            format_icon_ref(&exe),
            "\"C:\\Users\\Test\\AppData\\Local\\Programs\\Vela\\vela.exe\",0"
        );
        assert_eq!(PROG_ID, "VelaHTM");
        assert!(CAPABILITIES_KEY.ends_with("Capabilities"));
    }
}
