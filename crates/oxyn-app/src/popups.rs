//! Custom rounded Direct2D `WS_POPUP` surfaces replacing classic Win32 `TrackPopupMenu`,
//! plus the address bar autocomplete dropdown and `Ctrl+Shift+A` Tab Search popup.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::{
    cell::{Cell, RefCell},
    ptr,
    sync::Once,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
            DEFAULT_CHARSET, DEFAULT_PITCH, DeleteObject, EndPaint, FF_DONTCARE, FW_NORMAL,
            FillRect, GetMonitorInfoW, HDC, InvalidateRect, MONITOR_DEFAULTTONEAREST,
            MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
            SetBkColor, SetTextColor, ValidateRect,
        },
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{EM_SETSEL, WM_MOUSELEAVE},
        Input::KeyboardAndMouse::{
            SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_END,
            VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
        },
        WindowsAndMessaging::{
            CS_HREDRAW, CS_VREDRAW, CallWindowProcW, CreateWindowExW, DefWindowProcW,
            DestroyWindow, EN_CHANGE, ES_AUTOHSCROLL, GWLP_WNDPROC, GetClientRect,
            GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, LoadCursorW,
            MA_NOACTIVATE, MoveWindow, RegisterClassExW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
            SendMessageW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, WM_ACTIVATE, WM_CHAR,
            WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN,
            WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_SETFONT, WM_SIZE,
            WNDCLASSEXW, WNDPROC, WS_CHILD, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        },
    },
};

use crate::{
    d2d::{self, TextAlign},
    icons::Icon,
    tabs::{self, TabSearchEntry},
    theme::ThemePalette,
};

const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;

const CLASS_MENU: &str = "OxynMenuPopup";
const CLASS_AUTOCOMPLETE: &str = "OxynAutocompletePopup";
const CLASS_TAB_SEARCH: &str = "OxynTabSearchPopup";
const ID_TAB_SEARCH_EDIT: u16 = 4101;

static REGISTER_POPUP_CLASSES: Once = Once::new();

pub enum MenuRow {
    Header {
        title: String,
        subtitle: Option<String>,
        icon: Option<Icon>,
        accent_color: Option<u32>,
    },
    Info {
        label: String,
    },
    Action {
        label: String,
        shortcut: Option<String>,
        icon: Option<Icon>,
        enabled: bool,
        checked: bool,
        on_click: Box<dyn FnOnce()>,
    },
    Submenu {
        label: String,
        icon: Option<Icon>,
        enabled: bool,
        items: Vec<MenuRow>,
    },
    Separator,
}

impl MenuRow {
    fn is_selectable(&self) -> bool {
        match self {
            Self::Action { enabled, .. } | Self::Submenu { enabled, .. } => *enabled,
            Self::Header { .. } | Self::Info { .. } | Self::Separator => false,
        }
    }

    fn height_px(&self, dpi: u32) -> i32 {
        match self {
            Self::Header { subtitle, .. } => {
                if subtitle.is_some() {
                    scale(46, dpi)
                } else {
                    scale(32, dpi)
                }
            }
            Self::Info { .. } => scale(26, dpi),
            Self::Action { .. } | Self::Submenu { .. } => scale(32, dpi),
            Self::Separator => scale(9, dpi),
        }
    }
}

struct ActiveMenu {
    hwnd: HWND,
    owner: HWND,
    dpi: u32,
    items: Vec<MenuRow>,
    row_rects: Vec<RECT>,
    selected: Option<usize>,
    open_submenu_row: Option<usize>,
}

struct AutocompleteState {
    hwnd: HWND,
    dpi: u32,
    items: Vec<(String, String)>,
    selected: Option<usize>,
    hovered: Option<usize>,
}

struct TabSearchState {
    hwnd: HWND,
    owner: HWND,
    edit_hwnd: HWND,
    font: isize,
    dpi: u32,
    query: String,
    items: Vec<TabSearchEntry>,
    selected: usize,
    hovered: Option<usize>,
    visible_rows: usize,
}

thread_local! {
    static MENU_STATE: RefCell<Option<ActiveMenu>> = const { RefCell::new(None) };
    static SUBMENU_STATE: RefCell<Option<ActiveMenu>> = const { RefCell::new(None) };
    static AC_STATE: RefCell<Option<AutocompleteState>> = const { RefCell::new(None) };
    static TS_STATE: RefCell<Option<TabSearchState>> = const { RefCell::new(None) };
    static ORIG_TS_EDIT_PROC: Cell<WNDPROC> = const { Cell::new(None) };
}

fn scale(px: i32, dpi: u32) -> i32 {
    crate::tokens::scale_dpi(px, dpi)
}

fn visible_tab_search_rows(hwnd: HWND, dpi: u32) -> usize {
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        GetClientRect(hwnd, &mut client);
    }
    let list_top = scale(52, dpi);
    let row_h = scale(38, dpi);
    let pad = scale(8, dpi);
    ((client.bottom - list_top - pad) / row_h).max(1) as usize
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn palette() -> ThemePalette {
    let mode = tabs::with_state(|s| s.config.theme);
    ThemePalette::for_mode(mode)
}

fn apply_dwm_rounded_corners(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let pref = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

fn ensure_popup_classes() {
    REGISTER_POPUP_CLASSES.call_once(|| {
        let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
        let cursor = unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) };
        for (name, proc_fn) in [
            (CLASS_MENU, menu_wnd_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
            (CLASS_AUTOCOMPLETE, autocomplete_wnd_proc),
            (CLASS_TAB_SEARCH, tab_search_wnd_proc),
        ] {
            let class_w = to_wide(name);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(proc_fn),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: cursor,
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_w.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            unsafe {
                RegisterClassExW(&wc);
            }
        }
    });
}

fn monitor_work_area_for_point(x: i32, y: i32) -> RECT {
    let pt = POINT { x, y };
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if !hmon.is_null() && unsafe { GetMonitorInfoW(hmon, &mut mi) } != 0 {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    }
}

fn clamp_popup_pos(x: i32, y: i32, w: i32, h: i32, align_right: bool) -> (i32, i32) {
    let work = monitor_work_area_for_point(x, y);
    let mut px = if align_right { x - w } else { x };
    let mut py = y;
    if px + w > work.right - 4 {
        px = (work.right - w - 4).max(work.left + 4);
    }
    if px < work.left + 4 {
        px = work.left + 4;
    }
    if py + h > work.bottom - 4 {
        py = (work.bottom - h - 4).max(work.top + 4);
    }
    if py < work.top + 4 {
        py = work.top + 4;
    }
    (px, py)
}

pub fn close_all_popups() {
    close_menus();
    hide_autocomplete();
    close_tab_search();
}

pub fn close_menus() {
    let sub_hwnd = SUBMENU_STATE.with(|s| s.borrow_mut().take().map(|m| m.hwnd));
    let main_hwnd = MENU_STATE.with(|s| s.borrow_mut().take().map(|m| m.hwnd));
    for h in [sub_hwnd, main_hwnd].into_iter().flatten() {
        if !h.is_null() {
            d2d::drop_hwnd_target(h);
            unsafe {
                DestroyWindow(h);
            }
        }
    }
}

fn close_submenu_only() {
    let sub_hwnd = SUBMENU_STATE.with(|s| s.borrow_mut().take().map(|m| m.hwnd));
    MENU_STATE.with(|s| {
        if let Some(m) = s.borrow_mut().as_mut() {
            m.open_submenu_row = None;
        }
    });
    if let Some(h) = sub_hwnd
        && !h.is_null()
    {
        d2d::drop_hwnd_target(h);
        unsafe {
            DestroyWindow(h);
        }
    }
}

pub fn show_popup_menu(
    owner: HWND,
    anchor_x: i32,
    anchor_y: i32,
    width_96: i32,
    align_right: bool,
    dpi: u32,
    items: Vec<MenuRow>,
) {
    close_all_popups();
    if items.is_empty() {
        return;
    }
    ensure_popup_classes();

    let pad = scale(6, dpi);
    let w = scale(width_96, dpi);
    let mut y = pad;
    let mut row_rects = Vec::with_capacity(items.len());
    for item in &items {
        let h = item.height_px(dpi);
        row_rects.push(RECT {
            left: pad,
            top: y,
            right: w - pad,
            bottom: y + h,
        });
        y += h;
    }
    let total_h = (y + pad).max(scale(40, dpi));
    let (px, py) = clamp_popup_pos(anchor_x, anchor_y, w, total_h, align_right);

    let class_w = to_wide(CLASS_MENU);
    let empty_w = to_wide("");
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            empty_w.as_ptr(),
            WS_POPUP,
            px,
            py,
            w,
            total_h,
            owner,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    apply_dwm_rounded_corners(hwnd);

    MENU_STATE.with(|slot| {
        *slot.borrow_mut() = Some(ActiveMenu {
            hwnd,
            owner,
            dpi,
            items,
            row_rects,
            selected: None,
            open_submenu_row: None,
        });
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}

fn open_submenu_for_row(row_idx: usize, focus_sub: bool) {
    close_submenu_only();
    let sub_info = MENU_STATE.with(|slot| {
        let mut guard = slot.borrow_mut();
        let m = guard.as_mut()?;
        let row_rc = *m.row_rects.get(row_idx)?;
        let items_snapshot = match m.items.get_mut(row_idx)? {
            MenuRow::Submenu { enabled: true, items, .. } if !items.is_empty() => {
                std::mem::take(items)
            }
            _ => return None,
        };
        let mut win_rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(m.hwnd, &mut win_rc);
        }
        m.open_submenu_row = Some(row_idx);
        Some((m.hwnd, m.owner, m.dpi, win_rc, row_rc, items_snapshot))
    });

    let Some((parent_menu_hwnd, owner, dpi, parent_rc, row_rc, items)) = sub_info else {
        return;
    };

    let pad = scale(6, dpi);
    let w = scale(300, dpi);
    let mut y = pad;
    let mut row_rects = Vec::with_capacity(items.len());
    for item in &items {
        let h = item.height_px(dpi);
        row_rects.push(RECT {
            left: pad,
            top: y,
            right: w - pad,
            bottom: y + h,
        });
        y += h;
    }
    let total_h = (y + pad).max(scale(40, dpi));

    let work = monitor_work_area_for_point(parent_rc.left, parent_rc.top);
    let try_right = parent_rc.right - scale(2, dpi);
    let px = if try_right + w <= work.right - 4 {
        try_right
    } else {
        (parent_rc.left - w + scale(2, dpi)).max(work.left + 4)
    };
    let py = (parent_rc.top + row_rc.top - pad)
        .min(work.bottom - total_h - 4)
        .max(work.top + 4);

    let class_w = to_wide(CLASS_MENU);
    let empty_w = to_wide("");
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            empty_w.as_ptr(),
            WS_POPUP,
            px,
            py,
            w,
            total_h,
            parent_menu_hwnd,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        // Window creation failed: put the submenu items back into the parent
        // menu so the row stays usable on the next hover.
        MENU_STATE.with(|slot| {
            if let Some(m) = slot.borrow_mut().as_mut()
                && let Some(row_idx) = m.open_submenu_row.take()
                && let Some(MenuRow::Submenu { items: slot_items, .. }) = m.items.get_mut(row_idx)
            {
                *slot_items = items;
            }
        });
        return;
    }
    apply_dwm_rounded_corners(hwnd);

    let first_sel = items.iter().position(MenuRow::is_selectable);
    SUBMENU_STATE.with(|slot| {
        *slot.borrow_mut() = Some(ActiveMenu {
            hwnd,
            owner,
            dpi,
            items,
            row_rects,
            selected: if focus_sub { first_sel } else { None },
            open_submenu_row: None,
        });
    });

    unsafe {
        ShowWindow(hwnd, if focus_sub { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if focus_sub {
            SetFocus(hwnd);
        }
    }
}

fn restore_submenu_items_if_needed() {
    let taken = SUBMENU_STATE.with(|s| s.borrow_mut().take());
    if let Some(sub) = taken {
        MENU_STATE.with(|slot| {
            if let Some(m) = slot.borrow_mut().as_mut()
                && let Some(row_idx) = m.open_submenu_row.take()
                && let Some(MenuRow::Submenu { items, .. }) = m.items.get_mut(row_idx)
            {
                *items = sub.items;
            }
        });
        if !sub.hwnd.is_null() {
            d2d::drop_hwnd_target(sub.hwnd);
            unsafe {
                DestroyWindow(sub.hwnd);
            }
        }
    }
}

fn invoke_menu_row(is_submenu: bool, idx: usize) {
    let action: Option<(HWND, Box<dyn FnOnce()>)> = if is_submenu {
        SUBMENU_STATE.with(|slot| {
            let mut guard = slot.borrow_mut();
            let m = guard.as_mut()?;
            let owner = m.owner;
            if let Some(MenuRow::Action {
                enabled: true,
                on_click,
                ..
            }) = m.items.get_mut(idx)
            {
                let placeholder: Box<dyn FnOnce()> = Box::new(|| {});
                let f = std::mem::replace(on_click, placeholder);
                Some((owner, f))
            } else {
                None
            }
        })
    } else {
        MENU_STATE.with(|slot| {
            let mut guard = slot.borrow_mut();
            let m = guard.as_mut()?;
            let owner = m.owner;
            if let Some(MenuRow::Action {
                enabled: true,
                on_click,
                ..
            }) = m.items.get_mut(idx)
            {
                let placeholder: Box<dyn FnOnce()> = Box::new(|| {});
                let f = std::mem::replace(on_click, placeholder);
                Some((owner, f))
            } else {
                None
            }
        })
    };

    if let Some((owner, f)) = action {
        close_menus();
        if !owner.is_null() {
            unsafe {
                SetForegroundWindow(owner);
            }
        }
        f();
    }
}

fn menu_move_selection(is_submenu: bool, delta: isize) {
    let apply = |m: &mut ActiveMenu| {
        if m.items.is_empty() {
            return;
        }
        let len = m.items.len();
        let start = match m.selected {
            Some(i) => i,
            None if delta > 0 => len - 1,
            None => 0,
        };
        for step in 1..=len {
            let next = if delta > 0 {
                (start + step) % len
            } else {
                (start + len - (step % len)) % len
            };
            if m.items[next].is_selectable() {
                m.selected = Some(next);
                unsafe {
                    InvalidateRect(m.hwnd, ptr::null(), 0);
                }
                break;
            }
        }
    };
    if is_submenu {
        SUBMENU_STATE.with(|s| {
            if let Some(m) = s.borrow_mut().as_mut() {
                apply(m);
            }
        });
    } else {
        MENU_STATE.with(|s| {
            if let Some(m) = s.borrow_mut().as_mut() {
                apply(m);
            }
        });
    }
}

fn paint_menu(hwnd: HWND, m: &ActiveMenu) {
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        GetClientRect(hwnd, &mut client);
    }
    let w = (client.right - client.left).max(1) as u32;
    let h = (client.bottom - client.top).max(1) as u32;
    let pal = palette();
    let dpi = m.dpi;

    let drawn = d2d::paint_hwnd(hwnd, w, h, |c| {
        c.fill_rounded_rect(
            &client,
            scale(8, dpi) as f32,
            pal.bg_address,
            Some((pal.border, 1.0)),
        );
        for (idx, (item, rc)) in m.items.iter().zip(m.row_rects.iter()).enumerate() {
            let is_sel = m.selected == Some(idx) || m.open_submenu_row == Some(idx);
            match item {
                MenuRow::Separator => {
                    let mid = (rc.top + rc.bottom) / 2;
                    let sep = RECT {
                        left: rc.left + scale(6, dpi),
                        top: mid,
                        right: rc.right - scale(6, dpi),
                        bottom: mid + 1,
                    };
                    c.fill_rect(&sep, pal.border, 1.0);
                }
                MenuRow::Header {
                    title,
                    subtitle,
                    icon,
                    accent_color,
                } => {
                    let mut text_left = rc.left + scale(10, dpi);
                    if let Some(ic) = icon {
                        let ic_rc = RECT {
                            left: rc.left + scale(8, dpi),
                            top: rc.top,
                            right: rc.left + scale(28, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_icon(
                            &ic_rc,
                            *ic,
                            accent_color.unwrap_or(pal.accent),
                            scale(16, dpi) as f32,
                        );
                        text_left = rc.left + scale(34, dpi);
                    }
                    if let Some(sub) = subtitle {
                        let top_rc = RECT {
                            left: text_left,
                            top: rc.top + scale(4, dpi),
                            right: rc.right - scale(8, dpi),
                            bottom: rc.top + scale(24, dpi),
                        };
                        let bot_rc = RECT {
                            left: text_left,
                            top: rc.top + scale(23, dpi),
                            right: rc.right - scale(8, dpi),
                            bottom: rc.bottom - scale(3, dpi),
                        };
                        c.draw_text(
                            title,
                            &top_rc,
                            scale(13, dpi) as f32,
                            true,
                            pal.text_primary,
                            TextAlign::Left,
                        );
                        c.draw_text(
                            sub,
                            &bot_rc,
                            scale(11, dpi) as f32,
                            false,
                            accent_color.unwrap_or(pal.text_muted),
                            TextAlign::Left,
                        );
                    } else {
                        let text_rc = RECT {
                            left: text_left,
                            top: rc.top,
                            right: rc.right - scale(8, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_text(
                            title,
                            &text_rc,
                            scale(13, dpi) as f32,
                            true,
                            pal.text_primary,
                            TextAlign::Left,
                        );
                    }
                }
                MenuRow::Info { label } => {
                    let text_rc = RECT {
                        left: rc.left + scale(10, dpi),
                        top: rc.top,
                        right: rc.right - scale(10, dpi),
                        bottom: rc.bottom,
                    };
                    c.draw_text(
                        label,
                        &text_rc,
                        scale(11, dpi) as f32,
                        false,
                        pal.text_muted,
                        TextAlign::Left,
                    );
                }
                MenuRow::Action {
                    label,
                    shortcut,
                    icon,
                    enabled,
                    checked,
                    ..
                } => {
                    if is_sel && *enabled {
                        c.fill_rounded_rect(rc, scale(6, dpi) as f32, pal.bg_toolbar_btn_hover, None);
                    }
                    let fg = if !*enabled {
                        pal.text_muted
                    } else if *checked {
                        pal.accent
                    } else {
                        pal.text_primary
                    };
                    let mut text_left = rc.left + scale(10, dpi);
                    if let Some(ic) = icon {
                        let ic_rc = RECT {
                            left: rc.left + scale(8, dpi),
                            top: rc.top,
                            right: rc.left + scale(26, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_icon(&ic_rc, *ic, fg, scale(14, dpi) as f32);
                        text_left = rc.left + scale(32, dpi);
                    }
                    let mut text_right = rc.right - scale(10, dpi);
                    if let Some(sc) = shortcut {
                        let sc_w = scale(88, dpi);
                        let sc_rc = RECT {
                            left: (rc.right - sc_w - scale(8, dpi)).max(text_left + scale(40, dpi)),
                            top: rc.top,
                            right: rc.right - scale(10, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_text(
                            sc,
                            &sc_rc,
                            scale(11, dpi) as f32,
                            false,
                            pal.text_muted,
                            TextAlign::Right,
                        );
                        text_right = sc_rc.left - scale(6, dpi);
                    }
                    let text_rc = RECT {
                        left: text_left,
                        top: rc.top,
                        right: text_right.max(text_left + 12),
                        bottom: rc.bottom,
                    };
                    c.draw_text(
                        label,
                        &text_rc,
                        scale(13, dpi) as f32,
                        *checked,
                        fg,
                        TextAlign::Left,
                    );
                }
                MenuRow::Submenu {
                    label,
                    icon,
                    enabled,
                    ..
                } => {
                    if is_sel && *enabled {
                        c.fill_rounded_rect(rc, scale(6, dpi) as f32, pal.bg_toolbar_btn_hover, None);
                    }
                    let fg = if *enabled {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    };
                    let mut text_left = rc.left + scale(10, dpi);
                    if let Some(ic) = icon {
                        let ic_rc = RECT {
                            left: rc.left + scale(8, dpi),
                            top: rc.top,
                            right: rc.left + scale(26, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_icon(&ic_rc, *ic, fg, scale(14, dpi) as f32);
                        text_left = rc.left + scale(32, dpi);
                    }
                    let chev_rc = RECT {
                        left: rc.right - scale(22, dpi),
                        top: rc.top,
                        right: rc.right - scale(6, dpi),
                        bottom: rc.bottom,
                    };
                    c.draw_icon(&chev_rc, Icon::ChevronRight, pal.text_muted, scale(13, dpi) as f32);
                    let text_rc = RECT {
                        left: text_left,
                        top: rc.top,
                        right: chev_rc.left - scale(4, dpi),
                        bottom: rc.bottom,
                    };
                    c.draw_text(
                        label,
                        &text_rc,
                        scale(13, dpi) as f32,
                        false,
                        fg,
                        TextAlign::Left,
                    );
                }
            }
        }
    });

    if drawn {
        unsafe {
            ValidateRect(hwnd, ptr::null());
        }
    } else {
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        unsafe {
            let br = CreateSolidBrush(pal.bg_address);
            FillRect(hdc, &client, br);
            DeleteObject(br);
            EndPaint(hwnd, &ps);
        }
    }
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let is_sub = SUBMENU_STATE.with(|s| s.borrow().as_ref().is_some_and(|m| m.hwnd == hwnd));

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if is_sub {
                SUBMENU_STATE.with(|s| {
                    if let Some(m) = s.borrow().as_ref() {
                        paint_menu(hwnd, m);
                    }
                });
            } else {
                MENU_STATE.with(|s| {
                    if let Some(m) = s.borrow().as_ref() {
                        paint_menu(hwnd, m);
                    }
                });
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                TrackMouseEvent(&mut tme);
            }
            let hit_action = |m: &mut ActiveMenu| -> (bool, Option<usize>, bool) {
                let hit = m.row_rects.iter().enumerate().find_map(|(i, rc)| {
                    if x >= rc.left
                        && x < rc.right
                        && y >= rc.top
                        && y < rc.bottom
                        && m.items[i].is_selectable()
                    {
                        Some(i)
                    } else {
                        None
                    }
                });
                let changed = m.selected != hit;
                m.selected = hit;
                let is_sub_row = hit.is_some_and(|i| matches!(m.items[i], MenuRow::Submenu { .. }));
                (changed, hit, is_sub_row)
            };

            let (changed, hit, is_sub_row) = if is_sub {
                SUBMENU_STATE.with(|s| {
                    s.borrow_mut()
                        .as_mut()
                        .map(hit_action)
                        .unwrap_or((false, None, false))
                })
            } else {
                MENU_STATE.with(|s| {
                    s.borrow_mut()
                        .as_mut()
                        .map(hit_action)
                        .unwrap_or((false, None, false))
                })
            };

            if changed {
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                if !is_sub {
                    if is_sub_row && let Some(row_idx) = hit {
                        let already = MENU_STATE.with(|s| {
                            s.borrow()
                                .as_ref()
                                .is_some_and(|m| m.open_submenu_row == Some(row_idx))
                        });
                        if !already {
                            restore_submenu_items_if_needed();
                            open_submenu_for_row(row_idx, false);
                        }
                    } else if hit.is_some() {
                        restore_submenu_items_if_needed();
                    }
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if is_sub {
                SUBMENU_STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        m.selected = None;
                    }
                });
            } else {
                MENU_STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        m.selected = None;
                    }
                });
            }
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hit = if is_sub {
                SUBMENU_STATE.with(|s| {
                    s.borrow().as_ref().and_then(|m| {
                        m.row_rects.iter().enumerate().find_map(|(i, rc)| {
                            if x >= rc.left
                                && x < rc.right
                                && y >= rc.top
                                && y < rc.bottom
                                && m.items[i].is_selectable()
                            {
                                Some((i, matches!(m.items[i], MenuRow::Submenu { .. })))
                            } else {
                                None
                            }
                        })
                    })
                })
            } else {
                MENU_STATE.with(|s| {
                    s.borrow().as_ref().and_then(|m| {
                        m.row_rects.iter().enumerate().find_map(|(i, rc)| {
                            if x >= rc.left
                                && x < rc.right
                                && y >= rc.top
                                && y < rc.bottom
                                && m.items[i].is_selectable()
                            {
                                Some((i, matches!(m.items[i], MenuRow::Submenu { .. })))
                            } else {
                                None
                            }
                        })
                    })
                })
            };
            if let Some((idx, is_sub_row)) = hit {
                if is_sub_row && !is_sub {
                    restore_submenu_items_if_needed();
                    open_submenu_for_row(idx, true);
                } else {
                    invoke_menu_row(is_sub, idx);
                }
            }
            0
        }
        WM_KEYDOWN => {
            let vk = (wparam & 0xFFFF) as u16;
            match vk {
                VK_ESCAPE => {
                    if is_sub {
                        restore_submenu_items_if_needed();
                        let parent_h = MENU_STATE.with(|s| s.borrow().as_ref().map(|m| m.hwnd));
                        if let Some(ph) = parent_h {
                            unsafe {
                                SetFocus(ph);
                            }
                        }
                    } else {
                        close_menus();
                    }
                    0
                }
                VK_DOWN => {
                    menu_move_selection(is_sub, 1);
                    0
                }
                VK_UP => {
                    menu_move_selection(is_sub, -1);
                    0
                }
                VK_HOME => {
                    if is_sub {
                        SUBMENU_STATE.with(|s| {
                            if let Some(m) = s.borrow_mut().as_mut() {
                                m.selected = m.items.iter().position(MenuRow::is_selectable);
                            }
                        });
                    } else {
                        MENU_STATE.with(|s| {
                            if let Some(m) = s.borrow_mut().as_mut() {
                                m.selected = m.items.iter().position(MenuRow::is_selectable);
                            }
                        });
                    }
                    unsafe {
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    0
                }
                VK_END => {
                    if is_sub {
                        SUBMENU_STATE.with(|s| {
                            if let Some(m) = s.borrow_mut().as_mut() {
                                m.selected = m.items.iter().rposition(MenuRow::is_selectable);
                            }
                        });
                    } else {
                        MENU_STATE.with(|s| {
                            if let Some(m) = s.borrow_mut().as_mut() {
                                m.selected = m.items.iter().rposition(MenuRow::is_selectable);
                            }
                        });
                    }
                    unsafe {
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    0
                }
                VK_LEFT if is_sub => {
                    restore_submenu_items_if_needed();
                    let parent_h = MENU_STATE.with(|s| s.borrow().as_ref().map(|m| m.hwnd));
                    if let Some(ph) = parent_h {
                        unsafe {
                            SetFocus(ph);
                        }
                    }
                    0
                }
                VK_RIGHT if !is_sub => {
                    let row = MENU_STATE.with(|s| {
                        s.borrow().as_ref().and_then(|m| {
                            let i = m.selected?;
                            matches!(m.items.get(i)?, MenuRow::Submenu { enabled: true, .. })
                                .then_some(i)
                        })
                    });
                    if let Some(i) = row {
                        restore_submenu_items_if_needed();
                        open_submenu_for_row(i, true);
                    }
                    0
                }
                VK_RETURN | VK_SPACE => {
                    let sel = if is_sub {
                        SUBMENU_STATE.with(|s| {
                            s.borrow()
                                .as_ref()
                                .and_then(|m| m.selected.map(|i| (i, false)))
                        })
                    } else {
                        MENU_STATE.with(|s| {
                            s.borrow().as_ref().and_then(|m| {
                                let i = m.selected?;
                                Some((i, matches!(m.items.get(i)?, MenuRow::Submenu { .. })))
                            })
                        })
                    };
                    if let Some((idx, is_sub_row)) = sel {
                        if is_sub_row && !is_sub {
                            restore_submenu_items_if_needed();
                            open_submenu_for_row(idx, true);
                        } else {
                            invoke_menu_row(is_sub, idx);
                        }
                    }
                    0
                }
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }
        WM_ACTIVATE => {
            let state = (wparam & 0xFFFF) as u16;
            if state == 0 {
                let other = lparam as HWND;
                let main_h = MENU_STATE.with(|s| s.borrow().as_ref().map(|m| m.hwnd));
                let sub_h = SUBMENU_STATE.with(|s| s.borrow().as_ref().map(|m| m.hwnd));
                let stays_inside = !other.is_null()
                    && (main_h == Some(other) || sub_h == Some(other));
                if !stays_inside {
                    close_menus();
                }
            }
            0
        }
        WM_DESTROY => {
            d2d::drop_hwnd_target(hwnd);
            // The menu can be destroyed outside our own close path (external
            // DestroyWindow); drop the stale state so later calls do not use a
            // dead HWND.
            MENU_STATE.with(|s| {
                if s.borrow().as_ref().is_some_and(|m| m.hwnd == hwnd) {
                    *s.borrow_mut() = None;
                }
            });
            SUBMENU_STATE.with(|s| {
                if s.borrow().as_ref().is_some_and(|m| m.hwnd == hwnd) {
                    *s.borrow_mut() = None;
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn is_autocomplete_open() -> bool {
    AC_STATE.with(|s| {
        s.borrow()
            .as_ref()
            .is_some_and(|st| !st.hwnd.is_null() && !st.items.is_empty())
    })
}

pub fn hide_autocomplete() {
    let hwnd = AC_STATE.with(|s| s.borrow_mut().take().map(|st| st.hwnd));
    if let Some(h) = hwnd
        && !h.is_null()
    {
        d2d::drop_hwnd_target(h);
        unsafe {
            ShowWindow(h, SW_HIDE);
            DestroyWindow(h);
        }
    }
}

pub fn update_autocomplete(
    owner: HWND,
    screen_x: i32,
    screen_y: i32,
    width_px: i32,
    dpi: u32,
    items: Vec<(String, String)>,
) {
    if items.is_empty() {
        hide_autocomplete();
        return;
    }
    ensure_popup_classes();

    let pad = scale(6, dpi);
    let row_h = scale(34, dpi);
    let total_h = pad * 2 + (items.len() as i32) * row_h;
    let w = width_px.max(scale(220, dpi));

    let existing = AC_STATE.with(|s| s.borrow().as_ref().map(|st| st.hwnd));
    if let Some(hwnd) = existing
        && !hwnd.is_null()
    {
        AC_STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                st.dpi = dpi;
                st.items = items;
                st.selected = None;
                st.hovered = None;
            }
        });
        unsafe {
            MoveWindow(hwnd, screen_x, screen_y, w, total_h, 1);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            InvalidateRect(hwnd, ptr::null(), 0);
        }
        return;
    }

    let class_w = to_wide(CLASS_AUTOCOMPLETE);
    let empty_w = to_wide("");
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_w.as_ptr(),
            empty_w.as_ptr(),
            WS_POPUP,
            screen_x,
            screen_y,
            w,
            total_h,
            owner,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    apply_dwm_rounded_corners(hwnd);
    AC_STATE.with(|s| {
        *s.borrow_mut() = Some(AutocompleteState {
            hwnd,
            dpi,
            items,
            selected: None,
            hovered: None,
        });
    });
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

pub fn autocomplete_move_selection(delta: isize) -> Option<String> {
    AC_STATE.with(|s| {
        let mut guard = s.borrow_mut();
        let st = guard.as_mut()?;
        if st.items.is_empty() {
            return None;
        }
        let len = st.items.len();
        let next = match st.selected {
            None if delta > 0 => 0,
            None => len - 1,
            Some(i) if delta > 0 => (i + 1) % len,
            Some(i) => (i + len - 1) % len,
        };
        st.selected = Some(next);
        unsafe {
            InvalidateRect(st.hwnd, ptr::null(), 0);
        }
        st.items.get(next).map(|(_, u)| u.clone())
    })
}

pub fn autocomplete_selected_url() -> Option<String> {
    AC_STATE.with(|s| {
        let guard = s.borrow();
        let st = guard.as_ref()?;
        let idx = st.selected?;
        st.items.get(idx).map(|(_, u)| u.clone())
    })
}

unsafe extern "system" fn autocomplete_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            AC_STATE.with(|s| {
                let Some(st) = s.borrow().as_ref().map(|st| {
                    (
                        st.dpi,
                        st.items.clone(),
                        st.selected,
                        st.hovered,
                    )
                }) else {
                    return;
                };
                let (dpi, items, selected, hovered) = st;
                let mut client = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                unsafe {
                    GetClientRect(hwnd, &mut client);
                }
                let w = (client.right - client.left).max(1) as u32;
                let h = (client.bottom - client.top).max(1) as u32;
                let pal = palette();
                let pad = scale(6, dpi);
                let row_h = scale(34, dpi);

                let drawn = d2d::paint_hwnd(hwnd, w, h, |c| {
                    c.fill_rounded_rect(
                        &client,
                        scale(8, dpi) as f32,
                        pal.bg_address,
                        Some((pal.border, 1.0)),
                    );
                    for (idx, (title, url)) in items.iter().enumerate() {
                        let rc = RECT {
                            left: pad,
                            top: pad + (idx as i32) * row_h,
                            right: client.right - pad,
                            bottom: pad + ((idx as i32) + 1) * row_h,
                        };
                        let active = selected == Some(idx) || hovered == Some(idx);
                        if active {
                            c.fill_rounded_rect(
                                &rc,
                                scale(6, dpi) as f32,
                                pal.bg_toolbar_btn_hover,
                                None,
                            );
                        }
                        let ic = if url.starts_with("vela://") {
                            Icon::Home
                        } else {
                            Icon::Globe
                        };
                        let ic_rc = RECT {
                            left: rc.left + scale(8, dpi),
                            top: rc.top,
                            right: rc.left + scale(26, dpi),
                            bottom: rc.bottom,
                        };
                        c.draw_icon(
                            &ic_rc,
                            ic,
                            if active { pal.accent } else { pal.text_muted },
                            scale(14, dpi) as f32,
                        );
                        let avail = (rc.right - rc.left - scale(40, dpi)).max(80);
                        let title_w = (avail * 45) / 100;
                        let title_rc = RECT {
                            left: rc.left + scale(32, dpi),
                            top: rc.top,
                            right: rc.left + scale(32, dpi) + title_w,
                            bottom: rc.bottom,
                        };
                        let url_rc = RECT {
                            left: title_rc.right + scale(8, dpi),
                            top: rc.top,
                            right: rc.right - scale(10, dpi),
                            bottom: rc.bottom,
                        };
                        let display_title = if title.trim().is_empty() {
                            url.as_str()
                        } else {
                            title.as_str()
                        };
                        c.draw_text(
                            display_title,
                            &title_rc,
                            scale(13, dpi) as f32,
                            active,
                            pal.text_primary,
                            TextAlign::Left,
                        );
                        c.draw_text(
                            url,
                            &url_rc,
                            scale(12, dpi) as f32,
                            false,
                            pal.accent,
                            TextAlign::Left,
                        );
                    }
                });
                if drawn {
                    unsafe {
                        ValidateRect(hwnd, ptr::null());
                    }
                } else {
                    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
                    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                    unsafe {
                        let br = CreateSolidBrush(pal.bg_address);
                        FillRect(hdc, &client, br);
                        DeleteObject(br);
                        EndPaint(hwnd, &ps);
                    }
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                TrackMouseEvent(&mut tme);
            }
            let changed = AC_STATE.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return false;
                };
                let pad = scale(6, st.dpi);
                let row_h = scale(34, st.dpi);
                let hit = if y >= pad {
                    let idx = ((y - pad) / row_h) as usize;
                    (idx < st.items.len()).then_some(idx)
                } else {
                    None
                };
                let c = st.hovered != hit;
                st.hovered = hit;
                c
            });
            if changed {
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            AC_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.hovered = None;
                }
            });
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let url = AC_STATE.with(|s| {
                let guard = s.borrow();
                let st = guard.as_ref()?;
                let pad = scale(6, st.dpi);
                let row_h = scale(34, st.dpi);
                if y < pad {
                    return None;
                }
                let idx = ((y - pad) / row_h) as usize;
                st.items.get(idx).map(|(_, u)| u.clone())
            });
            if let Some(target) = url {
                hide_autocomplete();
                tabs::navigate_active_tab(&target);
                crate::window::sync_address_bar(true);
            }
            0
        }
        WM_DESTROY => {
            d2d::drop_hwnd_target(hwnd);
            // Clear stale state when the autocomplete popup is destroyed externally.
            AC_STATE.with(|s| {
                if s.borrow().as_ref().is_some_and(|st| st.hwnd == hwnd) {
                    *s.borrow_mut() = None;
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn close_tab_search() {
    let info = TS_STATE.with(|s| s.borrow_mut().take());
    if let Some(st) = info {
        if !st.hwnd.is_null() {
            d2d::drop_hwnd_target(st.hwnd);
            unsafe {
                DestroyWindow(st.hwnd);
            }
        }
        if st.font != 0 {
            unsafe {
                DeleteObject(st.font as _);
            }
        }
    }
}

pub fn show_tab_search(owner: HWND, dpi: u32) {
    let was_open = TS_STATE.with(|s| s.borrow().is_some());
    close_all_popups();
    if was_open {
        return;
    }
    ensure_popup_classes();

    let w = scale(520, dpi);
    let h = scale(380, dpi);
    let mut win_rc = RECT {
        left: 100,
        top: 100,
        right: 1200,
        bottom: 800,
    };
    if !owner.is_null() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(owner, &mut win_rc);
        }
    }
    let anchor_x = (win_rc.left + win_rc.right - w) / 2;
    let anchor_y = win_rc.top + scale(72, dpi);
    let (px, py) = clamp_popup_pos(anchor_x, anchor_y, w, h, false);

    let class_w = to_wide(CLASS_TAB_SEARCH);
    let empty_w = to_wide("");
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            empty_w.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            px,
            py,
            w,
            h,
            owner,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    apply_dwm_rounded_corners(hwnd);

    let font_face = to_wide("Segoe UI");
    let font = unsafe {
        CreateFontW(
            -scale(14, dpi),
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            font_face.as_ptr(),
        )
    };
    let edit_class = to_wide("EDIT");
    let edit_hwnd = unsafe {
        CreateWindowExW(
            0,
            edit_class.as_ptr(),
            empty_w.as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            scale(36, dpi),
            scale(16, dpi),
            w - scale(52, dpi),
            scale(20, dpi),
            hwnd,
            ID_TAB_SEARCH_EDIT as usize as HMENU,
            hinstance,
            ptr::null(),
        )
    };
    if !edit_hwnd.is_null() {
        unsafe {
            if !font.is_null() {
                SendMessageW(edit_hwnd, WM_SETFONT, font as WPARAM, 1);
            }
            let prev = SetWindowLongPtrW(
                edit_hwnd,
                GWLP_WNDPROC,
                tab_search_edit_proc as *const () as usize as isize,
            );
            let prev_proc: WNDPROC = std::mem::transmute(prev);
            ORIG_TS_EDIT_PROC.with(|c| c.set(prev_proc));
        }
    }

    let items = tabs::search_tabs_and_closed("");
    TS_STATE.with(|s| {
        *s.borrow_mut() = Some(TabSearchState {
            hwnd,
            owner,
            edit_hwnd,
            font: font as isize,
            dpi,
            query: String::new(),
            items,
            selected: 0,
            hovered: None,
            visible_rows: visible_tab_search_rows(hwnd, dpi),
        });
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        if !edit_hwnd.is_null() {
            SetFocus(edit_hwnd);
            SendMessageW(edit_hwnd, EM_SETSEL, 0, -1);
        }
    }
}

fn activate_tab_search_entry(idx: usize) {
    let target = TS_STATE.with(|s| {
        let guard = s.borrow();
        let st = guard.as_ref()?;
        Some((st.owner, st.items.get(idx)?.clone()))
    });
    if let Some((owner, entry)) = target {
        close_tab_search();
        if !owner.is_null() {
            unsafe {
                SetForegroundWindow(owner);
            }
        }
        match entry {
            TabSearchEntry::Open { id, .. } => tabs::switch_to_tab(id),
            TabSearchEntry::Closed { closed_index, .. } => {
                tabs::reopen_closed_tab_at(closed_index);
            }
        }
    }
}

fn read_edit_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe extern "system" fn tab_search_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        let vk = (wparam & 0xFFFF) as u16;
        match vk {
            VK_ESCAPE => {
                close_tab_search();
                return 0;
            }
            VK_DOWN => {
                TS_STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut()
                        && !st.items.is_empty()
                    {
                        let limit = st.items.len().min(st.visible_rows.max(1));
                        st.selected = (st.selected + 1) % limit;
                        unsafe {
                            InvalidateRect(st.hwnd, ptr::null(), 0);
                        }
                    }
                });
                return 0;
            }
            VK_UP => {
                TS_STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut()
                        && !st.items.is_empty()
                    {
                        let limit = st.items.len().min(st.visible_rows.max(1));
                        st.selected = (st.selected + limit - 1) % limit;
                        unsafe {
                            InvalidateRect(st.hwnd, ptr::null(), 0);
                        }
                    }
                });
                return 0;
            }
            VK_RETURN => {
                let (selected_opt, has_items, owner) = TS_STATE.with(|s| {
                    s.borrow()
                        .as_ref()
                        .map(|st| (Some(st.selected), !st.items.is_empty(), st.owner))
                        .unwrap_or((None, false, ptr::null_mut()))
                });
                if has_items {
                    if let Some(i) = selected_opt {
                        activate_tab_search_entry(i);
                    }
                } else {
                    let q = read_edit_text(hwnd).trim().to_string();
                    close_tab_search();
                    if !owner.is_null() {
                        unsafe {
                            SetForegroundWindow(owner);
                        }
                    }
                    if !q.is_empty() {
                        tabs::navigate_active_tab(&q);
                    }
                }
                return 0;
            }
            _ => {}
        }
    } else if msg == WM_CHAR && (wparam & 0xFFFF) as u16 == VK_RETURN {
        return 0;
    }
    let orig = ORIG_TS_EDIT_PROC.with(|c| c.get());
    unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn tab_search_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            let pal = palette();
            unsafe {
                SetTextColor(hdc, pal.text_primary);
                SetBkColor(hdc, pal.bg_chrome);
                CreateSolidBrush(pal.bg_chrome) as LRESULT
            }
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if id == ID_TAB_SEARCH_EDIT && code == EN_CHANGE {
                TS_STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        st.query = read_edit_text(st.edit_hwnd);
                        st.items = tabs::search_tabs_and_closed(&st.query);
                        st.visible_rows = visible_tab_search_rows(st.hwnd, st.dpi);
                        st.selected = 0;
                        st.hovered = None;
                        unsafe {
                            InvalidateRect(st.hwnd, ptr::null(), 0);
                        }
                    }
                });
            }
            0
        }
        WM_SIZE => {
            let w = (lparam & 0xFFFF) as u32;
            let h = ((lparam >> 16) & 0xFFFF) as u32;
            d2d::resize_hwnd_target(hwnd, w, h);
            TS_STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.visible_rows = visible_tab_search_rows(hwnd, st.dpi);
                }
            });
            0
        }
        WM_PAINT => {
            TS_STATE.with(|s| {
                let guard = s.borrow();
                let Some(st) = guard.as_ref() else {
                    return;
                };
                let dpi = st.dpi;
                let mut client = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                unsafe {
                    GetClientRect(hwnd, &mut client);
                }
                let w = (client.right - client.left).max(1) as u32;
                let h = (client.bottom - client.top).max(1) as u32;
                let pal = palette();
                let list_top = scale(52, dpi);
                let row_h = scale(38, dpi);
                let pad = scale(8, dpi);

                let drawn = d2d::paint_hwnd(hwnd, w, h, |c| {
                    c.fill_rounded_rect(
                        &client,
                        scale(10, dpi) as f32,
                        pal.bg_address,
                        Some((pal.border, 1.0)),
                    );
                    let input_box = RECT {
                        left: scale(10, dpi),
                        top: scale(10, dpi),
                        right: client.right - scale(10, dpi),
                        bottom: scale(42, dpi),
                    };
                    c.fill_rounded_rect(
                        &input_box,
                        scale(6, dpi) as f32,
                        pal.bg_chrome,
                        Some((pal.border_active, 1.0)),
                    );
                    let search_ic = RECT {
                        left: input_box.left + scale(6, dpi),
                        top: input_box.top,
                        right: input_box.left + scale(24, dpi),
                        bottom: input_box.bottom,
                    };
                    c.draw_icon(&search_ic, Icon::Search, pal.text_muted, scale(14, dpi) as f32);

                    let div = RECT {
                        left: scale(10, dpi),
                        top: list_top - scale(4, dpi),
                        right: client.right - scale(10, dpi),
                        bottom: list_top - scale(3, dpi),
                    };
                    c.fill_rect(&div, pal.border, 1.0);

                    if st.items.is_empty() {
                        let empty_rc = RECT {
                            left: pad,
                            top: list_top + scale(12, dpi),
                            right: client.right - pad,
                            bottom: list_top + scale(44, dpi),
                        };
                        c.draw_text(
                            "No matching tabs",
                            &empty_rc,
                            scale(13, dpi) as f32,
                            false,
                            pal.text_muted,
                            TextAlign::Center,
                        );
                        return;
                    }

                    let max_rows = ((client.bottom - list_top - pad) / row_h).max(1) as usize;
                    for (idx, entry) in st.items.iter().take(max_rows).enumerate() {
                        let rc = RECT {
                            left: pad,
                            top: list_top + (idx as i32) * row_h,
                            right: client.right - pad,
                            bottom: list_top + ((idx as i32) + 1) * row_h - scale(2, dpi),
                        };
                        let active = st.selected == idx || st.hovered == Some(idx);
                        if active {
                            c.fill_rounded_rect(
                                &rc,
                                scale(6, dpi) as f32,
                                pal.bg_toolbar_btn_hover,
                                None,
                            );
                        }
                        let ic_rc = RECT {
                            left: rc.left + scale(8, dpi),
                            top: rc.top + scale(9, dpi),
                            right: rc.left + scale(24, dpi),
                            bottom: rc.top + scale(25, dpi),
                        };
                        let (title, url, badge, badge_col) = match entry {
                            TabSearchEntry::Open {
                                id,
                                title,
                                url,
                                is_active,
                                pinned,
                                slept,
                                is_ai,
                            } => {
                                let fav = tabs::favicon_bitmap_for_tab(*id);
                                if let Some(bmp) = fav {
                                    c.draw_bgra_bitmap(
                                        &bmp.bgra,
                                        bmp.width,
                                        bmp.height,
                                        &ic_rc,
                                        if *slept { 0.55 } else { 1.0 },
                                    );
                                } else {
                                    let ic = if *is_ai {
                                        Icon::Bot
                                    } else if *slept {
                                        Icon::Moon
                                    } else if *pinned {
                                        Icon::Pin
                                    } else if url.starts_with("vela://") {
                                        Icon::Home
                                    } else {
                                        Icon::Globe
                                    };
                                    c.draw_icon(&ic_rc, ic, pal.accent, scale(14, dpi) as f32);
                                }
                                let b = if *is_ai {
                                    Some(("AI", pal.agent_accent))
                                } else if *is_active {
                                    Some(("Active", pal.accent))
                                } else if *slept {
                                    Some(("Sleeping", pal.text_muted))
                                } else if *pinned {
                                    Some(("Pinned", pal.accent))
                                } else {
                                    None
                                };
                                (title.as_str(), url.as_str(), b.map(|x| x.0), b.map(|x| x.1))
                            }
                            TabSearchEntry::Closed { title, url, .. } => {
                                c.draw_icon(&ic_rc, Icon::History, pal.text_muted, scale(14, dpi) as f32);
                                (title.as_str(), url.as_str(), Some("Closed"), Some(pal.text_muted))
                            }
                        };

                        let mut text_right = rc.right - scale(10, dpi);
                        if let Some(b_txt) = badge {
                            let b_w = scale(58, dpi);
                            let b_rc = RECT {
                                left: rc.right - b_w - scale(8, dpi),
                                top: rc.top + scale(8, dpi),
                                right: rc.right - scale(8, dpi),
                                bottom: rc.bottom - scale(8, dpi),
                            };
                            c.draw_text(
                                b_txt,
                                &b_rc,
                                scale(10, dpi) as f32,
                                true,
                                badge_col.unwrap_or(pal.text_muted),
                                TextAlign::Right,
                            );
                            text_right = b_rc.left - scale(6, dpi);
                        }
                        let title_rc = RECT {
                            left: rc.left + scale(32, dpi),
                            top: rc.top + scale(2, dpi),
                            right: text_right,
                            bottom: rc.top + scale(20, dpi),
                        };
                        let url_rc = RECT {
                            left: rc.left + scale(32, dpi),
                            top: rc.top + scale(18, dpi),
                            right: text_right,
                            bottom: rc.bottom - scale(2, dpi),
                        };
                        c.draw_text(
                            if title.trim().is_empty() { url } else { title },
                            &title_rc,
                            scale(13, dpi) as f32,
                            active,
                            pal.text_primary,
                            TextAlign::Left,
                        );
                        c.draw_text(
                            url,
                            &url_rc,
                            scale(11, dpi) as f32,
                            false,
                            pal.text_muted,
                            TextAlign::Left,
                        );
                    }
                });
                if drawn {
                    unsafe {
                        ValidateRect(hwnd, ptr::null());
                    }
                } else {
                    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
                    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                    unsafe {
                        let br = CreateSolidBrush(pal.bg_address);
                        FillRect(hdc, &client, br);
                        DeleteObject(br);
                        EndPaint(hwnd, &ps);
                    }
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let changed = TS_STATE.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return false;
                };
                let list_top = scale(52, st.dpi);
                let row_h = scale(38, st.dpi);
                let limit = st.items.len().min(st.visible_rows.max(1));
                let hit = if y >= list_top {
                    let idx = ((y - list_top) / row_h) as usize;
                    (idx < limit).then_some(idx)
                } else {
                    None
                };
                let c = st.hovered != hit;
                st.hovered = hit;
                c
            });
            if changed {
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hit = TS_STATE.with(|s| {
                let guard = s.borrow();
                let st = guard.as_ref()?;
                let list_top = scale(52, st.dpi);
                let row_h = scale(38, st.dpi);
                if y < list_top {
                    return None;
                }
                let idx = ((y - list_top) / row_h) as usize;
                let limit = st.items.len().min(st.visible_rows.max(1));
                (idx < limit).then_some(idx)
            });
            if let Some(idx) = hit {
                activate_tab_search_entry(idx);
            }
            0
        }
        WM_ACTIVATE => {
            let state = (wparam & 0xFFFF) as u16;
            if state == 0 {
                let other = lparam as HWND;
                let edit_h = TS_STATE.with(|s| s.borrow().as_ref().map(|st| st.edit_hwnd));
                if other.is_null() || edit_h != Some(other) {
                    close_tab_search();
                }
            }
            0
        }
        WM_DESTROY => {
            d2d::drop_hwnd_target(hwnd);
            // Clear stale state when the tab-search popup is destroyed externally.
            TS_STATE.with(|s| {
                if s.borrow().as_ref().is_some_and(|st| st.hwnd == hwnd) {
                    *s.borrow_mut() = None;
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
