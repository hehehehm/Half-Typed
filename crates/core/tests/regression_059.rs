use layout_keeper_core::config::{Config, ExceptionMode};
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

fn out(pref: Option<Lang>, s: &str) -> String {
    let mut p = Pad::new(pref);
    p.typ(s);
    p.text()
}

const PREFS: [Option<Lang>; 3] = [None, Some(Lang::Ru), Some(Lang::En)];

#[test]
fn real_russian_words_are_kept() {
    for w in ["модно", "можно", "код", "тот", "он", "и", "а", "привет", "слово", "дом", "да", "нет", "как", "что"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn real_english_words_are_kept() {
    for w in ["the", "and", "is", "it", "to", "of", "in", "on", "a", "I", "hello", "world", "code", "test", "you", "we", "be", "do", "go", "so", "no", "ok", "if", "at", "by", "or", "as", "an", "my", "me"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn wrong_layout_words_are_converted() {
    for (typed, want) in [("ghbdtn", "привет"), ("руддщ", "hello"), ("vjcrdf", "москва"), ("цщкдв", "world"), ("rjl", "код")] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{typed} ")), format!("{want} "), "{typed} {pref:?}");
        }
    }
}

#[test]
fn short_wrong_layout_words_are_converted() {
    for (typed, want) in [("yt", "не"), ("lf", "да"), ("yf", "на"), ("jy", "он"), ("rfr", "как"), ("xnj", "что"), ("'nj", "это"), ("njn", "тот")] {
        let got = out(Some(Lang::Ru), &format!("{typed} "));
        assert_eq!(got, format!("{want} "), "{typed}");
    }
}

#[test]
fn trailing_punctuation_is_kept() {
    for p in [".", ",", ";", ":", "!", "?"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("модно{p} ")), format!("модно{p} "), "модно{p} {pref:?}");
            let want = if p == "?" { "модно, ".to_string() } else { format!("модно{p} ") };
            assert_eq!(out(pref, &format!("vjlyj{p} ")), want, "vjlyj{p} {pref:?}");
            assert_eq!(out(pref, &format!("hello{p} ")), format!("hello{p} "), "hello{p} {pref:?}");
        }
    }
}

#[test]
fn digits_and_mixed_input_are_kept() {
    for w in ["abc123", "test1", "пароль1", "qwerty123", "hello2world", "a1b2c3", "оibm", "Привет123"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn password_like_tokens_are_kept() {
    for w in ["P@ssw0rd", "xK9#mQ2", "Tr0ub4dor", "admin123", "Aa1!bb2"] {
        for pref in PREFS {
            assert_eq!(out(pref, &format!("{w} ")), format!("{w} "), "{w} {pref:?}");
        }
    }
}

#[test]
fn user_backspace_edit_is_not_corrected_again() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("ghbdtn ");
    assert_eq!(p.text(), "привет ");
    p.back().back().back();
    assert_eq!(p.text(), "ghbdt");
    p.typ("n ");
    assert_eq!(p.text(), "ghbdtn ");
}

#[test]
fn user_backspace_inside_word_is_not_corrected() {
    let mut p = Pad::new(Some(Lang::Ru));
    p.typ("ghbdt");
    p.back();
    p.typ("tn ");
    assert_eq!(p.text(), "ghbdtn ");
}

#[test]
fn exception_modes_keep_saved_layout_only_for_no_correction() {
    let mut c = Config::default();
    c.set_layout("appnc.exe", Lang::Ru);
    c.add_exception_mode("appnc.exe", ExceptionMode::NoCorrection);
    c.set_exception_mode("appnc.exe", ExceptionMode::NoCorrection);
    c.set_layout("appnc.exe", Lang::En);
    let text = c.to_json();
    let back = Config::from_json(&text).unwrap();
    assert_eq!(back.exception_mode("appnc.exe"), Some(ExceptionMode::NoCorrection));
    assert_eq!(back.layout_for("appnc.exe"), Some(Lang::En));

    let mut d = Config::default();
    d.add_exception_mode("appall.exe", ExceptionMode::All);
    d.set_layout("appall.exe", Lang::Ru);
    d.set_exception_mode("appall.exe", ExceptionMode::All);
    let back = Config::from_json(&d.to_json()).unwrap();
    assert_eq!(back.exception_mode("appall.exe"), Some(ExceptionMode::All));
    assert_eq!(back.layout_for("appall.exe"), None);

    let mut n = Config::default();
    n.add_exception_mode("appns.exe", ExceptionMode::NoSwitch);
    n.set_layout("appns.exe", Lang::Ru);
    n.set_exception_mode("appns.exe", ExceptionMode::NoSwitch);
    let back = Config::from_json(&n.to_json()).unwrap();
    assert_eq!(back.exception_mode("appns.exe"), Some(ExceptionMode::NoSwitch));
    assert_eq!(back.layout_for("appns.exe"), None);
}

fn temp_config(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("typed-059-{tag}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.json")
}

#[test]
fn save_merged_keeps_parallel_changes() {
    let path = temp_config("merge");
    let mut base = Config::default();
    base.set_layout("telegram.exe", Lang::Ru);
    base.add_exception("void.exe");
    base.save(&path).unwrap();

    let mut gui = Config::load_or_create(&path).unwrap();
    let mut gui_sync = gui.snapshot();
    let mut daemon = Config::load_or_create(&path).unwrap();
    let mut daemon_sync = daemon.snapshot();

    gui.set_exception_mode("void.exe", ExceptionMode::NoSwitch);
    gui.set_layout("discord.exe", Lang::En);
    gui.add_exception("vivaldi.exe");
    gui.save_merged(&path, &mut gui_sync).unwrap();

    daemon.set_layout("msedge.exe", Lang::Ru);
    daemon.save_merged(&path, &mut daemon_sync).unwrap();

    let file = Config::load_or_create(&path).unwrap();
    assert_eq!(file.exception_mode("void.exe"), Some(ExceptionMode::NoSwitch));
    assert!(file.is_exception("vivaldi.exe"));
    assert_eq!(file.layout_for("discord.exe"), Some(Lang::En));
    assert_eq!(file.layout_for("msedge.exe"), Some(Lang::Ru));
    assert_eq!(file.layout_for("telegram.exe"), Some(Lang::Ru));
    assert_eq!(daemon.layout_for("discord.exe"), Some(Lang::En));
}

#[test]
fn save_merged_respects_deletions() {
    let path = temp_config("delete");
    let mut base = Config::default();
    base.set_layout("telegram.exe", Lang::Ru);
    base.set_layout("discord.exe", Lang::En);
    base.save(&path).unwrap();

    let mut gui = Config::load_or_create(&path).unwrap();
    let mut gui_sync = gui.snapshot();
    let mut daemon = Config::load_or_create(&path).unwrap();
    let mut daemon_sync = daemon.snapshot();

    gui.remove_app("telegram.exe");
    gui.save_merged(&path, &mut gui_sync).unwrap();

    daemon.set_layout("msedge.exe", Lang::Ru);
    daemon.save_merged(&path, &mut daemon_sync).unwrap();

    let file = Config::load_or_create(&path).unwrap();
    assert_eq!(file.layout_for("telegram.exe"), None);
    assert_eq!(file.layout_for("discord.exe"), Some(Lang::En));
    assert_eq!(file.layout_for("msedge.exe"), Some(Lang::Ru));
}
