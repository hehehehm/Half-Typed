use layout_keeper_core::engine::EngineOptions;
use layout_keeper_core::{Config, Engine, Key, Lang, Replacement};

struct Pad {
    e: Engine,
    screen: Vec<char>,
}

impl Pad {
    fn new(pref: Option<Lang>) -> Self {
        let mut o = EngineOptions::default();
        o.preferred_lang = pref;
        let mut e = Engine::new(o);
        e.note_layout(Lang::En);
        Pad { e, screen: Vec::new() }
    }

    fn apply(&mut self, r: Option<Replacement>) {
        if let Some(r) = r {
            let keep = self.screen.len().saturating_sub(r.delete);
            self.screen.truncate(keep);
            self.screen.extend(r.insert.chars());
        }
    }

    fn typ(&mut self, s: &str) -> &mut Self {
        for c in s.chars() {
            let key = if c == ' ' { Key::Boundary(' ') } else { Key::Char(c) };
            let r = self.e.feed(key, false);
            self.screen.push(c);
            self.apply(r);
        }
        self
    }

    fn back(&mut self) -> &mut Self {
        let r = self.e.feed(Key::Backspace, false);
        if r.is_none() {
            self.screen.pop();
        }
        self.apply(r);
        self
    }

    fn text(&self) -> String {
        self.screen.iter().collect()
    }
}

#[test]
fn skin_persists_and_merges_without_overwriting_other_fields() {
    let dir = std::env::temp_dir().join(format!("typed-skin-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("config.json");
    let _ = std::fs::remove_file(&path);

    let mut c1 = Config::default();
    assert_eq!(c1.skin, "classic");
    let mut base1 = c1.snapshot();
    c1.save_merged(&path, &mut base1).expect("initial save");

    let mut c2 = Config::from_json(&std::fs::read_to_string(&path).expect("read c2")).expect("parse c2");
    let mut base2 = c2.snapshot();

    c1.skin = "nerv".to_owned();
    c1.save_merged(&path, &mut base1).expect("save skin");

    c2.paused = true;
    c2.save_merged(&path, &mut base2).expect("save paused");

    let merged = Config::from_json(&std::fs::read_to_string(&path).expect("read merged")).expect("parse merged");
    assert_eq!(merged.skin, "nerv");
    assert!(merged.paused);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ru_and_sha_stay_in_russian_context_inside_en_program() {
    let mut p = Pad::new(Some(Lang::En));
    p.typ("зона ру ");
    assert_eq!(p.text(), "зона ру ");

    let mut p2 = Pad::new(Some(Lang::En));
    p2.typ("ну ша ");
    assert_eq!(p2.text(), "ну ша ");
}

#[test]
fn ru_and_sha_still_convert_without_russian_context_in_en_program() {
    let mut p = Pad::new(Some(Lang::En));
    p.typ("ру ");
    assert_eq!(p.text(), "he ");

    let mut p2 = Pad::new(Some(Lang::En));
    p2.typ("ша ");
    assert_eq!(p2.text(), "if ");
}

#[test]
fn wrong_layout_short_words_still_convert_after_english_context() {
    for (typed, expected) in [("hello lf ", "hello да "), ("hello ns ", "hello ты "), ("hello jr ", "hello ок ")] {
        let mut p = Pad::new(Some(Lang::En));
        p.typ(typed);
        assert_eq!(p.text(), expected, "input={typed}");
    }
}

#[test]
fn user_edit_after_backspace_still_respected() {
    let mut p = Pad::new(Some(Lang::En));
    p.typ("рк");
    p.back();
    p.typ("у ");
    assert_eq!(p.text(), "ру ");
}

#[test]
fn missing_skin_field_defaults_to_classic_and_saved_choice_is_kept() {
    let mut v = serde_json::to_value(Config::default()).expect("serialize");
    v.as_object_mut().expect("object").remove("skin");
    let old = Config::from_json(&v.to_string()).expect("parse old config");
    assert_eq!(old.skin, "classic");

    v.as_object_mut().expect("object").insert("skin".into(), serde_json::Value::String("braun".into()));
    let saved = Config::from_json(&v.to_string()).expect("parse saved config");
    assert_eq!(saved.skin, "braun");

    v.as_object_mut().expect("object").insert("skin".into(), serde_json::Value::String("swiss-board".into()));
    let saved = Config::from_json(&v.to_string()).expect("parse saved config");
    assert_eq!(saved.skin, "swiss-board");
}
