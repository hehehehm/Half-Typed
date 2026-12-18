use layout_keeper_core::{Engine, EngineOptions, Key, Lang, Replacement};

struct Pad {
    e: Engine,
    screen: String,
    mid_word_replacements: usize,
}

impl Pad {
    fn new(pref: Option<Lang>) -> Self {
        let mut o = EngineOptions::default();
        o.preferred_lang = pref;
        let mut e = Engine::new(o);
        e.note_layout(Lang::En);
        Pad { e, screen: String::new(), mid_word_replacements: 0 }
    }

    fn apply(&mut self, r: Option<Replacement>) {
        if let Some(r) = r {
            for _ in 0..r.delete {
                self.screen.pop();
            }
            self.screen.push_str(&r.insert);
        }
    }

    fn typ(&mut self, s: &str) -> &mut Self {
        for c in s.chars() {
            let boundary = c == ' ' || c == '\n' || c == '\t';
            let key = if boundary { Key::Boundary(c) } else { Key::Char(c) };
            let r = self.e.feed(key, false);
            self.screen.push(c);
            if r.is_some() && !boundary && !matches!(c, '.' | ',' | ';' | ':' | '!' | '?') {
                self.mid_word_replacements += 1;
            }
            self.apply(r);
        }
        self
    }
}

fn out(pref: Option<Lang>, s: &str) -> String {
    let mut p = Pad::new(pref);
    p.typ(s);
    p.screen
}

#[test]
fn no_replacement_before_word_boundary() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        for word in ["ghbdtn", "ghjcnj", "руддщ", "ghbdtn.", ",kznm", "rf;ljuj", "приветт", "ult", "cgfcb,j"] {
            let mut p = Pad::new(pref);
            for c in word.chars() {
                let r = p.e.feed(Key::Char(c), false);
                p.screen.push(c);
                assert!(r.is_none(), "{pref:?} {word:?} at {c:?}: {r:?}");
                assert_eq!(p.screen, &word[..p.screen.len()], "{pref:?} {word:?}");
            }
            assert_eq!(p.screen, word);
        }
    }
}

#[test]
fn firefox_misread_layout_keeps_word_intact_until_boundary() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("ghjcnj");
    assert_eq!(p.screen, "ghjcnj");
    assert_eq!(p.mid_word_replacements, 0);
    p.typ(" ");
    assert_eq!(p.screen, "просто ");
}

#[test]
fn boundary_fixes_layout() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        assert_eq!(out(pref, "ghbdtn "), "привет ", "{pref:?}");
        assert_eq!(out(pref, "руддщ "), "hello ", "{pref:?}");
    }
}

#[test]
fn boundary_fixes_typos() {
    assert_eq!(out(Some(Lang::En), "rhe "), "the ");
    assert_eq!(out(None, "wrod "), "word ");
}

#[test]
fn boundary_fixes_layout_and_punctuation() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        assert_eq!(out(pref, "ghbdtn. "), "привет. ", "{pref:?}");
        assert_eq!(out(pref, "ghbdtn, "), "привет, ", "{pref:?}");
        assert_eq!(out(pref, "ghbdtn!"), "привет!", "{pref:?}");
    }
}

#[test]
fn boundary_fixes_layout_and_typo_together() {
    let mut found = Vec::new();
    for tail in ["x", "n", "m", "r", "d", "j"] {
        let typed = format!("ghbdtn{tail} ");
        let got = out(Some(Lang::Ru), &typed);
        if got != typed && got.starts_with("привет") {
            found.push((typed, got));
        }
    }
    assert!(!found.is_empty(), "no layout+typo sample converted to привет");
}

#[test]
fn fresh_fix_tracks_undo_and_new_word() {
    let mut p = Pad::new(Some(Lang::Ru));
    assert!(!p.e.has_fresh_fix());
    p.typ("ghbdtn");
    assert!(!p.e.has_fresh_fix());
    p.typ(" ");
    assert_eq!(p.screen, "привет ");
    assert!(p.e.has_fresh_fix());
    let r = p.e.undo_last(Lang::Ru);
    assert!(r.is_some());
    p.apply(r);
    assert_eq!(p.screen, "ghbdtn ");
    assert!(!p.e.has_fresh_fix());
    p.typ("vbh ");
    assert_eq!(p.screen, "ghbdtn мир ");
    assert!(p.e.has_fresh_fix());
    p.typ("x");
    assert!(!p.e.has_fresh_fix());
}

#[test]
fn fresh_fix_undo_protects_word_from_first_undo() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("ghbdtn ");
    assert!(p.e.has_fresh_fix());
    let r = p.e.undo_last(Lang::Ru);
    p.apply(r);
    assert_eq!(p.screen, "ghbdtn ");
    p.typ(" ");
    assert_eq!(p.screen, "ghbdtn  ");
    assert!(!p.e.has_fresh_fix());
}

#[test]
fn fresh_fix_false_without_correction() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("привет ");
    assert_eq!(p.screen, "привет ");
    assert!(!p.e.has_fresh_fix());
}
