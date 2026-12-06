use layout_keeper_core::engine::EngineOptions;
use layout_keeper_core::{Engine, Key, Lang, Replacement};

struct Pad {
    e: Engine,
    screen: String,
}

impl Pad {
    fn new(pref: Option<Lang>, undo_bs: bool) -> Self {
        let mut o = EngineOptions::default();
        o.preferred_lang = pref;
        o.undo_on_backspace = undo_bs;
        let mut e = Engine::new(o);
        e.note_layout(Lang::En);
        Pad { e, screen: String::new() }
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
}

fn out(pref: Option<Lang>, s: &str) -> String {
    let mut p = Pad::new(pref, true);
    p.typ(s);
    p.screen
}

#[test]
fn punctuation_letters_inside_word() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        assert_eq!(out(pref, "rf;ljuj "), "каждого ", "{pref:?}");
    }
}

#[test]
fn punctuation_letter_at_word_start() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        assert_eq!(out(pref, ",kby "), "блин ", "{pref:?}");
        assert_eq!(out(pref, ";ehyfk "), "журнал ", "{pref:?}");
    }
}

#[test]
fn trailing_punctuation_with_primary_ru() {
    assert_eq!(out(Some(Lang::Ru), "ghbdtn. "), "привет. ");
    assert_eq!(out(Some(Lang::Ru), "ghbdtn, "), "привет, ");
    assert_eq!(out(Some(Lang::Ru), ";tkfnm, "), "желать, ");
}

#[test]
fn english_with_punctuation_untouched() {
    assert_eq!(out(Some(Lang::En), "hello, "), "hello, ");
    assert_eq!(out(Some(Lang::Ru), "hello, "), "hello, ");
}

#[test]
fn mixed_word_not_typo_fixed() {
    for pref in [Some(Lang::Ru), Some(Lang::En), None] {
        assert_eq!(out(pref, "оibm "), "оibm ", "{pref:?}");
    }
}

#[test]
fn undo_restores_whole_split_word() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.typ("ghbdtn!ghbdtn ");
    assert_eq!(p.screen, "привет!привет ");
    let r = p.e.undo_last(Lang::Ru);
    p.apply(r);
    assert_eq!(p.screen, "ghbdtn!ghbdtn ");
}

#[test]
fn backspace_reentry_keeps_left_part() {
    let mut p = Pad::new(Some(Lang::Ru), false);
    p.typ("ghbdtn ");
    assert_eq!(p.screen, "привет ");
    p.back().back().back();
    assert_eq!(p.screen, "прив");
    p.typ("tn ");
    assert_eq!(p.screen, "привет ");
}
