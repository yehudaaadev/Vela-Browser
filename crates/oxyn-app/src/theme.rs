use std::ptr;

use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn is_dark(self) -> bool {
        match self {
            Self::System => detect_system_dark_mode(),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

/// COLORREF helper (0x00BBGGRR) from RGB.
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg_chrome: u32,
    pub bg_toolbar_btn: u32,
    pub bg_toolbar_btn_pressed: u32,
    pub bg_address: u32,
    pub bg_tab_inactive: u32,
    pub bg_tab_active: u32,
    pub bg_tab_slept: u32,
    pub bg_tab_pinned: u32,
    pub bg_tab_ai: u32,
    pub bg_tab_private: u32,
    pub border: u32,
    pub border_active: u32,
    pub text_primary: u32,
    pub text_muted: u32,
    pub accent: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub text_on_accent: u32,
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        if mode.is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg_chrome: rgb(22, 25, 31),
            bg_toolbar_btn: rgb(33, 38, 46),
            bg_toolbar_btn_pressed: rgb(48, 54, 65),
            bg_address: rgb(15, 17, 22),
            bg_tab_inactive: rgb(28, 32, 39),
            bg_tab_active: rgb(44, 50, 61),
            bg_tab_slept: rgb(23, 26, 32),
            bg_tab_pinned: rgb(35, 42, 54),
            bg_tab_ai: rgb(30, 50, 74),
            bg_tab_private: rgb(48, 34, 66),
            border: rgb(52, 58, 69),
            border_active: rgb(88, 166, 255),
            text_primary: rgb(230, 237, 243),
            text_muted: rgb(145, 155, 168),
            accent: rgb(56, 139, 253),
            success: rgb(46, 160, 67),
            warning: rgb(210, 153, 34),
            danger: rgb(218, 54, 51),
            text_on_accent: rgb(255, 255, 255),
        }
    }

    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg_chrome: rgb(241, 243, 246),
            bg_toolbar_btn: rgb(255, 255, 255),
            bg_toolbar_btn_pressed: rgb(226, 230, 236),
            bg_address: rgb(255, 255, 255),
            bg_tab_inactive: rgb(228, 232, 238),
            bg_tab_active: rgb(255, 255, 255),
            bg_tab_slept: rgb(218, 222, 228),
            bg_tab_pinned: rgb(235, 241, 250),
            bg_tab_ai: rgb(219, 234, 254),
            bg_tab_private: rgb(237, 226, 249),
            border: rgb(206, 212, 220),
            border_active: rgb(9, 105, 218),
            text_primary: rgb(31, 35, 40),
            text_muted: rgb(101, 109, 118),
            accent: rgb(9, 105, 218),
            success: rgb(26, 127, 55),
            warning: rgb(154, 103, 0),
            danger: rgb(207, 34, 46),
            text_on_accent: rgb(255, 255, 255),
        }
    }
}

/// Reads Windows HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme.
/// Returns `true` when dark mode is active (DWORD == 0), `false` otherwise.
pub fn detect_system_dark_mode() -> bool {
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut data: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    if status == 0 {
        data == 0
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_roundtrip() {
        assert_eq!(ThemeMode::parse("light"), ThemeMode::Light);
        assert_eq!(ThemeMode::parse("DARK"), ThemeMode::Dark);
        assert_eq!(ThemeMode::parse("unknown"), ThemeMode::System);
        assert_eq!(ThemeMode::System.as_str(), "system");
        assert_eq!(ThemeMode::Light.as_str(), "light");
        assert_eq!(ThemeMode::Dark.as_str(), "dark");
    }
}
