
use crate::controller::{Command, Controller, Input};
use crate::picker::Press;
use layout_keeper_core::{layout, HotkeyCode, Key, Lang, Replacement};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HANDLE, BOOL, HWND, LPARAM, LRESULT, WPARAM, INVALID_HANDLE_VALUE, POINT, RECT};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    Thread32First, Thread32Next, THREADENTRY32, TH32CS_SNAPTHREAD,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, CreateMutexW, GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
    OpenMutexW, OpenProcess, QueryFullProcessImageNameW, SetPriorityClass, SetProcessInformation,
    TerminateProcess, WaitForSingleObject, ABOVE_NORMAL_PRIORITY_CLASS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_TERMINATE, ProcessPowerThrottling,
    SYNCHRONIZATION_SYNCHRONIZE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, GetKeyboardLayoutList, SendInput, SetActiveWindow, HKL, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LSHIFT,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LWIN, VK_MENU, VK_OEM_3, VK_RETURN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetDC, GetDeviceCaps, GetMonitorInfoW, MonitorFromWindow, ReleaseDC, HDC, LOGPIXELSX, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, WINEVENT_OUTOFCONTEXT, FindWindowW, GetAncestor, GetClassNameW, GetForegroundWindow,
    GetGUIThreadInfo, GetMessageW, GetWindowTextW, GetTopWindow, GetWindow, GetWindowLongW, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, GA_ROOT, GUI_CARETBLINKING, GUITHREADINFO, GWL_EXSTYLE, GW_HWNDFIRST, GW_HWNDNEXT, GW_OWNER,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    AllowSetForegroundWindow, ASFW_ANY, BringWindowToTop, PostMessageW, PostThreadMessageW, SetForegroundWindow, SetTimer, SetWindowsHookExW, ShowWindow, ShowWindowAsync, SW_HIDE,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MSLLHOOKSTRUCT, SW_RESTORE, SW_SHOW, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_APP, WM_INPUTLANGCHANGEREQUEST, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_CLOSE, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

static LAST_HWND: AtomicIsize = AtomicIsize::new(0);

const LK_MAGIC: usize = 0x4C4B_5045;
const WM_LK_FLUSH: u32 = WM_APP + 1;
const WM_LK_SEL_DONE: u32 = WM_APP + 2;
const WM_LK_SEED: u32 = WM_APP + 3;
const WM_LK_PICK: u32 = WM_APP + 5;
const WM_LK_TICK: u32 = WM_APP + 6;

static KB_HOOK: AtomicIsize = AtomicIsize::new(0);
static HOOK_MOD: AtomicIsize = AtomicIsize::new(0);
static LAST_KB: AtomicU32 = AtomicU32::new(0);
static LAST_REINSTALL: AtomicU32 = AtomicU32::new(0);
static KEY_SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_TICK: AtomicBool = AtomicBool::new(false);
static USER_LAYOUT_SWITCH: AtomicBool = AtomicBool::new(false);
static SEED_QUEUE: std::sync::Mutex<VecDeque<SeedMsg>> = std::sync::Mutex::new(VecDeque::new());
static SEL_DONE_QUEUE: std::sync::Mutex<VecDeque<Lang>> = std::sync::Mutex::new(VecDeque::new());

#[derive(Clone, Copy)]
struct Deferred {
    vk: u32,
    scan: u32,
    flags: u32,
    down: bool,
}

struct SeedMsg {
    seq: u64,
    left: String,
    right: Option<char>,
}

const M_SHIFT: u8 = 1;
const M_CTRL: u8 = 2;
const M_ALT: u8 = 4;
const M_WIN: u8 = 8;

fn mod_bit(vk: u32) -> u8 {
    match vk {
        0x10 | 0xA0 | 0xA1 => M_SHIFT,
        0x11 | 0xA2 | 0xA3 => M_CTRL,
        0x12 | 0xA4 | 0xA5 => M_ALT,
        0x5B | 0x5C => M_WIN,
        _ => 0,
    }
}

fn live_mods() -> u8 {
    let mut m = 0;
    for vk in [0x10u16, 0x11, 0x12, 0x5B, 0x5C] {
        if unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 } {
            m |= mod_bit(vk as u32);
        }
    }
    m
}

fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into())
}

struct WinKeys {
    hook_thread: u32,
}

impl crate::selection::Keys for WinKeys {
    fn modifiers_held(&self) -> bool {
        [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(key_down)
    }
    fn copy(&self) {
        send_chord(&[VK_LCONTROL], 0x43);
    }
    fn paste(&self) {
        send_chord(&[VK_LCONTROL], 0x56);
    }
    fn select_word_left(&self) {
        send_chord_ext(&[VK_LCONTROL, VK_LSHIFT], VK_LEFT, true);
    }
    fn done(&self, target: Lang) {
        if let Ok(mut q) = SEL_DONE_QUEUE.lock() {
            if q.len() >= 8 {
                q.pop_front();
            }
            q.push_back(target);
        }
        unsafe { PostThreadMessageW(self.hook_thread, WM_LK_SEL_DONE, 0, 0); }
    }
}

fn send_chord(mods: &[u16], vk: u16) {
    send_chord_ext(mods, vk, false)
}

fn send_chord_ext(mods: &[u16], vk: u16, extended: bool) {
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
    let ext = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let mut v: Vec<INPUT> = mods.iter().map(|&k| key_input(k, 0, 0)).collect();
    v.push(key_input(vk, 0, ext));
    v.push(key_input(vk, 0, ext | KEYEVENTF_KEYUP));
    v.extend(mods.iter().rev().map(|&k| key_input(k, 0, KEYEVENTF_KEYUP)));
    unsafe {
        SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

struct State {
    ctl: Controller,
    pending: Vec<Command>,
    thread_id: u32,
    lshift: bool,
    rshift: bool,
    swallow_up: Option<u32>,
    word_lang: Option<Lang>,
    picker_gen: u64,
    pending_switch: Option<PendingSwitch>,
}

#[derive(Clone, Copy)]
struct PendingSwitch {
    hwnd: isize,
    lang: Lang,
    since: Instant,
    tries: u8,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static DEFER: RefCell<VecDeque<Deferred>> = const { RefCell::new(VecDeque::new()) };
    static MODS: Cell<u8> = const { Cell::new(0) };
    static REPLAY: Cell<bool> = const { Cell::new(false) };
}

fn key_down(vk: u16) -> bool {
    let bit = mod_bit(vk as u32);
    if bit != 0 && REPLAY.with(|r| r.get()) {
        return MODS.with(|m| m.get()) & bit != 0;
    }
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn shortcut_mods() -> bool {
    key_down(VK_CONTROL) || key_down(VK_MENU) || key_down(VK_LWIN) || key_down(VK_RWIN)
}

fn live_layout() -> Option<Lang> {
    foreground().1
}

fn lang_of_hkl(h: HKL) -> Option<Lang> {
    match (h as usize) & 0x3ff {
        0x09 => Some(Lang::En),
        0x19 => Some(Lang::Ru),
        _ => None,
    }
}

unsafe fn usable_window(hwnd: HWND, walking: bool) -> bool {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return false;
    }
    if walking && !GetWindow(hwnd, GW_OWNER).is_null() {
        return false;
    }
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if style & WS_EX_TOOLWINDOW != 0 && style & WS_EX_APPWINDOW == 0 {
        return false;
    }
    let mut class = [0u16; 256];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
    !matches!(String::from_utf16_lossy(&class[..len]).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" |
        "ForegroundStaging" | "NotifyIconOverflowWindow")
}

fn target_window() -> HWND {
    unsafe {
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let mut hwnd = ptr::null_mut();
        if GetGUIThreadInfo(0, &mut info) != 0 {
            hwnd = if !info.hwndFocus.is_null() { info.hwndFocus } else { info.hwndActive };
        }
        if hwnd.is_null() {
            hwnd = GetForegroundWindow();
        }
        if !hwnd.is_null() {
            hwnd = GetAncestor(hwnd, GA_ROOT);
        }
        if usable_window(hwnd, false) {
            return hwnd;
        }
        let fg = GetAncestor(GetForegroundWindow(), GA_ROOT);
        if usable_window(fg, false) {
            return fg;
        }
        let mut next = if hwnd.is_null() {
            GetTopWindow(ptr::null_mut())
        } else {
            GetWindow(hwnd, GW_HWNDFIRST)
        };
        for _ in 0..4096 {
            if next.is_null() {
                break;
            }
            if usable_window(next, true) {
                return next;
            }
            next = GetWindow(next, GW_HWNDNEXT);
        }
        ptr::null_mut()
    }
}

fn foreground() -> (Option<String>, Option<Lang>) {
    foreground_for(target_window())
}

unsafe fn focus_window(hwnd: HWND) -> HWND {
    let root = if hwnd.is_null() { ptr::null_mut() } else { GetAncestor(hwnd, GA_ROOT) };
    let mut fg_info: GUITHREADINFO = std::mem::zeroed();
    fg_info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    if GetGUIThreadInfo(0, &mut fg_info) != 0 {
        for w in [fg_info.hwndFocus, fg_info.hwndCaret, fg_info.hwndActive] {
            if !w.is_null() && IsWindow(w) != 0 && (root.is_null() || GetAncestor(w, GA_ROOT) == root) {
                return w;
            }
        }
    }
    let mut info: GUITHREADINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    let tid = if hwnd.is_null() { 0 } else { GetWindowThreadProcessId(hwnd, ptr::null_mut()) };
    if GetGUIThreadInfo(tid, &mut info) != 0 {
        for w in [info.hwndFocus, info.hwndCaret, info.hwndActive] {
            if !w.is_null() && IsWindow(w) != 0 {
                return w;
            }
        }
    }
    if !hwnd.is_null() {
        hwnd
    } else {
        GetForegroundWindow()
    }
}

unsafe fn find_hkl(lang: Lang) -> Option<HKL> {
    let mut list: [HKL; 32] = [ptr::null_mut(); 32];
    let n = GetKeyboardLayoutList(list.len() as i32, list.as_mut_ptr()).max(0) as usize;
    list[..n].iter().copied().find(|&h| lang_of_hkl(h) == Some(lang))
}

const CLSID_TF_INPUT_PROCESSOR_PROFILES: GUID = GUID {
    data1: 0x33C53A50,
    data2: 0xF456,
    data3: 0x4884,
    data4: [0xB0, 0x49, 0x85, 0xFD, 0x64, 0x3E, 0xCF, 0xED],
};
const IID_ITF_INPUT_PROCESSOR_PROFILE_MGR: GUID = GUID {
    data1: 0x71C6E74C,
    data2: 0x0F28,
    data3: 0x11D8,
    data4: [0xA8, 0x2A, 0x00, 0x06, 0x5B, 0x84, 0x43, 0x5C],
};
const GUID_NULL: GUID = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
const TF_PROFILETYPE_KEYBOARDLAYOUT: u32 = 2;
const TF_IPPMF_FORSESSION: u32 = 0x20000000;
const TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE: u32 = 0x00000004;
const INPUTLANGCHANGE_SYSCHARSET: WPARAM = 1;

#[repr(C)]
struct TfProfileMgrVtbl {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
    activate_profile: unsafe extern "system" fn(
        *mut std::ffi::c_void,
        u32,
        u16,
        *const GUID,
        *const GUID,
        HKL,
        u32,
    ) -> HRESULT,
}

#[repr(C)]
struct TfProfileMgr {
    vtbl: *const TfProfileMgrVtbl,
}

unsafe fn tsf_activate_layout(hkl: HKL) -> bool {
    let _ = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
    let mut raw: *mut std::ffi::c_void = ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_TF_INPUT_PROCESSOR_PROFILES,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITF_INPUT_PROCESSOR_PROFILE_MGR,
        &mut raw,
    );
    if hr < 0 || raw.is_null() {
        log::warn!("TSF CoCreateInstance failed: hr=0x{:08x}", hr as u32);
        return false;
    }
    let mgr = raw as *mut TfProfileMgr;
    let langid = (hkl as usize & 0xFFFF) as u16;
    let res = ((*(*mgr).vtbl).activate_profile)(
        raw,
        TF_PROFILETYPE_KEYBOARDLAYOUT,
        langid,
        &GUID_NULL,
        &GUID_NULL,
        hkl,
        TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
    );
    ((*(*mgr).vtbl).release)(raw);
    if res < 0 {
        log::warn!("TSF ActivateProfile failed: hr=0x{:08x} hkl=0x{:x}", res as u32, hkl as usize);
        return false;
    }
    true
}

fn foreground_for(hwnd: HWND) -> (Option<String>, Option<Lang>) {
    unsafe {
        if hwnd.is_null() {
            return (None, None);
        }
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(hwnd, &mut pid);
        if tid == 0 {
            return (None, None);
        }
        let focus = focus_window(hwnd);
        let focus_tid = if !focus.is_null() { GetWindowThreadProcessId(focus, ptr::null_mut()) } else { 0 };
        let lang = (if focus_tid != 0 { lang_of_hkl(GetKeyboardLayout(focus_tid)) } else { None })
            .or_else(|| lang_of_hkl(GetKeyboardLayout(tid)));
        let mut app = None;
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !h.is_null() {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
                app = Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase());
            }
            CloseHandle(h);
        }
        (app, lang)
    }
}

fn switch_layout(lang: Lang) -> bool {
    switch_layout_for(target_window(), lang)
}

fn switch_layout_for(hwnd: HWND, lang: Lang) -> bool {
    unsafe {
        let Some(hkl) = find_hkl(lang) else {
            log::warn!("no installed keyboard layout for {lang} (Settings → Time & language → Language)");
            return false;
        };
        let base = if hwnd.is_null() { GetForegroundWindow() } else { hwnd };
        let root = if base.is_null() { base } else { GetAncestor(base, GA_ROOT) };
        if root.is_null() || IsIconic(root) != 0 || IsWindowVisible(root) == 0 {
            return false;
        }
        let root_tid = GetWindowThreadProcessId(root, ptr::null_mut());
        if root_tid == 0 {
            return false;
        }
        let tsf_ok = tsf_activate_layout(hkl);
        let mut targets: Vec<HWND> = vec![root];
        let mut fg_info: GUITHREADINFO = std::mem::zeroed();
        fg_info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(0, &mut fg_info) != 0 {
            for w in [fg_info.hwndFocus, fg_info.hwndActive, fg_info.hwndCaret] {
                if !w.is_null() && IsWindow(w) != 0 && GetAncestor(w, GA_ROOT) == root && !targets.contains(&w) {
                    targets.push(w);
                }
            }
        }
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(root_tid, &mut info) != 0 {
            for w in [info.hwndFocus, info.hwndActive, info.hwndCaret] {
                if !w.is_null() && IsWindow(w) != 0 && !targets.contains(&w) {
                    targets.push(w);
                }
            }
        }
        let focus = focus_window(root);
        if !focus.is_null() && IsWindow(focus) != 0 && !targets.contains(&focus) {
            targets.push(focus);
        }
        let fg = GetForegroundWindow();
        if !fg.is_null() && GetAncestor(fg, GA_ROOT) == root && !targets.contains(&fg) {
            targets.push(fg);
        }
        let mut posted = false;
        for w in &targets {
            posted |= PostMessageW(*w, WM_INPUTLANGCHANGEREQUEST, INPUTLANGCHANGE_SYSCHARSET, hkl as LPARAM) != 0;
        }
        if !tsf_ok && !posted {
            log::warn!("switch_layout_for({lang}) failed: targets={} err={}", targets.len(), GetLastError());
        } else {
            log::debug!("switch_layout_for({lang}): tsf_ok={tsf_ok} posted={posted} targets={}", targets.len());
        }
        tsf_ok || posted
    }
}

fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: LK_MAGIC } },
    }
}

fn replace(r: &Replacement, allow_switch: bool) -> Result<(), String> {
    const MODS: [u16; 8] = [VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN];
    let held = MODS.map(key_down);
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.lshift = held[0];
            st.rshift = held[1];
        }
    });
    let mut inputs = Vec::with_capacity(r.delete * 2 + r.insert.len() * 2 + 10);
    for (vk, down) in MODS.into_iter().zip(held) {
        if down { inputs.push(key_input(vk, 0, KEYEVENTF_KEYUP)); }
    }
    for _ in 0..r.delete {
        inputs.push(key_input(VK_BACK, 0, 0));
        inputs.push(key_input(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    for c in r.insert.chars() {
        match c {
            '\n' | '\r' | '\t' => {
                let vk = if c == '\t' { VK_TAB } else { VK_RETURN };
                let shift_was = held[0] || held[1];
                if shift_was {
                    inputs.push(key_input(VK_LSHIFT, 0, 0));
                }
                inputs.push(key_input(vk, 0, 0));
                inputs.push(key_input(vk, 0, KEYEVENTF_KEYUP));
                if shift_was {
                    inputs.push(key_input(VK_LSHIFT, 0, KEYEVENTF_KEYUP));
                }
            }
            _ => {
                let mut units = [0u16; 2];
                for &u in c.encode_utf16(&mut units).iter() {
                    inputs.push(key_input(0, u, KEYEVENTF_UNICODE));
                    inputs.push(key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    let complete = sent as usize == inputs.len();
    if complete && allow_switch {
        let dest = target_window();
        switch_layout_for(dest, r.target);
        arm_pending_switch(dest, r.target);
    }
    let physical = STATE.with(|s| s.borrow().as_ref().map(|st| [st.lshift, st.rshift]).unwrap_or([held[0], held[1]]));
    let restore: Vec<INPUT> = [VK_LSHIFT, VK_RSHIFT].into_iter().zip([held[0], held[1]]).zip(physical)
        .filter_map(|((vk, was_down), still_down)| {
            (was_down && still_down).then(|| key_input(vk, 0, 0))
        }).collect();
    if !restore.is_empty() {
        unsafe { SendInput(restore.len() as u32, restore.as_ptr(), std::mem::size_of::<INPUT>() as i32); }
    }
    if !complete {
        return Err(format!("SendInput sent {sent}/{} events (elevated target window?)", inputs.len()));
    }
    Ok(())
}

fn us_char(vk: u32, shift: bool) -> Option<char> {
    let pick = |a: char, b: char| Some(if shift { b } else { a });
    match vk {
        0x41..=0x5A => {
            let c = char::from(vk as u8 + 32);
            Some(if shift { c.to_ascii_uppercase() } else { c })
        }
        0x30..=0x39 => {
            let i = (vk - 0x30) as usize;
            pick(char::from(b'0' + i as u8), ")!@#$%^&*(".chars().nth(i)?)
        }
        0xBA => pick(';', ':'),
        0xBB => pick('=', '+'),
        0xBC => pick(',', '<'),
        0xBD => pick('-', '_'),
        0xBE => pick('.', '>'),
        0xBF => pick('/', '?'),
        0xC0 => pick('`', '~'),
        0xDB => pick('[', '{'),
        0xDC => pick('\\', '|'),
        0xDD => pick(']', '}'),
        0xDE => pick('\'', '"'),
        0x20 => Some(' '),
        _ => None,
    }
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5)
}

fn vk_to_hotkey_code(vk: u32) -> Option<HotkeyCode> {
    match vk {
        0x13 => Some(HotkeyCode::Pause),
        0x20 => Some(HotkeyCode::Space),
        0x09 => Some(HotkeyCode::Tab),
        0x0D => Some(HotkeyCode::Enter),
        0x1B => Some(HotkeyCode::Escape),
        0x08 => Some(HotkeyCode::Backspace),
        0x30..=0x39 => Some(HotkeyCode::Digit((vk - 0x30) as u8)),
        0x41..=0x5A => Some(HotkeyCode::Letter(char::from(vk as u8))),
        0x70..=0x7B => Some(HotkeyCode::F((vk - 0x6F) as u8)),
        _ => None,
    }
}

fn combo_mods() -> (bool, bool, bool, bool) {
    (
        key_down(VK_CONTROL),
        key_down(VK_MENU),
        key_down(VK_SHIFT),
        key_down(VK_LWIN) || key_down(VK_RWIN),
    )
}

fn match_hotkey(st: &State, vk: u32) -> Option<Input> {
    let code = vk_to_hotkey_code(vk)?;
    let (c, a, s, m) = combo_mods();
    if st.ctl.matches_undo_combo(code, c, a, s, m) {
        Some(Input::Undo)
    } else if vk == 0x5A && c && !a && !s && !m && st.ctl.has_fresh_fix() {
        Some(Input::Undo)
    } else if st.ctl.hotkey().matches_relaxed_shift(code, c, a, s, m) {
        Some(Input::Hotkey)
    } else if st.ctl.summon_hotkey().matches(code, c, a, s, m) {
        Some(Input::Summon)
    } else if st.ctl.pause_hotkey().is_some_and(|h| h.matches(code, c, a, s, m)) {
        Some(Input::Pause)
    } else if st.ctl.dict_hotkey().is_some_and(|h| h.matches(code, c, a, s, m)) {
        Some(Input::AddWord)
    } else {
        None
    }
}

fn caret_spot() -> crate::picker::win::Spot {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg, ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let mut spot = None;
        if GetGUIThreadInfo(tid, &mut info) != 0 && !info.hwndCaret.is_null() {
            let r: RECT = info.rcCaret;
            if r.bottom > r.top {
                let mut a = POINT { x: r.left, y: r.top };
                let mut b = POINT { x: r.left, y: r.bottom };
                if ClientToScreen(info.hwndCaret, &mut a) != 0 && ClientToScreen(info.hwndCaret, &mut b) != 0 {
                    spot = Some((a.x, a.y, b.y));
                }
            }
        }
        let (left, top, bottom) = spot.or_else(|| msaa_caret(fg)).unwrap_or_else(|| {
            let mut p = POINT { x: 0, y: 0 };
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            (p.x, p.y, p.y + 20)
        });
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mut work = [0i32, 0, 1920, 1080];
        if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
            work = [mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom];
        }
        crate::picker::win::Spot { left, top, bottom, work, scale: dpi_scale(fg) }
    }
}

#[repr(C)]
struct AccVar {
    vt: u16,
    r: [u16; 3],
    val: i64,
    pad: i64,
}

type AccLocation = unsafe extern "system" fn(*mut std::ffi::c_void, *mut i32, *mut i32, *mut i32, *mut i32, AccVar) -> i32;
type AccRelease = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;

fn msaa_caret(fg: HWND) -> Option<(i32, i32, i32)> {
    static COM: std::sync::Once = std::sync::Once::new();
    COM.call_once(|| unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(ptr::null(), 0x2);
    });
    let iid = windows_sys::core::GUID::from_u128(0x618736e0_3c3d_11cf_810c_00aa00389b71);
    unsafe {
        let mut obj: *mut std::ffi::c_void = ptr::null_mut();
        let focus = {
            let tid = GetWindowThreadProcessId(fg, ptr::null_mut());
            let mut info: GUITHREADINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            if GetGUIThreadInfo(tid, &mut info) != 0 && !info.hwndFocus.is_null() { info.hwndFocus } else { fg }
        };
        if windows_sys::Win32::UI::Accessibility::AccessibleObjectFromWindow(focus, 0xFFFF_FFF8, &iid, &mut obj) < 0 || obj.is_null() {
            return None;
        }
        let vtbl = *(obj as *const *const usize);
        let loc: AccLocation = std::mem::transmute(*vtbl.add(22));
        let rel: AccRelease = std::mem::transmute(*vtbl.add(2));
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        let hr = loc(obj, &mut x, &mut y, &mut w, &mut h, AccVar { vt: 3, r: [0; 3], val: 0, pad: 0 });
        rel(obj);
        (hr >= 0 && h > 0 && (x != 0 || y != 0)).then_some((x, y, y + h))
    }
}

fn sync_picker(st: &mut State) {
    let g = st.ctl.offer_gen();
    if g == st.picker_gen {
        return;
    }
    st.picker_gen = g;
    match st.ctl.offer() {
        Some(o) => crate::picker::win::show(o, &caret_spot()),
        None => crate::picker::win::hide(),
    }
}

fn sync_picker_now() {
    STATE.with(|s| {
        if let Ok(mut g) = s.try_borrow_mut() {
            if let Some(st) = g.as_mut() {
                sync_picker(st);
            }
        }
    });
}

fn enqueue(st: &mut State, input: Input) {
    let cmds = st.ctl.on_input(input);
    if !cmds.is_empty() {
        st.pending.extend(cmds);
        unsafe { PostThreadMessageW(st.thread_id, WM_LK_FLUSH, 0, 0) };
    }
}

fn handle_key(st: &mut State, vk: u32, down: bool) -> bool {
    if !down {
        if st.swallow_up == Some(vk) {
            st.swallow_up = None;
            return true;
        }
        if is_modifier(vk) && !st.pending.is_empty() {
            unsafe { PostThreadMessageW(st.thread_id, WM_LK_FLUSH, 0, 0); }
        }
    }
    if vk == VK_LSHIFT as u32 || vk == VK_RSHIFT as u32 || vk == VK_SHIFT as u32 {
        let other = if vk == VK_LSHIFT as u32 { st.rshift } else { st.lshift };
        if vk == VK_LSHIFT as u32 { st.lshift = down } else { st.rshift = down }
        if down && other {
            if st.ctl.hotkey().is_both_shifts() {
                enqueue(st, Input::Hotkey);
            } else if st.ctl.summon_hotkey().is_both_shifts() {
                enqueue(st, Input::Summon);
            } else if st.ctl.pause_hotkey().is_some_and(|h| h.is_both_shifts()) {
                enqueue(st, Input::Pause);
            }
        }
        return false;
    }
    if down && user_layout_chord(vk) {
        st.ctl.user_switched_layout();
        st.pending_switch = None;
        USER_LAYOUT_SWITCH.store(true, Ordering::SeqCst);
    }
    if !down || is_modifier(vk) {
        return false;
    }
    if st.ctl.offer().is_some() {
        let (c, a, sh, m) = combo_mods();
        let press = match vk {
            0x09 if !c && !a && !m => Some(if sh { Press::Prev } else { Press::Next }),
            0x0D if !c && !a && !m && !sh => Some(Press::Choose),
            0x1B if !c && !a && !m && !sh => Some(Press::Cancel),
            0x31..=0x39 if !c && !a && !m && !sh => Some(Press::Pick((vk - 0x31) as usize)),
            0x31..=0x39 if a && !c && !m && !sh => Some(Press::AltPick((vk - 0x31) as usize)),
            0x61..=0x69 if a && !c && !m && !sh => Some(Press::AltPick((vk - 0x61) as usize)),
            _ => None,
        };
        if let Some(cmds) = press.and_then(|p| st.ctl.offer_press(p)) {
            if a {
                unsafe {
                    let dummy = [key_input(0xE8, 0, 0), key_input(0xE8, 0, KEYEVENTF_KEYUP)];
                    SendInput(2, dummy.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                }
            }
            st.swallow_up = Some(vk);
            sync_picker(st);
            if !cmds.is_empty() {
                st.pending.extend(cmds);
                unsafe { PostThreadMessageW(st.thread_id, WM_LK_FLUSH, 0, 0) };
            }
            return true;
        }
    }
    KEY_SEQ.fetch_add(1, Ordering::SeqCst);
    crate::overlay::dismiss();
    if let Some(input) = match_hotkey(st, vk) {
        enqueue(st, input);
        st.word_lang = None;
        return true;
    }
    if matches!(vk, 0x21..=0x28) {
        st.word_lang = None;
        enqueue(st, Input::Key { key: Key::Reset, modifiers: false });
        if !shortcut_mods() && !key_down(VK_SHIFT) {
            super::win_secure::request_seed(KEY_SEQ.load(Ordering::SeqCst), vk == 0x23);
        }
        return false;
    }
    if vk == 0x2E && st.ctl.current_word_len() > 0 {
        enqueue(st, Input::Key { key: Key::Poison, modifiers: false });
        return false;
    }
    super::win_secure::poke();
    if super::win_secure::active() {
        st.word_lang = None;
        enqueue(st, Input::Key { key: Key::Reset, modifiers: false });
        return false;
    }
    let mods = shortcut_mods();
    let input = match vk {
        0x08 => Some(Input::Key { key: Key::Backspace, modifiers: mods }),
        0x0D => Some(Input::Key { key: Key::Boundary('\n'), modifiers: mods }),
        0x09 => Some(Input::Key { key: Key::Boundary('\t'), modifiers: mods }),
        _ => match us_char(vk, key_down(VK_SHIFT)) {
            Some(mut us) => {
                if unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0 && us.is_ascii_alphabetic() {
                    us = if us.is_ascii_uppercase() { us.to_ascii_lowercase() } else { us.to_ascii_uppercase() };
                }
                if layout::is_word_char(us) && st.word_lang.is_none() {
                    st.word_lang = live_layout().or_else(|| st.ctl.current_layout());
                }
                let c = match st.word_lang.or_else(live_layout).or_else(|| st.ctl.current_layout()) {
                    Some(Lang::Ru) => layout::en_to_ru(us).unwrap_or(us),
                    _ => us,
                };
                Some(Input::Key { key: Key::Char(c), modifiers: mods })
            }
            None => {
                st.word_lang = None;
                Some(Input::Key { key: Key::Reset, modifiers: mods })
            }
        },
    };
    let Some(input) = input else { return false };
    enqueue(st, input);
    if st.ctl.current_word_len() == 0 {
        st.word_lang = None;
    }
    if matches!(vk, 0x0D | 0x09 | 0x08) && st.pending.iter().any(|c| matches!(c, Command::Replace(_))) {
        st.swallow_up = Some(vk);
        return true;
    }
    false
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        LAST_KB.store(GetTickCount(), Ordering::Relaxed);
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let injected = kb.flags & LLKHF_INJECTED != 0 || kb.dwExtraInfo == LK_MAGIC;
        let msg = wparam as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if !injected && (down || up) {
            let ev = Deferred { vk: kb.vkCode, scan: kb.scanCode, flags: kb.flags, down };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let queued = DEFER.with(|d| !d.borrow().is_empty());
                let pending = STATE.with(|s| s.try_borrow().ok().and_then(|g| g.as_ref().map(|st| !st.pending.is_empty())).unwrap_or(false));
                if queued || pending {
                    if !queued {
                        MODS.with(|m| m.set(live_mods()));
                    }
                    DEFER.with(|d| d.borrow_mut().push_back(ev));
                    PostThreadMessageW(GetCurrentThreadId(), WM_LK_FLUSH, 0, 0);
                    return true;
                }
                STATE.with(|s| match s.try_borrow_mut() {
                    Ok(mut g) => g.as_mut().map(|st| handle_key(st, ev.vk, ev.down)).unwrap_or(false),
                    Err(_) => {
                        log::warn!("keyboard event skipped: state busy");
                        false
                    }
                })
            }));
            match result {
                Ok(true) => return 1,
                Ok(false) => {}
                Err(e) => log::error!("keyboard hook panicked: {}", panic_text(e.as_ref())),
            }
        }
    }
    CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
}

fn replay(ev: Deferred) {
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
    const LLKHF_EXTENDED: u32 = 0x0001;
    let mut flags = if ev.down { 0 } else { KEYEVENTF_KEYUP };
    if ev.flags & LLKHF_EXTENDED != 0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let input = key_input(ev.vk as u16, ev.scan as u16, flags);
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

fn pump() {
    flush();
    sync_picker_now();
    loop {
        let Some(ev) = DEFER.with(|d| d.borrow_mut().pop_front()) else { break };
        let bit = mod_bit(ev.vk);
        if bit != 0 {
            MODS.with(|m| m.set(if ev.down { m.get() | bit } else { m.get() & !bit }));
        }
        REPLAY.with(|r| r.set(true));
        let swallow = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            STATE.with(|s| match s.try_borrow_mut() {
                Ok(mut g) => g.as_mut().map(|st| handle_key(st, ev.vk, ev.down)).unwrap_or(false),
                Err(_) => false,
            })
        }))
        .unwrap_or_else(|e| {
            log::error!("deferred key panicked: {}", panic_text(e.as_ref()));
            false
        });
        REPLAY.with(|r| r.set(false));
        if !swallow {
            replay(ev);
        }
        flush();
    }
}

fn watchdog() {
    unsafe {
        let now = GetTickCount();
        if now.wrapping_sub(LAST_KB.load(Ordering::Relaxed)) < 2000 {
            return;
        }
        if now.wrapping_sub(LAST_REINSTALL.load(Ordering::Relaxed)) < 10_000 {
            return;
        }
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut info) == 0 || now.wrapping_sub(info.dwTime) > 300 {
            return;
        }
        let typing = (0x30u16..=0x5A).chain([0x20u16, 0x0D, 0x08]).any(|vk| (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0);
        if !typing {
            return;
        }
        LAST_REINSTALL.store(now, Ordering::Relaxed);
        install_keyboard_hook();
        log::warn!("keyboard hook was silent while typing; reinstalled");
    }
}

unsafe fn install_keyboard_hook() -> bool {
    let old = KB_HOOK.swap(0, Ordering::SeqCst);
    if old != 0 {
        UnhookWindowsHookEx(old as HHOOK);
    }
    let h: HHOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), HOOK_MOD.load(Ordering::SeqCst) as _, 0);
    KB_HOOK.store(h as isize, Ordering::SeqCst);
    LAST_KB.store(GetTickCount(), Ordering::Relaxed);
    !h.is_null()
}

fn seed_sink(seq: u64, left: String, right: Option<char>) {
    let tid = DAEMON_THREAD.load(Ordering::SeqCst);
    if let Ok(mut q) = SEED_QUEUE.lock() {
        if q.len() >= 16 {
            q.pop_front();
        }
        q.push_back(SeedMsg { seq, left, right });
    }
    unsafe { PostThreadMessageW(tid, WM_LK_SEED, 0, 0) };
}

fn on_seed() {
    let msg = SEED_QUEUE.lock().ok().and_then(|mut q| {
        let mut last = None;
        while let Some(m) = q.pop_front() {
            last = Some(m);
        }
        last
    });
    let Some(msg) = msg else { return };
    if msg.seq != KEY_SEQ.load(Ordering::SeqCst) || DEFER.with(|d| !d.borrow().is_empty()) {
        return;
    }
    STATE.with(|s| {
        if let Ok(mut g) = s.try_borrow_mut() {
            if let Some(st) = g.as_mut() {
                if st.pending.is_empty() && st.ctl.seed(&msg.left, msg.right) {
                    st.word_lang = None;
                }
            }
        }
    });
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && matches!(wparam as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        if wparam as u32 == WM_LBUTTONDOWN && lparam != 0 {
            let pt = (*(lparam as *const MSLLHOOKSTRUCT)).pt;
            if crate::picker::win::contains_screen_point(pt.x, pt.y) {
                return CallNextHookEx(ptr::null_mut(), code, wparam, lparam);
            }
        }
        let _ = std::panic::catch_unwind(|| {
            STATE.with(|s| {
                if let Ok(mut g) = s.try_borrow_mut() {
                    if let Some(st) = g.as_mut() {
                        crate::overlay::dismiss();
                        if st.pending.iter().any(|c| matches!(c, Command::Replace(_))) {
                            st.ctl.replace_failed();
                        }
                        st.pending.clear();
                        st.word_lang = None;
                        st.ctl.on_input(Input::Key { key: Key::Reset, modifiers: false });
                        let seq = KEY_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
                        super::win_secure::request_seed(seq, false);
                    }
                }
            })
        });
    }
    CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
}

fn flush() {
    let cmds: Vec<Command> = STATE.with(|s| {
        let mut g = s.borrow_mut();
        let Some(st) = g.as_mut() else { return vec![] };
        if st.pending.is_empty() {
            return vec![];
        }
        std::mem::take(&mut st.pending)
    });
    for c in cmds {
        let ok = match &c {
            Command::SwitchLayout(l) => {
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        st.word_lang = None;
                    }
                });
                let dest = target_window();
                let ok = switch_layout_for(dest, *l);
                arm_pending_switch(dest, *l);
                ok
            }
            Command::Replace(r) => match replace(r, STATE.with(|s| s.borrow().as_ref().map(|st| st.ctl.switching_allowed()).unwrap_or(true))) {
                Ok(()) => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.ctl.replace_succeeded(r.target);
                            st.word_lang = None;
                            if let Some((typed, fixed)) = st.ctl.take_last_correction() {
                                if st.ctl.offer().is_none() && st.ctl.config.pick_mode == layout_keeper_core::PickMode::Off {
                                    crate::overlay::show_correction(&typed, &fixed);
                                }
                            }
                        }
                    });
                    log::debug!("replaced {} chars with {} chars, layout {}", r.delete, r.insert.chars().count(), r.target);
                    true
                }
                Err(e) => {
                    log::warn!("replacement skipped: {e}");
                    crate::tray::notify_replace_failed();
                    false
                }
            },
            Command::SummonGui => {
                summon_gui();
                true
            }
            Command::ConvertSelection => {
                let hook_thread = STATE.with(|s| s.borrow().as_ref().map(|st| st.thread_id)).unwrap_or(0);
                crate::selection::spawn(WinKeys { hook_thread });
                true
            }
            Command::AddSelectedWord => {
                let hook_thread = STATE.with(|s| s.borrow().as_ref().map(|st| st.thread_id)).unwrap_or(0);
                crate::selection::spawn_add_word(WinKeys { hook_thread });
                true
            }
        };
        if !ok {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.ctl.replace_failed();
                }
            });
        }
    }
}

fn request_tick() {
    PENDING_TICK.store(true, Ordering::SeqCst);
    let tid = DAEMON_THREAD.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            PostThreadMessageW(tid, WM_LK_TICK, 0, 0);
        }
    }
}

fn state_busy() -> bool {
    STATE.with(|s| s.try_borrow_mut().is_err())
}

fn drive_pending_switch(hwnd: HWND) {
    let user = USER_LAYOUT_SWITCH.swap(false, Ordering::SeqCst);
    let pending = STATE.with(|s| s.borrow().as_ref().and_then(|st| st.pending_switch));
    let Some(p) = pending else { return };
    let same = !hwnd.is_null() && hwnd as isize == p.hwnd;
    let current = if same { foreground_for(hwnd).1 } else { None };
    let step = crate::controller::pending_switch_step(same, current, p.lang, p.since.elapsed().as_millis() as u64, p.tries, user);
    match step {
        crate::controller::PendingStep::Retry => {
            switch_layout_for(hwnd, p.lang);
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if let Some(cur) = st.pending_switch.as_mut() {
                        cur.tries = cur.tries.saturating_add(1);
                    }
                }
            });
        }
        crate::controller::PendingStep::Confirmed => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.pending_switch = None;
                }
            });
        }
        crate::controller::PendingStep::Drop => {
            if same && !user && current != Some(p.lang) {
                log::warn!("layout switch to {} did not stick after {} tries (current={:?})", p.lang, p.tries, current);
            }
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.pending_switch = None;
                }
            });
        }
    }
}

fn arm_pending_switch(hwnd: HWND, lang: Lang) {
    if hwnd.is_null() {
        return;
    }
    USER_LAYOUT_SWITCH.store(false, Ordering::SeqCst);
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.pending_switch = Some(PendingSwitch { hwnd: hwnd as isize, lang, since: Instant::now(), tries: 1 });
        }
    });
}

fn tick() {
    PENDING_TICK.store(false, Ordering::SeqCst);
    let hwnd = target_window();
    let (app, lang) = foreground_for(hwnd);
    let own = app.as_deref().is_some_and(crate::controller::is_own_app);
    if !own && app.is_some() {
        note_external(hwnd);
    }
    let cmds = STATE.with(|s| {
        let mut g = s.borrow_mut();
        let Some(st) = g.as_mut() else { return vec![] };
        if !own && app.is_some() {
            st.ctl.set_window(hwnd as isize);
        }
        let mut cmds = st.ctl.tick(app.as_deref(), lang);
        if st.pending.iter().any(|c| matches!(c, Command::Replace(_))) {
            cmds.retain(|c| !matches!(c, Command::SwitchLayout(_)));
        }
        cmds
    });
    if super::win_secure::active() {
        return;
    }
    let mut switched = false;
    for c in cmds {
        if let Command::SwitchLayout(l) = c {
            let dest = if own { external_window(hwnd) } else { hwnd };
            switch_layout_for(dest, l);
            arm_pending_switch(dest, l);
            switched = true;
            STATE.with(|s| {
                if let Ok(mut g) = s.try_borrow_mut() {
                    if let Some(st) = g.as_mut() {
                        st.word_lang = None;
                    }
                }
            });
        }
    }
    if !switched {
        let dest = if own { external_window(hwnd) } else { hwnd };
        drive_pending_switch(dest);
    }
}

fn external_window(current: HWND) -> HWND {
    let saved = LAST_HWND.load(Ordering::Relaxed) as HWND;
    if !saved.is_null() && unsafe { IsWindow(saved) } != 0 {
        let (app, _) = foreground_for(saved);
        if app.as_deref().is_some_and(|a| !crate::controller::is_own_app(a)) {
            return saved;
        }
    }
    current
}

unsafe extern "system" fn win_event_proc(_h: HWINEVENTHOOK, _e: u32, _w: HWND, _o: i32, _c: i32, _t: u32, _ms: u32) {
    super::win_secure::mark_pending();
    if state_busy() {
        request_tick();
    } else {
        tick();
    }
}

static FOCUS_KEY: std::sync::Mutex<(isize, i32, i32)> = std::sync::Mutex::new((0, 0, 0));

unsafe extern "system" fn focus_event_proc(_h: HWINEVENTHOOK, _e: u32, w: HWND, o: i32, c: i32, _t: u32, _ms: u32) {
    let key = (w as isize, o, c);
    let changed = match FOCUS_KEY.lock() {
        Ok(mut g) => {
            let ch = *g != key;
            *g = key;
            ch
        }
        Err(_) => false,
    };
    if changed {
        super::win_secure::mark_pending();
    } else {
        super::win_secure::poke();
    }
    if changed {
        let same_root = !w.is_null() && GetAncestor(w, GA_ROOT) == target_window();
        let recent_kb = GetTickCount().wrapping_sub(LAST_KB.load(Ordering::Relaxed)) < 250;
        let busy = STATE.with(|s| match s.try_borrow_mut() {
            Ok(mut g) => {
                if let Some(st) = g.as_mut() {
                    let mid_word = same_root && recent_kb && st.ctl.current_word_len() > 0;
                    if !mid_word {
                        st.word_lang = None;
                        st.ctl.context_changed();
                        sync_picker(st);
                    }
                }
                false
            }
            Err(_) => true,
        });
        if busy {
            request_tick();
        } else {
            tick();
        }
    }
}

fn daemon_mutex_name() -> Vec<u16> {
    "Local\\LayoutKeeper-daemon\0".encode_utf16().collect()
}

struct DaemonMutex(HANDLE);
impl Drop for DaemonMutex {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

fn acquire_daemon_mutex() -> Result<Option<DaemonMutex>, String> {
    let name = daemon_mutex_name();
    unsafe {
        let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
        let error = GetLastError();
        if handle.is_null() && error == ERROR_ACCESS_DENIED {
            return Ok(None);
        }
        if handle.is_null() {
            return Err(format!("CreateMutexW(LayoutKeeper-daemon) failed: {error}"));
        }
        let guard = DaemonMutex(handle);
        if error == ERROR_ALREADY_EXISTS {
            drop(guard);
            return Ok(None);
        }
        Ok(Some(guard))
    }
}

pub fn daemon_is_running() -> Result<bool, String> {
    let name = daemon_mutex_name();
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if !handle.is_null() {
            CloseHandle(handle);
            return Ok(true);
        }
        let error = GetLastError();
        if error == ERROR_FILE_NOT_FOUND { Ok(false) }
        else if error == ERROR_ACCESS_DENIED { Ok(true) }
        else { Err(format!("OpenMutexW(LayoutKeeper-daemon) failed: {error}")) }
    }
}

pub fn ensure_daemon_running() -> Result<(), String> {
    if !daemon_is_running()? {
        crate::platform::spawn_daemon()?;
    }
    Ok(())
}

fn post_quit_to_process(pid: u32) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut entry = std::mem::zeroed::<THREADENTRY32>();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        if Thread32First(snap, &mut entry) != 0 {
            loop {
                if entry.th32OwnerProcessID == pid {
                    PostThreadMessageW(entry.th32ThreadID, WM_QUIT, 0, 0);
                }
                if Thread32Next(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
}

pub fn stop_daemon() {
    stop_daemon_except(&[]);
}

pub fn stop_daemon_except(keep: &[u32]) {
    let mut unreachable = false;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let self_pid = GetCurrentProcessId();
        let mut pids = Vec::new();
        let mut entry = std::mem::zeroed::<PROCESSENTRY32W>();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let name = {
                    let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                    String::from_utf16_lossy(&entry.szExeFile[..end])
                };
                if super::win_admin::is_typed_exe_name(&name) && entry.th32ProcessID != self_pid && !keep.contains(&entry.th32ProcessID) {
                    pids.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        for pid in pids {
            post_quit_to_process(pid);
            let handle = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZATION_SYNCHRONIZE, 0, pid);
            if handle.is_null() {
                unreachable = true;
                continue;
            }
            let waited = WaitForSingleObject(handle, 1500);
            if waited != 0 {
                TerminateProcess(handle, 0);
                let _ = WaitForSingleObject(handle, 300);
            }
            CloseHandle(handle);
        }
    }
    if unreachable {
        super::win_admin::end_task();
    }
}

fn gui_mutex_name() -> Vec<u16> {
    "Local\\LayoutKeeper-gui\0".encode_utf16().collect()
}

pub struct GuiMutex(HANDLE);
impl Drop for GuiMutex {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

pub fn acquire_gui_mutex() -> Result<Option<GuiMutex>, String> {
    let name = gui_mutex_name();
    unsafe {
        let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
        let error = GetLastError();
        if handle.is_null() && error == ERROR_ACCESS_DENIED {
            return Ok(None);
        }
        if handle.is_null() {
            return Err(format!("CreateMutexW(LayoutKeeper-gui) failed: {error}"));
        }
        let guard = GuiMutex(handle);
        if error == ERROR_ALREADY_EXISTS {
            drop(guard);
            return Ok(None);
        }
        Ok(Some(guard))
    }
}

pub fn raise_settings_window() -> bool {
    let mut title: Vec<u16> = crate::brand::WINDOW_TITLE.encode_utf16().collect();
    title.push(0);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        force_foreground(hwnd);
        true
    }
}

fn keep_daemon_responsive() {
    unsafe {
        let process = GetCurrentProcess();
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        SetProcessInformation(process, ProcessPowerThrottling,
            &state as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32);
        SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS);
    }
}

static DAEMON_THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn on_tray_cmd(cmd: crate::tray::TrayCmd) {
    use crate::tray::TrayCmd;
    match cmd {
        TrayCmd::Show => show_settings(false),
        TrayCmd::ShowVault => show_settings(true),
        TrayCmd::Quit => quit_everything(),
    }
}

fn quit_everything() {
    let mut title: Vec<u16> = crate::brand::WINDOW_TITLE.encode_utf16().collect();
    title.push(0);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if FindWindowW(ptr::null(), title.as_ptr()).is_null() {
                    break;
                }
            }
        }
    }
    stop_daemon_except(&[]);
    let tid = DAEMON_THREAD.load(std::sync::atomic::Ordering::SeqCst);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
    } else {
        std::process::exit(0);
    }
}

fn show_settings(vault: bool) {
    if vault {
        crate::platform::request_open_vault();
    } else {
        crate::platform::request_show_gui();
    }
    let mut title: Vec<u16> = crate::brand::WINDOW_TITLE.encode_utf16().collect();
    title.push(0);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            force_foreground(hwnd);
            return;
        }
        AllowSetForegroundWindow(ASFW_ANY);
    }
    if vault {
        crate::platform::spawn_settings_gui_vault();
    } else {
        crate::platform::spawn_settings_gui();
    }
}

fn tray_logo() -> u8 {
    let path = layout_keeper_core::Config::default_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| layout_keeper_core::Config::from_json(&s).ok())
        .map(|c| crate::logos::index(c.logo))
        .unwrap_or_else(|| crate::logos::index(Default::default()))
}

pub fn run(ctl: Controller) -> Result<(), String> {
    let Some(_daemon_mutex) = acquire_daemon_mutex()? else {
        log::info!("Typed daemon already running; not installing duplicate hooks");
        return Ok(());
    };
    keep_daemon_responsive();
    unsafe {
        let thread_id = GetCurrentThreadId();
        DAEMON_THREAD.store(thread_id, std::sync::atomic::Ordering::SeqCst);
        crate::picker::win::set_click_target(thread_id, WM_LK_PICK);
        STATE.with(|s| {
            *s.borrow_mut() =
                Some(State { ctl, pending: vec![], thread_id, lshift: false, rshift: false, swallow_up: None, word_lang: None, picker_gen: 0, pending_switch: None })
        });
        let hmod = GetModuleHandleW(ptr::null());
        HOOK_MOD.store(hmod as isize, Ordering::SeqCst);
        if !install_keyboard_hook() {
            return Err("SetWindowsHookExW(WH_KEYBOARD_LL) failed".into());
        }
        let ms: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
        SetTimer(ptr::null_mut(), 0, 40, None);
        let ev_fg = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, ptr::null_mut(), Some(win_event_proc), 0, 0, WINEVENT_OUTOFCONTEXT);
        let ev_min = SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, ptr::null_mut(), Some(win_event_proc), 0, 0, WINEVENT_OUTOFCONTEXT);
        let ev_focus = SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS, ptr::null_mut(), Some(focus_event_proc), 0, 0, WINEVENT_OUTOFCONTEXT);
        super::win_secure::start(seed_sink);
        log::info!("running on Windows (WH_KEYBOARD_LL)");
        let tray = crate::tray::start_daemon_tray(tray_logo(), on_tray_cmd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_LK_FLUSH => pump(),
                WM_LK_SEED => on_seed(),
                WM_LK_PICK => {
                    while let Some(idx) = crate::picker::win::take_pick() {
                        STATE.with(|s| {
                            if let Ok(mut g) = s.try_borrow_mut() {
                                if let Some(st) = g.as_mut() {
                                    if let Some(cmds) = st.ctl.offer_press(Press::Click(idx)) {
                                        sync_picker(st);
                                        st.pending.extend(cmds);
                                    }
                                }
                            }
                        });
                    }
                    pump();
                }
                WM_LK_SEL_DONE => {
                    let lang = SEL_DONE_QUEUE.lock().ok().and_then(|mut q| q.pop_front());
                    if let Some(lang) = lang {
                        if switch_layout(lang) {
                            STATE.with(|s| {
                                if let Some(st) = s.borrow_mut().as_mut() {
                                    st.ctl.replace_succeeded(lang);
                                }
                            });
                        }
                    }
                }
                WM_LK_TICK => {
                    if state_busy() {
                        PENDING_TICK.store(true, Ordering::SeqCst);
                    } else {
                        tick();
                    }
                }
                WM_TIMER => {
                    pump();
                    sync_picker_now();
                    watchdog();
                    tick();
                    if PENDING_TICK.swap(false, Ordering::SeqCst) && !state_busy() {
                        tick();
                    }
                    if let Some(t) = &tray {
                        STATE.with(|s| {
                            if let Some(st) = s.borrow().as_ref() {
                                t.set_badge(st.ctl.current_layout(), st.ctl.config.paused, st.ctl.active_exception_mode());
                            }
                        });
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        for h in [ev_fg, ev_min, ev_focus] {
            if !h.is_null() {
                UnhookWinEvent(h);
            }
        }
        let kb = KB_HOOK.swap(0, Ordering::SeqCst);
        if kb != 0 {
            UnhookWindowsHookEx(kb as HHOOK);
        }
        if !ms.is_null() {
            UnhookWindowsHookEx(ms);
        }
        drop(tray);
    }
    Ok(())
}

pub fn probe() -> (Option<String>, Option<Lang>) {
    let hwnd = target_window();
    note_external(hwnd);
    foreground_for(hwnd)
}

pub fn window_title() -> Option<String> {
    let hwnd = target_window();
    if hwnd.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
}

pub fn type_text(text: &str) -> Result<(), String> {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for c in text.chars() {
        if c == '\t' {
            inputs.push(key_input(VK_TAB, 0, 0));
            inputs.push(key_input(VK_TAB, 0, KEYEVENTF_KEYUP));
        } else {
            let mut units = [0u16; 2];
            for &u in c.encode_utf16(&mut units).iter() {
                inputs.push(key_input(0, u, KEYEVENTF_UNICODE));
                inputs.push(key_input(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    for i in inputs.iter_mut() {
        i.Anonymous.ki.wScan = 0;
    }
    if sent as usize != inputs.len() {
        return Err("Windows заблокировал ввод (окно запущено от администратора?)".into());
    }
    Ok(())
}

fn summon_gui() {
    capture_fill_anchor();
    crate::platform::spawn_settings_gui_vault_popup();
}

fn note_external(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != 0 && pid != GetCurrentProcessId() && IsWindow(hwnd) != 0 {
            LAST_HWND.store(hwnd as isize, Ordering::Relaxed);
        }
    }
}

pub fn capture_fill_anchor() {
    unsafe {
        let hwnd = GetForegroundWindow();
        note_external(hwnd);
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let mut pt = POINT { x: 0, y: 0 };
        let mut near = false;
        if GetGUIThreadInfo(0, &mut info) != 0 && !info.hwndCaret.is_null() {
            let r: RECT = info.rcCaret;
            if r.right > r.left || r.bottom > r.top {
                pt.x = r.left;
                pt.y = r.bottom;
                if ClientToScreen(info.hwndCaret, &mut pt) != 0 {
                    near = true;
                }
            }
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mut work = [0i32, 0, 1920, 1080];
        if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
            work = [mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom];
        }
        if !near {
            pt.x = work[0] + (work[2] - work[0]) / 2;
            pt.y = work[1] + (work[3] - work[1]) / 2;
        }
        let anchor = crate::platform::FillAnchor {
            hwnd: hwnd as isize,
            x: pt.x,
            y: pt.y,
            scale: dpi_scale(hwnd),
            near,
            work,
        };
        crate::platform::write_fill_anchor(&anchor);
    }
}

fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe {
        let hdc: HDC = GetDC(hwnd);
        if hdc.is_null() {
            return 1.0;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32);
        let _ = ReleaseDC(hwnd, hdc);
        if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
    }
}

pub fn type_into_previous(text: &str, from_popup: bool) -> Result<(), String> {
    let hwnd = fill_hwnd(from_popup);
    if hwnd.is_null() {
        return Err("Не найдено окно, которое было активно.".into());
    }
    let hidden = if from_popup { hide_self_windows() } else { Vec::new() };
    let mut focused = false;
    for _ in 0..30 {
        force_foreground(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(20));
        if unsafe { GetForegroundWindow() } == hwnd {
            focused = true;
            break;
        }
    }
    if !focused {
        show_hwnds(&hidden);
        return Err("Не удалось вернуть фокус в прежнее окно.".into());
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    match type_text(text) {
        Ok(()) => Ok(()),
        Err(e) => {
            show_hwnds(&hidden);
            Err(e)
        }
    }
}

fn fill_hwnd(from_popup: bool) -> HWND {
    let alive = |h: isize| -> HWND {
        let hwnd = h as HWND;
        if !hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0 { hwnd } else { std::ptr::null_mut() }
    };
    if from_popup {
        let saved = alive(crate::platform::read_fill_anchor().hwnd);
        if !saved.is_null() {
            return saved;
        }
    }
    let mem = alive(LAST_HWND.load(Ordering::Relaxed));
    if !mem.is_null() {
        return mem;
    }
    alive(crate::platform::read_fill_anchor().hwnd)
}

struct HideBag {
    pid: u32,
    list: *mut Vec<isize>,
}

unsafe extern "system" fn hide_enum(w: HWND, lp: LPARAM) -> BOOL {
    let bag = &mut *(lp as *mut HideBag);
    let mut pid = 0u32;
    GetWindowThreadProcessId(w, &mut pid);
    if pid == bag.pid && IsWindowVisible(w) != 0 {
        ShowWindow(w, SW_HIDE);
        (*bag.list).push(w as isize);
    }
    1
}

fn hide_self_windows() -> Vec<isize> {
    let mut list = Vec::new();
    unsafe {
        let mut bag = HideBag { pid: GetCurrentProcessId(), list: &mut list };
        EnumWindows(Some(hide_enum), &mut bag as *mut HideBag as LPARAM);
    }
    list
}

fn show_hwnds(ids: &[isize]) {
    unsafe {
        let mut last = std::ptr::null_mut();
        for &h in ids {
            let hwnd = h as HWND;
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                last = hwnd;
            }
        }
        if !last.is_null() {
            SetForegroundWindow(last);
        }
    }
}

fn user_layout_chord(vk: u32) -> bool {
    let alt = key_down(VK_MENU);
    let ctrl = key_down(VK_CONTROL);
    let shift = key_down(VK_SHIFT) || matches!(vk, 0x10 | 0xA0 | 0xA1);
    let win = key_down(VK_LWIN) || key_down(VK_RWIN);
    let is_shift = matches!(vk, 0x10 | 0xA0 | 0xA1);
    let is_alt = matches!(vk, 0x12 | 0xA4 | 0xA5);
    if !ctrl && !win && ((is_shift && alt) || (is_alt && shift)) {
        return true;
    }
    win && !ctrl && !alt && vk == 0x20
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let fg = GetForegroundWindow();
        let mut _fg_pid = 0u32;
        let fg_tid = GetWindowThreadProcessId(fg, &mut _fg_pid);
        let mut gui_pid = 0u32;
        let gui_tid = GetWindowThreadProcessId(hwnd, &mut gui_pid);
        let this_tid = GetCurrentThreadId();
        AllowSetForegroundWindow(if gui_pid != 0 { gui_pid } else { ASFW_ANY });
        let attached_fg = fg_tid != 0 && fg_tid != this_tid && AttachThreadInput(this_tid, fg_tid, 1) != 0;
        let attached_gui = gui_tid != 0 && gui_tid != this_tid && gui_tid != fg_tid && AttachThreadInput(this_tid, gui_tid, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        SetActiveWindow(hwnd);
        if attached_gui {
            AttachThreadInput(this_tid, gui_tid, 0);
        }
        if attached_fg {
            AttachThreadInput(this_tid, fg_tid, 0);
        }
        if GetForegroundWindow() != hwnd {
            AllowSetForegroundWindow(ASFW_ANY);
            SetForegroundWindow(hwnd);
        }
    }
}
