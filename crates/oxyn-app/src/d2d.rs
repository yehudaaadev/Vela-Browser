//! Direct2D + DirectWrite chrome renderer for anti-aliased icons, rounded surfaces,
//! per-tab favicons, and custom `WS_POPUP` menus.
//!
//! Uses `ID2D1HwndRenderTarget` for `VelaMainWindow` and every custom `WS_POPUP` surface,
//! and a shared `ID2D1DCRenderTarget` bound per `WM_DRAWITEM` for native `BS_OWNERDRAW`
//! child controls so Win32 UI Automation (`TabItem` / `Button`) stays intact.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::{cell::RefCell, collections::HashMap};

use windows::Win32::{
    Foundation::{D2DERR_RECREATE_TARGET, HWND as WinHwnd, RECT as WinRect},
    Graphics::{
        Direct2D::{
            Common::{
                D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED,
                D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
            },
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND,
            D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
            D2D1_FEATURE_LEVEL_DEFAULT, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINE_JOIN_ROUND,
            D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
            D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
            D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1HwndRenderTarget,
            ID2D1RenderTarget, ID2D1StrokeStyle,
        },
        DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
            DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
            DWriteCreateFactory, IDWriteFactory,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::HDC as WinHdc,
    },
};
use windows::core::w;
use windows_numerics::Vector2 as D2D_POINT_2F;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::HDC;

use crate::icons::{Icon, Primitive};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

struct D2dState {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    round_stroke: ID2D1StrokeStyle,
    dc_rt: Option<ID2D1DCRenderTarget>,
    hwnd_rts: HashMap<isize, ID2D1HwndRenderTarget>,
}

impl D2dState {
    fn new() -> Option<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.ok()?;
        let dwrite: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok()?;
        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            ..Default::default()
        };
        let round_stroke = unsafe { factory.CreateStrokeStyle(&stroke_props, None) }.ok()?;
        Some(Self {
            factory,
            dwrite,
            round_stroke,
            dc_rt: None,
            hwnd_rts: HashMap::new(),
        })
    }

    fn ensure_dc_rt(&mut self) -> Option<ID2D1DCRenderTarget> {
        if let Some(rt) = &self.dc_rt {
            return Some(rt.clone());
        }
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = unsafe { self.factory.CreateDCRenderTarget(&props) }.ok()?;
        self.dc_rt = Some(rt.clone());
        Some(rt)
    }

    fn ensure_hwnd_rt(
        &mut self,
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> Option<ID2D1HwndRenderTarget> {
        let key = hwnd as isize;
        let w = width.max(1);
        let h = height.max(1);
        if let Some(rt) = self.hwnd_rts.get(&key) {
            let cur = unsafe { rt.GetPixelSize() };
            if cur.width != w || cur.height != h {
                let _ = unsafe { rt.Resize(&D2D_SIZE_U { width: w, height: h }) };
            }
            return Some(rt.clone());
        }
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: WinHwnd(hwnd),
            pixelSize: D2D_SIZE_U {
                width: w,
                height: h,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let rt = unsafe { self.factory.CreateHwndRenderTarget(&rt_props, &hwnd_props) }.ok()?;
        unsafe {
            rt.SetDpi(96.0, 96.0);
        }
        self.hwnd_rts.insert(key, rt.clone());
        Some(rt)
    }
}

thread_local! {
    static D2D: RefCell<Option<Option<D2dState>>> = const { RefCell::new(None) };
}

fn with_d2d<R>(f: impl FnOnce(&mut D2dState) -> R) -> Option<R> {
    D2D.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(D2dState::new());
        }
        slot.as_mut().and_then(|opt| opt.as_mut()).map(f)
    })
}

pub struct D2dCanvas<'a> {
    rt: &'a ID2D1RenderTarget,
    dwrite: &'a IDWriteFactory,
    stroke: &'a ID2D1StrokeStyle,
}

impl<'a> D2dCanvas<'a> {
    pub fn fill_rect(&self, rc: &RECT, colorref: u32, alpha: f32) {
        if rc.right <= rc.left || rc.bottom <= rc.top {
            return;
        }
        let Ok(brush) = (unsafe { self.rt.CreateSolidColorBrush(&color_f(colorref, alpha), None) })
        else {
            return;
        };
        let rect = to_rect_f(rc);
        unsafe {
            self.rt.FillRectangle(&rect, &brush);
        }
    }

    pub fn fill_rounded_rect(
        &self,
        rc: &RECT,
        radius: f32,
        fill_color: u32,
        border: Option<(u32, f32)>,
    ) {
        if rc.right <= rc.left || rc.bottom <= rc.top {
            return;
        }
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rc.left as f32 + 0.5,
                top: rc.top as f32 + 0.5,
                right: rc.right as f32 - 0.5,
                bottom: rc.bottom as f32 - 0.5,
            },
            radiusX: radius,
            radiusY: radius,
        };
        if let Ok(fill) = unsafe { self.rt.CreateSolidColorBrush(&color_f(fill_color, 1.0), None) }
        {
            unsafe {
                self.rt.FillRoundedRectangle(&rr, &fill);
            }
        }
        if let Some((border_color, stroke_w)) = border
            && stroke_w > 0.0
            && let Ok(stroke_brush) =
                unsafe { self.rt.CreateSolidColorBrush(&color_f(border_color, 1.0), None) }
        {
            unsafe {
                self.rt
                    .DrawRoundedRectangle(&rr, &stroke_brush, stroke_w, None);
            }
        }
    }

    pub fn draw_focus_ring(&self, rc: &RECT, colorref: u32, radius: f32) {
        if rc.right <= rc.left + 2 || rc.bottom <= rc.top + 2 {
            return;
        }
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rc.left as f32 + 1.0,
                top: rc.top as f32 + 1.0,
                right: rc.right as f32 - 1.0,
                bottom: rc.bottom as f32 - 1.0,
            },
            radiusX: radius,
            radiusY: radius,
        };
        if let Ok(brush) = unsafe { self.rt.CreateSolidColorBrush(&color_f(colorref, 1.0), None) } {
            unsafe {
                self.rt.DrawRoundedRectangle(&rr, &brush, 2.0, None);
            }
        }
    }

    pub fn draw_icon(&self, bounds: &RECT, icon: Icon, colorref: u32, icon_px: f32) {
        let Ok(brush) = (unsafe { self.rt.CreateSolidColorBrush(&color_f(colorref, 1.0), None) })
        else {
            return;
        };
        let cx = (bounds.left + bounds.right) as f32 * 0.5;
        let cy = (bounds.top + bounds.bottom) as f32 * 0.5;
        let size = icon_px.max(11.0);
        let ox = cx - size * 0.5;
        let oy = cy - size * 0.5;
        let map_x = |x: f32| -> f32 { ox + (x / 24.0) * size };
        let map_y = |y: f32| -> f32 { oy + (y / 24.0) * size };
        let stroke_w = (size / 12.5).clamp(1.25, 2.4);

        unsafe {
            for p in icon.primitives() {
                match *p {
                    Primitive::Line(x1, y1, x2, y2) => {
                        self.rt.DrawLine(
                            D2D_POINT_2F {
                                X: map_x(x1),
                                Y: map_y(y1),
                            },
                            D2D_POINT_2F {
                                X: map_x(x2),
                                Y: map_y(y2),
                            },
                            &brush,
                            stroke_w,
                            self.stroke,
                        );
                    }
                    Primitive::Polyline(pts) => {
                        for pair in pts.windows(2) {
                            let (x1, y1) = pair[0];
                            let (x2, y2) = pair[1];
                            self.rt.DrawLine(
                                D2D_POINT_2F {
                                    X: map_x(x1),
                                    Y: map_y(y1),
                                },
                                D2D_POINT_2F {
                                    X: map_x(x2),
                                    Y: map_y(y2),
                                },
                                &brush,
                                stroke_w,
                                self.stroke,
                            );
                        }
                    }
                    Primitive::Circle(cx0, cy0, r) => {
                        let rr = (r / 24.0) * size;
                        let ell = D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                X: map_x(cx0),
                                Y: map_y(cy0),
                            },
                            radiusX: rr,
                            radiusY: rr,
                        };
                        self.rt.DrawEllipse(&ell, &brush, stroke_w, self.stroke);
                    }
                    Primitive::RoundBox(x1, y1, x2, y2, rx) => {
                        let r = (rx / 24.0) * size;
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: map_x(x1),
                                top: map_y(y1),
                                right: map_x(x2),
                                bottom: map_y(y2),
                            },
                            radiusX: r,
                            radiusY: r,
                        };
                        self.rt
                            .DrawRoundedRectangle(&rr, &brush, stroke_w, self.stroke);
                    }
                }
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        rc: &RECT,
        font_px: f32,
        semibold: bool,
        colorref: u32,
        align: TextAlign,
    ) {
        if text.is_empty() || rc.right <= rc.left || rc.bottom <= rc.top {
            return;
        }
        let weight = if semibold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let Ok(fmt) = (unsafe {
            self.dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_px.max(9.0),
                w!(""),
            )
        }) else {
            return;
        };
        unsafe {
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetTextAlignment(match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trimming, &ellipsis);
            }
        }
        let Ok(brush) = (unsafe { self.rt.CreateSolidColorBrush(&color_f(colorref, 1.0), None) })
        else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let rect = to_rect_f(rc);
        unsafe {
            self.rt.DrawText(
                &wide,
                &fmt,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn draw_bgra_bitmap(
        &self,
        bgra: &[u8],
        width: u32,
        height: u32,
        dest: &RECT,
        opacity: f32,
    ) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if bgra.len() < expected {
            return false;
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let Ok(bitmap) = (unsafe {
            self.rt.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(bgra.as_ptr().cast()),
                width * 4,
                &props,
            )
        }) else {
            return false;
        };
        let dst = to_rect_f(dest);
        unsafe {
            self.rt.DrawBitmap(
                &bitmap,
                Some(&dst),
                opacity.clamp(0.0, 1.0),
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        true
    }
}

/// Renders into an `ID2D1HwndRenderTarget` owned by `hwnd`.
/// Returns `false` if Direct2D is unavailable so callers can fall back to GDI.
pub fn paint_hwnd(
    hwnd: HWND,
    width: u32,
    height: u32,
    draw: impl FnOnce(&D2dCanvas<'_>),
) -> bool {
    if hwnd.is_null() || width == 0 || height == 0 {
        return false;
    }
    with_d2d(|state| {
        let Some(hwnd_rt) = state.ensure_hwnd_rt(hwnd, width, height) else {
            return false;
        };
        let rt: &ID2D1RenderTarget = &hwnd_rt;
        unsafe {
            rt.BeginDraw();
        }
        let canvas = D2dCanvas {
            rt,
            dwrite: &state.dwrite,
            stroke: &state.round_stroke,
        };
        draw(&canvas);
        let hr = unsafe { rt.EndDraw(None, None) };
        if let Err(err) = hr {
            if err.code() == D2DERR_RECREATE_TARGET {
                state.hwnd_rts.remove(&(hwnd as isize));
            }
            return false;
        }
        true
    })
    .unwrap_or(false)
}

/// Renders into a GDI `HDC` (such as `DRAWITEMSTRUCT::hDC` during `WM_DRAWITEM`) via a cached
/// `ID2D1DCRenderTarget`. Returns `false` on failure so callers can fall back to GDI.
pub fn paint_dc(hdc: HDC, rc: &RECT, draw: impl FnOnce(&D2dCanvas<'_>)) -> bool {
    if hdc.is_null() || rc.right <= rc.left || rc.bottom <= rc.top {
        return false;
    }
    with_d2d(|state| {
        let Some(dc_rt) = state.ensure_dc_rt() else {
            return false;
        };
        let win_rc = WinRect {
            left: rc.left,
            top: rc.top,
            right: rc.right,
            bottom: rc.bottom,
        };
        if unsafe { dc_rt.BindDC(WinHdc(hdc), &win_rc) }.is_err() {
            state.dc_rt = None;
            return false;
        }
        let rt: &ID2D1RenderTarget = &dc_rt;
        unsafe {
            rt.BeginDraw();
        }
        let canvas = D2dCanvas {
            rt,
            dwrite: &state.dwrite,
            stroke: &state.round_stroke,
        };
        draw(&canvas);
        let hr = unsafe { rt.EndDraw(None, None) };
        if let Err(err) = hr {
            if err.code() == D2DERR_RECREATE_TARGET {
                state.dc_rt = None;
            }
            return false;
        }
        true
    })
    .unwrap_or(false)
}

pub fn resize_hwnd_target(hwnd: HWND, width: u32, height: u32) {
    if hwnd.is_null() || width == 0 || height == 0 {
        return;
    }
    let _ = with_d2d(|state| {
        if let Some(rt) = state.hwnd_rts.get(&(hwnd as isize)) {
            let _ = unsafe { rt.Resize(&D2D_SIZE_U { width, height }) };
        }
    });
}

pub fn drop_hwnd_target(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let _ = with_d2d(|state| {
        state.hwnd_rts.remove(&(hwnd as isize));
    });
}

pub fn color_f(colorref: u32, alpha: f32) -> D2D1_COLOR_F {
    let r = (colorref & 0xFF) as f32 / 255.0;
    let g = ((colorref >> 8) & 0xFF) as f32 / 255.0;
    let b = ((colorref >> 16) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r, g, b, a: alpha }
}

fn to_rect_f(rc: &RECT) -> D2D_RECT_F {
    D2D_RECT_F {
        left: rc.left as f32,
        top: rc.top as f32,
        right: rc.right as f32,
        bottom: rc.bottom as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_f_decodes_win32_colorref() {
        let c = color_f(0x0033_6699, 0.5);
        assert!((c.r - (0x99 as f32 / 255.0)).abs() < 1e-5);
        assert!((c.g - (0x66 as f32 / 255.0)).abs() < 1e-5);
        assert!((c.b - (0x33 as f32 / 255.0)).abs() < 1e-5);
        assert!((c.a - 0.5).abs() < 1e-5);
    }
}
