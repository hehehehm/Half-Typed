use crate::layout::Lang;
use fst::{IntoStreamer, Streamer};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

static EN_WORDS: &str = include_str!("../data/en.txt");
static RU_WORDS: &str = include_str!("../data/ru.txt");
static EN_EXTRA: &str = include_str!("../data/en_extra.txt");
static RU_EXTRA: &str = include_str!("../data/ru_extra.txt");
static EN_TECH: &str = include_str!("../data/en_tech.txt");
static RU_CLIPPED: &str = include_str!("../data/ru_clipped.txt");
static EN_BRANDS: &str = include_str!("../data/en_brands.txt");
static RU_BRANDS: &str = include_str!("../data/ru_brands.txt");
static EN_HYPHEN: &str = include_str!("../data/en_hyphen.txt");
static RU_HYPHEN: &str = include_str!("../data/ru_hyphen.txt");
static EN_FORMS: &[u8] = include_bytes!("../data/en_known.fst");
static RU_FORMS: &[u8] = include_bytes!("../data/ru_known.fst");
static RU_NAMES: &[u8] = include_bytes!("../data/ru_names.fst");

pub const SHORT_MAX: usize = 3;

pub struct Lexicon {
    pub lang: Lang,
    order: HashMap<String, u32>,
    words: Vec<String>,
    known: Vec<String>,
    short: HashSet<String>,
    hyphen: Vec<String>,
    forms: fst::Set<&'static [u8]>,
    names: Option<fst::Set<&'static [u8]>>,
}

pub fn normalize(w: &str) -> String {
    w.chars().flat_map(char::to_lowercase).map(|c| if c == 'ё' { 'е' } else { c }).collect()
}

fn fst_key(w: &str) -> Option<Vec<u8>> {
    w.chars()
        .map(|c| match c {
            'a'..='z' => Some(c as u8),
            'а'..='я' => Some((c as u32 - 'а' as u32 + 0xE0) as u8),
            _ => None,
        })
        .collect()
}

fn fst_word(k: &[u8]) -> String {
    k.iter().map(|&b| if b >= 0xE0 { char::from_u32(b as u32 - 0xE0 + 'а' as u32).unwrap_or('?') } else { b as char }).collect()
}

fn lines(src: &str) -> impl Iterator<Item = String> + '_ {
    src.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(normalize)
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

fn range_has<'a>(v: &'a [String], p: &str) -> bool {
    let i = v.partition_point(|w| w.as_str() < p);
    v.get(i).is_some_and(|w| w.starts_with(p))
}

fn range_of<'a>(v: &'a [String], p: &'a str) -> impl Iterator<Item = &'a String> + 'a {
    let i = v.partition_point(|w| w.as_str() < p);
    v[i..].iter().take_while(move |w| w.starts_with(p))
}

fn set_has(s: &fst::Set<&'static [u8]>, w: &str) -> bool {
    fst_key(w).is_some_and(|k| s.contains(k))
}

fn set_has_prefix(s: &fst::Set<&'static [u8]>, p: &str) -> bool {
    let Some(k) = fst_key(p) else { return false };
    let mut st = s.range().ge(&k).into_stream();
    st.next().is_some_and(|x| x.starts_with(&k))
}

impl Lexicon {
    fn build(lang: Lang, main: &[&str], known: &[&str], hyphen: &str, forms: &'static [u8], names: Option<&'static [u8]>) -> Self {
        let mut order = HashMap::new();
        let mut words = Vec::new();
        for src in main {
            for w in lines(src) {
                let n = order.len() as u32;
                order.entry(w.clone()).or_insert(n);
                words.push(w);
            }
        }
        let short = words.iter().filter(|w| w.chars().count() <= SHORT_MAX).cloned().collect();
        let known = sorted(known.iter().flat_map(|s| lines(s)).collect());
        Lexicon {
            lang,
            order,
            words: sorted(words),
            known,
            short,
            hyphen: sorted(lines(hyphen).collect()),
            forms: fst::Set::new(forms).expect("forms fst"),
            names: names.map(|b| fst::Set::new(b).expect("names fst")),
        }
    }

    pub fn is_short(&self, w: &str) -> bool {
        self.short.contains(w)
    }

    pub fn is_word(&self, w: &str) -> bool {
        self.words.binary_search_by(|x| x.as_str().cmp(w)).is_ok()
            || self.known.binary_search_by(|x| x.as_str().cmp(w)).is_ok()
            || set_has(&self.forms, w)
            || self.names.as_ref().is_some_and(|n| set_has(n, w))
    }

    pub fn has_prefix(&self, p: &str) -> bool {
        range_has(&self.words, p)
            || range_has(&self.known, p)
            || set_has_prefix(&self.forms, p)
            || self.names.as_ref().is_some_and(|n| set_has_prefix(n, p))
    }

    pub fn is_hyphen_word(&self, w: &str) -> bool {
        self.hyphen.binary_search_by(|x| x.as_str().cmp(w)).is_ok()
    }

    pub fn has_hyphen_prefix(&self, p: &str) -> bool {
        range_has(&self.hyphen, p)
    }

    pub fn order(&self, w: &str) -> u32 {
        self.order.get(w).copied().unwrap_or(u32::MAX)
    }

    pub fn each_with_prefix(&self, p: &str, min: usize, max: usize, mut f: impl FnMut(&str)) {
        for w in range_of(&self.words, p) {
            let n = w.chars().count();
            if n >= min && n <= max {
                f(w);
            }
        }
        let Some(k) = fst_key(p) else { return };
        let mut st = self.forms.range().ge(&k).into_stream();
        while let Some(x) = st.next() {
            if !x.starts_with(&k) {
                break;
            }
            if x.len() >= min && x.len() <= max {
                f(&fst_word(x));
            }
        }
    }

    pub fn each_hyphen_with_prefix(&self, p: &str, mut f: impl FnMut(&str)) {
        for w in range_of(&self.hyphen, p) {
            f(w);
        }
    }
}

pub fn get(lang: Lang) -> &'static Lexicon {
    static EN: OnceLock<Lexicon> = OnceLock::new();
    static RU: OnceLock<Lexicon> = OnceLock::new();
    match lang {
        Lang::En => EN.get_or_init(|| Lexicon::build(Lang::En, &[EN_EXTRA, EN_WORDS], &[EN_TECH, EN_BRANDS], EN_HYPHEN, EN_FORMS, None)),
        Lang::Ru => RU.get_or_init(|| Lexicon::build(Lang::Ru, &[RU_EXTRA, RU_WORDS], &[RU_CLIPPED, RU_BRANDS], RU_HYPHEN, RU_FORMS, Some(RU_NAMES))),
    }
}
