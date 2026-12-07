#![cfg(windows)]

use std::ffi::c_void;
use std::ptr;
use windows_sys::core::GUID;

pub const APP_ID: &str = "Typed.Typed";

type Qi = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
type Rel = unsafe extern "system" fn(*mut c_void) -> u32;
type Load = unsafe extern "system" fn(*mut c_void, *const u16, u32) -> i32;
type Save = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
type SetValue = unsafe extern "system" fn(*mut c_void, *const Key, *const Variant) -> i32;
type Commit = unsafe extern "system" fn(*mut c_void) -> i32;

#[repr(C)]
struct Key {
    fmt: GUID,
    pid: u32,
}

#[repr(C)]
struct Variant {
    vt: u16,
    r: [u16; 3],
    ptr: *mut c_void,
    pad: usize,
}

unsafe fn slot<T>(obj: *mut c_void, i: usize) -> T {
    let vtbl = *(obj as *const *const usize);
    std::mem::transmute_copy(&*vtbl.add(i))
}

pub fn tag_shortcut(path: &str) -> Result<(), String> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let id: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
    let clsid = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    let iid_link = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    let iid_file = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    let iid_store = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(ptr::null(), 0x2);
        let mut link: *mut c_void = ptr::null_mut();
        let hr = windows_sys::Win32::System::Com::CoCreateInstance(&clsid, ptr::null_mut(), 1, &iid_link, &mut link);
        if hr < 0 || link.is_null() {
            return Err(format!("CoCreateInstance {hr:#x}"));
        }
        let qi: Qi = slot(link, 0);
        let mut file: *mut c_void = ptr::null_mut();
        let mut store: *mut c_void = ptr::null_mut();
        let result = (|| {
            if qi(link, &iid_file, &mut file) < 0 {
                return Err("no IPersistFile".to_string());
            }
            let load: Load = slot(file, 5);
            if load(file, wide.as_ptr(), 2) < 0 {
                return Err("cannot load shortcut".to_string());
            }
            if qi(link, &iid_store, &mut store) < 0 {
                return Err("no IPropertyStore".to_string());
            }
            let key = Key { fmt: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
            let var = Variant { vt: 31, r: [0; 3], ptr: id.as_ptr() as *mut c_void, pad: 0 };
            let set: SetValue = slot(store, 6);
            if set(store, &key, &var) < 0 {
                return Err("SetValue failed".to_string());
            }
            let commit: Commit = slot(store, 7);
            if commit(store) < 0 {
                return Err("Commit failed".to_string());
            }
            let save: Save = slot(file, 6);
            if save(file, wide.as_ptr(), 1) < 0 {
                return Err("cannot save shortcut".to_string());
            }
            Ok(())
        })();
        for o in [store, file, link] {
            if !o.is_null() {
                let rel: Rel = slot(o, 2);
                rel(o);
            }
        }
        result
    }
}
