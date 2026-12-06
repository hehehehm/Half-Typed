use layout_keeper_core::candidates::{doubtful, pick, rank, Kind};
use layout_keeper_core::{Engine, EngineOptions, Key, Lang};

#[test]
fn applied_first_original_last() {
    let c = rank("ghbdtn", Some("привет"));
    assert_eq!(c[0].text, "привет");
    assert_eq!(c[0].kind, Kind::Applied);
    let last = c.last().unwrap();
    assert_eq!(last.kind, Kind::Original);
    assert_eq!(last.text, "ghbdtn");
}

#[test]
fn layout_reading_found_without_applied() {
    let c = rank("ghbdtn", None);
    assert_eq!(c[0].text, "привет");
    assert_eq!(c[0].kind, Kind::Layout);
}

#[test]
fn typo_variants_follow() {
    let c = rank("ghbdtn", Some("привет"));
    assert!(c.len() >= 3, "{c:?}");
    assert!(c.iter().any(|x| x.kind == Kind::Typo), "{c:?}");
    let scores: Vec<u32> = c.iter().map(|x| x.score).collect();
    let mut sorted = scores.clone();
    sorted.sort();
    assert_eq!(scores, sorted);
}

#[test]
fn case_kept() {
    let c = rank("Ghbdtn", Some("Привет"));
    assert_eq!(c[0].text, "Привет");
    assert!(c.iter().filter(|x| x.kind == Kind::Typo).all(|x| x.text.starts_with(|ch: char| ch.is_uppercase())), "{c:?}");
}

#[test]
fn pick_three_keeps_original() {
    let c = pick(&rank("ghbdtn", Some("привет")), 3);
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].text, "привет");
    assert_eq!(c[2].kind, Kind::Original);
}

#[test]
fn no_duplicates() {
    let c = rank("ghbdtn", Some("привет"));
    for (i, a) in c.iter().enumerate() {
        for b in &c[i + 1..] {
            assert_ne!(a.text.to_lowercase(), b.text.to_lowercase());
        }
    }
}

#[test]
fn doubt_rules() {
    assert!(!doubtful("ghbdtn", Some("привет")));
    assert!(!doubtful("привет", None));
}

#[test]
fn engine_replace_last_and_undo() {
    let mut e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..Default::default() });
    e.note_layout(Lang::En);
    let mut reps = Vec::new();
    for ch in "ghbdtn ".chars() {
        let k = if ch == ' ' { Key::Boundary(' ') } else { Key::Char(ch) };
        if let Some(r) = e.feed(k, false) {
            reps.push(r);
        }
    }
    let (typed, shown) = e.last_word().unwrap();
    assert_eq!(typed, "ghbdtn");
    assert_eq!(shown, "привет");
    let r = e.replace_last("приветы").unwrap();
    assert_eq!(r.delete, 7);
    assert_eq!(r.insert, "приветы ");
    assert_eq!(e.last_word().unwrap().1, "приветы");
    let r = e.replace_last("ghbdtn").unwrap();
    assert_eq!(r.insert, "ghbdtn ");
    assert_eq!(r.target, Lang::En);
    assert!(e.replace_last("ghbdtn").is_none());
}

#[test]
fn show_samples() {
    for (t, a) in [("ghbdtn", Some("привет")), ("ntrcn", Some("текст")), ("руддщ", Some("hello")), ("сабака", Some("собака")), ("vfif", None)] {
        let c: Vec<String> = pick(&rank(t, a), 3).into_iter().map(|c| c.text).collect();
        println!("{t} -> {c:?}");
    }
}
