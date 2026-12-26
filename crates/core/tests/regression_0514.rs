use layout_keeper_core::candidates;
use layout_keeper_core::lexicon;
use layout_keeper_core::{Boldness, Config, Decision, Engine, EngineOptions, Key, Lang};

fn type_str(e: &mut Engine, s: &str) -> Vec<layout_keeper_core::Replacement> {
    let mut out = Vec::new();
    for ch in s.chars() {
        let k = if ch == ' ' || ch == '\n' || ch == '\t' { Key::Boundary(ch) } else { Key::Char(ch) };
        if let Some(r) = e.feed(k, false) {
            out.push(r);
        }
    }
    out
}

#[test]
fn backspace_undo_bans_layout_fix_on_first_try_and_persists() {
    let mut cfg = Config::default();
    let mut e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..cfg.engine_options() });
    e.note_layout(Lang::En);
    let reps = type_str(&mut e, "ghbdtn ");
    assert_eq!(reps.len(), 1);
    assert_eq!(reps[0].insert, "привет ");
    let undo = e.feed(Key::Backspace, false).expect("undo");
    assert_eq!(undo.insert, "ghbdtn ");
    let learned = e.take_learned();
    assert!(!learned.is_empty());
    for l in &learned {
        cfg.apply_learn(l);
    }
    assert!(e.is_banned("ghbdtn"));
    let json = cfg.to_json();
    assert!(!json.contains("undone_once"));
    let reloaded = Config::from_json(&json).expect("reload");
    let mut e2 = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..reloaded.engine_options() });
    e2.note_layout(Lang::En);
    assert!(e2.is_banned("ghbdtn"));
    let reps2 = type_str(&mut e2, "ghbdtn ");
    assert!(reps2.is_empty(), "{reps2:?}");
}

#[test]
fn ctrl_z_undo_bans_typo_fix_on_first_try_and_persists() {
    let mut cfg = Config::default();
    let mut e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..cfg.engine_options() });
    e.note_layout(Lang::Ru);
    let reps = type_str(&mut e, "слешка ");
    assert_eq!(reps.len(), 1);
    assert_eq!(reps[0].insert, "слегка ");
    let undo = e.undo_last(Lang::Ru).expect("undo");
    assert_eq!(undo.insert, "слешка ");
    for l in e.take_learned() {
        cfg.apply_learn(&l);
    }
    assert!(e.is_banned("слешка"));
    let reloaded = Config::from_json(&cfg.to_json()).expect("reload");
    let mut e2 = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..reloaded.engine_options() });
    e2.note_layout(Lang::Ru);
    assert!(type_str(&mut e2, "слешка ").is_empty());
}

#[test]
fn picker_revert_to_original_bans_word_immediately() {
    let mut e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..Default::default() });
    e.note_layout(Lang::Ru);
    let reps = type_str(&mut e, "слешка ");
    assert_eq!(reps.len(), 1);
    let rev = e.replace_last("слешка").expect("revert");
    assert_eq!(rev.insert, "слешка ");
    assert!(e.is_banned("слешка"));
    assert!(!e.take_learned().is_empty());
    assert!(type_str(&mut e, "слешка ").is_empty());
}

#[test]
fn prefix_word_proveri_fixes_at_word_boundary_and_has_close_candidates() {
    for boldness in [Boldness::Cautious, Boldness::Typical, Boldness::Bold] {
        let mut e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), boldness, ..Default::default() });
        e.note_layout(Lang::Ru);
        let reps = type_str(&mut e, "провери ");
        assert_eq!(reps.len(), 1, "boldness={boldness:?}");
        assert_ne!(reps[0].insert, "провери ");
    }
    let ranked = candidates::rank("провери", Some("провари"));
    let texts: Vec<&str> = ranked.iter().map(|c| c.text.as_str()).collect();
    assert!(texts.contains(&"провари"), "{texts:?}");
    assert!(texts.contains(&"проведи"), "{texts:?}");
    assert!(candidates::doubtful("провери", Some("провари")));
}

#[test]
fn sleshka_prefers_slegka_over_proper_name_aleshka() {
    let ru = lexicon::get(Lang::Ru);
    let best = ru.nearest("слешка", 1).expect("nearest");
    assert_eq!(best.1, "слегка");
    let many = ru.nearest_many("слешка", 1, 5);
    let words: Vec<&str> = many.iter().map(|(_, w)| w.as_str()).collect();
    assert_eq!(words[0], "слегка", "{words:?}");
    assert!(words.len() >= 2, "{words:?}");
    let e = Engine::new(EngineOptions { preferred_lang: Some(Lang::Ru), ..Default::default() });
    match e.decide("слешка") {
        Decision::Convert { text, target, .. } => {
            assert_eq!(text, "слегка");
            assert_eq!(target, Lang::Ru);
        }
        other => panic!("expected Convert to слегка, got {other:?}"),
    }
}

#[test]
fn manual_convert_handles_layout_punctuation_inside_word() {
    let mut e = Engine::new(EngineOptions::default());
    e.note_layout(Lang::En);
    assert!(type_str(&mut e, "f[etnm").is_empty());
    let r = e.manual_convert(Lang::En).expect("convert mid-word");
    assert_eq!(r.delete, 6);
    assert_eq!(r.insert, "ахуеть");
    assert_eq!(r.target, Lang::Ru);

    let mut e2 = Engine::new(EngineOptions { autocorrect: false, ..Default::default() });
    e2.note_layout(Lang::En);
    type_str(&mut e2, "f[etnm ");
    let r2 = e2.manual_convert(Lang::En).expect("convert after space");
    assert_eq!(r2.delete, 7);
    assert_eq!(r2.insert, "ахуеть ");
    assert_eq!(r2.target, Lang::Ru);

    let mut e3 = Engine::new(EngineOptions::default());
    e3.note_layout(Lang::En);
    type_str(&mut e3, ";bpym");
    let r3 = e3.manual_convert(Lang::En).expect("convert semicolon word");
    assert_eq!(r3.delete, 5);
    assert_eq!(r3.insert, "жизнь");
    assert_eq!(r3.target, Lang::Ru);

    let mut e4 = Engine::new(EngineOptions::default());
    e4.seed("привет f[etnm", None);
    let r4 = e4.manual_convert(Lang::En).expect("convert seeded");
    assert_eq!(r4.delete, 6);
    assert_eq!(r4.insert, "ахуеть");
    assert_eq!(r4.target, Lang::Ru);
}
