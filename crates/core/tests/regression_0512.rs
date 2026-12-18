use layout_keeper_core::{Boldness, Config, Engine, EngineOptions, Key, Lang, Replacement};

struct Pad {
    e: Engine,
    text: String,
    lang: Lang,
}

impl Pad {
    fn new(opts: EngineOptions, lang: Lang) -> Self {
        Self {
            e: Engine::new(opts),
            text: String::new(),
            lang,
        }
    }

    fn apply(&mut self, r: Replacement) {
        let keep = self.text.chars().count().saturating_sub(r.delete);
        self.text = self.text.chars().take(keep).collect();
        self.text.push_str(&r.insert);
        self.lang = r.target;
        self.e.note_layout(r.target);
    }

    fn type_str(&mut self, s: &str) {
        for c in s.chars() {
            let key = if c == ' ' { Key::Boundary(' ') } else { Key::Char(c) };
            self.text.push(c);
            if let Some(r) = self.e.feed(key, false) {
                self.apply(r);
            }
        }
    }

    fn backspace(&mut self) {
        if let Some(r) = self.e.feed(Key::Backspace, false) {
            self.apply(r);
        } else {
            self.text.pop();
        }
    }

    fn undo(&mut self) -> bool {
        if let Some(r) = self.e.undo_last(self.lang) {
            self.apply(r);
            true
        } else {
            false
        }
    }
}

#[test]
fn boldness_cautious_skips_short_typo_while_typical_and_bold_fix_it() {
    let mut c = Pad::new(
        EngineOptions {
            boldness: Boldness::Cautious,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    c.type_str("rhe ");
    assert_eq!(c.text, "rhe ");

    let mut t = Pad::new(
        EngineOptions {
            boldness: Boldness::Typical,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    t.type_str("rhe ");
    assert_eq!(t.text, "the ");

    let mut b = Pad::new(
        EngineOptions {
            boldness: Boldness::Bold,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    b.type_str("rhe ");
    assert_eq!(b.text, "the ");
}

#[test]
fn boldness_controls_fix_typo_length_and_edit_distance() {
    let mut cautious = Pad::new(
        EngineOptions {
            boldness: Boldness::Cautious,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    cautious.type_str("wrod ");
    assert_eq!(cautious.text, "wrod ");

    let mut typical = Pad::new(
        EngineOptions {
            boldness: Boldness::Typical,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    typical.type_str("wrod ");
    assert_eq!(typical.text, "word ");

    let mut bold = Pad::new(
        EngineOptions {
            boldness: Boldness::Bold,
            fix_typos: true,
            ..Default::default()
        },
        Lang::En,
    );
    bold.type_str("wrod ");
    assert_eq!(bold.text, "word ");
}

#[test]
fn first_backspace_undo_protects_word_immediately_and_during_edit() {
    let mut p = Pad::new(EngineOptions::default(), Lang::En);
    p.type_str("ghbdtn ");
    assert_eq!(p.text, "привет ");
    p.backspace();
    assert_eq!(p.text, "ghbdtn ");
    assert!(p.e.options.never_correct.contains("ghbdtn"));

    p.backspace();
    assert_eq!(p.text, "ghbdtn");
    p.backspace();
    p.type_str("n ");
    assert_eq!(p.text, "ghbdtn ");

    let mut p2 = Pad::new(p.e.options.clone(), Lang::En);
    p2.type_str("ghbdtn ");
    assert_eq!(p2.text, "ghbdtn ");
}

#[test]
fn undo_last_protects_word_on_first_call_and_during_edit() {
    let mut p = Pad::new(EngineOptions::default(), Lang::En);
    p.type_str("ghbdtn ");
    assert_eq!(p.text, "привет ");
    assert!(p.undo());
    assert_eq!(p.text, "ghbdtn ");
    assert!(p.e.options.never_correct.contains("ghbdtn"));

    p.backspace();
    p.backspace();
    p.type_str("n ");
    assert_eq!(p.text, "ghbdtn ");
}

#[test]
fn beach_skin_and_boldness_survive_save_merged() {
    let dir = std::env::temp_dir().join(format!("typed-0512-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");

    let mut cfg = Config::default();
    cfg.skin = "beach".to_string();
    cfg.boldness = Boldness::Bold;
    let mut synced = serde_json::Value::Null;
    cfg.save_merged(&path, &mut synced).unwrap();

    let reloaded = Config::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(reloaded.skin, "beach");
    assert_eq!(reloaded.boldness, Boldness::Bold);
    assert_eq!(reloaded.engine_options().boldness, Boldness::Bold);

    let _ = std::fs::remove_dir_all(&dir);
}
