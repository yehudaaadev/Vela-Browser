// HWND is an opaque Win32 handle. The public fns below wrap Win32 calls and null-check
// their handles internally; marking them `unsafe` would leak the platform detail to
// every call site in this single-crate app.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::{
    cell::{Cell, RefCell},
    ptr,
};

use cef::Rect;
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, ClientToScreen,
        CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
        DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
        FF_DONTCARE, FW_NORMAL, FillRect, FrameRect, GetMonitorInfoW, GetStockObject, HBRUSH, HDC,
        InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, NULL_BRUSH,
        OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, RoundRect, SelectObject, SetBkColor, SetBkMode,
        SetTextColor, TRANSPARENT,
    },
    System::{
        DataExchange::{
            COPYDATASTRUCT, CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
            SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
    UI::{
        Controls::{
            BST_CHECKED, BST_UNCHECKED, DRAWITEMSTRUCT,
            Dialogs::{
                GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
                OPENFILENAMEW,
            },
            EM_SETSEL, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED, TTF_IDISHWND, TTF_SUBCLASS,
            TTM_ADDTOOLW, TTTOOLINFOW, TTS_ALWAYSTIP, TTS_NOPREFIX,
        },
        Input::KeyboardAndMouse::{
            EnableWindow, GetFocus, GetKeyState, SetFocus, VK_0, VK_1, VK_9, VK_A, VK_ADD, VK_B,
            VK_CONTROL, VK_D, VK_DOWN, VK_E, VK_ESCAPE, VK_F, VK_F5, VK_F6, VK_F11, VK_K, VK_L,
            VK_LBUTTON, VK_M, VK_N, VK_OEM_2, VK_OEM_MINUS, VK_OEM_PLUS, VK_P, VK_RETURN, VK_S,
            VK_SHIFT, VK_SUBTRACT, VK_T, VK_TAB, VK_UP, VK_W,
        },
        WindowsAndMessaging::{
            BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_OWNERDRAW,
            BS_PUSHBUTTON, CW_USEDEFAULT, CallWindowProcW, CreateWindowExW, DefWindowProcW,
            DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, GWLP_WNDPROC, GetClientRect,
            GetDlgCtrlID, GetMessageW, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW,
            GetWindowTextW, HMENU, IDC_ARROW, IDCANCEL, IDOK, IDYES, IsDialogMessageW, IsIconic,
            IsZoomed, KillTimer, LB_ADDSTRING, LB_DELETESTRING, LB_GETCOUNT, LB_GETCURSEL,
            LB_GETTEXT, LB_GETTEXTLEN, LBS_NOTIFY, LoadCursorW, MB_DEFBUTTON2, MB_ICONINFORMATION,
            MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MSG, MessageBoxW,
            MoveWindow, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_MAXIMIZE,
            SW_RESTORE, SW_SHOW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
            SetWindowTextW, ShowWindow, TranslateMessage, WM_CHAR, WM_CLOSE, WM_COMMAND,
            WM_COPYDATA, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED,
            WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_NCCALCSIZE, WM_NCHITTEST,
            WM_PAINT, WM_RBUTTONUP, WM_SETFOCUS, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER,
            WNDCLASSEXW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
            WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU,
            WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
};

use oxyn_agent::ConfirmDecision;

use crate::{
    cef_app,
    tabs::{self, TabId, TabSleepState, TabStripWidgets},
};

const TAB_BAR_HEIGHT: i32 = crate::tokens::TAB_BAR_HEIGHT_96;
const NAV_BAR_HEIGHT: i32 = crate::tokens::NAV_BAR_HEIGHT_96;
pub const CHROME_HEIGHT: i32 = TAB_BAR_HEIGHT + NAV_BAR_HEIGHT;

const ID_BTN_BACK: u16 = 1001;
const ID_BTN_FORWARD: u16 = 1002;
const ID_BTN_RELOAD: u16 = 1003;
const ID_ADDR_BAR: u16 = 1004;
const ID_BTN_NEW_TAB: u16 = 1005;
const ID_BTN_PIN: u16 = 1006;
const ID_BTN_SHIELD: u16 = 1007;
const ID_BTN_SHARE_AI: u16 = 1008;
const ID_BTN_AGENT: u16 = 1009;
const ID_BTN_COPY_TOKEN: u16 = 1010;
const ID_BTN_AUDIT: u16 = 1011;
const ID_BTN_SANDBOX: u16 = 1012;
const ID_BTN_SETTINGS: u16 = 1013;
const ID_BTN_SECURITY: u16 = 1014;
const ID_BTN_MENU: u16 = 1015;
const ID_BTN_RAIL_TOGGLE: u16 = 1016;

const ID_MENU_NEWTAB: u16 = 1101;
const ID_MENU_BOOKMARKS: u16 = 1102;
const ID_MENU_HISTORY: u16 = 1103;
const ID_MENU_DOWNLOADS: u16 = 1104;
const ID_MENU_ABOUT: u16 = 1105;
const ID_MENU_BOOKMARK_PAGE: u16 = 1106;
const ID_MENU_PRIVATE: u16 = 1107;
const ID_MENU_CRASH_DIR: u16 = 1108;
const ID_MENU_AGENT_PAUSE: u16 = 1109;
const ID_MENU_AGENT_STOP: u16 = 1110;

const ID_FIND_EDIT: u16 = 1201;
const ID_FIND_PREV: u16 = 1202;
const ID_FIND_NEXT: u16 = 1203;
const ID_FIND_CLOSE: u16 = 1204;

const ID_STALE_ABOUT: u16 = 1210;
const ID_STALE_DISMISS: u16 = 1211;
const ID_RECOVER_RESTORE: u16 = 1212;
const ID_RECOVER_DISMISS: u16 = 1213;
const ID_UPDATE_OPEN: u16 = 1214;
const ID_UPDATE_DISMISS: u16 = 1215;
const ID_WIN_MIN: u16 = 1220;
const ID_WIN_MAX: u16 = 1221;
const ID_WIN_CLOSE: u16 = 1222;
const STALE_BANNER_HEIGHT: i32 = crate::tokens::STALE_BANNER_HEIGHT_96;

thread_local! {
    static FIND_BAR_OPEN: Cell<bool> = const { Cell::new(false) };
    static FIND_BAR_HWND: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static FIND_PREV_HWND: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static FIND_NEXT_HWND: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static FIND_CLOSE_HWND: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static STALE_BANNER_DISMISSED: Cell<bool> = const { Cell::new(false) };
    static STALE_BANNER_LABEL: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static STALE_BANNER_ABOUT: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static STALE_BANNER_DISMISS: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static RECOVER_RESTORE_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static RECOVER_DISMISS_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static RECOVER_BANNER_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static UPDATE_OPEN_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static UPDATE_DISMISS_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static UPDATE_BANNER_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static WIN_MIN_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static WIN_MAX_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static WIN_CLOSE_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static WIN_MAX_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static RAIL_TOGGLE_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static RAIL_SETTINGS_BTN: Cell<HWND> = const { Cell::new(ptr::null_mut()) };
    static WINDOW_FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    static CONTENT_FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    static SAVED_MAXIMIZED: Cell<bool> = const { Cell::new(false) };
    static SAVED_WINDOW_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 1280, bottom: 820 }) };
    static ADDR_PILL_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static VIEWPORT_FRAME_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static RAIL_COLLAPSED: Cell<bool> = const { Cell::new(false) };
    static WINDOW_DPI: Cell<u32> = const { Cell::new(96) };
    static SUPPRESS_ADDR_EN_CHANGE: Cell<bool> = const { Cell::new(false) };
    static TAB_SCROLL_OFFSET: Cell<i32> = const { Cell::new(0) };
    static TAB_SCROLL_MAX: Cell<i32> = const { Cell::new(0) };
    static ORIG_TAB_BTN_PROC: Cell<isize> = const { Cell::new(0) };
    static DOWNLOAD_TOAST_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static DRAG_TAB_ID: Cell<Option<TabId>> = const { Cell::new(None) };
    static DRAG_LAST_Y: Cell<i32> = const { Cell::new(0) };
}

fn current_dpi() -> u32 {
    WINDOW_DPI.with(|c| c.get())
}

fn dpi(px_at_96: i32) -> i32 {
    crate::tokens::scale_dpi(px_at_96, current_dpi())
}

#[allow(dead_code)]
fn tab_bar_h() -> i32 {
    dpi(TAB_BAR_HEIGHT)
}

#[allow(dead_code)]
fn nav_bar_h() -> i32 {
    dpi(NAV_BAR_HEIGHT)
}

fn rail_w() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) || is_onboarding_mode() {
        0
    } else if RAIL_COLLAPSED.with(|c| c.get()) {
        dpi(crate::tokens::RAIL_COLLAPSED_WIDTH_96)
    } else {
        dpi(crate::tokens::RAIL_EXPANDED_WIDTH_96)
    }
}

pub fn is_onboarding_mode() -> bool {
    tabs::with_state(|s| {
        if s.config.first_run_completed || s.config.private_window || s.config.safe_mode {
            return false;
        }
        s.manager
            .active_tab()
            .and_then(|id| s.manager.get(id))
            .map(|t| t.url.trim().to_ascii_lowercase().starts_with("vela://welcome"))
            .unwrap_or_else(|| s.config.start_urls.is_empty())
    })
}

pub fn relayout() {
    layout_chrome_and_browser();
}

fn viewport_bezel() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        0
    } else {
        dpi(crate::tokens::VIEWPORT_BEZEL_96)
    }
}

fn drag_strip_h() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        0
    } else {
        dpi(34)
    }
}

fn rail_tabs_top_y() -> i32 {
    if RAIL_COLLAPSED.with(|c| c.get()) {
        dpi(120)
    } else {
        dpi(114)
    }
}

pub fn toggle_rail_collapsed() {
    RAIL_COLLAPSED.with(|c| c.set(!c.get()));
    layout_chrome_and_browser();
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if !main_hwnd.is_null() {
        unsafe {
            InvalidateRect(main_hwnd, ptr::null(), 1);
        }
    }
}

fn chrome_h() -> i32 {
    viewport_bezel()
}

fn recovery_banner_h() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        return 0;
    }
    if tabs::pending_restore_info().is_some() {
        dpi(STALE_BANNER_HEIGHT)
    } else {
        0
    }
}

fn update_banner_h() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        return 0;
    }
    if tabs::pending_update_notification().is_some() {
        dpi(STALE_BANNER_HEIGHT)
    } else {
        0
    }
}

fn stale_banner_h() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        return 0;
    }
    if !STALE_BANNER_DISMISSED.with(|c| c.get()) && crate::scheme::chromium_stale_warning().is_some() {
        dpi(STALE_BANNER_HEIGHT)
    } else {
        0
    }
}

fn find_bar_h() -> i32 {
    if CONTENT_FULLSCREEN.with(|c| c.get()) {
        return 0;
    }
    if FIND_BAR_OPEN.with(|c| c.get()) {
        dpi(32)
    } else {
        0
    }
}

pub fn sync_update_banner() {
    let locale = tabs::with_state(|s| s.config.locale.clone());
    let u_open = UPDATE_OPEN_BTN.with(|c| c.get());
    let u_dismiss = UPDATE_DISMISS_BTN.with(|c| c.get());
    let open_lbl = if locale == "id" { "Unduh" } else { "Download" };
    let dismiss_lbl = if locale == "id" { "Tutup" } else { "Dismiss" };
    unsafe {
        if !u_open.is_null() {
            let w = to_wide(open_lbl);
            SetWindowTextW(u_open, w.as_ptr());
        }
        if !u_dismiss.is_null() {
            let w = to_wide(dismiss_lbl);
            SetWindowTextW(u_dismiss, w.as_ptr());
        }
    }
    layout_chrome_and_browser();
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if !main_hwnd.is_null() {
        unsafe {
            InvalidateRect(main_hwnd, ptr::null(), 1);
        }
    }
}

pub fn sync_recovery_banner() {
    let locale = tabs::with_state(|s| s.config.locale.clone());
    let tr = crate::i18n::strings_for_code(&locale);
    let r_restore = RECOVER_RESTORE_BTN.with(|c| c.get());
    let r_dismiss = RECOVER_DISMISS_BTN.with(|c| c.get());
    unsafe {
        if !r_restore.is_null() {
            let w = to_wide(tr.recover_restore_btn);
            SetWindowTextW(r_restore, w.as_ptr());
        }
        if !r_dismiss.is_null() {
            let w = to_wide(tr.recover_dismiss_btn);
            SetWindowTextW(r_dismiss, w.as_ptr());
        }
    }
    layout_chrome_and_browser();
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if !main_hwnd.is_null() {
        unsafe {
            InvalidateRect(main_hwnd, ptr::null(), 0);
        }
    }
}

pub fn invalidate_tab_button(tab_id: TabId) {
    let hwnd = tabs::with_state(|s| {
        s.tab_widgets
            .iter()
            .find(|w| w.id == tab_id)
            .map(|w| w.select_btn)
    });
    if let Some(h) = hwnd
        && !h.is_null()
    {
        unsafe {
            InvalidateRect(h, ptr::null(), 0);
        }
    }
}

pub fn prompt_save_pdf_path(parent: HWND, suggested_title: &str) -> Option<std::path::PathBuf> {
    let base = tabs::sanitize_display_name(suggested_title);
    let stem = base.trim().trim_matches('.');
    let initial = if stem.is_empty() {
        "page.pdf".to_string()
    } else if stem.to_ascii_lowercase().ends_with(".pdf") {
        stem.to_string()
    } else {
        format!("{stem}.pdf")
    };
    let mut file_buf = vec![0u16; 1024];
    let init_w: Vec<u16> = initial.encode_utf16().collect();
    let copy_len = init_w.len().min(file_buf.len() - 1);
    file_buf[..copy_len].copy_from_slice(&init_w[..copy_len]);

    let filter: Vec<u16> = "PDF Document (*.pdf)\0*.pdf\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let def_ext = to_wide("pdf");
    let title = to_wide("Save as PDF");

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = parent;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    let path_str = String::from_utf16_lossy(&file_buf[..end]);
    if path_str.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(path_str))
    }
}

const ID_TAB_SELECT_BASE: u16 = 2000;
const ID_TAB_CLOSE_BASE: u16 = 3000;
const TAB_ID_STRIDE: u16 = 1000;

const TIMER_SLEEP_CHECK: usize = 1;
const SLEEP_CHECK_INTERVAL_MS: u32 = 5000;
const TIMER_CLIPBOARD_CLEAR: usize = 2;
const CLIPBOARD_CLEAR_MS: u32 = 30_000;
const TIMER_UPDATE_CHECK: usize = 3;
const UPDATE_CHECK_DELAY_MS: u32 = 5_000;
const CF_UNICODETEXT: u32 = 13;

thread_local! {
    static ORIG_EDIT_WNDPROC: Cell<Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>> = const { Cell::new(None) };
    static PENDING_CLIPBOARD_TOKEN: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn apply_app_window_icon(hwnd: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, LoadImageW, WM_SETICON,
    };
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("oxyn.ico"));
    }
    candidates.push(std::path::PathBuf::from("assets/branding/oxyn.ico"));
    for path in candidates {
        if path.is_file() {
            let w = to_wide(&path.to_string_lossy());
            let hicon = unsafe {
                LoadImageW(
                    ptr::null_mut(),
                    w.as_ptr(),
                    IMAGE_ICON,
                    0,
                    0,
                    LR_LOADFROMFILE | LR_DEFAULTSIZE,
                )
            };
            if !hicon.is_null() {
                unsafe {
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, hicon as LPARAM);
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, hicon as LPARAM);
                }
                break;
            }
        }
    }
}

pub fn create_main_window() {
    let class_name = to_wide("VelaMainWindow");
    let window_title = to_wide("Vela");
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: windows_sys::Win32::UI::WindowsAndMessaging::CS_HREDRAW
            | windows_sys::Win32::UI::WindowsAndMessaging::CS_VREDRAW,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: ptr::null_mut(),
    };

    unsafe {
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            820,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        let is_dark = tabs::with_state_mut(|s| {
            s.main_hwnd = hwnd;
            s.config.theme.is_dark()
        });
        let win_dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd);
        if win_dpi >= 96 {
            WINDOW_DPI.with(|c| c.set(win_dpi));
        }
        apply_app_window_icon(hwnd);
        crate::theme::apply_window_titlebar_theme(hwnd, is_dark);
        let margins = windows_sys::Win32::UI::Controls::MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 1,
            cyBottomHeight: 0,
        };
        let _ = windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd, &margins);
        let round: u32 = 2;
        let _ = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            33,
            (&round as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_FRAMECHANGED,
        );
        ShowWindow(hwnd, SW_SHOW);
    }

    layout_chrome_and_browser();
    sync_chrome_ui();
}

pub fn destroy_main_window(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}

pub fn destroy_child_window(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}

const ID_CONFIRM_ALLOW_ONCE: u16 = 2001;
const ID_CONFIRM_ALWAYS_ALLOW: u16 = 2002;
const ID_CONFIRM_DENY: u16 = 2003;

thread_local! {
    static CONFIRM_DIALOG_REGISTERED: Cell<bool> = const { Cell::new(false) };
    static CONFIRM_DIALOG_RESULT: Cell<Option<ConfirmDecision>> = const { Cell::new(None) };
}

/// Native Win32 modal confirmation dialog offering Allow once, Always allow this domain, and Deny.
/// Default button (Enter / Escape / Close) is always Deny, never Always allow.
pub fn show_confirm_dialog(title: &str, prompt: &str, domain: &str) -> ConfirmDecision {
    let owner = tabs::with_state(|s| s.main_hwnd);
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide("OxynConfirmDialogClass");

    CONFIRM_DIALOG_REGISTERED.with(|reg| {
        if !reg.get() {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(confirm_dialog_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
                hbrBackground: (COLOR_BTNFACE + 1) as HBRUSH,
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            unsafe {
                RegisterClassExW(&wc);
            }
            reg.set(true);
        }
    });

    let dlg_w = 500;
    let dlg_h = 220;
    let (x, y) = unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if !owner.is_null() && GetWindowRect(owner, &mut rect) != 0 {
            let cx = rect.left + (rect.right - rect.left - dlg_w) / 2;
            let cy = rect.top + (rect.bottom - rect.top - dlg_h) / 2;
            (cx.max(0), cy.max(0))
        } else {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            (((sw - dlg_w) / 2).max(0), ((sh - dlg_h) / 2).max(0))
        }
    };

    CONFIRM_DIALOG_RESULT.with(|r| r.set(None));

    let title_w = to_wide(title);
    let dlg = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
            class_name.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            dlg_w,
            dlg_h,
            owner,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if dlg.is_null() {
        return ConfirmDecision::Deny;
    }
    crate::theme::apply_window_titlebar_theme(dlg, current_palette().is_dark);

    let font = unsafe {
        CreateFontW(
            crate::theme::scaled_font_height(-14),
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
            to_wide("Segoe UI").as_ptr(),
        )
    };

    let static_class = to_wide("STATIC");
    let button_class = to_wide("BUTTON");
    let prompt_w = to_wide(prompt);
    let lbl_allow_once = to_wide("Allow once");
    let lbl_always = if domain.is_empty() {
        to_wide("Always allow this domain")
    } else {
        to_wide(&format!("Always allow {domain}"))
    };
    let lbl_deny = to_wide("Deny");

    let mut client = RECT {
        left: 0,
        top: 0,
        right: dlg_w,
        bottom: dlg_h,
    };
    unsafe {
        GetClientRect(dlg, &mut client);
    }
    let cw = client.right - client.left;
    let ch = client.bottom - client.top;
    let btn_y = ch - 44;

    let label_hwnd = unsafe {
        CreateWindowExW(
            0,
            static_class.as_ptr(),
            prompt_w.as_ptr(),
            WS_CHILD | WS_VISIBLE,
            16,
            16,
            cw - 32,
            btn_y - 28,
            dlg,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    let btn_once = unsafe {
        CreateWindowExW(
            0,
            button_class.as_ptr(),
            lbl_allow_once.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            16,
            btn_y,
            104,
            30,
            dlg,
            ID_CONFIRM_ALLOW_ONCE as usize as HMENU,
            hinstance,
            ptr::null(),
        )
    };
    let btn_always = unsafe {
        CreateWindowExW(
            0,
            button_class.as_ptr(),
            lbl_always.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            128,
            btn_y,
            cw - 246,
            30,
            dlg,
            ID_CONFIRM_ALWAYS_ALLOW as usize as HMENU,
            hinstance,
            ptr::null(),
        )
    };
    let btn_deny = unsafe {
        CreateWindowExW(
            0,
            button_class.as_ptr(),
            lbl_deny.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            cw - 110,
            btn_y,
            94,
            30,
            dlg,
            ID_CONFIRM_DENY as usize as HMENU,
            hinstance,
            ptr::null(),
        )
    };

    unsafe {
        for hwnd in [label_hwnd, btn_once, btn_always, btn_deny] {
            if !hwnd.is_null() && !font.is_null() {
                SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
            }
        }
        if domain.is_empty() && !btn_always.is_null() {
            EnableWindow(btn_always, 0);
        }
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        SetForegroundWindow(dlg);
        SetFocus(btn_deny);

        let mut msg: MSG = std::mem::zeroed();
        while CONFIRM_DIALOG_RESULT.with(|r| r.get().is_none()) {
            let gm = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if gm <= 0 {
                CONFIRM_DIALOG_RESULT.with(|r| r.set(Some(ConfirmDecision::Deny)));
                break;
            }
            if IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !owner.is_null() {
            EnableWindow(owner, 1);
        }
        DestroyWindow(dlg);
        if !font.is_null() {
            DeleteObject(font);
        }
        if !owner.is_null() {
            SetForegroundWindow(owner);
        }
    }

    CONFIRM_DIALOG_RESULT
        .with(|r| r.take())
        .unwrap_or(ConfirmDecision::Deny)
}

unsafe extern "system" fn confirm_dialog_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let notify = ((wparam >> 16) & 0xFFFF) as u32;
            if notify != BN_CLICKED {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            let decision = match id {
                ID_CONFIRM_ALLOW_ONCE => Some(ConfirmDecision::AllowOnce),
                ID_CONFIRM_ALWAYS_ALLOW => Some(ConfirmDecision::AlwaysAllowDomain),
                ID_CONFIRM_DENY => Some(ConfirmDecision::Deny),
                x if x as i32 == IDOK || x as i32 == IDCANCEL => Some(ConfirmDecision::Deny),
                _ => None,
            };
            if let Some(d) = decision {
                CONFIRM_DIALOG_RESULT.with(|r| r.set(Some(d)));
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            CONFIRM_DIALOG_RESULT.with(|r| r.set(Some(ConfirmDecision::Deny)));
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn show_download_confirm_dialog(file_name: &str, size_label: &str, domain: &str) -> bool {
    let owner = tabs::with_state(|s| s.main_hwnd);
    let title_w = to_wide("Vela Agent Download Confirmation");
    let body = format!(
        "An AI-controlled tab requested a file download.\n\n\
         File: {file_name}\n\
         Size: {size_label}\n\
         Source domain: {domain}\n\n\
         Allow this download? (Default: No)"
    );
    let body_w = to_wide(&body);
    let res = unsafe {
        MessageBoxW(
            owner,
            body_w.as_ptr(),
            title_w.as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST,
        )
    };
    res == IDYES
}

pub fn show_info_dialog(title: &str, body: &str) {
    let owner = tabs::with_state(|s| s.main_hwnd);
    let title_w = to_wide(title);
    let body_w = to_wide(body);
    unsafe {
        MessageBoxW(
            owner,
            body_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

pub fn copy_text_to_clipboard(text: &str) {
    let owner = tabs::with_state(|s| s.main_hwnd);
    let wide = to_wide(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(owner) == 0 {
            return;
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !hmem.is_null() {
            let locked = GlobalLock(hmem);
            if !locked.is_null() {
                ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), locked.cast::<u8>(), bytes);
                GlobalUnlock(hmem);
                if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                    // Ownership was not transferred: free the block or it leaks.
                    let _ = GlobalFree(hmem);
                }
            } else {
                let _ = GlobalFree(hmem);
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn copy_token_to_clipboard_with_auto_clear(token: &str) {
    copy_text_to_clipboard(token);
    PENDING_CLIPBOARD_TOKEN.with(|slot| {
        *slot.borrow_mut() = Some(token.to_string());
    });
    let owner = tabs::with_state(|s| s.main_hwnd);
    if !owner.is_null() {
        unsafe {
            SetTimer(owner, TIMER_CLIPBOARD_CLEAR, CLIPBOARD_CLEAR_MS, None);
        }
    }
}

pub fn clear_clipboard_if_token() {
    let owner = tabs::with_state(|s| s.main_hwnd);
    if !owner.is_null() {
        unsafe {
            KillTimer(owner, TIMER_CLIPBOARD_CLEAR);
        }
    }
    let expected = PENDING_CLIPBOARD_TOKEN.with(|slot| slot.borrow_mut().take());
    let Some(expected_token) = expected else {
        return;
    };
    unsafe {
        if OpenClipboard(owner) == 0 {
            // Clipboard is busy: keep the pending token so the next timer tick
            // (or shutdown) can still wipe it.
            PENDING_CLIPBOARD_TOKEN.with(|slot| *slot.borrow_mut() = Some(expected_token));
            return;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let matches = if !handle.is_null() {
            let locked = GlobalLock(handle);
            if !locked.is_null() {
                let mut len = 0usize;
                let ptr_u16 = locked.cast::<u16>();
                // Bound check first: the string is NUL-terminated but the bound
                // must be tested before dereferencing.
                while len < 4096 && *ptr_u16.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr_u16, len);
                let current = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                current == expected_token
            } else {
                false
            }
        } else {
            false
        };
        if matches {
            let _ = EmptyClipboard();
        }
        let _ = CloseClipboard();
    }
}

pub fn browser_bounds(main_hwnd: HWND) -> Rect {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 820,
    };
    if !main_hwnd.is_null() {
        unsafe {
            GetClientRect(main_hwnd, &mut rc);
        }
    }
    let rw = rail_w();
    let bezel = viewport_bezel();
    let left = rw + bezel;
    // The viewport starts below every visible chrome band (banners, find bar),
    // otherwise the browser child window covers them.
    let top = drag_strip_h()
        + recovery_banner_h()
        + update_banner_h()
        + stale_banner_h()
        + find_bar_h();
    let right = ((rc.right - rc.left) - bezel).max(left + 1);
    let bottom = ((rc.bottom - rc.top) - bezel).max(top + 1);
    Rect {
        x: left,
        y: top,
        width: (right - left).max(1),
        height: (bottom - top).max(1),
    }
}

pub fn set_child_visible(child_hwnd: HWND, visible: bool) {
    if child_hwnd.is_null() {
        return;
    }
    unsafe {
        ShowWindow(child_hwnd, if visible { SW_SHOW } else { SW_HIDE });
    }
}

pub fn resize_and_show_child(main_hwnd: HWND, child_hwnd: HWND) {
    if main_hwnd.is_null() || child_hwnd.is_null() {
        return;
    }
    let bounds = browser_bounds(main_hwnd);
    VIEWPORT_FRAME_RECT.with(|c| {
        c.set(RECT {
            left: (bounds.x - 1).max(0),
            top: (bounds.y - 1).max(0),
            right: bounds.x + bounds.width + 1,
            bottom: bounds.y + bounds.height + 1,
        });
    });
    unsafe {
        MoveWindow(child_hwnd, bounds.x, bounds.y, bounds.width, bounds.height, 1);
        ShowWindow(child_hwnd, SW_SHOW);
        InvalidateRect(main_hwnd, ptr::null(), 0);
    }
}

pub fn sync_chrome_ui() {
    sync_tab_bar();
    // Background title/update events must never clobber text the user is
    // actively typing: only refresh the bar when it does not have focus.
    // Explicit navigation paths keep calling `sync_address_bar(true)`.
    sync_address_bar(false);
    sync_nav_buttons();
}

pub fn sync_address_bar(force: bool) {
    let (addr_hwnd, main_hwnd, url, title) = tabs::with_state(|s| {
        let active = s.manager.active_tab().and_then(|id| s.manager.get(id));
        let url = active.map(|t| t.url.clone()).unwrap_or_default();
        let title = active.map(|t| t.title.clone()).unwrap_or_default();
        (s.toolbar.address, s.main_hwnd, url, title)
    });

    if !addr_hwnd.is_null() && (force || unsafe { GetFocus() != addr_hwnd }) {
        let focused = unsafe { GetFocus() == addr_hwnd };
        let display_url = if focused {
            crate::config::display_url_for_address_bar(&url).to_string()
        } else {
            crate::config::compact_url_for_unfocused_bar(&url)
        };
        let wide = to_wide(&display_url);
        SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(true));
        unsafe {
            SetWindowTextW(addr_hwnd, wide.as_ptr());
        }
        SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(false));
    }

    if !main_hwnd.is_null() {
        let win_title = format_window_title(
            &title,
            tabs::is_private_window(),
            tabs::is_sandbox_active(),
        );
        let wide = to_wide(&win_title);
        unsafe {
            SetWindowTextW(main_hwnd, wide.as_ptr());
        }
    }
}

fn format_window_title(title: &str, private_window: bool, sandbox_active: bool) -> String {
    let sandbox_tag = if sandbox_active {
        ""
    } else {
        " [UNSANDBOXED]"
    };
    let private_tag = if private_window {
        " [Private]"
    } else {
        ""
    };
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed == "Vela" {
        format!("Vela{private_tag}{sandbox_tag}")
    } else if trimmed.ends_with(" - Vela") || trimmed.ends_with(" Vela") {
        format!("{trimmed}{private_tag}{sandbox_tag}")
    } else {
        format!("{trimmed} - Vela{private_tag}{sandbox_tag}")
    }
}

pub fn sync_nav_buttons() {
    let (
        back_hwnd,
        fwd_hwnd,
        reload_hwnd,
        sec_hwnd,
        shield_hwnd,
        agent_hwnd,
        menu_hwnd,
        can_back,
        can_fwd,
        is_loading,
        blocked_count,
        active_url,
    ) = tabs::with_state(|s| {
        let active_id = s.manager.active_tab();
        let (b, f, l) = active_id
            .and_then(|id| s.runtime.get(&id))
            .map(|r| (r.can_go_back, r.can_go_forward, r.is_loading))
            .unwrap_or((false, false, false));
        let (blocked, url) = active_id
            .and_then(|id| s.manager.get(id))
            .map(|t| (t.blocked_count, t.url.clone()))
            .unwrap_or((0, String::new()));
        (
            s.toolbar.back,
            s.toolbar.forward,
            s.toolbar.reload,
            s.toolbar.security,
            s.toolbar.shield,
            s.toolbar.agent,
            s.toolbar.menu,
            b,
            f,
            l,
            blocked,
            url,
        )
    });

    let shield_label = format_shield_label(&active_url, blocked_count);
    let sec_label = format_security_label(&active_url);
    let agent_on = tabs::is_agent_running();

    unsafe {
        if !back_hwnd.is_null() {
            EnableWindow(back_hwnd, i32::from(can_back));
            InvalidateRect(back_hwnd, ptr::null(), 0);
        }
        if !fwd_hwnd.is_null() {
            EnableWindow(fwd_hwnd, i32::from(can_fwd));
            InvalidateRect(fwd_hwnd, ptr::null(), 0);
        }
        if !reload_hwnd.is_null() {
            let label = to_wide(if is_loading { "X" } else { "R" });
            SetWindowTextW(reload_hwnd, label.as_ptr());
            InvalidateRect(reload_hwnd, ptr::null(), 0);
        }
        if !sec_hwnd.is_null() {
            let label = to_wide(sec_label);
            SetWindowTextW(sec_hwnd, label.as_ptr());
            InvalidateRect(sec_hwnd, ptr::null(), 0);
        }
        if !shield_hwnd.is_null() {
            let label = to_wide(&shield_label);
            SetWindowTextW(shield_hwnd, label.as_ptr());
            InvalidateRect(shield_hwnd, ptr::null(), 0);
        }
        if !agent_hwnd.is_null() {
            let private = tabs::is_private_window();
            let label = to_wide(if private {
                "Private"
            } else if agent_on {
                "Kill AI"
            } else {
                "AI:OFF"
            });
            SetWindowTextW(agent_hwnd, label.as_ptr());
            EnableWindow(agent_hwnd, i32::from(!private));
            InvalidateRect(agent_hwnd, ptr::null(), 0);
        }
        if !menu_hwnd.is_null() {
            InvalidateRect(menu_hwnd, ptr::null(), 0);
        }
    }
}

fn format_security_label(url: &str) -> &'static str {
    let lower = url.trim().to_ascii_lowercase();
    if lower.starts_with("https://") {
        "HTTPS"
    } else if lower.starts_with("vela://") || lower.starts_with("about:") || lower.is_empty() {
        "Vela"
    } else if lower.starts_with("http://") {
        "HTTP"
    } else {
        "Local"
    }
}

fn format_shield_label(active_url: &str, blocked_count: u32) -> String {
    let Some(engine_lock) = cef_app::adblock_engine() else {
        return "Blk: OFF".to_string();
    };
    let Ok(engine) = engine_lock.read() else {
        return format!("Blk: {blocked_count}");
    };
    if !engine.is_enabled() {
        return "Blk: OFF".to_string();
    }
    if let Some(host) = oxyn_adblock::extract_host(active_url)
        && engine.is_allowlisted(&host)
    {
        return format!("Off ({blocked_count})");
    }
    format!("Blk: {blocked_count}")
}

pub fn sync_tab_bar() {
    let (main_hwnd, font, old_widgets, tabs_snapshot, active_tab, new_tab_btn) =
        tabs::with_state_mut(|s| {
            let old = std::mem::take(&mut s.tab_widgets);
            let snapshot: Vec<(TabId, String, bool, bool, bool)> = s
                .manager
                .tabs()
                .iter()
                .map(|t| {
                    let is_ai = s.runtime.get(&t.id).is_some_and(|r| r.agent_controlled);
                    (
                        t.id,
                        t.title.clone(),
                        t.pinned,
                        t.sleep_state == TabSleepState::Slept,
                        is_ai,
                    )
                })
                .collect();
            (
                s.main_hwnd,
                s.toolbar.font,
                old,
                snapshot,
                s.manager.active_tab(),
                s.toolbar.new_tab,
            )
        });

    for widget in old_widgets {
        unsafe {
            if !widget.select_btn.is_null() {
                DestroyWindow(widget.select_btn);
            }
            if !widget.close_btn.is_null() {
                DestroyWindow(widget.close_btn);
            }
        }
    }

    if main_hwnd.is_null() {
        return;
    }

    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 820,
    };
    unsafe {
        GetClientRect(main_hwnd, &mut rc);
    }
    let height = (rc.bottom - rc.top).max(200);
    let content_fs = CONTENT_FULLSCREEN.with(|c| c.get());
    let hide_tabs = content_fs || is_onboarding_mode();
    let collapsed = RAIL_COLLAPSED.with(|c| c.get());
    let rw = rail_w().max(dpi(crate::tokens::RAIL_COLLAPSED_WIDTH_96));
    let pad = dpi(8);
    let row_w = (rw - pad * 2).max(dpi(36));
    let row_h = dpi(crate::tokens::RAIL_TAB_ROW_HEIGHT_96);
    let gap_y = dpi(3);
    let close_w = dpi(24);
    let footer_reserve = if collapsed { dpi(124) } else { dpi(54) };
    let max_tabs_bottom = (height - footer_reserve).max(rail_tabs_top_y() + row_h);

    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let btn_class = to_wide("BUTTON");
    let mut new_widgets = Vec::with_capacity(tabs_snapshot.len());
    let row_step = row_h + gap_y;
    let total_rows = tabs_snapshot.len() as i32;
    let list_avail = (max_tabs_bottom - rail_tabs_top_y() - row_step).max(row_h);
    let max_scroll = (total_rows * row_step - list_avail).max(0);
    TAB_SCROLL_MAX.with(|c| c.set(max_scroll));
    let active_idx = active_tab.and_then(|aid| tabs_snapshot.iter().position(|(id, ..)| *id == aid));
    let scroll_off = TAB_SCROLL_OFFSET.with(|c| {
        let mut off = c.get().clamp(0, max_scroll);
        if let Some(idx) = active_idx {
            let row_top = (idx as i32) * row_step;
            let row_bot = row_top + row_h;
            if row_top < off {
                off = row_top;
            } else if row_bot > off + list_avail {
                off = row_bot - list_avail;
            }
            off = off.clamp(0, max_scroll);
        }
        c.set(off);
        off
    });
    let list_bottom_limit = max_tabs_bottom - row_step;
    let mut y = rail_tabs_top_y() - scroll_off;
    let vis_flag = if hide_tabs { 0 } else { WS_VISIBLE };

    for (idx, (tab_id, title, is_pinned, is_slept, is_ai)) in tabs_snapshot.iter().enumerate() {
        if idx as u16 >= TAB_ID_STRIDE {
            break;
        }
        let is_active = active_tab == Some(*tab_id);
        let is_muted = tabs::is_tab_muted(*tab_id);
        let is_audible = tabs::is_tab_audio_playing(*tab_id);
        let select_w = if collapsed {
            row_w
        } else {
            (row_w - close_w - dpi(2)).max(dpi(48))
        };
        let label = {
            let base = format_tab_label(title, is_active, *is_pinned, *is_slept, *is_ai);
            if is_muted {
                format!("[Muted] {base}")
            } else if is_audible {
                format!("[Audio] {base}")
            } else if *is_pinned {
                format!("[Pin] {base}")
            } else {
                base
            }
        };
        let label_w = to_wide(&label);
        let close_w_str = to_wide("x");

        let select_id = (ID_TAB_SELECT_BASE + idx as u16) as usize as HMENU;
        let close_id = (ID_TAB_CLOSE_BASE + idx as u16) as usize as HMENU;
        let in_viewport = y >= rail_tabs_top_y() && y + row_h <= list_bottom_limit;
        let row_vis = if in_viewport { vis_flag } else { 0 };
        let close_vis = if collapsed { 0 } else { row_vis };

        let select_btn = unsafe {
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                label_w.as_ptr(),
                WS_CHILD | row_vis | WS_TABSTOP | BS_OWNERDRAW as u32,
                pad,
                y,
                select_w,
                row_h,
                main_hwnd,
                select_id,
                hinstance,
                ptr::null(),
            )
        };
        let close_btn = unsafe {
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                close_w_str.as_ptr(),
                WS_CHILD | close_vis | WS_TABSTOP | BS_OWNERDRAW as u32,
                pad + select_w + dpi(2),
                y,
                close_w,
                row_h,
                main_hwnd,
                close_id,
                hinstance,
                ptr::null(),
            )
        };

        crate::uia::attach_tab_item(select_btn, is_active);
        crate::uia::attach_button(close_btn);

        unsafe {
            if font != 0 {
                SendMessageW(select_btn, WM_SETFONT, font as WPARAM, 1);
                SendMessageW(close_btn, WM_SETFONT, font as WPARAM, 1);
            }
            let prev_proc = SetWindowLongPtrW(
                select_btn,
                GWLP_WNDPROC,
                tab_btn_proc as *const () as isize,
            );
            ORIG_TAB_BTN_PROC.with(|c| {
                if c.get() == 0 && prev_proc != 0 {
                    c.set(prev_proc);
                }
            });
        }

        new_widgets.push(TabStripWidgets {
            id: *tab_id,
            select_btn,
            close_btn,
        });
        y += row_step;
    }

    if !new_tab_btn.is_null() {
        let nt_y = y.max(rail_tabs_top_y()).min((max_tabs_bottom - row_h).max(rail_tabs_top_y()));
        unsafe {
            MoveWindow(new_tab_btn, pad, nt_y, row_w, row_h, 1);
            ShowWindow(new_tab_btn, if hide_tabs { SW_HIDE } else { SW_SHOW });
        }
    }

    tabs::with_state_mut(|s| {
        s.tab_widgets = new_widgets;
    });
}

fn reposition_tab_widgets(rw: i32, height: i32, content_fs: bool) {
    let collapsed = RAIL_COLLAPSED.with(|c| c.get());
    let pad = dpi(8);
    let row_w = (rw - pad * 2).max(dpi(36));
    let row_h = dpi(crate::tokens::RAIL_TAB_ROW_HEIGHT_96);
    let gap_y = dpi(3);
    let close_w = dpi(24);
    let footer_reserve = if collapsed { dpi(124) } else { dpi(54) };
    let max_tabs_bottom = (height - footer_reserve).max(rail_tabs_top_y() + row_h);
    let new_tab = tabs::with_state(|s| s.toolbar.new_tab);

    let mut scroll_off = 0i32;
    let row_step = row_h + gap_y;
    let list_bottom_limit = max_tabs_bottom - row_step;
    tabs::with_state(|s| {
        let total_rows = s.tab_widgets.len() as i32;
        let list_avail = (list_bottom_limit - rail_tabs_top_y()).max(row_h);
        let max_scroll = (total_rows * row_step - list_avail).max(0);
        TAB_SCROLL_MAX.with(|c| c.set(max_scroll));
        scroll_off = TAB_SCROLL_OFFSET.with(|c| {
            let clamped = c.get().clamp(0, max_scroll);
            c.set(clamped);
            clamped
        });
    });

    let mut y = rail_tabs_top_y() - scroll_off;
    tabs::with_state(|s| {
        for w in &s.tab_widgets {
            let visible = !content_fs && y >= rail_tabs_top_y() && y + row_h <= list_bottom_limit;
            let select_w = if collapsed {
                row_w
            } else {
                (row_w - close_w - dpi(2)).max(dpi(48))
            };
            unsafe {
                if !w.select_btn.is_null() {
                    MoveWindow(w.select_btn, pad, y, select_w, row_h, 1);
                    ShowWindow(w.select_btn, if visible { SW_SHOW } else { SW_HIDE });
                }
                if !w.close_btn.is_null() {
                    MoveWindow(w.close_btn, pad + select_w + dpi(2), y, close_w, row_h, 1);
                    ShowWindow(
                        w.close_btn,
                        if visible && !collapsed { SW_SHOW } else { SW_HIDE },
                    );
                }
            }
            y += row_step;
        }
    });
    if !new_tab.is_null() {
        let nt_y = y.max(rail_tabs_top_y()).min((max_tabs_bottom - row_h).max(rail_tabs_top_y()));
        unsafe {
            MoveWindow(new_tab, pad, nt_y, row_w, row_h, 1);
            ShowWindow(new_tab, if content_fs { SW_HIDE } else { SW_SHOW });
        }
    }
}

fn format_tab_label(
    title: &str,
    _is_active: bool,
    _is_pinned: bool,
    _is_slept: bool,
    _is_ai: bool,
) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        "New Tab".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

pub fn invalidate_chrome() {
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if !main_hwnd.is_null() {
        unsafe {
            InvalidateRect(main_hwnd, ptr::null(), 0);
        }
    }
}

fn layout_chrome_and_browser() {
    let (
        main_hwnd,
        back,
        forward,
        reload,
        security,
        address,
        shield,
        agent,
        menu,
        active_child,
    ) = tabs::with_state(|s| {
        let child = s
            .manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.hwnd);
        (
            s.main_hwnd,
            s.toolbar.back,
            s.toolbar.forward,
            s.toolbar.reload,
            s.toolbar.security,
            s.toolbar.address,
            s.toolbar.shield,
            s.toolbar.agent,
            s.toolbar.menu,
            child,
        )
    });

    if main_hwnd.is_null() {
        return;
    }

    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 820,
    };
    unsafe {
        GetClientRect(main_hwnd, &mut rc);
    }
    let width = (rc.right - rc.left).max(460);
    let height = (rc.bottom - rc.top).max(chrome_h() + 1);
    let content_fs = CONTENT_FULLSCREEN.with(|c| c.get());
    let onboarding = !content_fs && is_onboarding_mode();
    let new_tab = tabs::with_state(|s| s.toolbar.new_tab);

    if content_fs || onboarding {
        unsafe {
            for h in [
                back, forward, reload, security, address, shield, agent, menu, new_tab,
                STALE_BANNER_LABEL.with(|c| c.get()),
                STALE_BANNER_ABOUT.with(|c| c.get()),
                STALE_BANNER_DISMISS.with(|c| c.get()),
                RECOVER_RESTORE_BTN.with(|c| c.get()),
                RECOVER_DISMISS_BTN.with(|c| c.get()),
                UPDATE_OPEN_BTN.with(|c| c.get()),
                UPDATE_DISMISS_BTN.with(|c| c.get()),
                RAIL_TOGGLE_BTN.with(|c| c.get()),
                RAIL_SETTINGS_BTN.with(|c| c.get()),
                FIND_BAR_HWND.with(|c| c.get()),
                FIND_PREV_HWND.with(|c| c.get()),
                FIND_NEXT_HWND.with(|c| c.get()),
                FIND_CLOSE_HWND.with(|c| c.get()),
            ] {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
            ADDR_PILL_RECT.with(|c| c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 }));
            RECOVER_BANNER_RECT.with(|c| c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 }));
            UPDATE_BANNER_RECT.with(|c| c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 }));
            VIEWPORT_FRAME_RECT.with(|c| c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 }));
            tabs::with_state(|s| {
                for w in &s.tab_widgets {
                    if !w.select_btn.is_null() {
                        ShowWindow(w.select_btn, SW_HIDE);
                    }
                    if !w.close_btn.is_null() {
                        ShowWindow(w.close_btn, SW_HIDE);
                    }
                }
            });
            let w_close = WIN_CLOSE_BTN.with(|c| c.get());
            let w_max = WIN_MAX_BTN.with(|c| c.get());
            let w_min = WIN_MIN_BTN.with(|c| c.get());
            if onboarding {
                let cap_w = dpi(42);
                let cap_h = dpi(28);
                let cap_y = dpi(3);
                if !w_close.is_null() {
                    MoveWindow(w_close, width - cap_w - dpi(4), cap_y, cap_w, cap_h, 1);
                    ShowWindow(w_close, SW_SHOW);
                }
                if !w_max.is_null() {
                    let mx = width - cap_w * 2 - dpi(4);
                    MoveWindow(w_max, mx, cap_y, cap_w, cap_h, 1);
                    ShowWindow(w_max, SW_SHOW);
                    WIN_MAX_RECT.with(|c| {
                        c.set(RECT {
                            left: mx,
                            top: cap_y,
                            right: mx + cap_w,
                            bottom: cap_y + cap_h,
                        });
                    });
                }
                if !w_min.is_null() {
                    MoveWindow(w_min, width - cap_w * 3 - dpi(4), cap_y, cap_w, cap_h, 1);
                    ShowWindow(w_min, SW_SHOW);
                }
            } else {
                for h in [w_min, w_max, w_close] {
                    if !h.is_null() {
                        ShowWindow(h, SW_HIDE);
                    }
                }
            }
            if let Some(child) = active_child
                && !child.is_null()
            {
                let top = if onboarding { drag_strip_h() } else { 0 };
                MoveWindow(child, 0, top, width, (height - top).max(1), 1);
            }
        }
        return;
    }

    let collapsed = RAIL_COLLAPSED.with(|c| c.get());
    let rw = rail_w();
    let pad = dpi(10);
    let gap = dpi(4);
    let btn_sz = dpi(30);
    let bezel = viewport_bezel();
    let vp_left = rw + bezel;
    let vp_right = (width - bezel).max(vp_left + dpi(160));
    let vp_w = (vp_right - vp_left).max(dpi(160));
    let vp_top = drag_strip_h();

    unsafe {
        let cap_w = dpi(42);
        let cap_h = dpi(28);
        let cap_y = dpi(3);
        let w_close = WIN_CLOSE_BTN.with(|c| c.get());
        let w_max = WIN_MAX_BTN.with(|c| c.get());
        let w_min = WIN_MIN_BTN.with(|c| c.get());
        if !w_close.is_null() {
            MoveWindow(w_close, width - cap_w - dpi(4), cap_y, cap_w, cap_h, 1);
            ShowWindow(w_close, SW_SHOW);
        }
        if !w_max.is_null() {
            let mx = width - cap_w * 2 - dpi(4);
            MoveWindow(w_max, mx, cap_y, cap_w, cap_h, 1);
            ShowWindow(w_max, SW_SHOW);
            WIN_MAX_RECT.with(|c| {
                c.set(RECT {
                    left: mx,
                    top: cap_y,
                    right: mx + cap_w,
                    bottom: cap_y + cap_h,
                });
            });
        }
        if !w_min.is_null() {
            MoveWindow(w_min, width - cap_w * 3 - dpi(4), cap_y, cap_w, cap_h, 1);
            ShowWindow(w_min, SW_SHOW);
        }
        let rail_toggle = RAIL_TOGGLE_BTN.with(|c| c.get());
        let rail_settings = RAIL_SETTINGS_BTN.with(|c| c.get());
        if !collapsed {
            let nav_y = dpi(10);
            for h in [back, forward, reload, security, address, shield, agent, menu, rail_toggle, rail_settings] {
                if !h.is_null() {
                    ShowWindow(h, SW_SHOW);
                }
            }
            if !rail_toggle.is_null() {
                MoveWindow(rail_toggle, pad, nav_y, btn_sz, btn_sz, 1);
            }
            let nav_x = pad + btn_sz + gap;
            if !back.is_null() {
                MoveWindow(back, nav_x, nav_y, btn_sz, btn_sz, 1);
            }
            if !forward.is_null() {
                MoveWindow(forward, nav_x + btn_sz + gap, nav_y, btn_sz, btn_sz, 1);
            }
            if !reload.is_null() {
                MoveWindow(reload, nav_x + (btn_sz + gap) * 2, nav_y, btn_sz, btn_sz, 1);
            }
            if !security.is_null() {
                MoveWindow(security, rw - pad - btn_sz, nav_y, btn_sz, btn_sz, 1);
            }

            let addr_y = dpi(48);
            let addr_h = dpi(34);
            let addr_w = (rw - pad * 2).max(dpi(80));
            ADDR_PILL_RECT.with(|c| {
                c.set(RECT {
                    left: pad,
                    top: addr_y,
                    right: pad + addr_w,
                    bottom: addr_y + addr_h,
                });
            });
            if !address.is_null() {
                let pad_left = dpi(30);
                let pad_right = dpi(10);
                let edit_h = dpi(18).min(addr_h - 4);
                let edit_y = addr_y + (addr_h - edit_h) / 2;
                MoveWindow(address, pad + pad_left, edit_y, (addr_w - pad_left - pad_right).max(40), edit_h, 1);
            }

            let fy = (height - dpi(44)).max(dpi(140));
            let fh = dpi(32);
            let dock_w = (rw - pad * 2).max(dpi(120));
            let slot_w = (dock_w / 4).max(dpi(28));
            for (i, h) in [shield, agent, rail_settings, menu].into_iter().enumerate() {
                if !h.is_null() {
                    MoveWindow(h, pad + i as i32 * slot_w, fy, slot_w - dpi(2), fh, 1);
                }
            }
        } else {
            let col_w = (rw - pad * 2).max(dpi(32));
            ADDR_PILL_RECT.with(|c| {
                c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 });
            });
            for h in [forward, address, rail_settings] {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
            for (i, h) in [rail_toggle, back, reload].into_iter().enumerate() {
                if !h.is_null() {
                    MoveWindow(h, pad, dpi(10) + i as i32 * (btn_sz + gap), col_w, btn_sz, 1);
                    ShowWindow(h, SW_SHOW);
                }
            }
            if !security.is_null() {
                ShowWindow(security, SW_HIDE);
            }
            let base_y = (height - dpi(112)).max(dpi(180));
            for (i, h) in [shield, agent, menu].into_iter().enumerate() {
                if !h.is_null() {
                    MoveWindow(h, pad, base_y + i as i32 * (btn_sz + gap), col_w, btn_sz, 1);
                    ShowWindow(h, SW_SHOW);
                }
            }
        }

        reposition_tab_widgets(rw, height, false);

        let rec_h = recovery_banner_h();
        let r_restore = RECOVER_RESTORE_BTN.with(|c| c.get());
        let r_dismiss = RECOVER_DISMISS_BTN.with(|c| c.get());
        if rec_h > 0 {
            let ry = vp_top;
            RECOVER_BANNER_RECT.with(|c| {
                c.set(RECT {
                    left: vp_left,
                    top: ry,
                    right: vp_right,
                    bottom: ry + rec_h,
                });
            });
            let dismiss_w = dpi(76);
            let restore_w = dpi(86);
            let btn_y = ry + dpi(3);
            let btn_h = (rec_h - dpi(6)).max(dpi(20));
            if !r_restore.is_null() {
                MoveWindow(
                    r_restore,
                    vp_right - dismiss_w - restore_w - dpi(16),
                    btn_y,
                    restore_w,
                    btn_h,
                    1,
                );
                ShowWindow(r_restore, SW_SHOW);
            }
            if !r_dismiss.is_null() {
                MoveWindow(r_dismiss, vp_right - dismiss_w - dpi(8), btn_y, dismiss_w, btn_h, 1);
                ShowWindow(r_dismiss, SW_SHOW);
            }
        } else {
            RECOVER_BANNER_RECT.with(|c| {
                c.set(RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                });
            });
            for h in [r_restore, r_dismiss] {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
        }

        let upd_h = update_banner_h();
        let u_open = UPDATE_OPEN_BTN.with(|c| c.get());
        let u_dismiss = UPDATE_DISMISS_BTN.with(|c| c.get());
        if upd_h > 0 {
            let uy = vp_top + rec_h;
            UPDATE_BANNER_RECT.with(|c| {
                c.set(RECT {
                    left: vp_left,
                    top: uy,
                    right: vp_right,
                    bottom: uy + upd_h,
                });
            });
            let dismiss_w = dpi(76);
            let open_w = dpi(86);
            let btn_y = uy + dpi(3);
            let btn_h = (upd_h - dpi(6)).max(dpi(20));
            if !u_open.is_null() {
                MoveWindow(
                    u_open,
                    vp_right - dismiss_w - open_w - dpi(16),
                    btn_y,
                    open_w,
                    btn_h,
                    1,
                );
                ShowWindow(u_open, SW_SHOW);
            }
            if !u_dismiss.is_null() {
                MoveWindow(u_dismiss, vp_right - dismiss_w - dpi(8), btn_y, dismiss_w, btn_h, 1);
                ShowWindow(u_dismiss, SW_SHOW);
            }
        } else {
            UPDATE_BANNER_RECT.with(|c| {
                c.set(RECT { left: 0, top: 0, right: 0, bottom: 0 });
            });
            for h in [u_open, u_dismiss] {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
        }

        let stale_visible = !STALE_BANNER_DISMISSED.with(|c| c.get())
            && crate::scheme::chromium_stale_warning().is_some();
        let stale_h = if stale_visible { dpi(STALE_BANNER_HEIGHT) } else { 0 };
        let s_label = STALE_BANNER_LABEL.with(|c| c.get());
        let s_about = STALE_BANNER_ABOUT.with(|c| c.get());
        let s_dismiss = STALE_BANNER_DISMISS.with(|c| c.get());
        if stale_visible {
            let sy = vp_top + rec_h + upd_h + 2;
            let dismiss_w = dpi(28);
            let about_w = dpi(72);
            let label_w = (vp_w - dismiss_w - about_w - dpi(24)).max(dpi(120));
            if !s_label.is_null() {
                MoveWindow(s_label, vp_left + dpi(8), sy + 2, label_w, stale_h - 6, 1);
                ShowWindow(s_label, SW_SHOW);
            }
            if !s_about.is_null() {
                MoveWindow(
                    s_about,
                    vp_right - dismiss_w - about_w - dpi(12),
                    sy,
                    about_w,
                    stale_h - 4,
                    1,
                );
                ShowWindow(s_about, SW_SHOW);
            }
            if !s_dismiss.is_null() {
                MoveWindow(s_dismiss, vp_right - dismiss_w - dpi(8), sy, dismiss_w, stale_h - 4, 1);
                ShowWindow(s_dismiss, SW_SHOW);
            }
        } else {
            for h in [s_label, s_about, s_dismiss] {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
        }
        if let Some(child) = active_child
            && !child.is_null()
        {
            let find_open = FIND_BAR_OPEN.with(|c| c.get());
            let find_h = if find_open { dpi(32) } else { 0 };
            if find_open {
                let fy = vp_top + rec_h + upd_h + stale_h + 2;
                let f_edit = FIND_BAR_HWND.with(|c| c.get());
                let f_prev = FIND_PREV_HWND.with(|c| c.get());
                let f_next = FIND_NEXT_HWND.with(|c| c.get());
                let f_close = FIND_CLOSE_HWND.with(|c| c.get());
                let mut fx = vp_right - dpi(10);
                for (h, w) in [(f_close, dpi(28)), (f_next, dpi(32)), (f_prev, dpi(32))] {
                    fx -= w + dpi(4);
                    if !h.is_null() {
                        MoveWindow(h, fx, fy, w, dpi(26), 1);
                        ShowWindow(h, SW_SHOW);
                    }
                }
                let edit_w = dpi(220).min((fx - vp_left - dpi(12)).max(dpi(80)));
                if !f_edit.is_null() {
                    MoveWindow(f_edit, fx - edit_w - dpi(4), fy, edit_w, dpi(26), 1);
                    ShowWindow(f_edit, SW_SHOW);
                }
            } else {
                for h in [
                    FIND_BAR_HWND.with(|c| c.get()),
                    FIND_PREV_HWND.with(|c| c.get()),
                    FIND_NEXT_HWND.with(|c| c.get()),
                    FIND_CLOSE_HWND.with(|c| c.get()),
                ] {
                    if !h.is_null() {
                        ShowWindow(h, SW_HIDE);
                    }
                }
            }
            let top_offset = vp_top + rec_h + upd_h + stale_h + find_h;
            let vp_h = (height - bezel - top_offset).max(1);
            VIEWPORT_FRAME_RECT.with(|c| {
                c.set(RECT {
                    left: (vp_left - 1).max(0),
                    top: (top_offset - 1).max(0),
                    right: vp_right + 1,
                    bottom: top_offset + vp_h + 1,
                });
            });
            MoveWindow(child, vp_left, top_offset, vp_w, vp_h, 1);
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            create_toolbar_controls(hwnd);
            unsafe {
                SetTimer(hwnd, TIMER_SLEEP_CHECK, SLEEP_CHECK_INTERVAL_MS, None);
                SetTimer(hwnd, TIMER_UPDATE_CHECK, UPDATE_CHECK_DELAY_MS, None);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_SLEEP_CHECK {
                tabs::tick_sleep_check();
                tabs::tick_agent_idle_timeout();
            } else if wparam == TIMER_CLIPBOARD_CLEAR {
                clear_clipboard_if_token();
            } else if wparam == TIMER_UPDATE_CHECK {
                unsafe {
                    KillTimer(hwnd, TIMER_UPDATE_CHECK);
                }
                tabs::trigger_startup_update_check();
            }
            0
        }
        WM_NCCALCSIZE => {
            if wparam != 0 && !CONTENT_FULLSCREEN.with(|c| c.get()) {
                let params = unsafe {
                    &mut *(lparam as *mut windows_sys::Win32::UI::WindowsAndMessaging::NCCALCSIZE_PARAMS)
                };
                if unsafe { IsZoomed(hwnd) } != 0 {
                    let mon = unsafe {
                        windows_sys::Win32::Graphics::Gdi::MonitorFromWindow(
                            hwnd,
                            windows_sys::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                        )
                    };
                    let mut mi: windows_sys::Win32::Graphics::Gdi::MONITORINFO =
                        unsafe { std::mem::zeroed() };
                    mi.cbSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::MONITORINFO>()
                        as u32;
                    if unsafe {
                        windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW(mon, &mut mi)
                    } != 0
                    {
                        params.rgrc[0] = mi.rcWork;
                    }
                }
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCHITTEST => {
            if CONTENT_FULLSCREEN.with(|c| c.get()) {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe {
                GetWindowRect(hwnd, &mut wr);
            }
            if unsafe { IsZoomed(hwnd) } == 0 {
                let border = dpi(6);
                let left = x < wr.left + border;
                let right = x >= wr.right - border;
                let top = y < wr.top + border;
                let bottom = y >= wr.bottom - border;
                if top && left {
                    return 13;
                }
                if top && right {
                    return 14;
                }
                if bottom && left {
                    return 16;
                }
                if bottom && right {
                    return 17;
                }
                if left {
                    return 10;
                }
                if right {
                    return 11;
                }
                if top {
                    return 12;
                }
                if bottom {
                    return 15;
                }
            }
            let cx = x - wr.left;
            let cy = y - wr.top;
            let max_rc = WIN_MAX_RECT.with(|c| c.get());
            if cx >= max_rc.left && cx < max_rc.right && cy >= max_rc.top && cy < max_rc.bottom {
                return 9;
            }
            if cy < drag_strip_h() && cx >= rail_w() && cx < (wr.right - wr.left) - dpi(136) {
                return 2;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            let sx = (lparam & 0xFFFF) as i16 as i32;
            let sy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            unsafe {
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
            }
            if pt.x >= 0 && pt.x < rail_w() && scroll_tab_rail(delta) {
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_LBUTTONUP => {
            let cx = (lparam & 0xFFFF) as i16 as i32;
            let cy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let toast_rc = DOWNLOAD_TOAST_RECT.with(|c| c.get());
            if cx >= toast_rc.left
                && cx < toast_rc.right
                && cy >= toast_rc.top
                && cy < toast_rc.bottom
            {
                tabs::open_new_tab(Some("vela://downloads"));
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_COPYDATA => {
            if tabs::is_private_window() || lparam == 0 {
                return 0;
            }
            let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
            if cds.dwData != crate::ipc::OXYN_COPYDATA_MAGIC
                || cds.lpData.is_null()
                || cds.cbData == 0
                || (cds.cbData as usize) > crate::ipc::MAX_IPC_PAYLOAD_BYTES
            {
                return 0;
            }
            let slice = unsafe {
                std::slice::from_raw_parts(cds.lpData.cast::<u8>(), cds.cbData as usize)
            };
            let Ok(payload) = serde_json::from_slice::<crate::ipc::IpcForwardPayload>(slice) else {
                return 0;
            };
            if payload.profile_hash != crate::ipc::current_profile_hash() {
                return 0;
            }
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
            let safe_urls: Vec<String> = payload
                .urls
                .into_iter()
                .filter(|u| crate::ipc::is_safe_forwarded_url(u))
                .collect();
            if safe_urls.is_empty() {
                tabs::open_new_tab(None);
            } else {
                for u in safe_urls {
                    tabs::open_new_tab(Some(&u));
                }
            }
            1
        }
        WM_MOVE => {
            crate::popups::close_all_popups();
            0
        }
        WM_CTLCOLORBTN => unsafe { GetStockObject(NULL_BRUSH) as LRESULT },
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            let pal = current_palette();
            unsafe {
                SetTextColor(hdc, pal.text_primary);
                SetBkColor(hdc, pal.bg_address);
                let brush = CreateSolidBrush(pal.bg_address);
                brush as LRESULT
            }
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            let pal = current_palette();
            let mut client = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            unsafe {
                GetClientRect(hwnd, &mut client);
            }
            let rw = rail_w();
            let rec_rc = RECOVER_BANNER_RECT.with(|c| c.get());
            let rec_info = tabs::pending_restore_info();
            let upd_rc = UPDATE_BANNER_RECT.with(|c| c.get());
            let upd_info = tabs::pending_update_notification();
            let pill = ADDR_PILL_RECT.with(|c| c.get());
            let vp_frame = VIEWPORT_FRAME_RECT.with(|c| c.get());
            let addr_hwnd = tabs::with_state(|s| s.toolbar.address);
            let addr_focused = !addr_hwnd.is_null() && unsafe { GetFocus() == addr_hwnd };
            let paint_rc = RECT {
                left: 0,
                top: 0,
                right: client.right.max(1),
                bottom: client.bottom.max(1),
            };

            let onboarding = is_onboarding_mode();
            let drawn_d2d = crate::d2d::paint_dc(hdc, &paint_rc, |c| {
                if rw > 0 || onboarding {
                    c.fill_rect(&paint_rc, pal.bg_chrome, 1.0);
                    if onboarding && rw == 0 {
                        let strip_h = drag_strip_h();
                        if strip_h > 0 {
                            let title_rc = RECT {
                                left: dpi(16),
                                top: dpi(4),
                                right: (client.right - dpi(150)).max(dpi(120)),
                                bottom: strip_h,
                            };
                            c.draw_text(
                                "Welcome to Vela",
                                &title_rc,
                                dpi(12) as f32,
                                false,
                                pal.text_muted,
                                crate::d2d::TextAlign::Center,
                            );
                        }
                    }
                    if rw > 0 {
                    if pill.right > pill.left && pill.bottom > pill.top {
                        let border = if addr_focused {
                            Some((pal.border_active, 1.5))
                        } else {
                            None
                        };
                        c.fill_rounded_rect(
                            &pill,
                            dpi(crate::tokens::RADIUS_LG) as f32,
                            pal.bg_address,
                            border,
                        );
                        let search_rc = RECT {
                            left: pill.left + dpi(9),
                            top: pill.top,
                            right: pill.left + dpi(25),
                            bottom: pill.bottom,
                        };
                        c.draw_icon(
                            &search_rc,
                            crate::icons::Icon::Search,
                            pal.text_muted,
                            dpi(13) as f32,
                        );
                    }
                    if !RAIL_COLLAPSED.with(|col| col.get()) {
                        let lbl_rc = RECT {
                            left: dpi(14),
                            top: dpi(90),
                            right: (rw - dpi(12)).max(dpi(40)),
                            bottom: dpi(108),
                        };
                        c.draw_text(
                            "TABS",
                            &lbl_rc,
                            dpi(10) as f32,
                            true,
                            pal.text_muted,
                            crate::d2d::TextAlign::Left,
                        );
                        let dock_rc = RECT {
                            left: dpi(8),
                            top: (client.bottom - dpi(46)).max(dpi(138)),
                            right: (rw - dpi(8)).max(dpi(40)),
                            bottom: (client.bottom - dpi(10)).max(dpi(174)),
                        };
                        c.fill_rounded_rect(
                            &dock_rc,
                            dpi(crate::tokens::RADIUS_LG) as f32,
                            pal.bg_address,
                            Some((pal.border, 1.0)),
                        );
                    }
                    let strip_h = drag_strip_h();
                    if strip_h > 0 && vp_frame.right > vp_frame.left {
                        let active_title = tabs::with_state(|s| {
                            s.manager
                                .active_tab()
                                .and_then(|id| s.manager.get(id))
                                .map(|t| t.title.clone())
                                .unwrap_or_else(|| "Vela".to_string())
                        });
                        let title_rc = RECT {
                            left: vp_frame.left + dpi(12),
                            top: dpi(4),
                            right: (client.right - dpi(150)).max(vp_frame.left + dpi(80)),
                            bottom: strip_h,
                        };
                        c.draw_text(
                            &active_title,
                            &title_rc,
                            dpi(12) as f32,
                            false,
                            pal.text_muted,
                            crate::d2d::TextAlign::Center,
                        );
                        if tabs::is_agent_recently_active() {
                            let badge_rc = RECT {
                                left: (client.right - dpi(220)).max(vp_frame.left + dpi(12)),
                                top: dpi(6),
                                right: (client.right - dpi(142)).max(vp_frame.left + dpi(72)),
                                bottom: (strip_h - dpi(4)).max(dpi(24)),
                            };
                            if badge_rc.right > badge_rc.left + dpi(40) {
                                c.fill_rounded_rect(
                                    &badge_rc,
                                    dpi(crate::tokens::RADIUS_SM) as f32,
                                    pal.bg_tab_pinned,
                                    Some((pal.accent, 1.0)),
                                );
                                c.draw_text(
                                    "AI Active",
                                    &badge_rc,
                                    dpi(11) as f32,
                                    true,
                                    pal.accent,
                                    crate::d2d::TextAlign::Center,
                                );
                            }
                        }
                    }
                    if vp_frame.right > vp_frame.left && vp_frame.bottom > vp_frame.top {
                        c.fill_rounded_rect(
                            &vp_frame,
                            dpi(crate::tokens::RADIUS_LG) as f32,
                            pal.bg_tab_active,
                            Some((pal.border, 1.0)),
                        );
                        let prog = tabs::active_tab_load_progress();
                        if prog > 0.02 {
                            let bar_w = (((vp_frame.right - vp_frame.left) as f32) * prog).round() as i32;
                            let prog_rc = RECT {
                                left: vp_frame.left + dpi(2),
                                top: vp_frame.top,
                                right: (vp_frame.left + bar_w).min(vp_frame.right - dpi(2)),
                                bottom: vp_frame.top + dpi(2),
                            };
                            if prog_rc.right > prog_rc.left {
                                c.fill_rect(&prog_rc, pal.accent, 1.0);
                            }
                        }
                    }
                    let max_scroll = TAB_SCROLL_MAX.with(|col| col.get());
                    if max_scroll > 0 && !RAIL_COLLAPSED.with(|col| col.get()) {
                        let top_y = rail_tabs_top_y();
                        let bot_y = (client.bottom - dpi(54)).max(top_y + dpi(24));
                        let track_h = (bot_y - top_y).max(dpi(20));
                        let thumb_h = ((track_h * track_h) / (track_h + max_scroll)).clamp(dpi(20), track_h);
                        let off = TAB_SCROLL_OFFSET.with(|col| col.get());
                        let thumb_y = top_y + ((track_h - thumb_h) * off) / max_scroll.max(1);
                        let thumb_rc = RECT {
                            left: rw - dpi(5),
                            top: thumb_y,
                            right: rw - dpi(2),
                            bottom: thumb_y + thumb_h,
                        };
                        c.fill_rounded_rect(&thumb_rc, 1.5, pal.border, None);
                    }
                    if !RAIL_COLLAPSED.with(|col| col.get())
                        && let Some((dl_name, dl_pct)) = tabs::active_download_toast()
                    {
                        let toast_rc = RECT {
                            left: dpi(8),
                            top: (client.bottom - dpi(78)).max(dpi(110)),
                            right: (rw - dpi(8)).max(dpi(40)),
                            bottom: (client.bottom - dpi(52)).max(dpi(136)),
                        };
                        DOWNLOAD_TOAST_RECT.with(|col| col.set(toast_rc));
                        c.fill_rounded_rect(
                            &toast_rc,
                            dpi(crate::tokens::RADIUS_SM) as f32,
                            pal.bg_tab_pinned,
                            Some((pal.accent, 1.0)),
                        );
                        let label = match dl_pct {
                            Some(p) => format!("DL {p}%: {dl_name}"),
                            None => format!("Downloading: {dl_name}"),
                        };
                        let text_rc = RECT {
                            left: toast_rc.left + dpi(8),
                            top: toast_rc.top,
                            right: toast_rc.right - dpi(8),
                            bottom: toast_rc.bottom,
                        };
                        c.draw_text(
                            &label,
                            &text_rc,
                            dpi(11) as f32,
                            false,
                            pal.text_primary,
                            crate::d2d::TextAlign::Left,
                        );
                    } else {
                        DOWNLOAD_TOAST_RECT.with(|col| {
                            col.set(RECT {
                                left: 0,
                                top: 0,
                                right: 0,
                                bottom: 0,
                            });
                        });
                    }
                    }
                }
                if let Some((tab_count, is_crash)) = rec_info
                    && rec_rc.bottom > rec_rc.top
                {
                    c.fill_rect(&rec_rc, pal.bg_tab_pinned, 1.0);
                    let icon_rc = RECT {
                        left: rec_rc.left + dpi(10),
                        top: rec_rc.top,
                        right: rec_rc.left + dpi(28),
                        bottom: rec_rc.bottom,
                    };
                    c.draw_icon(
                        &icon_rc,
                        if is_crash {
                            crate::icons::Icon::AlertTriangle
                        } else {
                            crate::icons::Icon::History
                        },
                        if is_crash { pal.warning } else { pal.accent },
                        dpi(15) as f32,
                    );
                    let locale = tabs::with_state(|s| s.config.locale.clone());
                    let tr = crate::i18n::strings_for_code(&locale);
                    let msg = format!(
                        "{} ({tab_count})",
                        if is_crash {
                            tr.recover_crash_prompt
                        } else {
                            tr.recover_session_prompt
                        }
                    );
                    let text_rc = RECT {
                        left: rec_rc.left + dpi(34),
                        top: rec_rc.top,
                        right: (rec_rc.right - dpi(186)).max(rec_rc.left + dpi(80)),
                        bottom: rec_rc.bottom,
                    };
                    c.draw_text(
                        &msg,
                        &text_rc,
                        dpi(12) as f32,
                        true,
                        pal.text_primary,
                        crate::d2d::TextAlign::Left,
                    );
                    let rdiv = RECT {
                        left: 0,
                        top: (rec_rc.bottom - 1).max(0),
                        right: client.right,
                        bottom: rec_rc.bottom,
                    };
                    c.fill_rect(&rdiv, pal.border, 1.0);
                }
                if let Some(info) = upd_info.as_ref()
                    && upd_rc.bottom > upd_rc.top
                {
                    c.fill_rect(&upd_rc, pal.bg_tab_pinned, 1.0);
                    let icon_rc = RECT {
                        left: upd_rc.left + dpi(10),
                        top: upd_rc.top,
                        right: upd_rc.left + dpi(28),
                        bottom: upd_rc.bottom,
                    };
                    c.draw_icon(
                        &icon_rc,
                        crate::icons::Icon::Info,
                        pal.accent,
                        dpi(15) as f32,
                    );
                    let locale = tabs::with_state(|s| s.config.locale.clone());
                    let msg = if locale == "id" {
                        format!("Pembaruan Vela {} tersedia", info.latest_version)
                    } else {
                        format!("Vela {} update is available", info.latest_version)
                    };
                    let text_rc = RECT {
                        left: upd_rc.left + dpi(34),
                        top: upd_rc.top,
                        right: (upd_rc.right - dpi(180)).max(upd_rc.left + dpi(60)),
                        bottom: upd_rc.bottom,
                    };
                    c.draw_text(
                        &msg,
                        &text_rc,
                        dpi(12) as f32,
                        false,
                        pal.text_primary,
                        crate::d2d::TextAlign::Left,
                    );
                    let udiv = RECT {
                        left: upd_rc.left,
                        top: (upd_rc.bottom - 1).max(0),
                        right: upd_rc.right,
                        bottom: upd_rc.bottom,
                    };
                    c.fill_rect(&udiv, pal.border, 1.0);
                }
            });

            if !drawn_d2d && rw > 0 {
                unsafe {
                    let bg = CreateSolidBrush(pal.bg_chrome);
                    FillRect(hdc, &paint_rc, bg);
                    DeleteObject(bg);
                }
                if pill.right > pill.left && pill.bottom > pill.top {
                    let border = if addr_focused {
                        pal.border_active
                    } else {
                        pal.border
                    };
                    draw_rounded_surface(
                        hdc,
                        &pill,
                        pal.bg_address,
                        border,
                        dpi(crate::tokens::RADIUS_MD),
                    );
                }
                let divider = RECT {
                    left: (rw - 1).max(0),
                    top: 0,
                    right: rw,
                    bottom: client.bottom,
                };
                unsafe {
                    let div_brush = CreateSolidBrush(pal.border);
                    FillRect(hdc, &divider, div_brush);
                    DeleteObject(div_brush);
                }
            }
            unsafe {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            if new_dpi >= 96 {
                WINDOW_DPI.with(|c| c.set(new_dpi));
            }
            if lparam != 0 {
                let suggested = unsafe { &*(lparam as *const RECT) };
                unsafe {
                    MoveWindow(
                        hwnd,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        1,
                    );
                }
            }
            layout_chrome_and_browser();
            sync_tab_bar();
            refresh_theme_ui();
            0
        }
        x if x == crate::uia::WM_OXYN_TAB_MIDDLE_CLICK => {
            let ctl_id = wparam as u16;
            if (ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&ctl_id) {
                let idx = (ctl_id - ID_TAB_SELECT_BASE) as usize;
                let tab_id = tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id));
                if let Some(tid) = tab_id {
                    tabs::close_tab(tid);
                }
            }
            0
        }
        x if x == crate::uia::WM_OXYN_TAB_CONTEXT_MENU => {
            let ctl_id = wparam as u16;
            if (ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&ctl_id) {
                let idx = (ctl_id - ID_TAB_SELECT_BASE) as usize;
                let tab_id = tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id));
                if let Some(tid) = tab_id {
                    show_tab_context_menu(hwnd, tid);
                }
            }
            0
        }
        x if x == crate::uia::WM_OXYN_TAB_REORDER => {
            let ctl_id = wparam as u16;
            let delta = if lparam > 0 { 1 } else { -1 };
            if (ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&ctl_id) {
                let idx = (ctl_id - ID_TAB_SELECT_BASE) as usize;
                let tab_id = tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id));
                if let Some(tid) = tab_id {
                    tabs::move_tab_by(tid, delta);
                }
            }
            0
        }
        WM_SETTINGCHANGE => {
            refresh_theme_ui();
            0
        }
        WM_SIZE => {
            crate::popups::close_all_popups();
            let w = (lparam & 0xFFFF) as u32;
            let h = ((lparam >> 16) & 0xFFFF) as u32;
            crate::d2d::resize_hwnd_target(hwnd, w, h);
            layout_chrome_and_browser();
            sync_tab_bar();
            0
        }
        WM_DRAWITEM => {
            if !lparam.eq(&0) {
                let dis = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
                if draw_owner_control(dis) {
                    return 1;
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_COMMAND => {
            let cmd_id = (wparam & 0xFFFF) as u16;
            let notify_code = ((wparam >> 16) & 0xFFFF) as u32;
            if notify_code == BN_CLICKED {
                match cmd_id {
                    ID_BTN_BACK => tabs::go_back_active(),
                    ID_BTN_FORWARD => tabs::go_forward_active(),
                    ID_BTN_RELOAD => tabs::reload_active(),
                    ID_BTN_NEW_TAB | ID_MENU_NEWTAB => tabs::open_new_tab(None),
                    ID_BTN_PIN => tabs::toggle_pin_active(),
                    ID_BTN_SHIELD => show_shield_popover(hwnd),
                    ID_BTN_SHARE_AI => tabs::toggle_share_active_tab(),
                    ID_BTN_AGENT => tabs::toggle_agent_server(),
                    ID_BTN_COPY_TOKEN => tabs::copy_agent_token_to_clipboard(),
                    ID_BTN_AUDIT => tabs::show_audit_log_dialog(),
                    ID_BTN_SECURITY => {
                        let url = tabs::with_state(|s| {
                            s.manager
                                .active_tab()
                                .and_then(|id| s.manager.get(id))
                                .map(|t| t.url.clone())
                                .unwrap_or_default()
                        });
                        let label = format_security_label(&url);
                        let msg = match label {
                            "HTTPS" => "Connection is encrypted with HTTPS.",
                            "Vela" => "Trusted internal Vela page.",
                            "HTTP" => "Connection is unencrypted HTTP.",
                            _ => "Local or non-HTTPS resource.",
                        };
                        show_info_dialog("Connection Security", msg);
                    }
                    ID_BTN_MENU => show_main_menu(hwnd),
                    ID_MENU_BOOKMARKS => tabs::open_new_tab(Some("vela://bookmarks")),
                    ID_MENU_HISTORY => tabs::open_new_tab(Some("vela://history")),
                    ID_MENU_DOWNLOADS => tabs::open_new_tab(Some("vela://downloads")),
                    ID_MENU_ABOUT => tabs::open_new_tab(Some("vela://about")),
                    ID_MENU_BOOKMARK_PAGE => {
                        let _ = tabs::toggle_bookmark_active();
                    }
                    ID_MENU_PRIVATE => tabs::spawn_private_window(),
                    ID_MENU_CRASH_DIR => crate::crash::open_crash_folder(),
                    ID_MENU_AGENT_PAUSE => {
                        tabs::toggle_pause_agent_task();
                    }
                    ID_MENU_AGENT_STOP => {
                        tabs::stop_agent_task();
                    }
                    ID_FIND_NEXT => {
                        let q = read_window_text(FIND_BAR_HWND.with(|c| c.get()));
                        tabs::find_in_active_tab(&q, true, false, true);
                    }
                    ID_FIND_PREV => {
                        let q = read_window_text(FIND_BAR_HWND.with(|c| c.get()));
                        tabs::find_in_active_tab(&q, false, false, true);
                    }
                    ID_FIND_CLOSE => toggle_find_bar(false),
                    ID_STALE_ABOUT => tabs::open_new_tab(Some("vela://about")),
                    ID_STALE_DISMISS => {
                        STALE_BANNER_DISMISSED.with(|c| c.set(true));
                        layout_chrome_and_browser();
                    }
                    ID_RECOVER_RESTORE => tabs::restore_pending_session(),
                    ID_RECOVER_DISMISS => tabs::dismiss_pending_session(),
                    ID_UPDATE_OPEN => tabs::open_update_release_page(),
                    ID_UPDATE_DISMISS => tabs::dismiss_update_notification(),
                    ID_WIN_MIN => unsafe {
                        ShowWindow(hwnd, windows_sys::Win32::UI::WindowsAndMessaging::SW_MINIMIZE);
                    },
                    ID_WIN_MAX => unsafe {
                        let cmd = if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE };
                        ShowWindow(hwnd, cmd);
                    },
                    ID_WIN_CLOSE => unsafe {
                        SendMessageW(hwnd, WM_CLOSE, 0, 0);
                    },
                    ID_BTN_SANDBOX => {
                        let msg = if tabs::is_sandbox_active() {
                            "CEF Windows sandbox is ACTIVE (launched via bootstrap.exe)."
                        } else {
                            "CEF sandbox is DISABLED (--no-sandbox / unbundled dev build). Do not browse untrusted sites."
                        };
                        show_info_dialog("Vela Sandbox Status", msg);
                    }
                    ID_BTN_SETTINGS => tabs::open_new_tab(Some("vela://settings")),
                    ID_BTN_RAIL_TOGGLE => toggle_rail_collapsed(),
                    id if (ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&id) => {
                        let idx = (id - ID_TAB_SELECT_BASE) as usize;
                        let target = tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id));
                        if let Some(tab_id) = target {
                            tabs::switch_to_tab(tab_id);
                        }
                    }
                    id if (ID_TAB_CLOSE_BASE..ID_TAB_CLOSE_BASE + TAB_ID_STRIDE).contains(&id) => {
                        let idx = (id - ID_TAB_CLOSE_BASE) as usize;
                        let target = tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id));
                        if let Some(tab_id) = target {
                            tabs::close_tab(tab_id);
                        }
                    }
                    _ => {}
                }
            } else if notify_code == windows_sys::Win32::UI::WindowsAndMessaging::EN_CHANGE
                && cmd_id == ID_FIND_EDIT
            {
                let q = read_window_text(FIND_BAR_HWND.with(|c| c.get()));
                tabs::find_in_active_tab(&q, true, false, false);
            } else if notify_code == windows_sys::Win32::UI::WindowsAndMessaging::EN_CHANGE
                && cmd_id == ID_ADDR_BAR
                && !SUPPRESS_ADDR_EN_CHANGE.with(|c| c.get())
            {
                let addr_hwnd = tabs::with_state(|s| s.toolbar.address);
                if !addr_hwnd.is_null() && unsafe { GetFocus() == addr_hwnd } {
                    let q = read_window_text(addr_hwnd);
                    let suggestions = tabs::suggest_local_urls(&q, 8);
                    let pill = ADDR_PILL_RECT.with(|c| c.get());
                    let mut pt = POINT {
                        x: pill.left,
                        y: pill.bottom + dpi(3),
                    };
                    unsafe {
                        ClientToScreen(hwnd, &mut pt);
                    }
                    crate::popups::update_autocomplete(
                        hwnd,
                        pt.x,
                        pt.y,
                        pill.right - pill.left,
                        current_dpi(),
                        suggestions,
                    );
                }
            }
            0
        }
        WM_KEYDOWN => {
            if handle_shortcut(wparam) {
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            // Only kill the agent when the close actually proceeds; a deferred
            // close (modal in a tab) must not orphan a running agent task.
            if tabs::request_close_all() {
                tabs::kill_agent_server();
                let has_live = tabs::has_live_browsers();
                unsafe { DestroyWindow(hwnd) };
                if !has_live {
                    cef::quit_message_loop();
                }
            }
            0
        }
        WM_DESTROY => {
            crate::popups::close_all_popups();
            crate::d2d::drop_hwnd_target(hwnd);
            unsafe {
                KillTimer(hwnd, TIMER_SLEEP_CHECK);
                KillTimer(hwnd, TIMER_UPDATE_CHECK);
                KillTimer(hwnd, TIMER_CLIPBOARD_CLEAR);
            }
            // Wipe the pending agent token from the clipboard now; no timer
            // will fire after destruction.
            clear_clipboard_if_token();
            let font = tabs::with_state_mut(|s| {
                s.main_hwnd = ptr::null_mut();
                let f = s.toolbar.font;
                s.toolbar.font = 0;
                f
            });
            if font != 0 {
                unsafe {
                    DeleteObject(font as _);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn create_toolbar_controls(parent: HWND) {
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let btn_class = to_wide("BUTTON");
    let edit_class = to_wide("EDIT");
    let font_face = to_wide("Segoe UI");

    let font = unsafe {
        CreateFontW(
            crate::theme::scaled_font_height(-14),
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

    let create_btn = |text: &str, id: u16| -> HWND {
        let label = to_wide(text);
        let btn = unsafe {
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                label.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                0,
                0,
                32,
                28,
                parent,
                id as usize as HMENU,
                hinstance,
                ptr::null(),
            )
        };
        if !font.is_null() {
            unsafe {
                SendMessageW(btn, WM_SETFONT, font as WPARAM, 1);
            }
        }
        crate::uia::attach_button(btn);
        btn
    };

    let back = create_btn("Back", ID_BTN_BACK);
    let forward = create_btn("Forward", ID_BTN_FORWARD);
    let reload = create_btn("Reload", ID_BTN_RELOAD);
    let security = create_btn("Site security", ID_BTN_SECURITY);
    let new_tab = create_btn("New Tab", ID_BTN_NEW_TAB);
    let shield = create_btn("Tracker shield", ID_BTN_SHIELD);
    let agent = create_btn("AI Agent", ID_BTN_AGENT);
    let menu = create_btn("Menu", ID_BTN_MENU);

    let tt_class = to_wide("tooltips_class32");
    let tooltip = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            tt_class.as_ptr(),
            ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            parent,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if !tooltip.is_null() {
        for (ctrl, tip) in [
            (back, "Back (Alt+Left)"),
            (forward, "Forward (Alt+Right)"),
            (reload, "Reload (F5)"),
            (security, "Connection security"),
            (new_tab, "New Tab (Ctrl+T)"),
            (shield, "Tracker shield (click to toggle site)"),
            (agent, "AI Agent (click to toggle / Kill Switch Ctrl+Shift+K)"),
            (menu, "Menu"),
        ] {
            let mut tip_w = to_wide(tip);
            let mut ti: TTTOOLINFOW = unsafe { std::mem::zeroed() };
            ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
            ti.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
            ti.hwnd = parent;
            ti.uId = ctrl as usize;
            ti.lpszText = tip_w.as_mut_ptr();
            unsafe {
                SendMessageW(tooltip, TTM_ADDTOOLW, 0, (&ti as *const TTTOOLINFOW) as LPARAM);
            }
        }
    }

    let empty = to_wide("");
    let address = unsafe {
        CreateWindowExW(
            0,
            edit_class.as_ptr(),
            empty.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            0,
            400,
            28,
            parent,
            ID_ADDR_BAR as usize as HMENU,
            hinstance,
            ptr::null(),
        )
    };

    unsafe {
        if !font.is_null() {
            SendMessageW(address, WM_SETFONT, font as WPARAM, 1);
        }
        let prev = SetWindowLongPtrW(
            address,
            GWLP_WNDPROC,
            address_edit_proc as *const () as usize as isize,
        );
        let prev_proc: WNDPROC = std::mem::transmute(prev);
        ORIG_EDIT_WNDPROC.with(|cell| cell.set(prev_proc));
    }

    let find_edit = unsafe {
        let e = CreateWindowExW(
            0,
            edit_class.as_ptr(),
            empty.as_ptr(),
            WS_CHILD | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            0,
            200,
            26,
            parent,
            ID_FIND_EDIT as usize as HMENU,
            hinstance,
            ptr::null(),
        );
        if !font.is_null() {
            SendMessageW(e, WM_SETFONT, font as WPARAM, 1);
        }
        e
    };
    let find_prev = create_btn("<", ID_FIND_PREV);
    let find_next = create_btn(">", ID_FIND_NEXT);
    let find_close = create_btn("x", ID_FIND_CLOSE);
    unsafe {
        ShowWindow(find_prev, SW_HIDE);
        ShowWindow(find_next, SW_HIDE);
        ShowWindow(find_close, SW_HIDE);
    }
    FIND_BAR_HWND.with(|c| c.set(find_edit));
    FIND_PREV_HWND.with(|c| c.set(find_prev));
    FIND_NEXT_HWND.with(|c| c.set(find_next));
    FIND_CLOSE_HWND.with(|c| c.set(find_close));

    let static_class = to_wide("STATIC");
    let stale_msg = crate::scheme::chromium_stale_warning().unwrap_or_default();
    let stale_wide = to_wide(&stale_msg);
    let stale_label = unsafe {
        let lbl = CreateWindowExW(
            0,
            static_class.as_ptr(),
            stale_wide.as_ptr(),
            WS_CHILD,
            0,
            0,
            400,
            22,
            parent,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        if !font.is_null() {
            SendMessageW(lbl, WM_SETFONT, font as WPARAM, 1);
        }
        lbl
    };
    let stale_about = create_btn("Details", ID_STALE_ABOUT);
    let stale_dismiss = create_btn("x", ID_STALE_DISMISS);
    unsafe {
        ShowWindow(stale_about, SW_HIDE);
        ShowWindow(stale_dismiss, SW_HIDE);
    }
    STALE_BANNER_LABEL.with(|c| c.set(stale_label));
    STALE_BANNER_ABOUT.with(|c| c.set(stale_about));
    STALE_BANNER_DISMISS.with(|c| c.set(stale_dismiss));

    let recover_restore = create_btn("Restore", ID_RECOVER_RESTORE);
    let recover_dismiss = create_btn("Dismiss", ID_RECOVER_DISMISS);
    unsafe {
        ShowWindow(recover_restore, SW_HIDE);
        ShowWindow(recover_dismiss, SW_HIDE);
    }
    RECOVER_RESTORE_BTN.with(|c| c.set(recover_restore));
    RECOVER_DISMISS_BTN.with(|c| c.set(recover_dismiss));

    let update_open = create_btn("Download", ID_UPDATE_OPEN);
    let update_dismiss = create_btn("Dismiss", ID_UPDATE_DISMISS);
    unsafe {
        ShowWindow(update_open, SW_HIDE);
        ShowWindow(update_dismiss, SW_HIDE);
    }
    UPDATE_OPEN_BTN.with(|c| c.set(update_open));
    UPDATE_DISMISS_BTN.with(|c| c.set(update_dismiss));

    let win_min = create_btn("Minimize", ID_WIN_MIN);
    let win_max = create_btn("Maximize", ID_WIN_MAX);
    let win_close = create_btn("Close", ID_WIN_CLOSE);
    let rail_toggle = create_btn("Toggle Sidebar", ID_BTN_RAIL_TOGGLE);
    let rail_settings = create_btn("Settings", ID_BTN_SETTINGS);
    WIN_MIN_BTN.with(|c| c.set(win_min));
    WIN_MAX_BTN.with(|c| c.set(win_max));
    WIN_CLOSE_BTN.with(|c| c.set(win_close));
    RAIL_TOGGLE_BTN.with(|c| c.set(rail_toggle));
    RAIL_SETTINGS_BTN.with(|c| c.set(rail_settings));
    if !tooltip.is_null() {
        for (ctrl, tip) in [
            (rail_toggle, "Toggle Sidebar (Ctrl+B)"),
            (rail_settings, "Settings"),
        ] {
            let mut tip_w = to_wide(tip);
            let mut ti: TTTOOLINFOW = unsafe { std::mem::zeroed() };
            ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
            ti.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
            ti.hwnd = parent;
            ti.uId = ctrl as usize;
            ti.lpszText = tip_w.as_mut_ptr();
            unsafe {
                SendMessageW(tooltip, TTM_ADDTOOLW, 0, (&ti as *const TTTOOLINFOW) as LPARAM);
            }
        }
    }

    tabs::with_state_mut(|s| {
        s.toolbar.back = back;
        s.toolbar.forward = forward;
        s.toolbar.reload = reload;
        s.toolbar.security = security;
        s.toolbar.address = address;
        s.toolbar.shield = shield;
        s.toolbar.agent = agent;
        s.toolbar.menu = menu;
        s.toolbar.new_tab = new_tab;
        s.toolbar.font = font as isize;
    });
}

fn scroll_tab_rail(delta: i32) -> bool {
    let max_scroll = TAB_SCROLL_MAX.with(|c| c.get());
    if max_scroll <= 0 || delta == 0 {
        return false;
    }
    let step = -((delta / 120) * dpi(34));
    let step = if step == 0 {
        if delta > 0 { -dpi(24) } else { dpi(24) }
    } else {
        step
    };
    let changed = TAB_SCROLL_OFFSET.with(|c| {
        let prev = c.get();
        let next = (prev + step).clamp(0, max_scroll);
        c.set(next);
        next != prev
    });
    if changed {
        layout_chrome_and_browser();
        invalidate_chrome();
    }
    changed
}

fn tab_id_for_button(hwnd: HWND) -> Option<TabId> {
    let ctl_id = unsafe { GetDlgCtrlID(hwnd) } as u16;
    if !(ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&ctl_id) {
        return None;
    }
    let idx = (ctl_id - ID_TAB_SELECT_BASE) as usize;
    tabs::with_state(|s| s.tab_widgets.get(idx).map(|w| w.id))
}

unsafe extern "system" fn tab_btn_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_LBUTTONDOWN {
        if let Some(tid) = tab_id_for_button(hwnd) {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
            }
            DRAG_TAB_ID.with(|c| c.set(Some(tid)));
            DRAG_LAST_Y.with(|c| c.set(pt.y));
        }
    } else if msg == WM_MOUSEMOVE {
        if let Some(tid) = DRAG_TAB_ID.with(|c| c.get())
            && unsafe { (GetKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
        {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
            }
            let dy = pt.y - DRAG_LAST_Y.with(|c| c.get());
            if dy.abs() >= dpi(28) {
                let delta = if dy > 0 { 1 } else { -1 };
                DRAG_LAST_Y.with(|c| c.set(pt.y));
                tabs::move_tab_by(tid, delta);
            }
        }
    } else if msg == WM_LBUTTONUP {
        DRAG_TAB_ID.with(|c| c.set(None));
    }
    if msg == WM_MBUTTONUP {
        if let Some(tid) = tab_id_for_button(hwnd) {
            tabs::close_tab(tid);
        }
        return 0;
    }
    if msg == WM_RBUTTONUP {
        if let Some(tid) = tab_id_for_button(hwnd) {
            let main_hwnd = tabs::with_state(|s| s.main_hwnd);
            show_tab_context_menu(main_hwnd, tid);
        }
        return 0;
    }
    if msg == WM_MOUSEWHEEL {
        let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
        if scroll_tab_rail(delta) {
            return 0;
        }
    }
    let orig = ORIG_TAB_BTN_PROC.with(|c| c.get());
    if orig == 0 {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let orig_fn: WNDPROC = unsafe { std::mem::transmute(orig) };
    unsafe { CallWindowProcW(orig_fn, hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn address_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_SETFOCUS {
        let url = tabs::with_state(|s| {
            s.manager
                .active_tab()
                .and_then(|id| s.manager.get(id))
                .map(|t| t.url.clone())
                .unwrap_or_default()
        });
        let full = crate::config::display_url_for_address_bar(&url);
        let wide = to_wide(full);
        SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(true));
        unsafe {
            SetWindowTextW(hwnd, wide.as_ptr());
            SendMessageW(hwnd, EM_SETSEL, 0, -1isize);
        }
        SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(false));
    } else if msg == WM_KILLFOCUS {
        crate::popups::hide_autocomplete();
        sync_address_bar(true);
    } else if msg == WM_KEYDOWN {
        let vk = (wparam & 0xFFFF) as u16;
        if vk == VK_DOWN && crate::popups::is_autocomplete_open() {
            if let Some(url) = crate::popups::autocomplete_move_selection(1) {
                let wide = to_wide(&url);
                // EM_SETSEL indexes UTF-16 units, not UTF-8 bytes.
                let caret = wide.len().saturating_sub(1) as isize;
                SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(true));
                unsafe {
                    SetWindowTextW(hwnd, wide.as_ptr());
                    SendMessageW(hwnd, EM_SETSEL, caret as WPARAM, caret as LPARAM);
                }
                SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(false));
            }
            return 0;
        }
        if vk == VK_UP && crate::popups::is_autocomplete_open() {
            if let Some(url) = crate::popups::autocomplete_move_selection(-1) {
                let wide = to_wide(&url);
                // EM_SETSEL indexes UTF-16 units, not UTF-8 bytes.
                let caret = wide.len().saturating_sub(1) as isize;
                SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(true));
                unsafe {
                    SetWindowTextW(hwnd, wide.as_ptr());
                    SendMessageW(hwnd, EM_SETSEL, caret as WPARAM, caret as LPARAM);
                }
                SUPPRESS_ADDR_EN_CHANGE.with(|c| c.set(false));
            }
            return 0;
        }
        if vk == VK_ESCAPE && crate::popups::is_autocomplete_open() {
            crate::popups::hide_autocomplete();
            return 0;
        }
        if vk == VK_RETURN {
            let selected = crate::popups::autocomplete_selected_url();
            crate::popups::hide_autocomplete();
            let text = selected.unwrap_or_else(|| read_window_text(hwnd));
            tabs::navigate_active_tab(&text);
            sync_address_bar(true);
            return 0;
        }
        if vk == VK_A && is_ctrl_pressed() && !is_shift_pressed() {
            unsafe {
                SendMessageW(hwnd, EM_SETSEL, 0, -1);
            }
            return 0;
        }
        if handle_shortcut(wparam) {
            return 0;
        }
    } else if msg == WM_CHAR && (wparam & 0xFFFF) as u16 == VK_RETURN {
        return 0;
    }

    let orig = ORIG_EDIT_WNDPROC.with(|cell| cell.get());
    unsafe { CallWindowProcW(orig, hwnd, msg, wparam, lparam) }
}

fn handle_shortcut(wparam: WPARAM) -> bool {
    let vk = (wparam & 0xFFFF) as u16;
    if vk == VK_F6 {
        cycle_chrome_focus(!is_shift_pressed());
        return true;
    }
    if vk == VK_F5 {
        tabs::reload_active();
        return true;
    }
    if vk == VK_F11 {
        toggle_fullscreen();
        return true;
    }
    if is_ctrl_pressed() && !is_shift_pressed() && vk == VK_OEM_2 {
        tabs::open_new_tab(Some("vela://shortcuts"));
        return true;
    }
    if is_ctrl_pressed() && !is_shift_pressed() && vk == VK_P {
        tabs::print_active_tab();
        return true;
    }
    if vk == VK_ESCAPE && CONTENT_FULLSCREEN.with(|c| c.get()) {
        tabs::exit_active_dom_fullscreen();
        set_content_fullscreen(false);
        return true;
    }
    if vk == VK_ESCAPE && FIND_BAR_OPEN.with(|c| c.get()) {
        toggle_find_bar(false);
        return true;
    }
    if !is_ctrl_pressed() || is_onboarding_mode() {
        return false;
    }
    if is_shift_pressed() {
        return match vk {
            VK_A => {
                let main_hwnd = tabs::with_state(|s| s.main_hwnd);
                crate::popups::show_tab_search(main_hwnd, current_dpi());
                true
            }
            VK_E => {
                tabs::toggle_allowlist_active();
                true
            }
            VK_S => {
                tabs::save_active_tab_as_pdf();
                true
            }
            VK_P => {
                tabs::toggle_pin_active();
                true
            }
            VK_K => {
                tabs::kill_agent_server();
                true
            }
            VK_T => {
                tabs::reopen_closed_tab();
                true
            }
            VK_N => {
                tabs::spawn_private_window();
                true
            }
            VK_TAB => {
                tabs::cycle_tab(false);
                true
            }
            _ => false,
        };
    }
    if (VK_1..=VK_9).contains(&vk) {
        tabs::switch_to_tab_index((vk - VK_1 + 1) as usize);
        return true;
    }
    match vk {
        VK_T => {
            tabs::open_new_tab(None);
            true
        }
        VK_W => {
            tabs::close_active_tab();
            true
        }
        VK_B => {
            toggle_rail_collapsed();
            true
        }
        VK_K => {
            let main_hwnd = tabs::with_state(|s| s.main_hwnd);
            crate::popups::show_tab_search(main_hwnd, current_dpi());
            true
        }
        VK_L => {
            // Always focus the address bar (Ctrl+L), regardless of rail state.
            focus_address_bar();
            true
        }
        VK_D => {
            let _ = tabs::toggle_bookmark_active();
            true
        }
        VK_M => {
            tabs::toggle_mute_active();
            true
        }
        VK_F => {
            toggle_find_bar(true);
            true
        }
        VK_TAB => {
            tabs::cycle_tab(true);
            true
        }
        VK_OEM_PLUS | VK_ADD => {
            tabs::adjust_zoom_active(0.5);
            true
        }
        VK_OEM_MINUS | VK_SUBTRACT => {
            tabs::adjust_zoom_active(-0.5);
            true
        }
        VK_0 => {
            tabs::reset_zoom_active();
            true
        }
        _ => false,
    }
}

pub fn toggle_find_bar(open: bool) {
    FIND_BAR_OPEN.with(|c| c.set(open));
    if !open {
        tabs::stop_find_active_tab();
    }
    layout_chrome_and_browser();
    if open {
        let edit = FIND_BAR_HWND.with(|c| c.get());
        if !edit.is_null() {
            unsafe {
                SetFocus(edit);
                SendMessageW(edit, EM_SETSEL, 0, -1);
            }
        }
    }
}

pub fn update_find_status(_tab_id: TabId, _ordinal: i32, _total: i32) {
    // Hooked by OxynFindHandler; reserved for find-bar match counter.
}

fn apply_borderless_state(main_hwnd: HWND, borderless: bool, was_borderless: bool) {
    if main_hwnd.is_null() || borderless == was_borderless {
        return;
    }
    unsafe {
        if borderless {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 820,
            };
            GetWindowRect(main_hwnd, &mut rc);
            SAVED_WINDOW_RECT.with(|c| c.set(rc));
            SAVED_MAXIMIZED.with(|c| c.set(IsZoomed(main_hwnd) != 0));
            let hmon = MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let mon_rc = if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
                mi.rcMonitor
            } else {
                RECT {
                    left: 0,
                    top: 0,
                    right: GetSystemMetrics(SM_CXSCREEN),
                    bottom: GetSystemMetrics(SM_CYSCREEN),
                }
            };
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                main_hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWL_STYLE,
                (WS_POPUP | WS_CLIPCHILDREN | WS_VISIBLE) as isize,
            );
            MoveWindow(
                main_hwnd,
                mon_rc.left,
                mon_rc.top,
                (mon_rc.right - mon_rc.left).max(320),
                (mon_rc.bottom - mon_rc.top).max(240),
                1,
            );
        } else {
            let rc = SAVED_WINDOW_RECT.with(|c| c.get());
            let was_max = SAVED_MAXIMIZED.with(|c| c.get());
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                main_hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWL_STYLE,
                (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE) as isize,
            );
            MoveWindow(
                main_hwnd,
                rc.left,
                rc.top,
                (rc.right - rc.left).max(460),
                (rc.bottom - rc.top).max(320),
                1,
            );
            if was_max {
                ShowWindow(main_hwnd, SW_MAXIMIZE);
            }
        }
        // Style changes only take effect after a frame recalculation.
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
            main_hwnd,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                | windows_sys::Win32::UI::WindowsAndMessaging::SWP_FRAMECHANGED,
        );
    }
}

pub fn set_content_fullscreen(enabled: bool) {
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    let prev_content = CONTENT_FULLSCREEN.with(|c| c.get());
    if prev_content == enabled {
        return;
    }
    let win_fs = WINDOW_FULLSCREEN.with(|c| c.get());
    let was_borderless = prev_content || win_fs;
    CONTENT_FULLSCREEN.with(|c| c.set(enabled));
    let now_borderless = enabled || win_fs;
    if enabled {
        crate::popups::close_all_popups();
    }
    apply_borderless_state(main_hwnd, now_borderless, was_borderless);
    layout_chrome_and_browser();
    if !enabled {
        sync_tab_bar();
        sync_chrome_ui();
    } else {
        let active_child = tabs::with_state(|s| {
            s.manager
                .active_tab()
                .and_then(|id| s.runtime.get(&id))
                .and_then(|r| r.hwnd)
        });
        if let Some(child) = active_child
            && !child.is_null()
        {
            unsafe {
                SetFocus(child);
            }
        }
    }
}

fn toggle_fullscreen() {
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if main_hwnd.is_null() {
        return;
    }
    let prev_win = WINDOW_FULLSCREEN.with(|c| c.get());
    let content_fs = CONTENT_FULLSCREEN.with(|c| c.get());
    let was_borderless = prev_win || content_fs;
    let next_win = !prev_win;
    WINDOW_FULLSCREEN.with(|c| c.set(next_win));
    let now_borderless = next_win || content_fs;
    apply_borderless_state(main_hwnd, now_borderless, was_borderless);
    layout_chrome_and_browser();
}

pub fn confirm_yes_no(title: &str, message: &str) -> bool {
    let parent = tabs::with_state(|s| s.main_hwnd);
    let t = to_wide(title);
    let m = to_wide(message);
    let res = unsafe {
        MessageBoxW(
            parent,
            m.as_ptr(),
            t.as_ptr(),
            MB_YESNO | MB_ICONINFORMATION | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    res == IDYES
}

pub fn focus_address_bar() {
    let addr = tabs::with_state(|s| s.toolbar.address);
    if !addr.is_null() {
        unsafe {
            SetFocus(addr);
            SendMessageW(addr, EM_SETSEL, 0, -1);
        }
    }
}

fn is_ctrl_pressed() -> bool {
    unsafe { (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0 }
}

fn is_shift_pressed() -> bool {
    unsafe { (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0 }
}

fn read_window_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..copied.max(0) as usize])
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Renders owner-drawn tab buttons with distinct visual indicators for active, `[AI]`,
/// slept, and pinned tabs (beyond text prefixes alone).
fn current_palette() -> crate::theme::ThemePalette {
    let mode = tabs::with_state(|s| s.config.theme);
    crate::theme::ThemePalette::for_mode(mode)
}

pub fn refresh_theme_ui() {
    tabs::sync_shared_ui_snapshot();
    tabs::sync_web_color_scheme();
    tabs::with_state(|s| {
        if !s.main_hwnd.is_null() {
            crate::theme::apply_window_titlebar_theme(s.main_hwnd, s.config.theme.is_dark());
            unsafe {
                InvalidateRect(s.main_hwnd, ptr::null(), 1);
            }
        }
        for h in [
            s.toolbar.back,
            s.toolbar.forward,
            s.toolbar.reload,
            s.toolbar.security,
            s.toolbar.address,
            s.toolbar.shield,
            s.toolbar.agent,
            s.toolbar.menu,
            s.toolbar.new_tab,
        ] {
            if !h.is_null() {
                unsafe {
                    InvalidateRect(h, ptr::null(), 1);
                }
            }
        }
        for w in &s.tab_widgets {
            if !w.select_btn.is_null() {
                unsafe {
                    InvalidateRect(w.select_btn, ptr::null(), 1);
                }
            }
            if !w.close_btn.is_null() {
                unsafe {
                    InvalidateRect(w.close_btn, ptr::null(), 1);
                }
            }
        }
    });
}

fn split_menu_shortcut(raw: &str) -> (String, Option<String>) {
    if let Some((label, sc)) = raw.split_once('\t') {
        (label.to_string(), Some(sc.to_string()))
    } else {
        (raw.to_string(), None)
    }
}

fn show_tab_context_menu(parent: HWND, tab_id: TabId) {
    use crate::icons::Icon;
    use crate::popups::MenuRow;

    let Some((is_pinned, is_muted)) =
        tabs::with_state(|s| s.manager.get(tab_id).map(|t| (t.pinned, t.muted)))
    else {
        return;
    };

    let items = vec![
        MenuRow::Action {
            label: if is_pinned {
                "Unpin Tab".to_string()
            } else {
                "Pin Tab".to_string()
            },
            shortcut: Some("Ctrl+Shift+P".to_string()),
            icon: Some(Icon::Pin),
            enabled: true,
            checked: is_pinned,
            on_click: Box::new(move || tabs::toggle_pin_tab(tab_id)),
        },
        MenuRow::Action {
            label: "Duplicate Tab".to_string(),
            shortcut: None,
            icon: Some(Icon::Plus),
            enabled: true,
            checked: false,
            on_click: Box::new(move || tabs::duplicate_tab(tab_id)),
        },
        MenuRow::Action {
            label: if is_muted {
                "Unmute Tab".to_string()
            } else {
                "Mute Tab".to_string()
            },
            shortcut: None,
            icon: Some(Icon::VolumeX),
            enabled: true,
            checked: is_muted,
            on_click: Box::new(move || tabs::toggle_mute_tab(tab_id)),
        },
        MenuRow::Separator,
        MenuRow::Action {
            label: "Close Other Tabs".to_string(),
            shortcut: None,
            icon: None,
            enabled: true,
            checked: false,
            on_click: Box::new(move || tabs::close_other_tabs(tab_id)),
        },
        MenuRow::Action {
            label: "Close Tab".to_string(),
            shortcut: Some("Ctrl+W".to_string()),
            icon: Some(Icon::Close),
            enabled: true,
            checked: false,
            on_click: Box::new(move || tabs::close_tab(tab_id)),
        },
    ];

    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
    }
    crate::popups::show_popup_menu(parent, pt.x, pt.y, 236, false, current_dpi(), items);
}

fn show_shield_popover(parent: HWND) {
    use crate::icons::Icon;
    use crate::popups::MenuRow;

    let (shield_btn, host, blocked, allowlisted, block_3p) = tabs::with_state(|s| {
        let active = s.manager.active_tab();
        let (url, blk) = active
            .and_then(|id| s.manager.get(id))
            .map(|t| (t.url.clone(), t.blocked_count))
            .unwrap_or_default();
        let host = oxyn_adblock::extract_host(&url).unwrap_or_default();
        let al = !host.is_empty()
            && s.config
                .allowlist
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&host));
        (
            s.toolbar.shield,
            host,
            blk,
            al,
            s.config.block_third_party_cookies,
        )
    });

    let pal = current_palette();
    let mut items = Vec::new();
    if host.is_empty() {
        items.push(MenuRow::Header {
            title: "Vela internal page".to_string(),
            subtitle: Some("Protected locally".to_string()),
            icon: Some(Icon::ShieldCheck),
            accent_color: Some(pal.success),
        });
    } else {
        items.push(MenuRow::Header {
            title: host.clone(),
            subtitle: Some(if allowlisted {
                format!("Blocker paused on site ({blocked} blocked)")
            } else {
                format!("{blocked} trackers & ads blocked")
            }),
            icon: Some(if allowlisted {
                Icon::ShieldOff
            } else {
                Icon::ShieldCheck
            }),
            accent_color: Some(if allowlisted {
                pal.warning
            } else {
                pal.success
            }),
        });
        items.push(MenuRow::Action {
            label: if allowlisted {
                "Enable blocker on this site".to_string()
            } else {
                "Disable blocker on this site".to_string()
            },
            shortcut: Some("Ctrl+Shift+E".to_string()),
            icon: Some(if allowlisted {
                Icon::ShieldCheck
            } else {
                Icon::ShieldOff
            }),
            enabled: true,
            checked: !allowlisted,
            on_click: Box::new(tabs::toggle_allowlist_active),
        });
    }
    items.push(MenuRow::Separator);
    items.push(MenuRow::Info {
        label: if block_3p {
            "Third-party cookies: Blocked".to_string()
        } else {
            "Third-party cookies: Allowed".to_string()
        },
    });
    items.push(MenuRow::Action {
        label: "Ad blocking & privacy settings...".to_string(),
        shortcut: None,
        icon: Some(Icon::Settings),
        enabled: true,
        checked: false,
        on_click: Box::new(|| tabs::open_new_tab(Some("vela://settings#adblock"))),
    });

    let mut pt = POINT { x: 0, y: 0 };
    if !shield_btn.is_null() {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetWindowRect(shield_btn, &mut rc);
        }
        pt.x = rc.right;
        pt.y = rc.bottom + dpi(4);
    } else {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        }
    }
    crate::popups::show_popup_menu(parent, pt.x, pt.y, 286, true, current_dpi(), items);
}

fn show_main_menu(parent: HWND) {
    use crate::icons::Icon;
    use crate::popups::MenuRow;

    let (menu_btn, agent_on, is_pinned, is_ai_tab, sandbox_on, locale) = tabs::with_state(|s| {
        let active_id = s.manager.active_tab();
        let pinned = active_id
            .and_then(|id| s.manager.get(id))
            .is_some_and(|t| t.pinned);
        let ai_tab = active_id
            .and_then(|id| s.runtime.get(&id))
            .is_some_and(|r| r.agent_controlled);
        (
            s.toolbar.menu,
            s.agent_handle.is_some(),
            pinned,
            ai_tab,
            s.sandbox_active,
            s.config.locale.clone(),
        )
    });
    let tr = crate::i18n::strings_for_code(&locale);
    let closed_recent = tabs::recently_closed_tabs(10);

    let action = |raw: &str, icon: Option<Icon>, checked: bool, f: Box<dyn FnOnce()>| {
        let (label, shortcut) = split_menu_shortcut(raw);
        MenuRow::Action {
            label,
            shortcut,
            icon,
            enabled: true,
            checked,
            on_click: f,
        }
    };

    let mut recent_sub_items = Vec::new();
    if !closed_recent.is_empty() {
        recent_sub_items.push(action(
            tr.menu_reopen_closed,
            Some(Icon::History),
            false,
            Box::new(tabs::reopen_closed_tab),
        ));
        recent_sub_items.push(MenuRow::Separator);
        for (idx, entry) in closed_recent.iter().enumerate() {
            let title = if entry.title.trim().is_empty() {
                entry.url.clone()
            } else {
                entry.title.clone()
            };
            let host = oxyn_adblock::extract_host(&entry.url);
            recent_sub_items.push(MenuRow::Action {
                label: title,
                shortcut: host,
                icon: Some(Icon::Globe),
                enabled: true,
                checked: false,
                on_click: Box::new(move || tabs::reopen_closed_tab_at(idx)),
            });
        }
    }

    let mut items = vec![
        action(
            tr.menu_new_tab,
            Some(Icon::Plus),
            false,
            Box::new(|| tabs::open_new_tab(None)),
        ),
        action(
            tr.menu_new_private,
            Some(Icon::Lock),
            false,
            Box::new(tabs::spawn_private_window),
        ),
        action(
            tr.menu_search_tabs,
            Some(Icon::Search),
            false,
            Box::new(move || {
                crate::popups::show_tab_search(parent, current_dpi());
            }),
        ),
        MenuRow::Submenu {
            label: tr.menu_recently_closed.to_string(),
            icon: Some(Icon::History),
            enabled: !recent_sub_items.is_empty(),
            items: recent_sub_items,
        },
        MenuRow::Separator,
        action(
            tr.menu_bookmark_page,
            Some(Icon::Bookmark),
            false,
            Box::new(|| {
                let _ = tabs::toggle_bookmark_active();
            }),
        ),
        action(
            tr.nav_bookmarks,
            Some(Icon::Bookmark),
            false,
            Box::new(|| tabs::open_new_tab(Some("vela://bookmarks"))),
        ),
        action(
            tr.nav_history,
            Some(Icon::History),
            false,
            Box::new(|| tabs::open_new_tab(Some("vela://history"))),
        ),
        action(
            tr.nav_downloads,
            Some(Icon::Download),
            false,
            Box::new(|| tabs::open_new_tab(Some("vela://downloads"))),
        ),
        MenuRow::Separator,
        action(
            tr.menu_save_pdf,
            Some(Icon::FileText),
            false,
            Box::new(tabs::save_active_tab_as_pdf),
        ),
        action(
            tr.menu_print,
            Some(Icon::FileText),
            false,
            Box::new(tabs::print_active_tab),
        ),
        MenuRow::Separator,
        action(
            if is_pinned {
                tr.menu_unpin_tab
            } else {
                tr.menu_pin_tab
            },
            Some(Icon::Pin),
            is_pinned,
            Box::new(tabs::toggle_pin_active),
        ),
        action(
            if is_ai_tab {
                tr.menu_unshare_ai
            } else {
                tr.menu_share_ai
            },
            Some(Icon::Bot),
            is_ai_tab,
            Box::new(tabs::toggle_share_active_tab),
        ),
    ];

    if agent_on {
        let paused = tabs::is_agent_task_paused();
        items.push(action(
            tr.menu_copy_token,
            Some(Icon::Lock),
            false,
            Box::new(tabs::copy_agent_token_to_clipboard),
        ));
        items.push(action(
            if paused {
                tr.menu_resume_ai
            } else {
                tr.menu_pause_ai
            },
            Some(Icon::Pause),
            paused,
            Box::new(|| {
                let _ = tabs::toggle_pause_agent_task();
            }),
        ));
        items.push(action(
            tr.menu_stop_ai,
            Some(Icon::Stop),
            false,
            Box::new(|| {
                let _ = tabs::stop_agent_task();
            }),
        ));
    }

    items.push(action(
        tr.menu_audit_log,
        Some(Icon::FileText),
        false,
        Box::new(tabs::show_audit_log_dialog),
    ));
    items.push(action(
        if sandbox_on {
            tr.sandbox_active
        } else {
            tr.sandbox_off
        },
        Some(Icon::ShieldCheck),
        sandbox_on,
        Box::new(move || {
            let msg = if tabs::is_sandbox_active() {
                "CEF Windows sandbox is ACTIVE (launched via bootstrap.exe)."
            } else {
                "CEF sandbox is DISABLED (--no-sandbox / unbundled dev build). Do not browse untrusted sites."
            };
            show_info_dialog("Vela Sandbox Status", msg);
        }),
    ));
    items.push(MenuRow::Separator);
    items.push(action(
        tr.nav_settings,
        Some(Icon::Settings),
        false,
        Box::new(|| tabs::open_new_tab(Some("vela://settings"))),
    ));
    items.push(action(
        tr.menu_about,
        Some(Icon::Info),
        false,
        Box::new(|| tabs::open_new_tab(Some("vela://about"))),
    ));
    items.push(action(
        tr.menu_crash_folder,
        Some(Icon::AlertTriangle),
        false,
        Box::new(crate::crash::open_crash_folder),
    ));

    let mut pt = POINT { x: 0, y: 0 };
    if !menu_btn.is_null() {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetWindowRect(menu_btn, &mut rc);
        }
        pt.x = rc.right;
        pt.y = rc.bottom + dpi(4);
    } else {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        }
    }
    crate::popups::show_popup_menu(parent, pt.x, pt.y, 274, true, current_dpi(), items);
}

fn draw_focus_ring(hdc: HDC, rc: &RECT, color: u32) {
    let inner = RECT {
        left: rc.left + 1,
        top: rc.top + 1,
        right: (rc.right - 1).max(rc.left + 1),
        bottom: (rc.bottom - 1).max(rc.top + 1),
    };
    unsafe {
        let brush = CreateSolidBrush(color);
        FrameRect(hdc, rc, brush);
        FrameRect(hdc, &inner, brush);
        DeleteObject(brush);
    }
}

fn cycle_chrome_focus(forward: bool) {
    let controls: Vec<HWND> = tabs::with_state(|s| {
        let mut list = Vec::new();
        for w in &s.tab_widgets {
            if !w.select_btn.is_null() {
                list.push(w.select_btn);
            }
        }
        for h in [
            s.toolbar.new_tab,
            s.toolbar.back,
            s.toolbar.forward,
            s.toolbar.reload,
            s.toolbar.security,
            s.toolbar.address,
            s.toolbar.shield,
            s.toolbar.agent,
            s.toolbar.menu,
        ] {
            if !h.is_null() {
                list.push(h);
            }
        }
        if let Some(child) = s
            .manager
            .active_tab()
            .and_then(|id| s.runtime.get(&id))
            .and_then(|r| r.hwnd)
            && !child.is_null()
        {
            list.push(child);
        }
        list
    });
    if controls.is_empty() {
        return;
    }
    let focused = unsafe { GetFocus() };
    let next_idx = match controls.iter().position(|&h| h == focused) {
        Some(i) if forward => (i + 1) % controls.len(),
        Some(i) => (i + controls.len() - 1) % controls.len(),
        None if forward => 0,
        None => controls.len() - 1,
    };
    unsafe {
        SetFocus(controls[next_idx]);
    }
}

fn draw_owner_control(dis: &DRAWITEMSTRUCT) -> bool {
    let ctl_id = dis.CtlID as u16;
    if (ID_TAB_SELECT_BASE..ID_TAB_SELECT_BASE + TAB_ID_STRIDE).contains(&ctl_id) {
        return draw_owner_tab_button(dis, ctl_id);
    }
    draw_owner_toolbar_button(dis, ctl_id)
}

fn draw_rounded_surface(hdc: HDC, rc: &RECT, bg: u32, border: u32, radius_px: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, border);
        let brush = CreateSolidBrush(bg);
        let old_pen = SelectObject(hdc, pen);
        let old_brush = SelectObject(hdc, brush);
        let d = (radius_px * 2).max(2);
        RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, d, d);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

fn draw_owner_toolbar_button(dis: &DRAWITEMSTRUCT, ctl_id: u16) -> bool {
    use crate::icons::{Icon, draw_icon_gdi};

    let pal = current_palette();
    let font = tabs::with_state(|s| s.toolbar.font);
    let is_disabled = (dis.itemState & ODS_DISABLED) != 0;
    let is_pressed = (dis.itemState & ODS_SELECTED) != 0;
    let is_hovered = crate::uia::is_hovered(dis.hwndItem);
    let agent_on = tabs::is_agent_running();
    let is_close_btn = (ID_TAB_CLOSE_BASE..ID_TAB_CLOSE_BASE + TAB_ID_STRIDE).contains(&ctl_id);

    let text = read_window_text(dis.hwndItem);
    let is_dock_btn = !RAIL_COLLAPSED.with(|c| c.get())
        && matches!(
            ctl_id,
            ID_BTN_SHIELD | ID_BTN_AGENT | ID_BTN_SETTINGS | ID_BTN_MENU
        );
    let rest_bg = if is_dock_btn {
        pal.bg_address
    } else {
        pal.bg_chrome
    };
    let (bg_color, border_color, fg_color) = if ctl_id == ID_BTN_AGENT && agent_on {
        let active_bg = if is_pressed {
            pal.bg_toolbar_btn_pressed
        } else if is_hovered {
            pal.bg_toolbar_btn_hover
        } else {
            pal.bg_tab_active
        };
        (active_bg, pal.accent, pal.accent)
    } else if ctl_id == ID_BTN_SECURITY {
        let sec_col = match text.as_str() {
            "HTTPS" => pal.success,
            "HTTP" => pal.warning,
            _ => pal.accent,
        };
        let bg = if is_pressed {
            pal.bg_toolbar_btn_pressed
        } else if is_hovered {
            pal.bg_toolbar_btn_hover
        } else {
            pal.bg_chrome
        };
        (bg, bg, sec_col)
    } else if is_close_btn {
        let bg = if is_pressed {
            pal.bg_toolbar_btn_pressed
        } else if is_hovered {
            pal.bg_toolbar_btn_hover
        } else {
            pal.bg_chrome
        };
        (
            bg,
            bg,
            if is_hovered {
                pal.text_primary
            } else {
                pal.text_muted
            },
        )
    } else {
        let bg = if is_pressed {
            pal.bg_toolbar_btn_pressed
        } else if is_hovered {
            pal.bg_toolbar_btn_hover
        } else {
            rest_bg
        };
        let border = if is_hovered || is_pressed {
            pal.border
        } else {
            rest_bg
        };
        let fg = if is_disabled {
            pal.text_muted
        } else if ctl_id == ID_BTN_SHIELD {
            if text.starts_with("Off") {
                pal.text_muted
            } else {
                pal.success
            }
        } else {
            pal.text_primary
        };
        (bg, border, fg)
    };

    let inner = RECT {
        left: dis.rcItem.left + 1,
        top: dis.rcItem.top + 1,
        right: (dis.rcItem.right - 1).max(dis.rcItem.left + 2),
        bottom: (dis.rcItem.bottom - 1).max(dis.rcItem.top + 2),
    };
    let is_recover_primary = ctl_id == ID_RECOVER_RESTORE;
    let is_recover_dismiss = ctl_id == ID_RECOVER_DISMISS;
    let (bg_color, border_color, fg_color) = if is_recover_primary {
        let bg = if is_pressed {
            pal.border_active
        } else {
            pal.accent
        };
        (bg, pal.accent, pal.text_on_accent)
    } else if is_recover_dismiss {
        let bg = if is_pressed {
            pal.bg_toolbar_btn_pressed
        } else if is_hovered {
            pal.bg_toolbar_btn_hover
        } else {
            pal.bg_tab_pinned
        };
        (bg, pal.border, pal.text_primary)
    } else {
        (bg_color, border_color, fg_color)
    };

    let icon_opt = if is_close_btn {
        Some(Icon::Close)
    } else {
        match ctl_id {
            ID_BTN_BACK => Some(Icon::ArrowLeft),
            ID_BTN_FORWARD => Some(Icon::ArrowRight),
            ID_BTN_RELOAD => {
                // While the active tab is loading the button's text is "X" (Stop).
                if text == "X" {
                    Some(Icon::Stop)
                } else {
                    Some(Icon::RotateCw)
                }
            }
            ID_BTN_NEW_TAB => Some(Icon::Plus),
            ID_BTN_MENU => Some(Icon::Menu),
            ID_BTN_RAIL_TOGGLE => Some(Icon::Menu),
            ID_BTN_SETTINGS => Some(Icon::Settings),
            ID_BTN_AGENT => Some(Icon::Bot),
            ID_BTN_SECURITY => Some(match text.as_str() {
                "HTTPS" => Icon::Lock,
                "HTTP" => Icon::AlertTriangle,
                _ => Icon::Home,
            }),
            ID_BTN_SHIELD => {
                if text.starts_with("Off") {
                    Some(Icon::ShieldOff)
                } else {
                    Some(Icon::ShieldCheck)
                }
            }
            _ => None,
        }
    };

    let outer_bg = if is_recover_primary || is_recover_dismiss {
        pal.bg_tab_pinned
    } else {
        rest_bg
    };

    let drawn_d2d = crate::d2d::paint_dc(dis.hDC, &dis.rcItem, |c| {
        c.fill_rect(&dis.rcItem, outer_bg, 1.0);
        c.fill_rounded_rect(
            &inner,
            dpi(crate::tokens::RADIUS_MD) as f32,
            bg_color,
            if border_color != bg_color {
                Some((border_color, 1.0))
            } else {
                None
            },
        );
        if (dis.itemState & ODS_FOCUS) != 0 {
            c.draw_focus_ring(&dis.rcItem, pal.border_active, dpi(crate::tokens::RADIUS_MD) as f32);
        }
        if ctl_id == ID_WIN_MIN || ctl_id == ID_WIN_MAX || ctl_id == ID_WIN_CLOSE {
            let glyph = match ctl_id {
                ID_WIN_MIN => "\u{2014}",
                ID_WIN_MAX => "\u{25A1}",
                _ => "\u{2715}",
            };
            let cap_bg = if ctl_id == ID_WIN_CLOSE && (is_hovered || is_pressed) {
                0x002311E8
            } else if is_pressed {
                pal.bg_toolbar_btn_pressed
            } else if is_hovered {
                pal.bg_toolbar_btn_hover
            } else {
                pal.bg_chrome
            };
            let cap_fg = if ctl_id == ID_WIN_CLOSE && (is_hovered || is_pressed) {
                0x00FFFFFF
            } else {
                pal.text_muted
            };
            c.fill_rounded_rect(&inner, dpi(crate::tokens::RADIUS_MD) as f32, cap_bg, None);
            c.draw_text(
                glyph,
                &inner,
                dpi(12) as f32,
                false,
                cap_fg,
                crate::d2d::TextAlign::Center,
            );
        } else if ctl_id == ID_BTN_NEW_TAB && (inner.right - inner.left) > dpi(90) {
            let ic_rc = RECT {
                left: inner.left + dpi(8),
                top: inner.top,
                right: inner.left + dpi(26),
                bottom: inner.bottom,
            };
            c.draw_icon(&ic_rc, Icon::Plus, pal.text_muted, dpi(14) as f32);
            let lbl_rc = RECT {
                left: inner.left + dpi(30),
                top: inner.top,
                right: inner.right - dpi(6),
                bottom: inner.bottom,
            };
            c.draw_text(
                "New Tab",
                &lbl_rc,
                dpi(12) as f32,
                false,
                pal.text_muted,
                crate::d2d::TextAlign::Left,
            );
        } else if ctl_id == ID_BTN_SHIELD {
            let count_str: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
            let has_count = !count_str.is_empty() && count_str != "0";
            let icon_rc = if has_count {
                RECT {
                    left: inner.left + dpi(2),
                    top: inner.top,
                    right: inner.left + dpi(22),
                    bottom: inner.bottom,
                }
            } else {
                inner
            };
            if let Some(ic) = icon_opt {
                c.draw_icon(&icon_rc, ic, fg_color, dpi(15) as f32);
            }
            if has_count {
                let cnt_rc = RECT {
                    left: inner.left + dpi(20),
                    top: inner.top,
                    right: inner.right - dpi(2),
                    bottom: inner.bottom,
                };
                c.draw_text(
                    &count_str,
                    &cnt_rc,
                    dpi(11) as f32,
                    true,
                    pal.text_primary,
                    crate::d2d::TextAlign::Center,
                );
            }
        } else if let Some(ic) = icon_opt {
            let sz = if is_close_btn { dpi(12) } else { dpi(16) };
            c.draw_icon(&inner, ic, fg_color, sz as f32);
        } else {
            c.draw_text(
                &text,
                &inner,
                dpi(12) as f32,
                is_recover_primary,
                fg_color,
                crate::d2d::TextAlign::Center,
            );
        }
    });
    if drawn_d2d {
        return true;
    }

    unsafe {
        let chrome_brush = CreateSolidBrush(outer_bg);
        FillRect(dis.hDC, &dis.rcItem, chrome_brush);
        DeleteObject(chrome_brush);
    }

    draw_rounded_surface(
        dis.hDC,
        &inner,
        bg_color,
        border_color,
        crate::tokens::RADIUS_MD,
    );

    if (dis.itemState & ODS_FOCUS) != 0 {
        draw_focus_ring(dis.hDC, &dis.rcItem, pal.border_active);
    }

    if ctl_id == ID_BTN_SHIELD {
        let count_str: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        let has_count = !count_str.is_empty() && count_str != "0";
        let icon_rc = if has_count {
            RECT {
                left: inner.left + 2,
                top: inner.top,
                right: inner.left + 22,
                bottom: inner.bottom,
            }
        } else {
            inner
        };
        if let Some(ic) = icon_opt {
            draw_icon_gdi(dis.hDC, &icon_rc, ic, fg_color, 15);
        }
        if has_count {
            unsafe {
                let mut cnt_w = to_wide(&count_str);
                let mut cnt_rc = RECT {
                    left: inner.left + 21,
                    top: inner.top,
                    right: inner.right - 2,
                    bottom: inner.bottom,
                };
                let old_font = if font != 0 {
                    SelectObject(dis.hDC, font as *mut _)
                } else {
                    ptr::null_mut()
                };
                SetBkMode(dis.hDC, TRANSPARENT as i32);
                SetTextColor(dis.hDC, pal.text_primary);
                DrawTextW(
                    dis.hDC,
                    cnt_w.as_mut_ptr(),
                    (cnt_w.len().saturating_sub(1)) as i32,
                    &mut cnt_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                if !old_font.is_null() {
                    SelectObject(dis.hDC, old_font);
                }
            }
        }
    } else if let Some(ic) = icon_opt {
        let sz = if is_close_btn { 12 } else { 16 };
        draw_icon_gdi(dis.hDC, &inner, ic, fg_color, sz);
    } else {
        unsafe {
            let mut label_w = to_wide(&text);
            let mut text_rc = inner;
            let old_font = if font != 0 {
                SelectObject(dis.hDC, font as *mut _)
            } else {
                ptr::null_mut()
            };
            SetBkMode(dis.hDC, TRANSPARENT as i32);
            SetTextColor(dis.hDC, fg_color);
            DrawTextW(
                dis.hDC,
                label_w.as_mut_ptr(),
                (label_w.len().saturating_sub(1)) as i32,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if !old_font.is_null() {
                SelectObject(dis.hDC, old_font);
            }
        }
    }
    true
}

fn draw_owner_tab_button(dis: &DRAWITEMSTRUCT, ctl_id: u16) -> bool {
    use crate::icons::{Icon, draw_icon_gdi};

    let idx = (ctl_id - ID_TAB_SELECT_BASE) as usize;
    let tab_info = tabs::with_state(|s| {
        let widget = s.tab_widgets.get(idx)?;
        let tab = s.manager.get(widget.id)?;
        let is_active = s.manager.active_tab() == Some(widget.id);
        let (is_ai, is_loading) = s
            .runtime
            .get(&widget.id)
            .map(|r| (r.agent_controlled, r.is_loading))
            .unwrap_or((false, false));
        Some((
            widget.id,
            tab.title.clone(),
            tab.url.clone(),
            is_active,
            tab.pinned,
            tab.muted,
            tab.sleep_state == TabSleepState::Slept,
            is_ai,
            is_loading,
            s.toolbar.font,
        ))
    });
    let Some((
        tab_id,
        title,
        url,
        is_active,
        is_pinned,
        is_muted,
        is_slept,
        is_ai,
        is_loading,
        font,
    )) = tab_info
    else {
        return false;
    };
    let favicon_bmp = tabs::favicon_bitmap_for_tab(tab_id);

    let pal = current_palette();
    let is_hovered = crate::uia::is_hovered(dis.hwndItem);
    let bg_color = if is_ai {
        pal.bg_tab_ai
    } else if is_active {
        pal.bg_tab_active
    } else if is_hovered {
        pal.bg_toolbar_btn_hover
    } else if is_slept {
        pal.bg_tab_slept
    } else if is_pinned {
        pal.bg_tab_pinned
    } else {
        pal.bg_tab_inactive
    };
    let border_color = if is_ai {
        pal.agent_accent
    } else if is_active {
        pal.border
    } else {
        bg_color
    };
    let text_color = if is_slept {
        pal.text_muted
    } else {
        pal.text_primary
    };

    let inner = RECT {
        left: dis.rcItem.left + 1,
        top: dis.rcItem.top + 1,
        right: (dis.rcItem.right - 1).max(dis.rcItem.left + 4),
        bottom: (dis.rcItem.bottom - 1).max(dis.rcItem.top + 4),
    };
    let label = format_tab_label(&title, is_active, is_pinned, is_slept, is_ai);

    let drawn_d2d = crate::d2d::paint_dc(dis.hDC, &dis.rcItem, |c| {
        c.fill_rect(&dis.rcItem, pal.bg_chrome, 1.0);
        c.fill_rounded_rect(
            &inner,
            dpi(crate::tokens::RADIUS_MD) as f32,
            bg_color,
            if border_color != bg_color {
                Some((border_color, 1.0))
            } else {
                None
            },
        );
        if (dis.itemState & ODS_FOCUS) != 0 {
            c.draw_focus_ring(&dis.rcItem, pal.border_active, dpi(crate::tokens::RADIUS_MD) as f32);
        }
        if is_ai {
            let accent = RECT {
                left: inner.left + dpi(2),
                top: inner.top + dpi(7),
                right: (inner.left + dpi(4)).min(inner.right),
                bottom: (inner.bottom - dpi(7)).max(inner.top + dpi(9)),
            };
            c.fill_rounded_rect(&accent, dpi(2) as f32, pal.agent_accent, None);
        }

        let compact_tab = inner.right - inner.left < dpi(64);
        let ic_sz = dpi(14);
        let ic_top = inner.top + ((inner.bottom - inner.top - ic_sz) / 2).max(0);
        let ic_left = if compact_tab {
            inner.left + ((inner.right - inner.left - ic_sz) / 2).max(0)
        } else {
            inner.left + dpi(10)
        };
        let ic_rc = RECT {
            left: ic_left,
            top: ic_top,
            right: ic_left + ic_sz,
            bottom: ic_top + ic_sz,
        };
        let mut text_left = inner.left + dpi(30);

        if is_ai {
            c.draw_icon(&ic_rc, Icon::Bot, pal.agent_accent, dpi(13) as f32);
        } else if is_muted {
            c.draw_icon(&ic_rc, Icon::VolumeX, pal.warning, dpi(13) as f32);
        } else if is_loading {
            c.draw_icon(&ic_rc, Icon::RotateCw, pal.accent, dpi(13) as f32);
        } else if let Some(bmp) = &favicon_bmp {
            c.draw_bgra_bitmap(
                &bmp.bgra,
                bmp.width,
                bmp.height,
                &ic_rc,
                if is_slept { 0.5 } else { 1.0 },
            );
        } else if is_pinned {
            c.draw_icon(&ic_rc, Icon::Pin, pal.accent, dpi(13) as f32);
        } else if is_slept {
            c.draw_icon(&ic_rc, Icon::Moon, pal.text_muted, dpi(13) as f32);
        } else if url.starts_with("vela://") {
            c.draw_icon(&ic_rc, Icon::Home, pal.text_muted, dpi(13) as f32);
        } else {
            c.draw_icon(&ic_rc, Icon::Globe, pal.text_muted, dpi(13) as f32);
        }

        if is_pinned && favicon_bmp.is_some() {
            let dot = RECT {
                left: ic_rc.right - dpi(3),
                top: ic_rc.top - dpi(1),
                right: ic_rc.right + dpi(2),
                bottom: ic_rc.top + dpi(4),
            };
            c.fill_rounded_rect(&dot, dpi(2) as f32, pal.accent, None);
        }

        if !compact_tab {
            let text_rc = RECT {
                left: text_left,
                top: inner.top + 1,
                right: (inner.right - dpi(6)).max(text_left + 8),
                bottom: inner.bottom - 2,
            };
            c.draw_text(
                &label,
                &text_rc,
                dpi(12) as f32,
                is_active,
                text_color,
                crate::d2d::TextAlign::Left,
            );
        }
        let _ = &mut text_left;
    });
    if drawn_d2d {
        return true;
    }

    unsafe {
        let chrome_brush = CreateSolidBrush(pal.bg_chrome);
        FillRect(dis.hDC, &dis.rcItem, chrome_brush);
        DeleteObject(chrome_brush);
    }

    draw_rounded_surface(
        dis.hDC,
        &inner,
        bg_color,
        border_color,
        crate::tokens::RADIUS_MD,
    );

    if (dis.itemState & ODS_FOCUS) != 0 {
        draw_focus_ring(dis.hDC, &dis.rcItem, pal.border_active);
    }

    unsafe {
        if is_ai {
            let accent = RECT {
                left: inner.left + 2,
                top: inner.top + 5,
                right: (inner.left + 5).min(inner.right),
                bottom: (inner.bottom - 5).max(inner.top + 6),
            };
            let ai_brush = CreateSolidBrush(pal.agent_accent);
            FillRect(dis.hDC, &accent, ai_brush);
            DeleteObject(ai_brush);
        }
        if is_active {
            let bottom_bar = RECT {
                left: inner.left + 8,
                top: (inner.bottom - 2).max(inner.top),
                right: (inner.right - 8).max(inner.left + 10),
                bottom: inner.bottom,
            };
            let active_brush = CreateSolidBrush(if is_ai {
                pal.agent_accent
            } else if is_loading {
                pal.warning
            } else {
                pal.accent
            });
            FillRect(dis.hDC, &bottom_bar, active_brush);
            DeleteObject(active_brush);
        }
    }

    let (status_icon, icon_color) = if is_ai {
        (Some(Icon::Bot), pal.agent_accent)
    } else if is_muted {
        (Some(Icon::VolumeX), pal.warning)
    } else if is_loading {
        (Some(Icon::RotateCw), pal.accent)
    } else if is_pinned {
        (Some(Icon::Pin), pal.accent)
    } else if is_slept {
        (Some(Icon::Moon), pal.text_muted)
    } else if url.starts_with("vela://") {
        (Some(Icon::Home), pal.text_muted)
    } else {
        (None, pal.text_muted)
    };

    let mut text_left = inner.left + 10;
    if let Some(ic) = status_icon {
        let icon_rc = RECT {
            left: inner.left + 7,
            top: inner.top,
            right: inner.left + 23,
            bottom: inner.bottom,
        };
        draw_icon_gdi(dis.hDC, &icon_rc, ic, icon_color, 13);
        text_left = inner.left + 26;
    }

    unsafe {
        let label = format_tab_label(&title, is_active, is_pinned, is_slept, is_ai);
        let mut label_w = to_wide(&label);
        let mut text_rc = RECT {
            left: text_left,
            top: inner.top + 1,
            right: (inner.right - 6).max(text_left + 8),
            bottom: inner.bottom - 2,
        };
        let old_font = if font != 0 {
            SelectObject(dis.hDC, font as *mut _)
        } else {
            ptr::null_mut()
        };
        SetBkMode(dis.hDC, TRANSPARENT as i32);
        SetTextColor(dis.hDC, text_color);
        DrawTextW(
            dis.hDC,
            label_w.as_mut_ptr(),
            (label_w.len().saturating_sub(1)) as i32,
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if !old_font.is_null() {
            SelectObject(dis.hDC, old_font);
        }
    }
    true
}

const ID_SET_CHK_ADBLOCK: u16 = 3101;
const ID_SET_LIST_ALLOWLIST: u16 = 3102;
const ID_SET_BTN_REM_ALLOWLIST: u16 = 3103;
const ID_SET_EDIT_SLEEP: u16 = 3104;
const ID_SET_CHK_AGENT: u16 = 3105;
const ID_SET_LIST_AGENT_DOMAINS: u16 = 3106;
const ID_SET_BTN_REM_AGENT_DOM: u16 = 3107;
const ID_SET_BTN_AUDIT: u16 = 3108;
const ID_SET_BTN_SAVE: u16 = 3109;
const ID_SET_BTN_CANCEL: u16 = 3110;

#[derive(Default, Clone, Copy)]
struct SettingsDialogHandles {
    list_allowlist: HWND,
    list_agent_domains: HWND,
}

thread_local! {
    static SETTINGS_DIALOG_REGISTERED: Cell<bool> = const { Cell::new(false) };
    static SETTINGS_DIALOG_DONE: Cell<Option<bool>> = const { Cell::new(None) };
    static SETTINGS_HANDLES: Cell<SettingsDialogHandles> = Cell::new(SettingsDialogHandles::default());
}

pub fn show_settings_dialog() {
    let owner = tabs::with_state(|s| s.main_hwnd);
    let snap = tabs::get_settings_snapshot();
    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide("OxynSettingsDialogClass");

    SETTINGS_DIALOG_REGISTERED.with(|reg| {
        if !reg.get() {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(settings_dialog_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
                hbrBackground: (COLOR_BTNFACE + 1) as HBRUSH,
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            unsafe {
                RegisterClassExW(&wc);
            }
            reg.set(true);
        }
    });

    let dlg_w = 500;
    let dlg_h = 460;
    let (x, y) = unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if !owner.is_null() && GetWindowRect(owner, &mut rect) != 0 {
            let cx = rect.left + (rect.right - rect.left - dlg_w) / 2;
            let cy = rect.top + (rect.bottom - rect.top - dlg_h) / 2;
            (cx.max(0), cy.max(0))
        } else {
            (
                ((GetSystemMetrics(SM_CXSCREEN) - dlg_w) / 2).max(0),
                ((GetSystemMetrics(SM_CYSCREEN) - dlg_h) / 2).max(0),
            )
        }
    };

    SETTINGS_DIALOG_DONE.with(|d| d.set(None));
    let title_w = to_wide("Vela Settings");
    let dlg = unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            class_name.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            dlg_w,
            dlg_h,
            owner,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if dlg.is_null() {
        return;
    }

    let font = unsafe {
        CreateFontW(
            crate::theme::scaled_font_height(-14),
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
            to_wide("Segoe UI").as_ptr(),
        )
    };

    let static_cls = to_wide("STATIC");
    let btn_cls = to_wide("BUTTON");
    let edit_cls = to_wide("EDIT");
    let list_cls = to_wide("LISTBOX");

    let mk = |cls: &[u16], text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: u16| -> HWND {
        let tw = to_wide(text);
        let hw = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                tw.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                dlg,
                id as usize as HMENU,
                hinstance,
                ptr::null(),
            )
        };
        if !hw.is_null() && !font.is_null() {
            unsafe {
                SendMessageW(hw, WM_SETFONT, font as WPARAM, 1);
            }
        }
        hw
    };

    let chk_adblock = mk(
        &btn_cls,
        "Enable ad & tracker blocking (network + cosmetic)",
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        16,
        14,
        450,
        22,
        ID_SET_CHK_ADBLOCK,
    );
    let _ = mk(&static_cls, "Adblock per-site allowlist:", 0, 16, 42, 240, 18, 0);
    let list_allowlist = mk(
        &list_cls,
        "",
        WS_BORDER | WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
        16,
        62,
        340,
        74,
        ID_SET_LIST_ALLOWLIST,
    );
    let _ = mk(
        &btn_cls,
        "Remove",
        WS_TABSTOP | BS_PUSHBUTTON as u32,
        366,
        62,
        100,
        28,
        ID_SET_BTN_REM_ALLOWLIST,
    );

    let _ = mk(
        &static_cls,
        "Tab sleep timeout (seconds, 0 = off):",
        0,
        16,
        148,
        240,
        20,
        0,
    );
    let edit_sleep = mk(
        &edit_cls,
        &snap.sleep_timeout_secs.to_string(),
        WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        264,
        144,
        92,
        24,
        ID_SET_EDIT_SLEEP,
    );
    let _ = mk(
        &static_cls,
        "Pinned tabs: never sleep automatically.",
        0,
        16,
        174,
        440,
        18,
        0,
    );

    let chk_agent = mk(
        &btn_cls,
        "Enable local AI agent MCP server (127.0.0.1)",
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        16,
        204,
        440,
        22,
        ID_SET_CHK_AGENT,
    );
    let _ = mk(
        &static_cls,
        "Agent Always-Allow domains:",
        0,
        16,
        232,
        260,
        18,
        0,
    );
    let list_agent_domains = mk(
        &list_cls,
        "",
        WS_BORDER | WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
        16,
        252,
        340,
        96,
        ID_SET_LIST_AGENT_DOMAINS,
    );
    let _ = mk(
        &btn_cls,
        "Remove",
        WS_TABSTOP | BS_PUSHBUTTON as u32,
        366,
        252,
        100,
        28,
        ID_SET_BTN_REM_AGENT_DOM,
    );

    let _ = mk(
        &btn_cls,
        "View Audit Log...",
        WS_TABSTOP | BS_PUSHBUTTON as u32,
        16,
        372,
        130,
        30,
        ID_SET_BTN_AUDIT,
    );
    let btn_save = mk(
        &btn_cls,
        "Save",
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        276,
        372,
        90,
        30,
        ID_SET_BTN_SAVE,
    );
    let _ = mk(
        &btn_cls,
        "Cancel",
        WS_TABSTOP | BS_PUSHBUTTON as u32,
        376,
        372,
        90,
        30,
        ID_SET_BTN_CANCEL,
    );

    unsafe {
        SendMessageW(
            chk_adblock,
            BM_SETCHECK,
            if snap.adblock_enabled { BST_CHECKED } else { BST_UNCHECKED } as WPARAM,
            0,
        );
        SendMessageW(
            chk_agent,
            BM_SETCHECK,
            if snap.agent_enabled { BST_CHECKED } else { BST_UNCHECKED } as WPARAM,
            0,
        );
        for host in &snap.allowlist {
            let w = to_wide(host);
            SendMessageW(list_allowlist, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
        for dom in &snap.agent_allowed_domains {
            let w = to_wide(dom);
            SendMessageW(list_agent_domains, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
    }

    SETTINGS_HANDLES.with(|h| {
        h.set(SettingsDialogHandles {
            list_allowlist,
            list_agent_domains,
        });
    });

    unsafe {
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        SetForegroundWindow(dlg);
        SetFocus(btn_save);

        let mut msg: MSG = std::mem::zeroed();
        while SETTINGS_DIALOG_DONE.with(|d| d.get().is_none()) {
            let gm = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if gm <= 0 {
                SETTINGS_DIALOG_DONE.with(|d| d.set(Some(false)));
                break;
            }
            if IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let should_save = SETTINGS_DIALOG_DONE.with(|d| d.take()).unwrap_or(false);
        if should_save {
            let adblock_enabled = SendMessageW(chk_adblock, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
            let agent_enabled = SendMessageW(chk_agent, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
            let sleep_text = read_window_text(edit_sleep);
            let sleep_timeout_secs = sleep_text
                .trim()
                .parse::<u64>()
                .unwrap_or(snap.sleep_timeout_secs);
            let allowlist = read_listbox_items(list_allowlist);
            let agent_allowed_domains = read_listbox_items(list_agent_domains);
            tabs::apply_settings_update(tabs::SettingsSnapshot {
                adblock_enabled,
                allowlist,
                sleep_timeout_secs,
                agent_enabled,
                agent_allowed_domains,
            });
        }

        if !owner.is_null() {
            EnableWindow(owner, 1);
        }
        DestroyWindow(dlg);
        if !font.is_null() {
            DeleteObject(font);
        }
        if !owner.is_null() {
            SetForegroundWindow(owner);
        }
    }
}

fn read_listbox_items(list_hwnd: HWND) -> Vec<String> {
    let mut out = Vec::new();
    let count = unsafe { SendMessageW(list_hwnd, LB_GETCOUNT, 0, 0) } as isize;
    for i in 0..count.max(0) {
        let len = unsafe { SendMessageW(list_hwnd, LB_GETTEXTLEN, i as WPARAM, 0) } as isize;
        if len > 0 && len < 4096 {
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = unsafe {
                SendMessageW(
                    list_hwnd,
                    LB_GETTEXT,
                    i as WPARAM,
                    buf.as_mut_ptr() as LPARAM,
                )
            } as usize;
            let s = String::from_utf16_lossy(&buf[..copied.min(buf.len())]);
            if !s.trim().is_empty() {
                out.push(s);
            }
        }
    }
    out
}

unsafe extern "system" fn settings_dialog_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let notify = ((wparam >> 16) & 0xFFFF) as u32;
            if notify != BN_CLICKED {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            let h = SETTINGS_HANDLES.with(|c| c.get());
            match id {
                ID_SET_BTN_REM_ALLOWLIST => {
                    let sel = unsafe { SendMessageW(h.list_allowlist, LB_GETCURSEL, 0, 0) };
                    if sel >= 0 {
                        unsafe {
                            SendMessageW(h.list_allowlist, LB_DELETESTRING, sel as WPARAM, 0);
                        }
                    }
                    return 0;
                }
                ID_SET_BTN_REM_AGENT_DOM => {
                    let sel = unsafe { SendMessageW(h.list_agent_domains, LB_GETCURSEL, 0, 0) };
                    if sel >= 0 {
                        unsafe {
                            SendMessageW(h.list_agent_domains, LB_DELETESTRING, sel as WPARAM, 0);
                        }
                    }
                    return 0;
                }
                ID_SET_BTN_AUDIT => {
                    tabs::show_audit_log_dialog();
                    return 0;
                }
                ID_SET_BTN_SAVE | 1 => {
                    SETTINGS_DIALOG_DONE.with(|d| d.set(Some(true)));
                    return 0;
                }
                ID_SET_BTN_CANCEL | 2 => {
                    SETTINGS_DIALOG_DONE.with(|d| d.set(Some(false)));
                    return 0;
                }
                _ => {}
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            SETTINGS_DIALOG_DONE.with(|d| d.set(Some(false)));
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}


#[cfg(test)]
mod tests {
    use super::format_window_title;

    #[test]
    fn window_title_deduplicates_vela_suffix_and_uses_vela_fallback() {
        assert_eq!(format_window_title("", false, true), "Vela");
        assert_eq!(format_window_title("Vela", false, true), "Vela");
        assert_eq!(
            format_window_title("Welcome to Vela", false, true),
            "Welcome to Vela"
        );
        assert_eq!(
            format_window_title("New Tab - Vela", false, true),
            "New Tab - Vela"
        );
        assert_eq!(
            format_window_title("GitHub", true, false),
            "GitHub - Vela [Private] [UNSANDBOXED]"
        );
    }
}
