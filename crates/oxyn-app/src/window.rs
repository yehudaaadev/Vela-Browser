use std::{
    cell::{Cell, RefCell},
    ptr,
};

use cef::Rect;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET,
        DEFAULT_PITCH, DeleteObject, FF_DONTCARE, FW_NORMAL, HBRUSH, OUT_DEFAULT_PRECIS,
    },
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
    UI::{
        Controls::EM_SETSEL,
        Input::KeyboardAndMouse::{
            EnableWindow, GetFocus, GetKeyState, SetFocus, VK_A, VK_CONTROL, VK_F5, VK_K, VK_L,
            VK_P, VK_RETURN, VK_SHIFT, VK_T, VK_W,
        },
        WindowsAndMessaging::{
            BN_CLICKED, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CW_USEDEFAULT, CallWindowProcW,
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL,
            GWLP_WNDPROC, GetClientRect, GetMessageW, GetSystemMetrics, GetWindowRect,
            GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, IDCANCEL, IDOK, IDYES,
            IsDialogMessageW, KillTimer, LoadCursorW, MB_DEFBUTTON2, MB_ICONINFORMATION,
            MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MSG, MessageBoxW,
            MoveWindow, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW, SendMessageW,
            SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
            TranslateMessage, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_KEYDOWN,
            WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD,
            WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP,
            WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
};

use oxyn_agent::ConfirmDecision;

use crate::{
    cef_app,
    tabs::{self, TabId, TabSleepState, TabStripWidgets},
};

const TAB_BAR_HEIGHT: i32 = 32;
const NAV_BAR_HEIGHT: i32 = 36;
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
        hbrBackground: (COLOR_BTNFACE + 1) as HBRUSH,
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
        tabs::with_state_mut(|s| {
            s.main_hwnd = hwnd;
        });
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

    let font = unsafe {
        CreateFontW(
            -14,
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
        let win_title = if title.is_empty() || title == "Oxyn" {
            format!("Oxyn{sandbox_tag}")
        } else {
            format!("{title} - Oxyn{sandbox_tag}")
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
        pin_hwnd,
        shield_hwnd,
        share_hwnd,
        agent_hwnd,
        tok_hwnd,
        sbx_hwnd,
        can_back,
        can_fwd,
        is_loading,
        is_pinned,
        is_agent_tab,
        blocked_count,
        active_url,
    ) = tabs::with_state(|s| {
        let active_id = s.manager.active_tab();
        let (b, f, l, ai) = active_id
            .and_then(|id| s.runtime.get(&id))
            .map(|r| (r.can_go_back, r.can_go_forward, r.is_loading, r.agent_controlled))
            .unwrap_or((false, false, false, false));
        let (pinned, blocked, url) = active_id
            .and_then(|id| s.manager.get(id))
            .map(|t| (t.pinned, t.blocked_count, t.url.clone()))
            .unwrap_or((false, 0, String::new()));
        (
            s.toolbar.back,
            s.toolbar.forward,
            s.toolbar.reload,
            s.toolbar.pin,
            s.toolbar.shield,
            s.toolbar.share_ai,
            s.toolbar.agent,
            s.toolbar.copy_token,
            s.toolbar.sandbox,
            b,
            f,
            l,
            pinned,
            ai,
            blocked,
            url,
        )
    });

    let shield_label = format_shield_label(&active_url, blocked_count);
    let agent_on = tabs::is_agent_running();

    unsafe {
        if !back_hwnd.is_null() {
            EnableWindow(back_hwnd, i32::from(can_back));
        }
        if !fwd_hwnd.is_null() {
            EnableWindow(fwd_hwnd, i32::from(can_fwd));
        }
        if !reload_hwnd.is_null() {
            let label = to_wide(if is_loading { "X" } else { "R" });
            SetWindowTextW(reload_hwnd, label.as_ptr());
        }
        if !pin_hwnd.is_null() {
            let label = to_wide(if is_pinned { "[Pin]" } else { "Pin" });
            SetWindowTextW(pin_hwnd, label.as_ptr());
        }
        if !shield_hwnd.is_null() {
            let label = to_wide(&shield_label);
            SetWindowTextW(shield_hwnd, label.as_ptr());
        }
        if !share_hwnd.is_null() {
            let label = to_wide(if is_agent_tab { "[AI]" } else { "Share" });
            SetWindowTextW(share_hwnd, label.as_ptr());
        }
        if !agent_hwnd.is_null() {
            let label = to_wide(if agent_on { "Kill AI" } else { "AI:OFF" });
            SetWindowTextW(agent_hwnd, label.as_ptr());
        }
        if !tok_hwnd.is_null() {
            EnableWindow(tok_hwnd, i32::from(agent_on));
        }
        if !sbx_hwnd.is_null() {
            let label = to_wide(if tabs::is_sandbox_active() {
                "SBX:ON"
            } else {
                "SBX:OFF"
            });
            SetWindowTextW(sbx_hwnd, label.as_ptr());
        }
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
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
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
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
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
    is_active: bool,
    is_pinned: bool,
    is_slept: bool,
    is_ai: bool,
) -> String {
    let trimmed = title.trim();
    let base = if trimmed.is_empty() { "New Tab" } else { trimmed };
    let truncated: String = base.chars().take(16).collect();
    let mut prefix = String::new();
    if is_ai {
        prefix.push_str("[AI] ");
    }
    if is_pinned {
        prefix.push_str("* ");
    } else if is_slept {
        prefix.push_str("(z) ");
    }
    let body = format!("{prefix}{truncated}");
    if is_active {
        format!("[{body}]")
    } else {
        body
    }
}

fn layout_chrome_and_browser() {
    let (
        main_hwnd,
        back,
        forward,
        reload,
        address,
        pin,
        shield,
        share_ai,
        agent,
        copy_token,
        audit,
        sandbox,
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
            s.toolbar.address,
            s.toolbar.pin,
            s.toolbar.shield,
            s.toolbar.share_ai,
            s.toolbar.agent,
            s.toolbar.copy_token,
            s.toolbar.audit,
            s.toolbar.sandbox,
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

    let nav_y = TAB_BAR_HEIGHT + 4;
    let nav_h = NAV_BAR_HEIGHT - 8;
    let btn_w = 30;
    let pin_w = 44;
    let shield_w = 72;
    let share_w = 48;
    let agent_w = 56;
    let tok_w = 38;
    let audit_w = 38;
    let sbx_w = 56;
    let gap = 4;
    let mut x = 6;

    let right_controls_w = pin_w
        + gap
        + shield_w
        + gap
        + share_w
        + gap
        + agent_w
        + gap
        + tok_w
        + gap
        + audit_w
        + gap
        + sbx_w
        + 8;
    let addr_w = (width - (x + (btn_w + gap) * 3 + 2) - right_controls_w - gap).max(80);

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
        x += btn_w + gap + 2;
        if !address.is_null() {
            MoveWindow(address, x, nav_y, addr_w, nav_h, 1);
        }
        x += addr_w + gap;
        for (h, w) in [
            (pin, pin_w),
            (shield, shield_w),
            (share_ai, share_w),
            (agent, agent_w),
            (copy_token, tok_w),
            (audit, audit_w),
            (sandbox, sbx_w),
        ] {
            if !h.is_null() {
                MoveWindow(h, x, nav_y, w, nav_h, 1);
            }
            x += w + gap;
        }
        if let Some(child) = active_child
            && !child.is_null()
        {
            MoveWindow(child, 0, CHROME_HEIGHT, width, height - CHROME_HEIGHT, 1);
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
        WM_SIZE => {
            layout_chrome_and_browser();
            sync_tab_bar();
            0
        }
        WM_COMMAND => {
            let cmd_id = (wparam & 0xFFFF) as u16;
            let notify_code = ((wparam >> 16) & 0xFFFF) as u32;
            if notify_code == BN_CLICKED {
                match cmd_id {
                    ID_BTN_BACK => tabs::go_back_active(),
                    ID_BTN_FORWARD => tabs::go_forward_active(),
                    ID_BTN_RELOAD => tabs::reload_active(),
                    ID_BTN_NEW_TAB => tabs::open_new_tab(None),
                    ID_BTN_PIN => tabs::toggle_pin_active(),
                    ID_BTN_SHIELD => tabs::toggle_allowlist_active(),
                    ID_BTN_SHARE_AI => tabs::toggle_share_active_tab(),
                    ID_BTN_AGENT => tabs::toggle_agent_server(),
                    ID_BTN_COPY_TOKEN => tabs::copy_agent_token_to_clipboard(),
                    ID_BTN_AUDIT => tabs::show_audit_log_dialog(),
                    ID_BTN_SANDBOX => {
                        let msg = if tabs::is_sandbox_active() {
                            "CEF Windows sandbox is ACTIVE (launched via bootstrap.exe)."
                        } else {
                            "CEF sandbox is DISABLED (--no-sandbox / unbundled dev build). Do not browse untrusted sites."
                        };
                        show_info_dialog("Oxyn Sandbox Status", msg);
                    }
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
            -14,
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
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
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
        btn
    };

    let back = create_btn("<", ID_BTN_BACK);
    let forward = create_btn(">", ID_BTN_FORWARD);
    let reload = create_btn("R", ID_BTN_RELOAD);
    let new_tab = create_btn("+", ID_BTN_NEW_TAB);
    let pin = create_btn("Pin", ID_BTN_PIN);
    let shield = create_btn("Blk: 0", ID_BTN_SHIELD);
    let share_ai = create_btn("Share", ID_BTN_SHARE_AI);
    let agent = create_btn("AI:OFF", ID_BTN_AGENT);
    let copy_token = create_btn("Tok", ID_BTN_COPY_TOKEN);
    let audit = create_btn("Log", ID_BTN_AUDIT);
    let sandbox = create_btn("SBX:OFF", ID_BTN_SANDBOX);

    let empty = to_wide("");
    let address = unsafe {
        CreateWindowExW(
            0,
            edit_class.as_ptr(),
            empty.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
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

    tabs::with_state_mut(|s| {
        s.toolbar.back = back;
        s.toolbar.forward = forward;
        s.toolbar.reload = reload;
        s.toolbar.address = address;
        s.toolbar.pin = pin;
        s.toolbar.shield = shield;
        s.toolbar.share_ai = share_ai;
        s.toolbar.agent = agent;
        s.toolbar.copy_token = copy_token;
        s.toolbar.audit = audit;
        s.toolbar.sandbox = sandbox;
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
    if vk == VK_F5 {
        tabs::reload_active();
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
            _ => false,
        };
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
        _ => false,
    }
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
