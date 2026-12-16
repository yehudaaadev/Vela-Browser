//! Native Win32 UI Automation (UIA) providers for owner-drawn chrome controls.
//!
//! Win32 `BS_OWNERDRAW` `BUTTON` controls are exposed by the default Windows proxy as
//! `ControlType.Pane` with `IsKeyboardFocusable=False`. Subclassing them to handle
//! `WM_GETOBJECT` with `UiaReturnRawElementProvider` gives screen readers (Narrator,
//! NVDA) and UIA clients proper `ControlType.TabItem` (`SelectionItemPattern`) and
//! `ControlType.Button` (`InvokePattern`) semantics.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{
    E_NOINTERFACE, E_NOTIMPL, E_POINTER, HWND, LPARAM, LRESULT, S_OK, SysAllocString, WPARAM,
};
use windows_sys::Win32::UI::Accessibility::{
    ProviderOptions_ServerSideProvider, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
    UIA_InvokePatternId, UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId,
    UIA_IsEnabledPropertyId, UIA_IsKeyboardFocusablePropertyId, UIA_NamePropertyId,
    UIA_SelectionItemIsSelectedPropertyId, UIA_SelectionItemPatternId, UIA_TabItemControlTypeId,
    UiaHostProviderFromHwnd, UiaReturnRawElementProvider, UiaRootObjectId,
};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, CallWindowProcW, GWLP_USERDATA, GWLP_WNDPROC, GetDlgCtrlID, GetParent,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, PostMessageW, SetWindowLongPtrW,
    WM_APP, WM_COMMAND, WM_ERASEBKGND, WM_GETOBJECT, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP,
    WM_MOUSEMOVE, WM_RBUTTONUP, WNDPROC,
};

pub const WM_OXYN_TAB_MIDDLE_CLICK: u32 = WM_APP + 10;
pub const WM_OXYN_TAB_CONTEXT_MENU: u32 = WM_APP + 11;
pub const WM_OXYN_TAB_REORDER: u32 = WM_APP + 12;
use windows_sys::core::{GUID, HRESULT};

const VT_EMPTY: u16 = 0;
const VT_I4: u16 = 3;
const VT_BSTR: u16 = 8;
const VT_BOOL: u16 = 11;
const VARIANT_TRUE: i16 = -1;
const VARIANT_FALSE: i16 = 0;

const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_C000_000000000046);
const IID_IRAW_ELEMENT_PROVIDER_SIMPLE: GUID =
    GUID::from_u128(0xD6DD68D1_86FD_4332_8666_9ABEDEA2D24C);
const IID_ISELECTION_ITEM_PROVIDER: GUID =
    GUID::from_u128(0x2FC229CF_5860_4099_B8BF_3F084A529B92);
const IID_IINVOKE_PROVIDER: GUID = GUID::from_u128(0xFB377FBE_8EA6_46D5_9C73_6499642D3059);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct UiaVariant {
    pub vt: u16,
    pub reserved: [u16; 3],
    pub data: u64,
    pub extra: u64,
}

impl UiaVariant {
    pub fn empty() -> Self {
        Self {
            vt: VT_EMPTY,
            reserved: [0; 3],
            data: 0,
            extra: 0,
        }
    }

    pub fn from_i32(v: i32) -> Self {
        Self {
            vt: VT_I4,
            reserved: [0; 3],
            data: (v as u32) as u64,
            extra: 0,
        }
    }

    pub fn from_bool(v: bool) -> Self {
        let b = if v { VARIANT_TRUE } else { VARIANT_FALSE };
        Self {
            vt: VT_BOOL,
            reserved: [0; 3],
            data: (b as u16) as u64,
            extra: 0,
        }
    }

    pub fn from_bstr(bstr: *const u16) -> Self {
        Self {
            vt: VT_BSTR,
            reserved: [0; 3],
            data: bstr as usize as u64,
            extra: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiaRole {
    Button,
    TabItem { selected: bool },
}

impl UiaRole {
    pub fn encode(self) -> isize {
        match self {
            Self::Button => 1,
            Self::TabItem { selected: false } => 2,
            Self::TabItem { selected: true } => 3,
        }
    }

    pub fn decode(raw: isize) -> Option<Self> {
        match raw {
            1 => Some(Self::Button),
            2 => Some(Self::TabItem { selected: false }),
            3 => Some(Self::TabItem { selected: true }),
            _ => None,
        }
    }
}

static ORIGINAL_BTN_PROC: AtomicIsize = AtomicIsize::new(0);
static HOVERED_HWND: AtomicIsize = AtomicIsize::new(0);
static DRAG_TAB_HWND: AtomicIsize = AtomicIsize::new(0);
static DRAG_START_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Returns `true` when the mouse pointer is currently over `hwnd`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn is_hovered(hwnd: HWND) -> bool {
    !hwnd.is_null() && HOVERED_HWND.load(Ordering::Acquire) == (hwnd as isize)
}

/// Subclasses an owner-drawn Win32 `BUTTON` to expose `ControlType.Button` + `InvokePattern`.
pub fn attach_button(hwnd: HWND) {
    attach_role(hwnd, UiaRole::Button);
}

/// Subclasses an owner-drawn Win32 `BUTTON` to expose `ControlType.TabItem` + `SelectionItemPattern`.
pub fn attach_tab_item(hwnd: HWND, selected: bool) {
    attach_role(hwnd, UiaRole::TabItem { selected });
}

fn attach_role(hwnd: HWND, role: UiaRole) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, role.encode());
        let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, uia_button_wndproc as *const () as isize);
        if prev != 0 && prev != (uia_button_wndproc as *const () as isize) {
            let _ = ORIGINAL_BTN_PROC.compare_exchange(
                0,
                prev,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        }
    }
}

unsafe extern "system" fn uia_button_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return 1;
    } else if msg == WM_MBUTTONUP {
        let raw_role = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
        if matches!(UiaRole::decode(raw_role), Some(UiaRole::TabItem { .. })) {
            unsafe {
                let parent = GetParent(hwnd);
                let ctrl_id = GetDlgCtrlID(hwnd) as WPARAM;
                if !parent.is_null() {
                    let _ = PostMessageW(parent, WM_OXYN_TAB_MIDDLE_CLICK, ctrl_id, 0);
                }
            }
            return 0;
        }
    } else if msg == WM_RBUTTONUP {
        let raw_role = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
        if matches!(UiaRole::decode(raw_role), Some(UiaRole::TabItem { .. })) {
            unsafe {
                let parent = GetParent(hwnd);
                let ctrl_id = GetDlgCtrlID(hwnd) as WPARAM;
                if !parent.is_null() {
                    let _ = PostMessageW(parent, WM_OXYN_TAB_CONTEXT_MENU, ctrl_id, 0);
                }
            }
            return 0;
        }
    } else if msg == WM_LBUTTONDOWN {
        let raw_role = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
        if matches!(UiaRole::decode(raw_role), Some(UiaRole::TabItem { .. })) {
            let x = (lparam as i32 & 0xFFFF) as i16 as i32;
            DRAG_TAB_HWND.store(hwnd as isize, Ordering::Release);
            DRAG_START_X.store(x, Ordering::Release);
        }
    } else if msg == WM_LBUTTONUP {
        DRAG_TAB_HWND.store(0, Ordering::Release);
    } else if msg == WM_MOUSEMOVE {
        if DRAG_TAB_HWND.load(Ordering::Acquire) == (hwnd as isize) {
            let x = (lparam as i32 & 0xFFFF) as i16 as i32;
            let dx = x - DRAG_START_X.load(Ordering::Acquire);
            if dx.abs() >= 28 {
                DRAG_TAB_HWND.store(0, Ordering::Release);
                let delta: LPARAM = if dx > 0 { 1 } else { -1 };
                unsafe {
                    let parent = GetParent(hwnd);
                    let ctrl_id = GetDlgCtrlID(hwnd) as WPARAM;
                    if !parent.is_null() {
                        let _ = PostMessageW(parent, WM_OXYN_TAB_REORDER, ctrl_id, delta);
                    }
                }
            }
        }
        let cur = hwnd as isize;
        let prev = HOVERED_HWND.swap(cur, Ordering::AcqRel);
        if prev != cur {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                TrackMouseEvent(&mut tme);
                if prev != 0 {
                    InvalidateRect(prev as HWND, ptr::null(), 0);
                }
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
    } else if msg == WM_MOUSELEAVE {
        let cur = hwnd as isize;
        if HOVERED_HWND
            .compare_exchange(cur, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
    } else if msg == WM_GETOBJECT && (lparam as i32) == UiaRootObjectId {
        let raw_role = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
        if let Some(role) = UiaRole::decode(raw_role) {
            let provider = SimpleControlProvider::new_raw(hwnd, role);
            let res = unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, provider.cast()) };
            unsafe {
                simple_release(provider.cast());
            }
            return res;
        }
    }

    let orig = ORIGINAL_BTN_PROC.load(Ordering::Acquire);
    if orig != 0 {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute(orig) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

fn trigger_button_click(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            let ctrl_id = GetDlgCtrlID(hwnd) as u32;
            let wp = ((BN_CLICKED << 16) | (ctrl_id & 0xFFFF)) as WPARAM;
            let _ = PostMessageW(parent, WM_COMMAND, wp, hwnd as LPARAM);
        }
    }
}

fn read_hwnd_text_wide(hwnd: HWND) -> Vec<u16> {
    if hwnd.is_null() {
        return vec![0];
    }
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return vec![0];
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        buf.truncate((copied.max(0) as usize) + 1);
        if *buf.last().unwrap_or(&1) != 0 {
            buf.push(0);
        }
        buf
    }
}

// --- IRawElementProviderSimple ---

#[repr(C)]
struct SimpleProviderVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_provider_options: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    get_pattern_provider:
        unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> HRESULT,
    get_property_value: unsafe extern "system" fn(*mut c_void, i32, *mut UiaVariant) -> HRESULT,
    get_host_raw_element_provider:
        unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct SimpleControlProvider {
    vtbl: *const SimpleProviderVtbl,
    ref_count: AtomicU32,
    hwnd: HWND,
    role: UiaRole,
}

static SIMPLE_VTBL: SimpleProviderVtbl = SimpleProviderVtbl {
    query_interface: simple_query_interface,
    add_ref: simple_add_ref,
    release: simple_release,
    get_provider_options: simple_get_provider_options,
    get_pattern_provider: simple_get_pattern_provider,
    get_property_value: simple_get_property_value,
    get_host_raw_element_provider: simple_get_host_raw_element_provider,
};

impl SimpleControlProvider {
    fn new_raw(hwnd: HWND, role: UiaRole) -> *mut Self {
        Box::into_raw(Box::new(Self {
            vtbl: &SIMPLE_VTBL,
            ref_count: AtomicU32::new(1),
            hwnd,
            role,
        }))
    }
}

unsafe extern "system" fn simple_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    unsafe {
        *ppv = ptr::null_mut();
    }
    if riid.is_null() {
        return E_NOINTERFACE;
    }
    let iid = unsafe { &*riid };
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_IRAW_ELEMENT_PROVIDER_SIMPLE) {
        unsafe {
            *ppv = this;
            simple_add_ref(this);
        }
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn simple_add_ref(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const SimpleControlProvider) };
    obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn simple_release(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const SimpleControlProvider) };
    let prev = obj.ref_count.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 {
        unsafe {
            drop(Box::from_raw(this as *mut SimpleControlProvider));
        }
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn simple_get_provider_options(
    _this: *mut c_void,
    out: *mut i32,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe {
        *out = ProviderOptions_ServerSideProvider;
    }
    S_OK
}

unsafe extern "system" fn simple_get_pattern_provider(
    this: *mut c_void,
    pattern_id: i32,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe {
        *out = ptr::null_mut();
    }
    let obj = unsafe { &*(this as *const SimpleControlProvider) };
    match obj.role {
        UiaRole::TabItem { selected } if pattern_id == UIA_SelectionItemPatternId => {
            unsafe {
                *out = SelectionItemProvider::new_raw(obj.hwnd, selected).cast();
            }
        }
        UiaRole::Button if pattern_id == UIA_InvokePatternId => {
            unsafe {
                *out = InvokeProvider::new_raw(obj.hwnd).cast();
            }
        }
        _ => {}
    }
    S_OK
}

unsafe extern "system" fn simple_get_property_value(
    this: *mut c_void,
    property_id: i32,
    out: *mut UiaVariant,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    let obj = unsafe { &*(this as *const SimpleControlProvider) };
    let val = if property_id == UIA_ControlTypePropertyId {
        let ct = match obj.role {
            UiaRole::Button => UIA_ButtonControlTypeId,
            UiaRole::TabItem { .. } => UIA_TabItemControlTypeId,
        };
        UiaVariant::from_i32(ct)
    } else if property_id == UIA_NamePropertyId {
        let wide = read_hwnd_text_wide(obj.hwnd);
        let bstr = unsafe { SysAllocString(wide.as_ptr()) };
        if bstr.is_null() {
            UiaVariant::empty()
        } else {
            UiaVariant::from_bstr(bstr)
        }
    } else if property_id == UIA_IsKeyboardFocusablePropertyId
        || property_id == UIA_IsControlElementPropertyId
        || property_id == UIA_IsContentElementPropertyId
        || property_id == UIA_IsEnabledPropertyId
    {
        UiaVariant::from_bool(true)
    } else if property_id == UIA_SelectionItemIsSelectedPropertyId {
        match obj.role {
            UiaRole::TabItem { selected } => UiaVariant::from_bool(selected),
            UiaRole::Button => UiaVariant::empty(),
        }
    } else {
        UiaVariant::empty()
    };
    unsafe {
        *out = val;
    }
    S_OK
}

unsafe extern "system" fn simple_get_host_raw_element_provider(
    this: *mut c_void,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    let obj = unsafe { &*(this as *const SimpleControlProvider) };
    unsafe { UiaHostProviderFromHwnd(obj.hwnd, out.cast()) }
}

// --- ISelectionItemProvider ---

#[repr(C)]
struct SelectionItemVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    select: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    add_to_selection: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    remove_from_selection: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    get_is_selected: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    get_selection_container:
        unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct SelectionItemProvider {
    vtbl: *const SelectionItemVtbl,
    ref_count: AtomicU32,
    hwnd: HWND,
    selected: bool,
}

static SELECTION_ITEM_VTBL: SelectionItemVtbl = SelectionItemVtbl {
    query_interface: sel_query_interface,
    add_ref: sel_add_ref,
    release: sel_release,
    select: sel_select,
    add_to_selection: sel_not_impl,
    remove_from_selection: sel_not_impl,
    get_is_selected: sel_get_is_selected,
    get_selection_container: sel_get_selection_container,
};

impl SelectionItemProvider {
    fn new_raw(hwnd: HWND, selected: bool) -> *mut Self {
        Box::into_raw(Box::new(Self {
            vtbl: &SELECTION_ITEM_VTBL,
            ref_count: AtomicU32::new(1),
            hwnd,
            selected,
        }))
    }
}

unsafe extern "system" fn sel_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    unsafe {
        *ppv = ptr::null_mut();
    }
    if riid.is_null() {
        return E_NOINTERFACE;
    }
    let iid = unsafe { &*riid };
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_ISELECTION_ITEM_PROVIDER) {
        unsafe {
            *ppv = this;
            sel_add_ref(this);
        }
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn sel_add_ref(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const SelectionItemProvider) };
    obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn sel_release(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const SelectionItemProvider) };
    let prev = obj.ref_count.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 {
        unsafe {
            drop(Box::from_raw(this as *mut SelectionItemProvider));
        }
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn sel_select(this: *mut c_void) -> HRESULT {
    let obj = unsafe { &*(this as *const SelectionItemProvider) };
    trigger_button_click(obj.hwnd);
    S_OK
}

unsafe extern "system" fn sel_not_impl(_this: *mut c_void) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn sel_get_is_selected(this: *mut c_void, out: *mut i32) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    let obj = unsafe { &*(this as *const SelectionItemProvider) };
    unsafe {
        *out = if obj.selected { 1 } else { 0 };
    }
    S_OK
}

unsafe extern "system" fn sel_get_selection_container(
    _this: *mut c_void,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    unsafe {
        *out = ptr::null_mut();
    }
    S_OK
}

// --- IInvokeProvider ---

#[repr(C)]
struct InvokeVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    invoke: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

#[repr(C)]
struct InvokeProvider {
    vtbl: *const InvokeVtbl,
    ref_count: AtomicU32,
    hwnd: HWND,
}

static INVOKE_VTBL: InvokeVtbl = InvokeVtbl {
    query_interface: inv_query_interface,
    add_ref: inv_add_ref,
    release: inv_release,
    invoke: inv_invoke,
};

impl InvokeProvider {
    fn new_raw(hwnd: HWND) -> *mut Self {
        Box::into_raw(Box::new(Self {
            vtbl: &INVOKE_VTBL,
            ref_count: AtomicU32::new(1),
            hwnd,
        }))
    }
}

unsafe extern "system" fn inv_query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    unsafe {
        *ppv = ptr::null_mut();
    }
    if riid.is_null() {
        return E_NOINTERFACE;
    }
    let iid = unsafe { &*riid };
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_IINVOKE_PROVIDER) {
        unsafe {
            *ppv = this;
            inv_add_ref(this);
        }
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn inv_add_ref(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const InvokeProvider) };
    obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn inv_release(this: *mut c_void) -> u32 {
    let obj = unsafe { &*(this as *const InvokeProvider) };
    let prev = obj.ref_count.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 {
        unsafe {
            drop(Box::from_raw(this as *mut InvokeProvider));
        }
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn inv_invoke(this: *mut c_void) -> HRESULT {
    let obj = unsafe { &*(this as *const InvokeProvider) };
    trigger_button_click(obj.hwnd);
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uia_role_roundtrips() {
        for role in [
            UiaRole::Button,
            UiaRole::TabItem { selected: false },
            UiaRole::TabItem { selected: true },
        ] {
            assert_eq!(UiaRole::decode(role.encode()), Some(role));
        }
        assert_eq!(UiaRole::decode(0), None);
        assert_eq!(UiaRole::decode(99), None);
    }

    #[test]
    fn simple_provider_reports_tab_item_and_button_properties_and_patterns() {
        unsafe {
            let tab = SimpleControlProvider::new_raw(ptr::null_mut(), UiaRole::TabItem { selected: true });
            let mut v = UiaVariant::empty();
            assert_eq!(
                simple_get_property_value(tab.cast(), UIA_ControlTypePropertyId, &mut v),
                S_OK
            );
            assert_eq!(v.vt, VT_I4);
            assert_eq!(v.data as i32, UIA_TabItemControlTypeId);

            assert_eq!(
                simple_get_property_value(tab.cast(), UIA_IsKeyboardFocusablePropertyId, &mut v),
                S_OK
            );
            assert_eq!(v.vt, VT_BOOL);
            assert_eq!(v.data as u16 as i16, VARIANT_TRUE);

            assert_eq!(
                simple_get_property_value(tab.cast(), UIA_SelectionItemIsSelectedPropertyId, &mut v),
                S_OK
            );
            assert_eq!(v.vt, VT_BOOL);
            assert_eq!(v.data as u16 as i16, VARIANT_TRUE);

            let mut pat: *mut c_void = ptr::null_mut();
            assert_eq!(
                simple_get_pattern_provider(tab.cast(), UIA_SelectionItemPatternId, &mut pat),
                S_OK
            );
            assert!(!pat.is_null());
            let mut is_sel = 0i32;
            assert_eq!(sel_get_is_selected(pat, &mut is_sel), S_OK);
            assert_eq!(is_sel, 1);
            assert_eq!(sel_release(pat), 0);
            assert_eq!(simple_release(tab.cast()), 0);

            let btn = SimpleControlProvider::new_raw(ptr::null_mut(), UiaRole::Button);
            assert_eq!(
                simple_get_property_value(btn.cast(), UIA_ControlTypePropertyId, &mut v),
                S_OK
            );
            assert_eq!(v.data as i32, UIA_ButtonControlTypeId);

            let mut inv: *mut c_void = ptr::null_mut();
            assert_eq!(
                simple_get_pattern_provider(btn.cast(), UIA_InvokePatternId, &mut inv),
                S_OK
            );
            assert!(!inv.is_null());
            assert_eq!(inv_release(inv), 0);
            assert_eq!(simple_release(btn.cast()), 0);
        }
    }
}
