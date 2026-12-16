//! Vector icon library based on Lucide Icons (ISC License).
//!
//! Geometry is defined once on a 24x24 viewBox and rendered both in native Win32
//! chrome (scaled cleanly to any DPI) and as inline `<svg>` in `vela://` pages.

use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        CreatePen, DeleteObject, Ellipse, GetStockObject, HDC, LineTo, MoveToEx, NULL_BRUSH,
        PS_SOLID, RoundRect, SelectObject,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ArrowLeft,
    ArrowRight,
    RotateCw,
    Plus,
    Close,
    Lock,
    AlertTriangle,
    Home,
    ShieldCheck,
    ShieldOff,
    Bot,
    Pause,
    Stop,
    Menu,
    Pin,
    Moon,
    VolumeX,
    Search,
    Bookmark,
    History,
    Download,
    Settings,
    Info,
    Globe,
    FileText,
    ChevronRight,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Primitive {
    Line(f32, f32, f32, f32),
    Polyline(&'static [(f32, f32)]),
    Circle(f32, f32, f32),
    RoundBox(f32, f32, f32, f32, f32),
}

impl Icon {
    pub(crate) fn primitives(self) -> &'static [Primitive] {
        match self {
            Self::ArrowLeft => &[
                Primitive::Line(19.0, 12.0, 5.0, 12.0),
                Primitive::Polyline(&[(12.0, 19.0), (5.0, 12.0), (12.0, 5.0)]),
            ],
            Self::ArrowRight => &[
                Primitive::Line(5.0, 12.0, 19.0, 12.0),
                Primitive::Polyline(&[(12.0, 5.0), (19.0, 12.0), (12.0, 19.0)]),
            ],
            Self::RotateCw => &[
                Primitive::Polyline(&[
                    (20.0, 12.0),
                    (19.0, 16.5),
                    (15.5, 19.5),
                    (11.0, 20.0),
                    (6.5, 18.0),
                    (4.5, 13.5),
                    (5.0, 9.0),
                    (8.0, 5.5),
                    (12.5, 4.5),
                    (17.0, 6.0),
                    (19.5, 8.5),
                ]),
                Primitive::Polyline(&[(19.5, 4.0), (19.5, 8.5), (15.0, 8.5)]),
            ],
            Self::Plus => &[
                Primitive::Line(12.0, 5.0, 12.0, 19.0),
                Primitive::Line(5.0, 12.0, 19.0, 12.0),
            ],
            Self::Close => &[
                Primitive::Line(18.0, 6.0, 6.0, 18.0),
                Primitive::Line(6.0, 6.0, 18.0, 18.0),
            ],
            Self::Lock => &[
                Primitive::RoundBox(5.0, 11.0, 19.0, 21.0, 2.0),
                Primitive::Polyline(&[
                    (8.0, 11.0),
                    (8.0, 7.5),
                    (9.5, 5.0),
                    (12.0, 4.0),
                    (14.5, 5.0),
                    (16.0, 7.5),
                    (16.0, 11.0),
                ]),
            ],
            Self::AlertTriangle => &[
                Primitive::Polyline(&[(12.0, 4.0), (21.0, 19.5), (3.0, 19.5), (12.0, 4.0)]),
                Primitive::Line(12.0, 9.5, 12.0, 14.0),
                Primitive::Line(12.0, 16.5, 12.0, 17.3),
            ],
            Self::Home => &[
                Primitive::Polyline(&[(4.0, 10.5), (12.0, 4.0), (20.0, 10.5)]),
                Primitive::Polyline(&[(6.0, 9.5), (6.0, 20.0), (18.0, 20.0), (18.0, 9.5)]),
                Primitive::Polyline(&[(10.0, 20.0), (10.0, 14.0), (14.0, 14.0), (14.0, 20.0)]),
            ],
            Self::ShieldCheck => &[
                Primitive::Polyline(&[
                    (12.0, 3.0),
                    (19.5, 6.0),
                    (19.5, 12.0),
                    (16.5, 17.5),
                    (12.0, 21.0),
                    (7.5, 17.5),
                    (4.5, 12.0),
                    (4.5, 6.0),
                    (12.0, 3.0),
                ]),
                Primitive::Polyline(&[(9.0, 12.0), (11.2, 14.2), (15.5, 9.8)]),
            ],
            Self::ShieldOff => &[
                Primitive::Polyline(&[
                    (12.0, 3.0),
                    (19.5, 6.0),
                    (19.5, 12.0),
                    (16.5, 17.5),
                    (12.0, 21.0),
                    (7.5, 17.5),
                    (4.5, 12.0),
                    (4.5, 6.0),
                    (12.0, 3.0),
                ]),
                Primitive::Line(4.0, 4.0, 20.0, 20.0),
            ],
            Self::Bot => &[
                Primitive::Line(12.0, 4.0, 12.0, 8.0),
                Primitive::Line(9.5, 4.0, 14.5, 4.0),
                Primitive::RoundBox(4.5, 8.0, 19.5, 19.0, 3.0),
                Primitive::Line(9.0, 13.0, 9.0, 14.5),
                Primitive::Line(15.0, 13.0, 15.0, 14.5),
                Primitive::Line(2.5, 13.5, 4.5, 13.5),
                Primitive::Line(19.5, 13.5, 21.5, 13.5),
            ],
            Self::Pause => &[
                Primitive::RoundBox(6.0, 5.0, 10.0, 19.0, 1.0),
                Primitive::RoundBox(14.0, 5.0, 18.0, 19.0, 1.0),
            ],
            Self::Stop => &[Primitive::RoundBox(5.5, 5.5, 18.5, 18.5, 2.0)],
            Self::Menu => &[
                Primitive::Line(4.0, 6.5, 20.0, 6.5),
                Primitive::Line(4.0, 12.0, 20.0, 12.0),
                Primitive::Line(4.0, 17.5, 20.0, 17.5),
            ],
            Self::Pin => &[
                Primitive::Line(12.0, 15.0, 12.0, 21.0),
                Primitive::Polyline(&[
                    (7.0, 15.0),
                    (17.0, 15.0),
                    (15.0, 11.0),
                    (15.0, 5.0),
                    (9.0, 5.0),
                    (9.0, 11.0),
                    (7.0, 15.0),
                ]),
                Primitive::Line(8.0, 5.0, 16.0, 5.0),
            ],
            Self::Moon => &[Primitive::Polyline(&[
                (19.0, 14.5),
                (16.0, 18.5),
                (11.0, 19.5),
                (6.5, 17.0),
                (4.5, 12.5),
                (6.0, 7.5),
                (10.0, 4.5),
                (9.0, 9.5),
                (11.5, 13.5),
                (15.5, 15.0),
                (19.0, 14.5),
            ])],
            Self::VolumeX => &[
                Primitive::Polyline(&[
                    (4.0, 9.5),
                    (8.0, 9.5),
                    (12.5, 5.5),
                    (12.5, 18.5),
                    (8.0, 14.5),
                    (4.0, 14.5),
                    (4.0, 9.5),
                ]),
                Primitive::Line(16.0, 9.0, 21.0, 15.0),
                Primitive::Line(21.0, 9.0, 16.0, 15.0),
            ],
            Self::Search => &[
                Primitive::Circle(11.0, 11.0, 6.5),
                Primitive::Line(16.0, 16.0, 20.5, 20.5),
            ],
            Self::Bookmark => &[Primitive::Polyline(&[
                (6.0, 4.0),
                (18.0, 4.0),
                (18.0, 20.5),
                (12.0, 16.5),
                (6.0, 20.5),
                (6.0, 4.0),
            ])],
            Self::History => &[
                Primitive::Circle(12.0, 12.0, 8.0),
                Primitive::Polyline(&[(12.0, 7.5), (12.0, 12.0), (15.5, 14.0)]),
            ],
            Self::Download => &[
                Primitive::Line(12.0, 4.0, 12.0, 15.0),
                Primitive::Polyline(&[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]),
                Primitive::Polyline(&[(4.5, 16.0), (4.5, 19.5), (19.5, 19.5), (19.5, 16.0)]),
            ],
            Self::Settings => &[
                Primitive::Circle(12.0, 12.0, 3.0),
                Primitive::Circle(12.0, 12.0, 7.5),
                Primitive::Line(12.0, 2.5, 12.0, 4.5),
                Primitive::Line(12.0, 19.5, 12.0, 21.5),
                Primitive::Line(2.5, 12.0, 4.5, 12.0),
                Primitive::Line(19.5, 12.0, 21.5, 12.0),
            ],
            Self::Info => &[
                Primitive::Circle(12.0, 12.0, 8.5),
                Primitive::Line(12.0, 11.0, 12.0, 16.5),
                Primitive::Line(12.0, 7.5, 12.0, 8.2),
            ],
            Self::Globe => &[
                Primitive::Circle(12.0, 12.0, 8.5),
                Primitive::Line(3.8, 12.0, 20.2, 12.0),
                Primitive::Polyline(&[
                    (12.0, 3.5),
                    (15.2, 7.5),
                    (15.2, 16.5),
                    (12.0, 20.5),
                    (8.8, 16.5),
                    (8.8, 7.5),
                    (12.0, 3.5),
                ]),
            ],
            Self::FileText => &[
                Primitive::RoundBox(5.0, 3.0, 19.0, 21.0, 2.0),
                Primitive::Line(8.5, 9.0, 15.5, 9.0),
                Primitive::Line(8.5, 13.0, 15.5, 13.0),
                Primitive::Line(8.5, 17.0, 13.0, 17.0),
            ],
            Self::ChevronRight => &[Primitive::Polyline(&[
                (9.0, 6.0),
                (15.0, 12.0),
                (9.0, 18.0),
            ])],
        }
    }

    /// Renders an inline `<svg>` string for `vela://` internal pages (strict CSP safe).
    pub fn svg(self, size_px: u32) -> String {
        let mut inner = String::new();
        for p in self.primitives() {
            match *p {
                Primitive::Line(x1, y1, x2, y2) => {
                    inner.push_str(&format!(
                        "<line x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\"/>"
                    ));
                }
                Primitive::Polyline(pts) => {
                    inner.push_str("<polyline points=\"");
                    for (i, (x, y)) in pts.iter().enumerate() {
                        if i > 0 {
                            inner.push(' ');
                        }
                        inner.push_str(&format!("{x},{y}"));
                    }
                    inner.push_str("\"/>");
                }
                Primitive::Circle(cx, cy, r) => {
                    inner.push_str(&format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\"/>"));
                }
                Primitive::RoundBox(x1, y1, x2, y2, rx) => {
                    let w = x2 - x1;
                    let h = y2 - y1;
                    inner.push_str(&format!(
                        "<rect x=\"{x1}\" y=\"{y1}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\"/>"
                    ));
                }
            }
        }
        format!(
            "<svg width=\"{size_px}\" height=\"{size_px}\" viewBox=\"0 0 24 24\" fill=\"none\" \
             stroke=\"currentColor\" stroke-width=\"1.85\" stroke-linecap=\"round\" \
             stroke-linejoin=\"round\" aria-hidden=\"true\">{inner}</svg>"
        )
    }
}

/// Draws a vector icon centered inside `bounds` using GDI primitives scaled cleanly to DPI.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn draw_icon_gdi(hdc: HDC, bounds: &RECT, icon: Icon, color: u32, icon_px: i32) {
    if hdc.is_null() {
        return;
    }
    let cx = (bounds.left + bounds.right) / 2;
    let cy = (bounds.top + bounds.bottom) / 2;
    let size = icon_px.max(12) as f32;
    let ox = cx as f32 - size * 0.5;
    let oy = cy as f32 - size * 0.5;
    let map_x = |x: f32| -> i32 { (ox + (x / 24.0) * size).round() as i32 };
    let map_y = |y: f32| -> i32 { (oy + (y / 24.0) * size).round() as i32 };
    let stroke = ((size / 12.0).round() as i32).clamp(1, 3);

    unsafe {
        let pen = CreatePen(PS_SOLID, stroke, color);
        let old_pen = SelectObject(hdc, pen);
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));

        for p in icon.primitives() {
            match *p {
                Primitive::Line(x1, y1, x2, y2) => {
                    MoveToEx(hdc, map_x(x1), map_y(y1), std::ptr::null_mut());
                    LineTo(hdc, map_x(x2), map_y(y2));
                }
                Primitive::Polyline(pts) => {
                    if let Some(&(sx, sy)) = pts.first() {
                        MoveToEx(hdc, map_x(sx), map_y(sy), std::ptr::null_mut());
                        for &(px, py) in pts.iter().skip(1) {
                            LineTo(hdc, map_x(px), map_y(py));
                        }
                    }
                }
                Primitive::Circle(cx0, cy0, r) => {
                    Ellipse(
                        hdc,
                        map_x(cx0 - r),
                        map_y(cy0 - r),
                        map_x(cx0 + r),
                        map_y(cy0 + r),
                    );
                }
                Primitive::RoundBox(x1, y1, x2, y2, rx) => {
                    let r = ((rx / 24.0) * size * 2.0).round() as i32;
                    RoundRect(hdc, map_x(x1), map_y(y1), map_x(x2), map_y(y2), r, r);
                }
            }
        }

        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_produce_valid_svg() {
        let all = [
            Icon::ArrowLeft,
            Icon::ArrowRight,
            Icon::RotateCw,
            Icon::Plus,
            Icon::Close,
            Icon::Lock,
            Icon::AlertTriangle,
            Icon::Home,
            Icon::ShieldCheck,
            Icon::ShieldOff,
            Icon::Bot,
            Icon::Pause,
            Icon::Stop,
            Icon::Menu,
            Icon::Pin,
            Icon::Moon,
            Icon::VolumeX,
            Icon::Search,
            Icon::Bookmark,
            Icon::History,
            Icon::Download,
            Icon::Settings,
            Icon::Info,
            Icon::Globe,
            Icon::FileText,
            Icon::ChevronRight,
        ];
        for icon in all {
            let s = icon.svg(16);
            assert!(s.starts_with("<svg width=\"16\""));
            assert!(s.ends_with("</svg>"));
            assert!(!icon.primitives().is_empty());
        }
    }
}
