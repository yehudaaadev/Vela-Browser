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
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, CreateFontW, CreatePen,
        CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
        DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FW_NORMAL,
        FillRect, FrameRect, HBRUSH, HDC, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
        PS_SOLID, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
    },
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
    UI::{
        Controls::{
            BST_CHECKED, BST_UNCHECKED, DRAWITEMSTRUCT, EM_SETSEL, ODS_DISABLED, ODS_FOCUS,
            ODS_SELECTED, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTTOOLINFOW, TTS_ALWAYSTIP,
            TTS_NOPREFIX,
        },
        Input::KeyboardAndMouse::{
            EnableWindow, GetFocus, GetKeyState, SetFocus, VK_0, VK_1, VK_9, VK_A, VK_ADD,
            VK_CONTROL, VK_D, VK_ESCAPE, VK_F, VK_F5, VK_F6, VK_F11, VK_K, VK_L, VK_N,
            VK_OEM_2, VK_OEM_MINUS, VK_OEM_PLUS, VK_P, VK_RETURN, VK_SHIFT, VK_SUBTRACT, VK_T,
            VK_TAB, VK_W,
        },
        WindowsAndMessaging::{
            AppendMenuW, BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
            BS_OWNERDRAW, BS_PUSHBUTTON, CW_USEDEFAULT, CallWindowProcW, CreatePopupMenu,
            CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
            ES_AUTOHSCROLL, GWLP_WNDPROC, GetClientRect, GetMessageW, GetSystemMetrics,
            GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, IDCANCEL,
            IDOK, IDYES, IsDialogMessageW, KillTimer, LB_ADDSTRING, LB_DELETESTRING, LB_GETCOUNT,
            LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN, LBS_NOTIFY, LoadCursorW, MB_DEFBUTTON2,
            MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
            MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, MoveWindow, RegisterClassExW, SM_CXSCREEN,
            SM_CYSCREEN, SW_HIDE, SW_SHOW, SendMessageW, SetForegroundWindow, SetTimer,
            SetWindowLongPtrW, SetWindowTextW, ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD,
            TPM_TOPALIGN, TrackPopupMenu, TranslateMessage, WM_CHAR, WM_CLOSE, WM_COMMAND,
            WM_CREATE, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND,
            WM_KEYDOWN, WM_PAINT, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSEXW,
            WNDPROC, WS_BORDER,
            WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST,
            WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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
    static FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    static SAVED_WINDOW_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 1280, bottom: 820 }) };
    static ADDR_PILL_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static WINDOW_DPI: Cell<u32> = const { Cell::new(96) };
}

fn current_dpi() -> u32 {
    WINDOW_DPI.with(|c| c.get())
}

fn dpi(px_at_96: i32) -> i32 {
    crate::tokens::scale_dpi(px_at_96, current_dpi())
}

fn tab_bar_h() -> i32 {
    dpi(TAB_BAR_HEIGHT)
}

fn nav_bar_h() -> i32 {
    dpi(NAV_BAR_HEIGHT)
}

fn chrome_h() -> i32 {
    tab_bar_h() + nav_bar_h()
}

const ID_TAB_SELECT_BASE: u16 = 2000;
const ID_TAB_CLOSE_BASE: u16 = 3000;
const TAB_ID_STRIDE: u16 = 1000;

const TIMER_SLEEP_CHECK: usize = 1;
const SLEEP_CHECK_INTERVAL_MS: u32 = 5000;
const TIMER_CLIPBOARD_CLEAR: usize = 2;
const CLIPBOARD_CLEAR_MS: u32 = 30_000;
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
    let class_name = to_wide("OxynMainWindow");
    let window_title = to_wide("Oxyn");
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
    let title_w = to_wide("Oxyn Agent Download Confirmation");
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
                let _ = SetClipboardData(CF_UNICODETEXT, hmem);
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
            return;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let matches = if !handle.is_null() {
            let locked = GlobalLock(handle);
            if !locked.is_null() {
                let mut len = 0usize;
                let ptr_u16 = locked.cast::<u16>();
                while *ptr_u16.add(len) != 0 && len < 4096 {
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
    Rect {
        x: 0,
        y: CHROME_HEIGHT,
        width: (rc.right - rc.left).max(1),
        height: (rc.bottom - rc.top - CHROME_HEIGHT).max(1),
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
    unsafe {
        MoveWindow(child_hwnd, bounds.x, bounds.y, bounds.width, bounds.height, 1);
        ShowWindow(child_hwnd, SW_SHOW);
    }
}

pub fn sync_chrome_ui() {
    sync_tab_bar();
    sync_address_bar(true);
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
        let display_url = crate::config::display_url_for_address_bar(&url);
        let wide = to_wide(display_url);
        unsafe {
            SetWindowTextW(addr_hwnd, wide.as_ptr());
        }
    }

    if !main_hwnd.is_null() {
        let sandbox_tag = if tabs::is_sandbox_active() {
            ""
        } else {
            " [UNSANDBOXED]"
        };
        let private_tag = if tabs::is_private_window() {
            " [Private]"
        } else {
            ""
        };
        let win_title = if title.is_empty() || title == "Oxyn" {
            format!("Oxyn{private_tag}{sandbox_tag}")
        } else {
            if title.ends_with(" - Oxyn") || title == "Oxyn" {
                format!("{title}{private_tag}{sandbox_tag}")
            } else {
                format!("{title} - Oxyn{private_tag}{sandbox_tag}")
            }
        };
        let wide = to_wide(&win_title);
        unsafe {
            SetWindowTextW(main_hwnd, wide.as_ptr());
        }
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
    } else if lower.starts_with("oxyn://") || lower.starts_with("about:") || lower.is_empty() {
        "Oxyn"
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
    let width = (rc.right - rc.left).max(200);
    let new_btn_w = 32;
    let close_w = 24;
    let margin = 4;
    let max_tabs_width = (width - new_btn_w - margin * 2).max(100);
    let count = tabs_snapshot.len().max(1) as i32;
    let tab_slot_w = (max_tabs_width / count).clamp(72, 210);

    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    let btn_class = to_wide("BUTTON");
    let mut new_widgets = Vec::with_capacity(tabs_snapshot.len());
    let mut x = margin;

    for (idx, (tab_id, title, is_pinned, is_slept, is_ai)) in tabs_snapshot.iter().enumerate() {
        if idx as u16 >= TAB_ID_STRIDE {
            break;
        }
        let is_active = active_tab == Some(*tab_id);
        let select_w = (tab_slot_w - close_w - 2).max(36);
        let label = format_tab_label(title, is_active, *is_pinned, *is_slept, *is_ai);
        let label_w = to_wide(&label);
        let close_w_str = to_wide("x");

        let select_id = (ID_TAB_SELECT_BASE + idx as u16) as usize as HMENU;
        let close_id = (ID_TAB_CLOSE_BASE + idx as u16) as usize as HMENU;

        let select_btn = unsafe {
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                label_w.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                x,
                4,
                select_w,
                TAB_BAR_HEIGHT - 8,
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
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                x + select_w,
                4,
                close_w,
                TAB_BAR_HEIGHT - 8,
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
        }

        new_widgets.push(TabStripWidgets {
            id: *tab_id,
            select_btn,
            close_btn,
        });
        x += tab_slot_w + 2;
    }

    if !new_tab_btn.is_null() {
        unsafe {
            MoveWindow(
                new_tab_btn,
                x.min(width - new_btn_w - margin),
                4,
                new_btn_w,
                TAB_BAR_HEIGHT - 8,
                1,
            );
        }
    }

    tabs::with_state_mut(|s| {
        s.tab_widgets = new_widgets;
    });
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
    let height = (rc.bottom - rc.top).max(CHROME_HEIGHT + 1);

    let nav_y = tab_bar_h() + dpi(5);
    let nav_h = nav_bar_h() - dpi(10);
    let btn_w = dpi(32);
    let sec_w = dpi(32);
    let shield_w = dpi(48);
    let agent_w = dpi(36);
    let menu_w = dpi(32);
    let gap = dpi(4);
    let mut x = dpi(8);

    let left_w = (btn_w + gap) * 3 + sec_w + gap + dpi(2);
    let right_controls_w = shield_w + gap + agent_w + gap + menu_w + dpi(10);
    let addr_w = (width - (x + left_w) - right_controls_w - gap).max(dpi(120));

    unsafe {
        if !back.is_null() {
            MoveWindow(back, x, nav_y, btn_w, nav_h, 1);
        }
        x += btn_w + gap;
        if !forward.is_null() {
            MoveWindow(forward, x, nav_y, btn_w, nav_h, 1);
        }
        x += btn_w + gap;
        if !reload.is_null() {
            MoveWindow(reload, x, nav_y, btn_w, nav_h, 1);
        }
        x += btn_w + gap + dpi(2);
        if !security.is_null() {
            MoveWindow(security, x, nav_y, sec_w, nav_h, 1);
        }
        x += sec_w + gap;
        ADDR_PILL_RECT.with(|c| {
            c.set(RECT {
                left: x,
                top: nav_y,
                right: x + addr_w,
                bottom: nav_y + nav_h,
            });
        });
        if !address.is_null() {
            let pad_x = dpi(10);
            let edit_h = dpi(18).min(nav_h - 4);
            let edit_y = nav_y + (nav_h - edit_h) / 2;
            MoveWindow(address, x + pad_x, edit_y, (addr_w - pad_x * 2).max(40), edit_h, 1);
        }
        x += addr_w + gap;
        for (h, w) in [(shield, shield_w), (agent, agent_w), (menu, menu_w)] {
            if !h.is_null() {
                MoveWindow(h, x, nav_y, w, nav_h, 1);
            }
            x += w + gap;
        }
        let stale_visible = !STALE_BANNER_DISMISSED.with(|c| c.get())
            && crate::scheme::chromium_stale_warning().is_some();
        let stale_h = if stale_visible { dpi(STALE_BANNER_HEIGHT) } else { 0 };
        let s_label = STALE_BANNER_LABEL.with(|c| c.get());
        let s_about = STALE_BANNER_ABOUT.with(|c| c.get());
        let s_dismiss = STALE_BANNER_DISMISS.with(|c| c.get());
        if stale_visible {
            let sy = chrome_h() + 2;
            let dismiss_w = 28;
            let about_w = 72;
            let label_w = (width - dismiss_w - about_w - 24).max(120);
            if !s_label.is_null() {
                MoveWindow(s_label, 8, sy + 2, label_w, STALE_BANNER_HEIGHT - 6, 1);
                ShowWindow(s_label, SW_SHOW);
            }
            if !s_about.is_null() {
                MoveWindow(
                    s_about,
                    width - dismiss_w - about_w - 12,
                    sy,
                    about_w,
                    STALE_BANNER_HEIGHT - 4,
                    1,
                );
                ShowWindow(s_about, SW_SHOW);
            }
            if !s_dismiss.is_null() {
                MoveWindow(
                    s_dismiss,
                    width - dismiss_w - 8,
                    sy,
                    dismiss_w,
                    STALE_BANNER_HEIGHT - 4,
                    1,
                );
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
            let find_h = if find_open { 32 } else { 0 };
            if find_open {
                let fy = CHROME_HEIGHT + stale_h + 2;
                let f_edit = FIND_BAR_HWND.with(|c| c.get());
                let f_prev = FIND_PREV_HWND.with(|c| c.get());
                let f_next = FIND_NEXT_HWND.with(|c| c.get());
                let f_close = FIND_CLOSE_HWND.with(|c| c.get());
                let mut fx = width - 10;
                for (h, w) in [(f_close, 28), (f_next, 32), (f_prev, 32)] {
                    fx -= w + 4;
                    if !h.is_null() {
                        MoveWindow(h, fx, fy, w, 26, 1);
                        ShowWindow(h, SW_SHOW);
                    }
                }
                let edit_w = 220.min((fx - 12).max(80));
                if !f_edit.is_null() {
                    MoveWindow(f_edit, fx - edit_w - 4, fy, edit_w, 26, 1);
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
            let top_offset = CHROME_HEIGHT + stale_h + find_h;
            MoveWindow(
                child,
                0,
                top_offset,
                width,
                (height - top_offset).max(1),
                1,
            );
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
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_SLEEP_CHECK {
                tabs::tick_sleep_check();
            } else if wparam == TIMER_CLIPBOARD_CLEAR {
                clear_clipboard_if_token();
            }
            0
        }
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            if !hdc.is_null() {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 1280,
                    bottom: 820,
                };
                unsafe {
                    GetClientRect(hwnd, &mut rc);
                    let pal = current_palette();
                    let chrome_rc = RECT {
                        left: rc.left,
                        top: rc.top,
                        right: rc.right,
                        bottom: CHROME_HEIGHT.min(rc.bottom),
                    };
                    let brush = CreateSolidBrush(pal.bg_chrome);
                    FillRect(hdc, &chrome_rc, brush);
                    DeleteObject(brush);
                    let border_rc = RECT {
                        left: rc.left,
                        top: (CHROME_HEIGHT - 1).max(0),
                        right: rc.right,
                        bottom: CHROME_HEIGHT,
                    };
                    let bbrush = CreateSolidBrush(pal.border);
                    FillRect(hdc, &border_rc, bbrush);
                    DeleteObject(bbrush);
                }
                return 1;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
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
            let chrome_rc = RECT {
                left: 0,
                top: 0,
                right: client.right,
                bottom: chrome_h(),
            };
            unsafe {
                let bg = CreateSolidBrush(pal.bg_chrome);
                FillRect(hdc, &chrome_rc, bg);
                DeleteObject(bg);
            }
            let pill = ADDR_PILL_RECT.with(|c| c.get());
            if pill.right > pill.left && pill.bottom > pill.top {
                let addr_hwnd = tabs::with_state(|s| s.toolbar.address);
                let focused = unsafe { GetFocus() == addr_hwnd };
                let border = if focused {
                    pal.border_active
                } else {
                    pal.border
                };
                draw_rounded_surface(hdc, &pill, pal.bg_address, border, dpi(crate::tokens::RADIUS_MD));
            }
            let divider = RECT {
                left: 0,
                top: (chrome_h() - 1).max(0),
                right: client.right,
                bottom: chrome_h(),
            };
            unsafe {
                let div_brush = CreateSolidBrush(pal.border);
                FillRect(hdc, &divider, div_brush);
                DeleteObject(div_brush);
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
                            "Oxyn" => "Trusted internal Oxyn page.",
                            "HTTP" => "Connection is unencrypted HTTP.",
                            _ => "Local or non-HTTPS resource.",
                        };
                        show_info_dialog("Connection Security", msg);
                    }
                    ID_BTN_MENU => show_main_menu(hwnd),
                    ID_MENU_BOOKMARKS => tabs::open_new_tab(Some("oxyn://bookmarks")),
                    ID_MENU_HISTORY => tabs::open_new_tab(Some("oxyn://history")),
                    ID_MENU_DOWNLOADS => tabs::open_new_tab(Some("oxyn://downloads")),
                    ID_MENU_ABOUT => tabs::open_new_tab(Some("oxyn://about")),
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
                    ID_STALE_ABOUT => tabs::open_new_tab(Some("oxyn://about")),
                    ID_STALE_DISMISS => {
                        STALE_BANNER_DISMISSED.with(|c| c.set(true));
                        layout_chrome_and_browser();
                    }
                    ID_BTN_SANDBOX => {
                        let msg = if tabs::is_sandbox_active() {
                            "CEF Windows sandbox is ACTIVE (launched via bootstrap.exe)."
                        } else {
                            "CEF sandbox is DISABLED (--no-sandbox / unbundled dev build). Do not browse untrusted sites."
                        };
                        show_info_dialog("Oxyn Sandbox Status", msg);
                    }
                    ID_BTN_SETTINGS => tabs::open_new_tab(Some("oxyn://settings")),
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
            tabs::kill_agent_server();
            if tabs::request_close_all() {
                let has_live = tabs::has_live_browsers();
                unsafe { DestroyWindow(hwnd) };
                if !has_live {
                    cef::quit_message_loop();
                }
            }
            0
        }
        WM_DESTROY => {
            unsafe {
                KillTimer(hwnd, TIMER_SLEEP_CHECK);
            }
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

unsafe extern "system" fn address_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        let vk = (wparam & 0xFFFF) as u16;
        if vk == VK_RETURN {
            let text = read_window_text(hwnd);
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
        tabs::open_new_tab(Some("oxyn://shortcuts"));
        return true;
    }
    if is_ctrl_pressed() && !is_shift_pressed() && vk == VK_P {
        tabs::print_active_tab();
        return true;
    }
    if vk == VK_ESCAPE && FIND_BAR_OPEN.with(|c| c.get()) {
        toggle_find_bar(false);
        return true;
    }
    if !is_ctrl_pressed() {
        return false;
    }
    if is_shift_pressed() {
        return match vk {
            VK_A => {
                tabs::toggle_allowlist_active();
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
        VK_L => {
            focus_address_bar();
            true
        }
        VK_D => {
            let _ = tabs::toggle_bookmark_active();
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

fn toggle_fullscreen() {
    let main_hwnd = tabs::with_state(|s| s.main_hwnd);
    if main_hwnd.is_null() {
        return;
    }
    let currently_fs = FULLSCREEN.with(|c| c.get());
    unsafe {
        if !currently_fs {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 820,
            };
            GetWindowRect(main_hwnd, &mut rc);
            SAVED_WINDOW_RECT.with(|c| c.set(rc));
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                main_hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWL_STYLE,
                (WS_POPUP | WS_CLIPCHILDREN | WS_VISIBLE) as isize,
            );
            MoveWindow(main_hwnd, 0, 0, sw, sh, 1);
            FULLSCREEN.with(|c| c.set(true));
        } else {
            let rc = SAVED_WINDOW_RECT.with(|c| c.get());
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
            FULLSCREEN.with(|c| c.set(false));
        }
    }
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

fn show_tab_context_menu(parent: HWND, tab_id: TabId) {
    let Some((is_pinned, is_muted)) =
        tabs::with_state(|s| s.manager.get(tab_id).map(|t| (t.pinned, t.muted)))
    else {
        return;
    };
    const CMD_PIN: u32 = 1;
    const CMD_DUP: u32 = 2;
    const CMD_MUTE: u32 = 3;
    const CMD_CLOSE_OTHERS: u32 = 4;
    const CMD_CLOSE: u32 = 5;

    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let add = |id: u32, label: &str| {
            let w = to_wide(label);
            AppendMenuW(hmenu, MF_STRING, id as usize, w.as_ptr());
        };
        add(CMD_PIN, if is_pinned { "Unpin Tab" } else { "Pin Tab" });
        add(CMD_DUP, "Duplicate Tab");
        add(CMD_MUTE, if is_muted { "Unmute Tab" } else { "Mute Tab" });
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        add(CMD_CLOSE_OTHERS, "Close Other Tabs");
        add(CMD_CLOSE, "Close Tab");

        let mut pt = POINT { x: 0, y: 0 };
        windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        SetForegroundWindow(parent);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            parent,
            ptr::null(),
        ) as u32;
        DestroyMenu(hmenu);

        match cmd {
            CMD_PIN => tabs::toggle_pin_tab(tab_id),
            CMD_DUP => tabs::duplicate_tab(tab_id),
            CMD_MUTE => tabs::toggle_mute_tab(tab_id),
            CMD_CLOSE_OTHERS => tabs::close_other_tabs(tab_id),
            CMD_CLOSE => tabs::close_tab(tab_id),
            _ => {}
        }
    }
}

fn show_shield_popover(parent: HWND) {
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

    const CMD_TOGGLE_SITE: u32 = 1;
    const CMD_SETTINGS: u32 = 2;

    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let add_disabled = |label: &str| {
            let w = to_wide(label);
            AppendMenuW(
                hmenu,
                MF_STRING | windows_sys::Win32::UI::WindowsAndMessaging::MF_GRAYED,
                0,
                w.as_ptr(),
            );
        };
        let add = |id: u32, label: &str| {
            let w = to_wide(label);
            AppendMenuW(hmenu, MF_STRING, id as usize, w.as_ptr());
        };

        if host.is_empty() {
            add_disabled("Oxyn internal page (protected locally)");
        } else {
            add_disabled(&format!("{host} — {blocked} items blocked"));
            add(
                CMD_TOGGLE_SITE,
                if allowlisted {
                    "Enable tracker & ad blocker on this site"
                } else {
                    "Disable tracker & ad blocker on this site"
                },
            );
        }
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        add_disabled(if block_3p {
            "Third-party cookies: Blocked"
        } else {
            "Third-party cookies: Allowed"
        });
        add(CMD_SETTINGS, "Ad blocking & privacy settings...");

        let mut pt = POINT { x: 0, y: 0 };
        if !shield_btn.is_null() {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(shield_btn, &mut rc);
            pt.x = rc.left;
            pt.y = rc.bottom;
        } else {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        }

        SetForegroundWindow(parent);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            parent,
            ptr::null(),
        ) as u32;
        DestroyMenu(hmenu);

        match cmd {
            CMD_TOGGLE_SITE => tabs::toggle_allowlist_active(),
            CMD_SETTINGS => tabs::open_new_tab(Some("oxyn://settings")),
            _ => {}
        }
    }
}

fn show_main_menu(parent: HWND) {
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

    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let add_item = |id: u16, label: &str| {
            let w = to_wide(label);
            AppendMenuW(hmenu, MF_STRING, id as usize, w.as_ptr());
        };
        add_item(ID_MENU_NEWTAB, tr.menu_new_tab);
        add_item(ID_MENU_PRIVATE, tr.menu_new_private);
        add_item(ID_MENU_BOOKMARK_PAGE, tr.menu_bookmark_page);
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        add_item(ID_MENU_BOOKMARKS, tr.nav_bookmarks);
        add_item(ID_MENU_HISTORY, tr.nav_history);
        add_item(ID_MENU_DOWNLOADS, tr.nav_downloads);
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        add_item(
            ID_BTN_PIN,
            if is_pinned {
                tr.menu_unpin_tab
            } else {
                tr.menu_pin_tab
            },
        );
        add_item(
            ID_BTN_SHARE_AI,
            if is_ai_tab {
                tr.menu_unshare_ai
            } else {
                tr.menu_share_ai
            },
        );
        if agent_on {
            add_item(ID_BTN_COPY_TOKEN, tr.menu_copy_token);
            let paused = tabs::is_agent_task_paused();
            add_item(
                ID_MENU_AGENT_PAUSE,
                if paused {
                    tr.menu_resume_ai
                } else {
                    tr.menu_pause_ai
                },
            );
            add_item(ID_MENU_AGENT_STOP, tr.menu_stop_ai);
        }
        add_item(ID_BTN_AUDIT, tr.menu_audit_log);
        add_item(
            ID_BTN_SANDBOX,
            if sandbox_on {
                tr.sandbox_active
            } else {
                tr.sandbox_off
            },
        );
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        add_item(ID_BTN_SETTINGS, tr.nav_settings);
        add_item(ID_MENU_ABOUT, tr.menu_about);
        add_item(ID_MENU_CRASH_DIR, tr.menu_crash_folder);

        let mut pt = POINT { x: 0, y: 0 };
        if !menu_btn.is_null() {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(menu_btn, &mut rc);
            pt.x = rc.left;
            pt.y = rc.bottom;
        } else {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        }

        SetForegroundWindow(parent);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            parent,
            ptr::null(),
        );
        DestroyMenu(hmenu);
        if cmd != 0 {
            SendMessageW(
                parent,
                WM_COMMAND,
                ((BN_CLICKED as usize) << 16) | (cmd as usize & 0xFFFF),
                0,
            );
        }
    }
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
    let (bg_color, border_color, fg_color) = if ctl_id == ID_BTN_AGENT && agent_on {
        let active_bg = if is_pressed {
            pal.border_active
        } else {
            pal.danger
        };
        (active_bg, pal.danger, pal.text_on_accent)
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
            pal.bg_chrome
        };
        let border = if is_hovered || is_pressed {
            pal.border
        } else {
            pal.bg_chrome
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

    unsafe {
        let chrome_brush = CreateSolidBrush(pal.bg_chrome);
        FillRect(dis.hDC, &dis.rcItem, chrome_brush);
        DeleteObject(chrome_brush);
    }

    let inner = RECT {
        left: dis.rcItem.left + 1,
        top: dis.rcItem.top + 1,
        right: (dis.rcItem.right - 1).max(dis.rcItem.left + 2),
        bottom: (dis.rcItem.bottom - 1).max(dis.rcItem.top + 2),
    };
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

    let icon_opt = if is_close_btn {
        Some(Icon::Close)
    } else {
        match ctl_id {
            ID_BTN_BACK => Some(Icon::ArrowLeft),
            ID_BTN_FORWARD => Some(Icon::ArrowRight),
            ID_BTN_RELOAD => Some(Icon::RotateCw),
            ID_BTN_NEW_TAB => Some(Icon::Plus),
            ID_BTN_MENU => Some(Icon::Menu),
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
    let Some((title, url, is_active, is_pinned, is_muted, is_slept, is_ai, is_loading, font)) =
        tab_info
    else {
        return false;
    };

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

    unsafe {
        let chrome_brush = CreateSolidBrush(pal.bg_chrome);
        FillRect(dis.hDC, &dis.rcItem, chrome_brush);
        DeleteObject(chrome_brush);
    }

    let inner = RECT {
        left: dis.rcItem.left + 1,
        top: dis.rcItem.top + 1,
        right: (dis.rcItem.right - 1).max(dis.rcItem.left + 4),
        bottom: (dis.rcItem.bottom - 1).max(dis.rcItem.top + 4),
    };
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
    } else if url.starts_with("oxyn://") {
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
    let title_w = to_wide("Oxyn Settings");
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
