use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetGUIThreadInfo, GetWindowLongW, GUITHREADINFO, GWL_STYLE};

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
