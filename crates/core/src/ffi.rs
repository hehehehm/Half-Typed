
use crate::engine::{Decision, Engine, EngineOptions};
use crate::layout::{self, Lang};
use std::ffi::{c_char, CStr, CString};

unsafe fn to_str<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    CStr::from_ptr(p).to_str().ok()
}

fn into_c(s: String) -> *mut c_char {
    CString::new(s).map(CString::into_raw).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn lk_convert_layout(text: *const c_char) -> *mut c_char {
    let Some(t) = to_str(text) else { return std::ptr::null_mut() };
    let from = layout::detect_script(t).unwrap_or(Lang::En);
    into_c(layout::convert(t, from))
}

#[no_mangle]
pub unsafe extern "C" fn lk_autocorrect_word(word: *const c_char) -> *mut c_char {
    let Some(w) = to_str(word) else { return std::ptr::null_mut() };
    match Engine::new(EngineOptions::default()).decide(w) {
        Decision::Convert { text, .. } => into_c(text),
        Decision::Keep(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn lk_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}
