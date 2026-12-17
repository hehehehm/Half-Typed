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
    let saved = cb.get_text().ok();
    let text = copy_text(&mut cb, keys).filter(|s| !looks_like_line_copy(s));
    match &saved {
        Some(s) => {
            let _ = cb.set_text(s.clone());
        }
        None => {
            let _ = cb.clear();
        }
    }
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

fn copy_text(cb: &mut arboard::Clipboard, keys: &impl Keys) -> Option<String> {
    let _ = cb.clear();
    keys.copy();
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(400) {
        std::thread::sleep(Duration::from_millis(20));
        if let Ok(s) = cb.get_text() {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn looks_like_line_copy(s: &str) -> bool {
    s.ends_with('\n') && s.matches('\n').count() == 1
}

fn run(keys: &impl Keys) -> Result<(), String> {
    if !wait_modifiers_released(keys) {
        return Err("hotkey modifiers still held".into());
    }
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let saved = cb.get_text().ok();
    let restore = |cb: &mut arboard::Clipboard| {
        match &saved {
            Some(s) => { let _ = cb.set_text(s.clone()); }
            None => { let _ = cb.clear(); }
        }
    };
    let mut text = copy_text(&mut cb, keys).filter(|s| !looks_like_line_copy(s));
    if text.is_none() {
        keys.select_word_left();
        std::thread::sleep(Duration::from_millis(40));
        text = copy_text(&mut cb, keys).filter(|s| !looks_like_line_copy(s));
    }
    let Some(text) = text else {
        restore(&mut cb);
        return Err("nothing selected".into());
    };
    let Some((out, target)) = layout::convert_text(&text) else {
        restore(&mut cb);
        return Err("selection has no letters".into());
    };
    cb.set_text(out).map_err(|e| { restore(&mut cb); e.to_string() })?;
    std::thread::sleep(Duration::from_millis(30));
    keys.paste();
    std::thread::sleep(Duration::from_millis(300));
    restore(&mut cb);
    keys.done(target);
    log::debug!("converted selection of {} chars to {target}", text.chars().count());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pick_word;

    #[test]
    fn picks_single_word() {
        assert_eq!(pick_word("  Привет, ").as_deref(), Some("Привет"));
        assert_eq!(pick_word("kubectl").as_deref(), Some("kubectl"));
        assert_eq!(pick_word("two words"), None);
        assert_eq!(pick_word("  "), None);
    }
}
