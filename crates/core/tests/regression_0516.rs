use layout_keeper_core::{Boldness, Config, Engine, Key, Lang};

fn run_cautious_ru(text: &str) -> Vec<String> {
    let mut cfg = Config::default();
    cfg.boldness = Boldness::Cautious;
    let mut opts = cfg.engine_options();
    opts.preferred_lang = Some(Lang::Ru);
    let mut eng = Engine::new(opts);
    eng.note_layout(Lang::En);
    let mut out = Vec::new();
    for ch in text.chars() {
        let key = if ch == ' ' { Key::Boundary(' ') } else { Key::Char(ch) };
        if let Some(r) = eng.feed(key, false) {
            out.push(r.insert);
        }
    }
    out
}

#[test]
fn wrong_layout_russian_phrases_autocorrect_under_cautious() {
    let a = run_cautious_ru("yf hf,jnftn ");
    assert!(a.iter().any(|s| s == "работает "), "{a:?}");
    let b = run_cautious_ru(",kznm! ");
    assert!(b.iter().any(|s| s == "блять!"), "{b:?}");
    let c = run_cautious_ru("xbybnm ");
    assert!(c.iter().any(|s| s == "чинить "), "{c:?}");
    let d = run_cautious_ru(",eltim!& ");
    assert!(d.iter().any(|s| s == "будешь!"), "{d:?}");
}
