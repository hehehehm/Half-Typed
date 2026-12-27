use layout_keeper_core::Config;
use std::path::PathBuf;

fn temp_config(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("typed-0515-{}-{}", name, std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("config.json");
    let _ = std::fs::remove_file(&path);
    path
}

fn filled() -> Config {
    let mut c = Config::default();
    c.custom_words = vec!["кубер".into(), "деплой".into()];
    c.never_correct = vec!["ghbdtn".into(), "руддщ".into()];
    c.never_typo_fix = vec!["ghbdtn".into(), "превет".into()];
    c
}

#[test]
fn deleting_words_from_dictionary_lists_survives_save_merged() {
    let path = temp_config("words");
    filled().save(&path).unwrap();
    let mut gui = Config::load_or_create(&path).unwrap();
    let mut synced = gui.snapshot();
    gui.custom_words.retain(|w| w != "кубер");
    gui.never_correct.retain(|w| w != "ghbdtn");
    gui.never_typo_fix.retain(|w| w != "превет");
    gui.save_merged(&path, &mut synced).unwrap();
    let file = Config::load_or_create(&path).unwrap();
    assert_eq!(file.custom_words, vec!["деплой".to_string()]);
    assert_eq!(file.never_correct, vec!["руддщ".to_string()]);
    assert_eq!(file.never_typo_fix, vec!["ghbdtn".to_string()]);
    assert_eq!(gui.never_correct, vec!["руддщ".to_string()]);
}

#[test]
fn deleted_word_is_not_restored_by_parallel_daemon_save() {
    let path = temp_config("parallel");
    filled().save(&path).unwrap();
    let mut gui = Config::load_or_create(&path).unwrap();
    let mut gui_sync = gui.snapshot();
    let mut daemon = Config::load_or_create(&path).unwrap();
    let mut daemon_sync = daemon.snapshot();
    gui.never_correct.retain(|w| w != "ghbdtn");
    gui.never_typo_fix.retain(|w| w != "ghbdtn");
    gui.custom_words.retain(|w| w != "деплой");
    gui.save_merged(&path, &mut gui_sync).unwrap();
    daemon.custom_words.push("новое".into());
    daemon.save_merged(&path, &mut daemon_sync).unwrap();
    let file = Config::load_or_create(&path).unwrap();
    assert!(!file.never_correct.iter().any(|w| w == "ghbdtn"), "{:?}", file.never_correct);
    assert!(!file.never_typo_fix.iter().any(|w| w == "ghbdtn"), "{:?}", file.never_typo_fix);
    assert!(!file.custom_words.iter().any(|w| w == "деплой"), "{:?}", file.custom_words);
    assert!(file.custom_words.iter().any(|w| w == "новое"), "{:?}", file.custom_words);
    daemon.save_merged(&path, &mut daemon_sync).unwrap();
    let again = Config::load_or_create(&path).unwrap();
    assert!(!again.never_correct.iter().any(|w| w == "ghbdtn"));
    assert!(!again.custom_words.iter().any(|w| w == "деплой"));
}

#[test]
fn deleting_last_word_leaves_list_empty_after_reload() {
    let path = temp_config("last");
    let mut c = Config::default();
    c.never_typo_fix = vec!["одно".into()];
    c.save(&path).unwrap();
    let mut gui = Config::load_or_create(&path).unwrap();
    let mut synced = gui.snapshot();
    gui.never_typo_fix.clear();
    gui.save_merged(&path, &mut synced).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let file = Config::from_json(&text).unwrap();
    assert!(file.never_typo_fix.is_empty(), "{text}");
}
