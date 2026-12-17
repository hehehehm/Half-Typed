
use layout_keeper_core::engine::EngineOptions;
use layout_keeper_core::{Engine, Key, Lang, Replacement};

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

const PREFS: [Option<Lang>; 3] = [None, Some(Lang::Ru), Some(Lang::En)];

fn out(pref: Option<Lang>, s: &str) -> String {
    let mut p = Pad::new(pref);
    p.typ(s);
    p.text()
}


#[test]
fn rare_english_short_words_stay_in_ru_program() {
    for w in ["cat", "vs", "cd", "ls", "db", "bob"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn real_russian_short_words_stay_in_en_program() {
    for w in ["рук", "ем", "св", "дом", "лес"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn short_wrong_layout_words_convert_in_any_program() {
    for (typed, want) in [("lf", "да"), ("ns", "ты"), ("jr", "ок"), ("yt", "не"), ("ghb", "при"), ("сфе", "cat"), ("he", "he")] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{typed} ")), format!("{want} "), "{typed} {pref:?}");
        }
    }
}

#[test]
fn backspace_edit_of_short_word_is_respected() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("lr").back().typ("f ");
    assert_eq!(p.text(), "lf ");
}

#[test]
fn undo_of_short_conversion_restores_typed() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("lf ");
    assert_eq!(p.text(), "да ");
    p.back();
    assert_eq!(p.text(), "lf ");
}
