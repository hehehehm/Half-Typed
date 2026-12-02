use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static GEN: AtomicU64 = AtomicU64::new(0);

pub fn show_correction(typed: &str, fixed: &str) {
    let text = format!("{typed} → {fixed}  ·  ⌫ отменить");
    show_text(&text);
}

pub fn show_text(text: &str) {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let text = text.to_string();
    std::thread::Builder::new()
        .name("typed-toast".into())
        .spawn(move || paint(gen, &text))
        .ok();
}

pub fn show_layout(label: &str) {
    #[cfg(windows)]
    windows::chip(label);
    #[cfg(not(windows))]
    show_text(label);
}

pub fn dismiss() {
    GEN.fetch_add(1, Ordering::SeqCst);
}

fn alive(gen: u64) -> bool {
    GEN.load(Ordering::SeqCst) == gen
}

fn paint(gen: u64, text: &str) {
    #[cfg(target_os = "linux")]
    linux::paint(gen, text);
    #[cfg(target_os = "windows")]
    windows::paint(gen, text);
    #[cfg(target_os = "macos")]
    macos::paint(gen, text);
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    let _ = (gen, text);
}

fn wait_or_timeout(gen: u64) {
    let start = std::time::Instant::now();
    while alive(gen) && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{alive, wait_or_timeout};
    use std::ffi::CString;
    use std::ptr;
    use x11_dl::xlib;

    pub fn paint(gen: u64, text: &str) {
        let Ok(xl) = xlib::Xlib::open() else { return };
        unsafe {
            (xl.XSetErrorHandler)(Some(ignore));
            let dpy = (xl.XOpenDisplay)(ptr::null());
            if dpy.is_null() {
                return;
            }
            let screen = (xl.XDefaultScreen)(dpy);
            let root = (xl.XRootWindow)(dpy, screen);
            let mut root_x = 0;
            let mut root_y = 0;
            let mut wx = 0;
            let mut wy = 0;
            let mut mask = 0u32;
            let mut child = 0;
            let mut root_r = 0;
            (xl.XQueryPointer)(dpy, root, &mut root_r, &mut child, &mut root_x, &mut root_y, &mut wx, &mut wy, &mut mask);
            let w = (text.chars().count() as i32 * 8 + 28).clamp(160, 720);
            let h = 36;
            let x = (root_x + 16).max(0);
            let y = (root_y + 20).max(0);
            let win = (xl.XCreateSimpleWindow)(dpy, root, x, y, w as u32, h as u32, 0, 0, 0x001C1E22);
            let mut attr: xlib::XSetWindowAttributes = std::mem::zeroed();
            attr.override_redirect = xlib::True;
            attr.background_pixel = 0x001C1E22;
            attr.border_pixel = 0x003A3E44;
            attr.save_under = xlib::True;
            (xl.XChangeWindowAttributes)(
                dpy,
                win,
                xlib::CWOverrideRedirect | xlib::CWBackPixel | xlib::CWBorderPixel | xlib::CWSaveUnder,
                &mut attr,
            );
            (xl.XSelectInput)(dpy, win, xlib::ExposureMask);
            (xl.XMapRaised)(dpy, win);
            let gc = (xl.XCreateGC)(dpy, win, 0, ptr::null_mut());
            (xl.XSetForeground)(dpy, gc, 0x00F3F4F6);
            let fs_name = CString::new("-*-*-*-*-*-*-13-*-*-*-*-*-*-*").unwrap();
            let mut missing: *mut *mut i8 = ptr::null_mut();
            let mut nmissing = 0;
            let mut def_string: *mut i8 = ptr::null_mut();
            let fontset = (xl.XCreateFontSet)(dpy, fs_name.as_ptr(), &mut missing, &mut nmissing, &mut def_string);
            if !missing.is_null() {
                (xl.XFreeStringList)(missing);
            }
            let ctext = CString::new(text.replace('\0', "")).unwrap_or_else(|_| CString::new("typed").unwrap());
            if !fontset.is_null() {
                (xl.Xutf8DrawString)(dpy, win, fontset, gc, 14, 24, ctext.as_ptr(), ctext.as_bytes().len() as i32);
            } else {
                (xl.XDrawString)(dpy, win, gc, 14, 24, ctext.as_ptr(), ctext.as_bytes().len() as i32);
            }
            (xl.XFlush)(dpy);
            wait_or_timeout(gen);
            let _ = alive(gen);
            if !fontset.is_null() {
                (xl.XFreeFontSet)(dpy, fontset);
            }
            (xl.XFreeGC)(dpy, gc);
            (xl.XDestroyWindow)(dpy, win);
            (xl.XCloseDisplay)(dpy);
        }
    }

    extern "C" fn ignore(_d: *mut xlib::Display, _e: *mut xlib::XErrorEvent) -> i32 {
        0
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::wait_or_timeout;
    use std::ptr;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, SetBkMode, SetTextColor, TextOutW, TRANSPARENT,
        PAINTSTRUCT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        PeekMessageW, PostQuitMessage, RegisterClassW, SetWindowPos, ShowWindow, TranslateMessage,
        CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, PM_REMOVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
        WM_DESTROY, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows_sys::Win32::Foundation::POINT;

    struct Ctx {
        text: Vec<u16>,
    }

    pub fn chip(label: &str) {
        let gen = super::GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let label = label.to_string();
        std::thread::Builder::new()
            .name("typed-layout".into())
            .spawn(move || paint_chip(gen, &label))
            .ok();
    }

    fn paint_chip(gen: u64, text: &str) {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        let class: Vec<u16> = "TypedLayoutChip\0".encode_utf16().collect();
        unsafe {
            let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: CreateSolidBrush(0x00F23C28),
                lpszMenuName: ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let pt = caret_or_cursor();
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
                class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                pt.x + 4,
                (pt.y + 18).max(0),
                46,
                26,
                ptr::null_mut(),
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }
            let boxed = Box::into_raw(Box::new(Ctx { text: wide }));
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                boxed as isize,
            );
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let start = std::time::Instant::now();
            let mut msg = std::mem::zeroed();
            while start.elapsed() < std::time::Duration::from_millis(800) && super::alive(gen) {
                while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            DestroyWindow(hwnd);
        }
    }

    fn caret_or_cursor() -> POINT {
        unsafe {
            let mut info: windows_sys::Win32::UI::WindowsAndMessaging::GUITHREADINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<windows_sys::Win32::UI::WindowsAndMessaging::GUITHREADINFO>() as u32;
            if windows_sys::Win32::UI::WindowsAndMessaging::GetGUIThreadInfo(0, &mut info) != 0 && !info.hwndCaret.is_null() {
                let r = info.rcCaret;
                if r.right > r.left || r.bottom > r.top {
                    let mut pt = POINT { x: r.left, y: r.bottom };
                    if windows_sys::Win32::Graphics::Gdi::ClientToScreen(info.hwndCaret, &mut pt) != 0 {
                        return pt;
                    }
                }
            }
            let mut pt = POINT { x: 80, y: 80 };
            GetCursorPos(&mut pt);
            pt
        }
    }

    pub fn paint(gen: u64, text: &str) {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        std::thread::scope(|_| {});
        let class: Vec<u16> = "TypedCaretToast\0".encode_utf16().collect();
        unsafe {
            let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: CreateSolidBrush(0x001C1E22),
                lpszMenuName: ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let w = (text.chars().count() as i32 * 8 + 28).clamp(160, 720);
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                pt.x + 16,
                pt.y + 20,
                w,
                36,
                ptr::null_mut(),
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }
            let boxed = Box::into_raw(Box::new(Ctx { text: wide }));
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                boxed as isize,
            );
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | 0x0002);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let start = std::time::Instant::now();
            let mut msg = std::mem::zeroed();
            while start.elapsed() < std::time::Duration::from_secs(2) && super::alive(gen) {
                while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                    if msg.message == windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT {
                        return;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            DestroyWindow(hwnd);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
                let hdc = BeginPaint(hwnd, &mut ps);
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, 0x00F3F4F6);
                let data = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                );
                if data != 0 {
                    let ctx = &*(data as *const Ctx);
                    TextOutW(hdc, 12, 10, ctx.text.as_ptr(), ctx.text.len() as i32 - 1);
                }
                EndPaint(hwnd, &ps);
                0
            }
            WM_DESTROY => {
                let data = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                );
                if data != 0 {
                    drop(Box::from_raw(data as *mut Ctx));
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        hwnd,
                        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        0,
                    );
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::wait_or_timeout;
    pub fn paint(gen: u64, _text: &str) {
        wait_or_timeout(gen);
    }
}
