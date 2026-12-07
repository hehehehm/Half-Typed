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

#[test]
fn ctrl_z_keeps_word_without_rewriting() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.typ("ghbdtn ");
    assert_eq!(p.screen, "привет ");
    assert!(p.e.feed(Key::Char('z'), true).is_none());
    assert!(p.e.undo_last(Lang::Ru).is_none());
    assert!(p.e.manual_convert(Lang::Ru).is_none());
    assert_eq!(p.e.current_len(), 0);
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.typ("ghbdtn");
    assert!(p.e.feed(Key::Char('z'), true).is_none());
    assert!(p.e.is_stale());
    assert_eq!(p.e.current_len(), 6);
    assert!(p.e.feed(Key::Char('f'), false).is_none());
    assert!(p.e.feed(Key::Boundary(' '), false).is_none());
    assert!(p.e.undo_last(Lang::Ru).is_none());
}

#[test]
fn ctrl_z_after_glued_word_restores_original_strokes() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.typ("ghbdtn!");
    assert!(p.e.feed(Key::Char('Z'), true).is_none());
    assert_eq!(p.e.current_len(), 6);
    assert!(p.e.is_stale());
}

#[test]
fn seeded_word_continues_with_left_context() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.e.seed("напиши прив", None);
    assert_eq!(p.e.current_len(), 4);
    p.screen = "напиши прив".into();
    p.typ("tn ");
    assert_eq!(p.screen, "напиши привет ");
}

#[test]
fn seeded_mid_word_never_rewrites() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.e.seed("ghb", Some('d'));
    assert!(p.e.feed(Key::Char('x'), false).is_none());
    assert!(p.e.feed(Key::Boundary(' '), false).is_none());
}

#[test]
fn seed_without_word_is_empty() {
    let mut p = Pad::new(Some(Lang::Ru), true);
    p.e.seed("привет, ", None);
    assert_eq!(p.e.current_len(), 0);
}

#[test]
fn question_mark_stays_after_english_word() {
    assert_eq!(out(Some(Lang::Ru), "ok? "), "ok? ");
    assert_eq!(out(Some(Lang::Ru), "ghbdtn? "), "привет, ");
}

#[test]
fn english_dictionary_word_not_switched() {
    assert_eq!(out(Some(Lang::Ru), "here "), "here ");
    assert_eq!(out(Some(Lang::Ru), "ghbdtn "), "привет ");
}

#[test]
fn three_letter_neighbour_typo() {
    for pref in [Some(Lang::Ru), None] {
        assert_eq!(out(pref, ".tp "), "без ", "{pref:?}");
    }
    assert_eq!(out(Some(Lang::Ru), "ytn "), "нет ");
    assert_eq!(out(Some(Lang::En), "the "), "the ");
    assert_eq!(out(Some(Lang::Ru), "lkz "), "для ");
}
