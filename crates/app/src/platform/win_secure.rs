use std::ffi::c_void;
use std::ptr;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::time::{Duration, Instant};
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

const FIELD_SAFE: u8 = 0;
const FIELD_SECRET: u8 = 1;
const FIELD_PENDING: u8 = 2;

static FIELD_STATE: AtomicU8 = AtomicU8::new(FIELD_PENDING);
static POKE: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
static BUSY_SINCE: AtomicU64 = AtomicU64::new(0);
static BASE: OnceLock<Instant> = OnceLock::new();
static SINK: OnceLock<SeedSink> = OnceLock::new();

pub type SeedSink = fn(u64, String, Option<char>);

enum Job {
    Check,
    Seed(u64, bool),
}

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
    let since = BUSY_SINCE.load(Ordering::Relaxed);
    if since != 0 {
        let age = now_ms().saturating_sub(since);
        if age > 400 {
            FIELD_STATE.store(FIELD_SECRET, Ordering::Relaxed);
        }
        if age > 3000 {
            BUSY_SINCE.store(0, Ordering::Relaxed);
            FIELD_STATE.store(FIELD_SECRET, Ordering::Relaxed);
            log::warn!("UI Automation worker stalled for {age} ms; starting a new one");
            spawn_worker();
        }
    }
    FIELD_STATE.load(Ordering::Relaxed) != FIELD_SAFE
}

pub fn mark_pending() {
    FIELD_STATE.store(FIELD_PENDING, Ordering::Relaxed);
    send(Job::Check);
}

pub fn poke() {
    send(Job::Check);
}

pub fn request_seed(seq: u64, at_end: bool) {
    send(Job::Seed(seq, at_end));
}

fn send(job: Job) {
    if let Some(m) = POKE.get() {
        if let Ok(s) = m.try_lock() {
            let _ = s.send(job);
        }
    }
}

fn now_ms() -> u64 {
    BASE.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into())
}

pub fn start(sink: SeedSink) {
    if SINK.set(sink).is_err() {
        return;
    }
    spawn_worker();
    poke();
}

fn spawn_worker() {
    let (tx, rx) = channel::<Job>();
    match POKE.get() {
        Some(m) => {
            if let Ok(mut g) = m.lock() {
                *g = tx;
            }
        }
        None => {
            let _ = POKE.set(Mutex::new(tx));
        }
    }
    std::thread::spawn(move || {
        let uia = unsafe {
            CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32);
            let mut p: *mut c_void = ptr::null_mut();
            let hr = CoCreateInstance(&CLSID_CUIAUTOMATION, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IUIAUTOMATION, &mut p);
            if hr < 0 { ptr::null_mut() } else { p }
        };
        while let Ok(first) = rx.recv() {
            let mut jobs = vec![first];
            while let Ok(j) = rx.try_recv() {
                jobs.push(j);
            }
            if jobs.iter().any(|j| matches!(j, Job::Check)) {
                BUSY_SINCE.store(now_ms(), Ordering::Relaxed);
                let secret = std::panic::catch_unwind(AssertUnwindSafe(|| classic_password() || unsafe { uia_password(uia) })).unwrap_or_else(|e| {
                    log::error!("password check panicked: {}", panic_text(e.as_ref()));
                    true
                });
                BUSY_SINCE.store(0, Ordering::Relaxed);
                FIELD_STATE.store(if secret { FIELD_SECRET } else { FIELD_SAFE }, Ordering::Relaxed);
            }
            let seed = jobs.iter().filter_map(|j| match j {
                Job::Seed(seq, end) => Some((*seq, *end)),
                Job::Check => None,
            }).last();
            if let Some((seq, at_end)) = seed {
                std::thread::sleep(Duration::from_millis(60));
                if FIELD_STATE.load(Ordering::Relaxed) != FIELD_SAFE {
                    continue;
                }
                BUSY_SINCE.store(now_ms(), Ordering::Relaxed);
                let got = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe { caret_context(uia, at_end) })).unwrap_or_else(|e| {
                    log::error!("caret context panicked: {}", panic_text(e.as_ref()));
                    None
                });
                BUSY_SINCE.store(0, Ordering::Relaxed);
                if let (Some((left, right)), Some(sink)) = (got, SINK.get()) {
                    sink(seq, left, right);
                }
            }
        }
    });
}

type GetOut = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type GetText = unsafe extern "system" fn(*mut c_void, i32, *mut *mut u16) -> i32;
type CompareEnds = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, i32, *mut i32) -> i32;
type MoveToRange = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, i32) -> i32;
type MoveBy = unsafe extern "system" fn(*mut c_void, i32, i32, i32, *mut i32) -> i32;

const UIA_TEXT_PATTERN: i32 = 10014;

unsafe fn range_text(range: *mut c_void, max: i32) -> String {
    let get_text: GetText = std::mem::transmute(slot(range, 12));
    let mut b: *mut u16 = ptr::null_mut();
    if get_text(range, max, &mut b) < 0 || b.is_null() {
        return String::new();
    }
    take_bstr(b)
}

unsafe fn caret_context(uia: *mut c_void, at_end: bool) -> Option<(String, Option<char>)> {
    if uia.is_null() {
        return None;
    }
    let get_focused: GetFocused = std::mem::transmute(slot(uia, 8));
    let mut el: *mut c_void = ptr::null_mut();
    if get_focused(uia, &mut el) < 0 || el.is_null() {
        return None;
    }
    let get_pat: GetPattern = std::mem::transmute(slot(el, 16));
    let mut tp: *mut c_void = ptr::null_mut();
    if get_pat(el, UIA_TEXT_PATTERN, &mut tp) < 0 || tp.is_null() {
        let value = if at_end { pattern_value(el).unwrap_or_default() } else { String::new() };
        release(el);
        return (!value.is_empty()).then_some((value, None));
    }
    let field = pattern_value(el);
    release(el);
    if field.as_deref().is_some_and(|f| f.is_empty()) {
        release(tp);
        return None;
    }
    let get_doc: GetOut = std::mem::transmute(slot(tp, 7));
    let mut doc: *mut c_void = ptr::null_mut();
    let _ = get_doc(tp, &mut doc);
    let get_sel: GetOut = std::mem::transmute(slot(tp, 5));
    let mut arr: *mut c_void = ptr::null_mut();
    let hr = get_sel(tp, &mut arr);
    release(tp);
    if hr < 0 || arr.is_null() {
        if !doc.is_null() {
            release(doc);
        }
        return None;
    }
    let len_fn: ArrLen = std::mem::transmute(slot(arr, 3));
    let get_fn: ArrGet = std::mem::transmute(slot(arr, 4));
    let mut n = 0i32;
    let _ = len_fn(arr, &mut n);
    let mut range: *mut c_void = ptr::null_mut();
    if n < 1 || get_fn(arr, 0, &mut range) < 0 || range.is_null() {
        release(arr);
        return None;
    }
    release(arr);
    if !range_text(range, 4).is_empty() {
        release(range);
        if !doc.is_null() {
            release(doc);
        }
        return None;
    }
    let clone: GetOut = std::mem::transmute(slot(range, 3));
    let mut ahead: *mut c_void = ptr::null_mut();
    let _ = clone(range, &mut ahead);
    let move_by: MoveBy = std::mem::transmute(slot(range, 14));
    let mut moved = 0i32;
    let _ = move_by(range, 0, 0, -48, &mut moved);
    if !doc.is_null() {
        let compare: CompareEnds = std::mem::transmute(slot(range, 5));
        let mut cmp = 0i32;
        if compare(range, 0, doc, 0, &mut cmp) >= 0 && cmp < 0 {
            let to_doc: MoveToRange = std::mem::transmute(slot(range, 15));
            let _ = to_doc(range, 0, doc, 0);
        }
        release(doc);
    }
    let left = range_text(range, -1);
    release(range);
    if let Some(f) = field.as_deref() {
        if !left.is_empty() && !crate::controller::seed_belongs(&left, f) {
            if !ahead.is_null() {
                release(ahead);
            }
            return None;
        }
    }
    let mut right = None;
    if !ahead.is_null() {
        let move_ahead: MoveBy = std::mem::transmute(slot(ahead, 14));
        let mut m = 0i32;
        let _ = move_ahead(ahead, 1, 0, 1, &mut m);
        right = range_text(ahead, 2).chars().next();
        release(ahead);
    }
    Some((left, right))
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
            value = pattern_value(el).unwrap_or_default();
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

unsafe fn pattern_value(el: *mut c_void) -> Option<String> {
    let get_pat: GetPattern = std::mem::transmute(slot(el, 16));
    let mut pat: *mut c_void = ptr::null_mut();
    if get_pat(el, UIA_VALUE_PATTERN, &mut pat) < 0 || pat.is_null() {
        return None;
    }
    let get_val: GetBstr = std::mem::transmute(slot(pat, 4));
    let mut b: *mut u16 = ptr::null_mut();
    let hr = get_val(pat, &mut b);
    release(pat);
    if hr < 0 || b.is_null() {
        return None;
    }
    Some(take_bstr(b))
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
