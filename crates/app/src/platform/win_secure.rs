use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GUITHREADINFO, GWL_STYLE};

const CLSID_CUIAUTOMATION: GUID = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
const IID_IUIAUTOMATION: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
const UIA_IS_PASSWORD: i32 = 30019;
const VT_BOOL: u16 = 11;
const ES_PASSWORD: i32 = 0x20;

static SECRET: AtomicBool = AtomicBool::new(false);
static POKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

#[repr(C)]
struct Variant {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    val: i64,
    extra: i64,
}

type Release = unsafe extern "system" fn(*mut c_void) -> u32;
type GetFocused = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type GetProp = unsafe extern "system" fn(*mut c_void, i32, *mut Variant) -> i32;

unsafe fn slot(obj: *mut c_void, i: usize) -> *const c_void {
    let table = *(obj as *const *const *const c_void);
    *table.add(i)
}

pub fn active() -> bool {
    SECRET.load(Ordering::Relaxed)
}

pub fn poke() {
    if let Some(m) = POKE.get() {
        if let Ok(s) = m.try_lock() {
            let _ = s.send(());
        }
    }
}

pub fn start() {
    let (tx, rx) = channel::<()>();
    if POKE.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let uia = unsafe {
            CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32);
            let mut p: *mut c_void = ptr::null_mut();
            let hr = CoCreateInstance(&CLSID_CUIAUTOMATION, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IUIAUTOMATION, &mut p);
            if hr < 0 { ptr::null_mut() } else { p }
        };
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}
            let secret = classic_password() || unsafe { uia_password(uia) };
            SECRET.store(secret, Ordering::Relaxed);
        }
    });
    poke();
}

fn classic_password() -> bool {
    unsafe {
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(0, &mut info) == 0 || info.hwndFocus.is_null() {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(info.hwndFocus, buf.as_mut_ptr(), buf.len() as i32);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]).to_lowercase();
        class.contains("edit") && GetWindowLongW(info.hwndFocus, GWL_STYLE) & ES_PASSWORD != 0
    }
}

unsafe fn uia_password(uia: *mut c_void) -> bool {
    if uia.is_null() {
        return false;
    }
    let get_focused: GetFocused = std::mem::transmute(slot(uia, 8));
    let mut el: *mut c_void = ptr::null_mut();
    if get_focused(uia, &mut el) < 0 || el.is_null() {
        return false;
    }
    let get_prop: GetProp = std::mem::transmute(slot(el, 10));
    let mut v = Variant { vt: 0, r1: 0, r2: 0, r3: 0, val: 0, extra: 0 };
    let ok = get_prop(el, UIA_IS_PASSWORD, &mut v) >= 0;
    let release: Release = std::mem::transmute(slot(el, 2));
    release(el);
    ok && v.vt == VT_BOOL && (v.val as i16) != 0
}

const UIA_NAME: i32 = 30005;
const UIA_AUTOMATION_ID: i32 = 30011;
const UIA_CLASS: i32 = 30012;
const UIA_CONTROL_TYPE: i32 = 30003;
const UIA_VALUE: i32 = 30045;
const UIA_EDIT: i32 = 50004;
const UIA_VALUE_PATTERN: i32 = 10002;
const TREE_DESCENDANTS: i32 = 4;
const VT_I4: u16 = 3;
const VT_BSTR: u16 = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct Var16 {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    val: u64,
}

type ElFromHwnd = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32;
type MakeCond = unsafe extern "system" fn(*mut c_void, i32, Var16, *mut *mut c_void) -> i32;
type FindAll = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, *mut *mut c_void) -> i32;
type ArrLen = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
type ArrGet = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
type GetPattern = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
type GetBstr = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;

#[link(name = "oleaut32")]
extern "system" {
    fn SysStringLen(bstr: *const u16) -> u32;
    fn SysFreeString(bstr: *const u16);
}

pub fn browser_domain() -> Option<String> {
    unsafe {
        CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32);
        let mut uia: *mut c_void = ptr::null_mut();
        if CoCreateInstance(&CLSID_CUIAUTOMATION, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IUIAUTOMATION, &mut uia) < 0 || uia.is_null() {
            return None;
        }
        let hwnd = GetForegroundWindow();
        let found = if hwnd.is_null() { None } else { address_from(uia, hwnd as *mut c_void) };
        release(uia);
        found.and_then(|raw| host_domain(&raw))
    }
}

fn host_domain(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    super::domain_like(t)
}

unsafe fn address_from(uia: *mut c_void, hwnd: *mut c_void) -> Option<String> {
    let from_hwnd: ElFromHwnd = std::mem::transmute(slot(uia, 6));
    let mut root: *mut c_void = ptr::null_mut();
    if from_hwnd(uia, hwnd, &mut root) < 0 || root.is_null() {
        return None;
    }
    let make: MakeCond = std::mem::transmute(slot(uia, 23));
    let mut cond: *mut c_void = ptr::null_mut();
    let var = Var16 { vt: VT_I4, r1: 0, r2: 0, r3: 0, val: UIA_EDIT as u64 };
    if make(uia, UIA_CONTROL_TYPE, var, &mut cond) < 0 || cond.is_null() {
        release(root);
        return None;
    }
    let find: FindAll = std::mem::transmute(slot(root, 6));
    let mut arr: *mut c_void = ptr::null_mut();
    if find(root, TREE_DESCENDANTS, cond, &mut arr) < 0 || arr.is_null() {
        release(cond);
        release(root);
        return None;
    }
    let len_fn: ArrLen = std::mem::transmute(slot(arr, 3));
    let get_fn: ArrGet = std::mem::transmute(slot(arr, 4));
    let mut n = 0i32;
    let _ = len_fn(arr, &mut n);
    let mut best: Option<(i32, String)> = None;
    let cap = n.min(48);
    for i in 0..cap {
        let mut el: *mut c_void = ptr::null_mut();
        if get_fn(arr, i, &mut el) < 0 || el.is_null() {
            continue;
        }
        let name = prop_str(el, UIA_NAME);
        let class = prop_str(el, UIA_CLASS);
        let aid = prop_str(el, UIA_AUTOMATION_ID);
        let mut value = prop_str(el, UIA_VALUE);
        if value.is_empty() {
            value = pattern_value(el);
        }
        let score = bar_score(&name, &class, &aid);
        if score > 0 {
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) && !value.is_empty() {
                best = Some((score, value));
            }
        }
        release(el);
    }
    release(arr);
    release(cond);
    release(root);
    best.map(|(_, v)| v)
}

fn bar_score(name: &str, class: &str, aid: &str) -> i32 {
    let n = name.to_lowercase();
    let c = class.to_lowercase();
    let a = aid.to_lowercase();
    let mut s = 0;
    if c.contains("omnibox") || c.contains("urlbar") {
        s += 5;
    }
    if a.contains("urlbar") || a.contains("address") || a.contains("omnibox") {
        s += 5;
    }
    if n.contains("address") || n.contains("адрес") || n.contains("omnibox") || n.contains("urlbar") || n.contains("search bar") || n.contains("строка поиска") {
        s += 4;
    }
    s
}

unsafe fn prop_str(el: *mut c_void, id: i32) -> String {
    let get_prop: GetProp = std::mem::transmute(slot(el, 10));
    let mut v = Variant { vt: 0, r1: 0, r2: 0, r3: 0, val: 0, extra: 0 };
    if get_prop(el, id, &mut v) < 0 || v.vt != VT_BSTR || v.val == 0 {
        return String::new();
    }
    take_bstr(v.val as *const u16)
}

unsafe fn pattern_value(el: *mut c_void) -> String {
    let get_pat: GetPattern = std::mem::transmute(slot(el, 16));
    let mut pat: *mut c_void = ptr::null_mut();
    if get_pat(el, UIA_VALUE_PATTERN, &mut pat) < 0 || pat.is_null() {
        return String::new();
    }
    let get_val: GetBstr = std::mem::transmute(slot(pat, 4));
    let mut b: *mut u16 = ptr::null_mut();
    let hr = get_val(pat, &mut b);
    release(pat);
    if hr < 0 || b.is_null() {
        return String::new();
    }
    take_bstr(b)
}

unsafe fn take_bstr(b: *const u16) -> String {
    let n = SysStringLen(b) as usize;
    let s = if n == 0 {
        String::new()
    } else {
        let slice = std::slice::from_raw_parts(b, n);
        String::from_utf16_lossy(slice)
    };
    SysFreeString(b);
    s
}

unsafe fn release(obj: *mut c_void) {
    if obj.is_null() {
        return;
    }
    let release: Release = std::mem::transmute(slot(obj, 2));
    release(obj);
}
