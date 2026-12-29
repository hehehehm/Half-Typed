use std::path::PathBuf;

fn path() -> PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("vault.session")
}

pub fn pin_path() -> PathBuf {
    layout_keeper_core::vault::default_path().with_file_name("vault.pinwrap")
}

fn tries_path() -> PathBuf {
    layout_keeper_core::vault::default_path().with_file_name("vault.pintries")
}

pub fn present() -> bool {
    path().is_file()
}

pub fn clear() {
    let _ = std::fs::remove_file(path());
}

pub const MAX_PIN_TRIES: u32 = 5;

pub fn pin_tries() -> u32 {
    let Ok(bytes) = std::fs::read(tries_path()) else { return 0 };
    #[cfg(windows)]
    {
        if let Some(plain) = unprotect_bytes(&bytes) {
            if let Ok(s) = std::str::from_utf8(&plain) {
                if let Ok(n) = s.trim().parse::<u32>() {
                    return n;
                }
            }
            return MAX_PIN_TRIES;
        }
        if bytes.len() <= 4 && bytes.iter().all(|b| b.is_ascii_digit() || b.is_ascii_whitespace()) {
            if let Ok(s) = std::str::from_utf8(&bytes) {
                if let Ok(n) = s.trim().parse::<u32>() {
                    return n;
                }
            }
        }
        MAX_PIN_TRIES
    }
    #[cfg(not(windows))]
    {
        std::str::from_utf8(&bytes).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(MAX_PIN_TRIES)
    }
}

pub fn pin_fail() {
    let n = pin_tries().saturating_add(1);
    let p = tries_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text = n.to_string();
    #[cfg(windows)]
    {
        if let Some(blob) = protect(text.as_bytes()) {
            let _ = std::fs::write(p, blob);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::fs::write(p, text);
    }
}

pub fn pin_reset() {
    let _ = std::fs::remove_file(tries_path());
}

pub fn store(key: &[u8; 32]) {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    #[cfg(windows)]
    {
        if let Some(blob) = protect(key) {
            let _ = std::fs::write(p, blob);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::fs::write(p, key);
    }
}

pub fn load() -> Option<[u8; 32]> {
    let bytes = std::fs::read(path()).ok()?;
    #[cfg(windows)]
    {
        unprotect(&bytes)
    }
    #[cfg(not(windows))]
    {
        if bytes.len() == 32 {
            let mut k = [0u8; 32];
            k.copy_from_slice(&bytes);
            Some(k)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn protect(key: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let mut input = Blob { cb_data: key.len() as u32, pb_data: key.as_ptr() as *mut u8 };
        let mut output = Blob { cb_data: 0, pb_data: std::ptr::null_mut() };
        if CryptProtectData(&mut input, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output) == 0 {
            return None;
        }
        let out = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec();
        LocalFree(output.pb_data as *mut std::ffi::c_void);
        Some(out)
    }
}

#[cfg(windows)]
fn unprotect_bytes(blob: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let mut input = Blob { cb_data: blob.len() as u32, pb_data: blob.as_ptr() as *mut u8 };
        let mut output = Blob { cb_data: 0, pb_data: std::ptr::null_mut() };
        if CryptUnprotectData(&mut input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output) == 0 {
            return None;
        }
        let out = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec();
        LocalFree(output.pb_data as *mut std::ffi::c_void);
        Some(out)
    }
}

#[cfg(windows)]
fn unprotect(blob: &[u8]) -> Option<[u8; 32]> {
    let slice = unprotect_bytes(blob)?;
    (slice.len() == 32).then(|| {
        let mut k = [0u8; 32];
        k.copy_from_slice(&slice);
        k
    })
}

#[cfg(windows)]
#[repr(C)]
struct Blob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[cfg(windows)]
#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(input: *mut Blob, desc: *const u16, entropy: *const Blob, reserved: *mut std::ffi::c_void, prompt: *mut std::ffi::c_void, flags: u32, output: *mut Blob) -> i32;
    fn CryptUnprotectData(input: *mut Blob, desc: *mut *mut u16, entropy: *const Blob, reserved: *mut std::ffi::c_void, prompt: *mut std::ffi::c_void, flags: u32, output: *mut Blob) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(ptr: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}
