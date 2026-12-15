//! Single source of truth for Oxyn Stage 6 design tokens.
//!
//! Shared between the native Win32 chrome (`theme.rs`, `window.rs`) and every
//! `oxyn://` internal page (`scheme.rs`) via CSS custom properties (`--ox-*`).

use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn to_colorref(self) -> u32 {
        (self.0 as u32) | ((self.1 as u32) << 8) | ((self.2 as u32) << 16)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

// Spacing scale (4px grid at 96 DPI)
pub const SPACE_1: i32 = 4;
pub const SPACE_2: i32 = 8;
pub const SPACE_3: i32 = 12;
pub const SPACE_4: i32 = 16;
pub const SPACE_6: i32 = 24;
pub const SPACE_8: i32 = 32;

// Corner radii (at 96 DPI)
pub const RADIUS_SM: i32 = 4;
pub const RADIUS_MD: i32 = 6;
pub const RADIUS_LG: i32 = 10;
pub const RADIUS_PILL: i32 = 999;

// Base chrome metrics (at 96 DPI)
pub const TAB_BAR_HEIGHT_96: i32 = 38;
pub const NAV_BAR_HEIGHT_96: i32 = 42;
pub const STALE_BANNER_HEIGHT_96: i32 = 32;
pub const TOOLBAR_BTN_SIZE_96: i32 = 30;
pub const ADDR_BAR_HEIGHT_96: i32 = 30;

// Typography base heights (at 96 DPI)
pub const FONT_CAPTION_PX: i32 = 11;
pub const FONT_CONTROL_PX: i32 = 12;
pub const FONT_BODY_PX: i32 = 13;
pub const FONT_HEADING_SM_PX: i32 = 15;
pub const FONT_HEADING_MD_PX: i32 = 20;
pub const FONT_DISPLAY_PX: i32 = 26;

// Motion rules (all < 150ms)
pub const MOTION_FAST_MS: u32 = 90;
pub const MOTION_STANDARD_MS: u32 = 130;

/// Scales a logical 96-DPI pixel measurement to the monitor's current DPI.
pub const fn scale_dpi(px_at_96: i32, dpi: u32) -> i32 {
    let clamped = if dpi < 96 {
        96
    } else if dpi > 384 {
        384
    } else {
        dpi
    };
    ((px_at_96 as i64 * clamped as i64) + 48) as i32 / 96
}

/// Returns `true` when Windows "Show animations in Windows" is disabled.
pub fn prefers_reduced_motion() -> bool {
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && enabled == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignTokens {
    pub is_dark: bool,
    pub bg_canvas: Rgb,
    pub bg_surface: Rgb,
    pub bg_surface_subtle: Rgb,
    pub bg_surface_hover: Rgb,
    pub bg_surface_pressed: Rgb,
    pub border_subtle: Rgb,
    pub border_strong: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub text_muted: Rgb,
    pub accent_primary: Rgb,
    pub accent_subtle: Rgb,
    pub text_on_accent: Rgb,
    pub semantic_success: Rgb,
    pub semantic_warning: Rgb,
    pub semantic_danger: Rgb,
    pub agent_tint: Rgb,
    pub agent_accent: Rgb,
    pub private_tint: Rgb,
}

impl DesignTokens {
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: Rgb(244, 246, 248),
            bg_surface: Rgb(255, 255, 255),
            bg_surface_subtle: Rgb(234, 238, 242),
            bg_surface_hover: Rgb(225, 230, 236),
            bg_surface_pressed: Rgb(212, 219, 227),
            border_subtle: Rgb(216, 222, 230),
            border_strong: Rgb(184, 194, 206),
            text_primary: Rgb(22, 27, 34),
            text_secondary: Rgb(82, 93, 106),
            text_muted: Rgb(110, 119, 129),
            accent_primary: Rgb(11, 102, 212),
            accent_subtle: Rgb(231, 241, 253),
            text_on_accent: Rgb(255, 255, 255),
            semantic_success: Rgb(26, 127, 55),
            semantic_warning: Rgb(154, 103, 0),
            semantic_danger: Rgb(207, 34, 46),
            agent_tint: Rgb(230, 244, 241),
            agent_accent: Rgb(13, 122, 111),
            private_tint: Rgb(240, 235, 248),
        }
    }

    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: Rgb(17, 20, 24),
            bg_surface: Rgb(24, 28, 34),
            bg_surface_subtle: Rgb(31, 36, 45),
            bg_surface_hover: Rgb(39, 45, 56),
            bg_surface_pressed: Rgb(49, 56, 70),
            border_subtle: Rgb(40, 46, 56),
            border_strong: Rgb(59, 67, 82),
            text_primary: Rgb(230, 237, 243),
            text_secondary: Rgb(150, 161, 174),
            text_muted: Rgb(118, 131, 144),
            accent_primary: Rgb(77, 163, 255),
            accent_subtle: Rgb(23, 42, 66),
            text_on_accent: Rgb(255, 255, 255),
            semantic_success: Rgb(63, 185, 80),
            semantic_warning: Rgb(210, 153, 34),
            semantic_danger: Rgb(248, 81, 73),
            agent_tint: Rgb(19, 45, 42),
            agent_accent: Rgb(45, 212, 191),
            private_tint: Rgb(38, 30, 53),
        }
    }

    pub const fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    /// Generates CSS custom properties and shared base styles for `oxyn://` internal pages.
    pub fn to_css_document_base(&self) -> String {
        let motion_fast = if prefers_reduced_motion() {
            0
        } else {
            MOTION_FAST_MS
        };
        let motion_std = if prefers_reduced_motion() {
            0
        } else {
            MOTION_STANDARD_MS
        };
        format!(
            ":root{{\
             --ox-bg-canvas:{bg_canvas};\
             --ox-bg-surface:{bg_surface};\
             --ox-bg-subtle:{bg_subtle};\
             --ox-bg-hover:{bg_hover};\
             --ox-bg-pressed:{bg_pressed};\
             --ox-border-subtle:{border_subtle};\
             --ox-border-strong:{border_strong};\
             --ox-text-primary:{text_primary};\
             --ox-text-secondary:{text_secondary};\
             --ox-text-muted:{text_muted};\
             --ox-accent:{accent};\
             --ox-accent-subtle:{accent_subtle};\
             --ox-on-accent:{on_accent};\
             --ox-success:{success};\
             --ox-warning:{warning};\
             --ox-danger:{danger};\
             --ox-agent-tint:{agent_tint};\
             --ox-agent-accent:{agent_accent};\
             --ox-radius-sm:{r_sm}px;\
             --ox-radius-md:{r_md}px;\
             --ox-radius-lg:{r_lg}px;\
             --ox-motion-fast:{motion_fast}ms;\
             --ox-motion-std:{motion_std}ms;\
             color-scheme:{scheme};\
             }}\
             *{{box-sizing:border-box}}\
             body{{font-family:'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif;\
             font-size:{f_body}px;background:var(--ox-bg-canvas);color:var(--ox-text-primary);\
             margin:0;padding:{s6}px;line-height:1.55;-webkit-font-smoothing:antialiased}}\
             .card{{max-width:840px;margin:{s4}px auto;padding:{s6}px;border:1px solid var(--ox-border-subtle);\
             border-radius:var(--ox-radius-lg);background:var(--ox-bg-surface)}}\
             h1{{margin:0 0 {s3}px;font-size:{f_h1}px;font-weight:600;letter-spacing:-0.01em}}\
             h2{{margin:{s6}px 0 {s2}px;font-size:{f_h2}px;font-weight:600}}\
             p{{margin:{s2}px 0;color:var(--ox-text-secondary)}}\
             code{{font-family:'Cascadia Mono','Consolas',monospace;font-size:12px;\
             background:var(--ox-bg-subtle);padding:2px 6px;border-radius:var(--ox-radius-sm);\
             color:var(--ox-text-primary)}}\
             .pill{{display:inline-flex;align-items:center;gap:6px;padding:3px 10px;\
             border-radius:999px;font-size:{f_cap}px;font-weight:500;\
             border:1px solid var(--ox-border-subtle);background:var(--ox-bg-subtle);\
             color:var(--ox-text-primary);margin-right:6px}}\
             a{{color:var(--ox-accent);text-decoration:none}}a:hover{{text-decoration:underline}}\
             .row{{display:flex;justify-content:space-between;align-items:center;padding:10px 0;\
             border-bottom:1px solid var(--ox-border-subtle);gap:12px}}\
             .row:last-child{{border-bottom:none}}\
             button,input[type=text],input[type=search],select{{\
             font-family:inherit;font-size:{f_body}px;background:var(--ox-bg-subtle);\
             color:var(--ox-text-primary);border:1px solid var(--ox-border-strong);\
             border-radius:var(--ox-radius-md);padding:7px 12px;\
             transition:background var(--ox-motion-fast) ease,border-color var(--ox-motion-fast) ease}}\
             button{{cursor:pointer;font-weight:500}}button:hover{{background:var(--ox-bg-hover)}}\
             button:active{{background:var(--ox-bg-pressed)}}\
             button.primary{{background:var(--ox-accent);color:var(--ox-on-accent);border-color:var(--ox-accent)}}\
             button.danger{{background:var(--ox-danger);color:var(--ox-on-accent);border-color:var(--ox-danger)}}\
             button:focus-visible,input:focus-visible,select:focus-visible,a:focus-visible{{\
             outline:2px solid var(--ox-accent);outline-offset:2px}}\
             @media (prefers-reduced-motion: reduce){{*,*::before,*::after{{transition:none!important;animation:none!important}} }}\
             @media (forced-colors: active){{.card,button,input,select{{border:1px solid CanvasText}} }}",
            bg_canvas = self.bg_canvas.to_hex(),
            bg_surface = self.bg_surface.to_hex(),
            bg_subtle = self.bg_surface_subtle.to_hex(),
            bg_hover = self.bg_surface_hover.to_hex(),
            bg_pressed = self.bg_surface_pressed.to_hex(),
            border_subtle = self.border_subtle.to_hex(),
            border_strong = self.border_strong.to_hex(),
            text_primary = self.text_primary.to_hex(),
            text_secondary = self.text_secondary.to_hex(),
            text_muted = self.text_muted.to_hex(),
            accent = self.accent_primary.to_hex(),
            accent_subtle = self.accent_subtle.to_hex(),
            on_accent = self.text_on_accent.to_hex(),
            success = self.semantic_success.to_hex(),
            warning = self.semantic_warning.to_hex(),
            danger = self.semantic_danger.to_hex(),
            agent_tint = self.agent_tint.to_hex(),
            agent_accent = self.agent_accent.to_hex(),
            r_sm = RADIUS_SM,
            r_md = RADIUS_MD,
            r_lg = RADIUS_LG,
            scheme = if self.is_dark { "dark" } else { "light" },
            f_body = FONT_BODY_PX,
            f_h1 = FONT_HEADING_MD_PX,
            f_h2 = FONT_HEADING_SM_PX,
            f_cap = FONT_CAPTION_PX,
            s2 = SPACE_2,
            s3 = SPACE_3,
            s4 = SPACE_4,
            s6 = SPACE_6,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_generate_valid_css_vars_and_colorref() {
        assert_eq!(Rgb(0x11, 0x22, 0x33).to_colorref(), 0x0033_2211);
        assert_eq!(Rgb(0x11, 0x22, 0x33).to_hex(), "#112233");

        for dark in [false, true] {
            let css = DesignTokens::for_dark(dark).to_css_document_base();
            assert!(css.contains("--ox-bg-canvas:#"));
            assert!(css.contains("--ox-accent:#"));
            assert!(css.contains("prefers-reduced-motion: reduce"));
            assert!(css.contains("forced-colors: active"));
            assert!(!css.contains("{{"));
            assert!(!css.contains("}}"));
        }
    }

    #[test]
    fn scale_dpi_handles_standard_and_high_dpi() {
        assert_eq!(scale_dpi(32, 96), 32);
        assert_eq!(scale_dpi(32, 144), 48);
        assert_eq!(scale_dpi(32, 192), 64);
        assert_eq!(scale_dpi(32, 72), 32); // clamped to 96
    }

    #[test]
    fn motion_stays_under_150ms() {
        const {
            assert!(MOTION_FAST_MS < 150);
            assert!(MOTION_STANDARD_MS < 150);
        }
    }
}
