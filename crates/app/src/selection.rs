#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use layout_keeper_core::layout;
use layout_keeper_core::Lang;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub trait Keys: Send + 'static {
    fn modifiers_held(&self) -> bool;
    fn copy(&self);
    fn paste(&self);
    fn select_word_left(&self);
    fn done(&self, target: Lang);
}

static BUSY: AtomicBool = AtomicBool::new(false);

pub fn spawn<K: Keys>(keys: K) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&keys)));
        match r {
            Ok(Err(e)) => log::warn!("convert selection: {e}"),
            Err(_) => log::warn!("convert selection panicked"),
            Ok(Ok(())) => {}
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

pub fn spawn_add_word<K: Keys>(keys: K) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| add_word(&keys)));
        match r {
            Ok(Err(e)) => {
                log::warn!("add word: {e}");
                crate::overlay::show_text(&format!("Словарь: {e}"));
            }
            Err(_) => log::warn!("add word panicked"),
            Ok(Ok(w)) => crate::overlay::show_text(&format!("Добавлено в словарь: {w}")),
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

pub fn pick_word(text: &str) -> Option<String> {
    let w = text.trim().trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'');
    if w.is_empty() || w.chars().any(char::is_whitespace) || w.chars().count() > 40 {
        return None;
    }
    Some(w.to_string())
}

fn add_word(keys: &impl Keys) -> Result<String, String> {
    if !wait_modifiers_released(keys) {
        return Err("отпустите клавиши".into());
    }
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let saved = save_clipboard(&mut cb);
    let seq = clipboard_seq();
    let copied = copy_text(&mut cb, keys);
    let mutated = copied.mutated || clipboard_changed(seq);
    let text = copied.text.filter(|s| !looks_like_line_copy(s));
    restore_clipboard(&mut cb, &saved, mutated);
    let word = text.as_deref().and_then(pick_word).ok_or_else(|| "выделите одно слово".to_string())?;
    layout_keeper_core::userdict::classify(&word).map_err(|e| e.message_ru().to_string())?;
    let path = layout_keeper_core::Config::default_path();
    let mut cfg = layout_keeper_core::Config::load_or_create(&path).map_err(|e| e.to_string())?;
    let mut base = cfg.snapshot();
    if layout_keeper_core::userdict::contains_word(&cfg.custom_words, &word) {
        return Ok(word);
    }
    cfg.custom_words.push(word.clone());
    cfg.never_correct.retain(|w| w.to_lowercase() != word.to_lowercase());
    cfg.save_merged(&path, &mut base).map_err(|e| e.to_string())?;
    Ok(word)
}

fn wait_modifiers_released(keys: &impl Keys) -> bool {
    let t = Instant::now();
    while keys.modifiers_held() {
        if t.elapsed() > Duration::from_millis(1500) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Copied {
    pub text: Option<String>,
    pub mutated: bool,
}

#[cfg(windows)]
fn clipboard_seq() -> Option<u32> {
    Some(unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() })
}

#[cfg(not(windows))]
fn clipboard_seq() -> Option<u32> {
    None
}

fn clipboard_changed(before: Option<u32>) -> bool {
    match (before, clipboard_seq()) {
        (Some(a), Some(b)) => a != b,
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CopyWatch {
    Waiting,
    Copied,
}

pub(crate) fn copy_watch(seq_before: Option<u32>, seq_now: Option<u32>, marker_set: bool, marker: &str, before_text: Option<&str>, now_text: Option<&str>) -> CopyWatch {
    if let (Some(a), Some(b)) = (seq_before, seq_now) {
        return if a != b { CopyWatch::Copied } else { CopyWatch::Waiting };
    }
    match now_text {
        Some(t) if marker_set && t == marker => CopyWatch::Waiting,
        Some(t) if !marker_set && before_text == Some(t) => CopyWatch::Waiting,
        Some(t) if !t.is_empty() => CopyWatch::Copied,
        _ => CopyWatch::Waiting,
    }
}

const COPY_MARKER: &str = "\u{2063}typed-copy-probe\u{2063}";

fn copy_text(cb: &mut arboard::Clipboard, keys: &impl Keys) -> Copied {
    let seq_before = clipboard_seq();
    let before_text = cb.get_text().ok();
    let marker_set = seq_before.is_none() && cb.set_text(COPY_MARKER).is_ok();
    let marker_written = marker_set;
    keys.copy();
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(400) {
        std::thread::sleep(Duration::from_millis(20));
        let now_text = cb.get_text().ok();
        if copy_watch(seq_before, clipboard_seq(), marker_set, COPY_MARKER, before_text.as_deref(), now_text.as_deref()) == CopyWatch::Copied {
            let text = now_text.filter(|s| !s.is_empty() && !(marker_set && s == COPY_MARKER));
            return Copied { text, mutated: true };
        }
    }
    Copied { text: None, mutated: marker_written || clipboard_changed(seq_before) }
}

enum SavedClipboard {
    #[cfg(windows)]
    Formats(Vec<(u32, Vec<u8>)>),
    Text(String),
    Empty,
    Unknown,
}

#[cfg(any(windows, test))]
pub(crate) fn is_copyable_clipboard_format(fmt: u32) -> bool {
    !matches!(fmt, 0 | 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x300..=0x3FF)
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut core::ffi::c_void;
    fn GlobalFree(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn GlobalLock(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn GlobalUnlock(hmem: *mut core::ffi::c_void) -> i32;
    fn GlobalSize(hmem: *mut core::ffi::c_void) -> usize;
}

#[cfg(windows)]
fn save_clipboard(cb: &mut arboard::Clipboard) -> SavedClipboard {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, CountClipboardFormats, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    };
    for _ in 0..5 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            let count = unsafe { CountClipboardFormats() };
            if count == 0 {
                unsafe { CloseClipboard() };
                return SavedClipboard::Empty;
            }
            let mut items = Vec::new();
            let mut fmt = 0u32;
            loop {
                fmt = unsafe { EnumClipboardFormats(fmt) };
                if fmt == 0 {
                    break;
                }
                if !is_copyable_clipboard_format(fmt) {
                    continue;
                }
                let h = unsafe { GetClipboardData(fmt) };
                if h.is_null() {
                    continue;
                }
                let size = unsafe { GlobalSize(h) };
                if size == 0 || size > 64 * 1024 * 1024 {
                    continue;
                }
                let ptr = unsafe { GlobalLock(h) };
                if !ptr.is_null() {
                    let data = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) }.to_vec();
                    unsafe { GlobalUnlock(h) };
                    items.push((fmt, data));
                }
            }
            unsafe { CloseClipboard() };
            return if items.is_empty() { SavedClipboard::Unknown } else { SavedClipboard::Formats(items) };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    match cb.get_text() {
        Ok(s) => SavedClipboard::Text(s),
        Err(_) => SavedClipboard::Unknown,
    }
}

#[cfg(not(windows))]
fn save_clipboard(cb: &mut arboard::Clipboard) -> SavedClipboard {
    match cb.get_text() {
        Ok(s) => SavedClipboard::Text(s),
        Err(_) => SavedClipboard::Unknown,
    }
}

#[cfg(windows)]
fn restore_win_formats(items: &[(u32, Vec<u8>)]) -> bool {
    const GMEM_MOVEABLE: u32 = 0x0002;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return false;
    }
    if unsafe { EmptyClipboard() } == 0 {
        unsafe { CloseClipboard() };
        return false;
    }
    let mut restored = false;
    for (fmt, data) in items {
        let h = unsafe { GlobalAlloc(GMEM_MOVEABLE, data.len()) };
        if h.is_null() {
            continue;
        }
        let ptr = unsafe { GlobalLock(h) };
        if ptr.is_null() {
            unsafe { GlobalFree(h) };
            continue;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
            GlobalUnlock(h);
        }
        if unsafe { SetClipboardData(*fmt, h) }.is_null() {
            unsafe { GlobalFree(h) };
        } else {
            restored = true;
        }
    }
    unsafe { CloseClipboard() };
    restored
}

fn restore_clipboard(cb: &mut arboard::Clipboard, saved: &SavedClipboard, mutated: bool) {
    if !mutated {
        return;
    }
    for _ in 0..8 {
        let ok = match saved {
            #[cfg(windows)]
            SavedClipboard::Formats(items) => restore_win_formats(items),
            SavedClipboard::Text(s) => cb.set_text(s.clone()).is_ok(),
            SavedClipboard::Empty => cb.clear().is_ok(),
            SavedClipboard::Unknown => return,
        };
        if ok {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn looks_like_line_copy(s: &str) -> bool {
    s.ends_with('\n') && s.matches('\n').count() == 1
}

fn run(keys: &impl Keys) -> Result<(), String> {
    if !wait_modifiers_released(keys) {
        return Err("hotkey modifiers still held".into());
    }
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let saved = save_clipboard(&mut cb);
    let seq = clipboard_seq();
    let mut mutated = false;
    let mut copied = copy_text(&mut cb, keys);
    mutated |= copied.mutated;
    let mut text = copied.text.filter(|s| !looks_like_line_copy(s));
    if text.is_none() {
        keys.select_word_left();
        std::thread::sleep(Duration::from_millis(40));
        copied = copy_text(&mut cb, keys);
        mutated |= copied.mutated;
        text = copied.text.filter(|s| !looks_like_line_copy(s));
    }
    mutated |= clipboard_changed(seq);
    let Some(text) = text else {
        restore_clipboard(&mut cb, &saved, mutated);
        return Err("nothing selected".into());
    };
    let Some((out, target)) = layout::convert_text(&text) else {
        restore_clipboard(&mut cb, &saved, mutated);
        return Err("selection has no letters".into());
    };
    if let Err(e) = cb.set_text(out) {
        restore_clipboard(&mut cb, &saved, true);
        return Err(e.to_string());
    }
    std::thread::sleep(Duration::from_millis(30));
    keys.paste();
    std::thread::sleep(Duration::from_millis(300));
    restore_clipboard(&mut cb, &saved, true);
    keys.done(target);
    log::debug!("converted selection of {} chars to {target}", text.chars().count());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pick_word;

    #[test]
    fn skips_gdi_handle_clipboard_formats() {
        use super::is_copyable_clipboard_format;
        assert!(is_copyable_clipboard_format(13));
        assert!(is_copyable_clipboard_format(8));
        assert!(is_copyable_clipboard_format(15));
        assert!(!is_copyable_clipboard_format(2));
        assert!(!is_copyable_clipboard_format(14));
        assert!(!is_copyable_clipboard_format(0x80));
        assert!(!is_copyable_clipboard_format(0x305));
    }

    #[test]
    fn picks_single_word() {
        assert_eq!(pick_word("  Привет, ").as_deref(), Some("Привет"));
        assert_eq!(pick_word("kubectl").as_deref(), Some("kubectl"));
        assert_eq!(pick_word("two words"), None);
        assert_eq!(pick_word("  "), None);
    }

    #[test]
    fn windows_copy_counts_only_when_clipboard_sequence_changes() {
        use super::{copy_watch, CopyWatch};
        assert_eq!(copy_watch(Some(7), Some(7), false, "m", Some("старое"), Some("старое")), CopyWatch::Waiting);
        assert_eq!(copy_watch(Some(7), Some(8), false, "m", Some("старое"), Some("старое")), CopyWatch::Copied);
        assert_eq!(copy_watch(Some(7), Some(8), false, "m", None, None), CopyWatch::Copied);
    }

    #[test]
    fn marker_copy_ignores_previous_clipboard_text() {
        use super::{copy_watch, CopyWatch};
        assert_eq!(copy_watch(None, None, true, "m", Some("старое"), Some("m")), CopyWatch::Waiting);
        assert_eq!(copy_watch(None, None, true, "m", Some("старое"), Some("старое")), CopyWatch::Copied);
        assert_eq!(copy_watch(None, None, false, "m", Some("старое"), Some("старое")), CopyWatch::Waiting);
        assert_eq!(copy_watch(None, None, false, "m", Some("старое"), Some("новое")), CopyWatch::Copied);
    }
}
