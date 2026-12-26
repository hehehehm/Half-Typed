use crate::layout::Lang;
use crate::morph::{self, Morph};
use fst::{IntoStreamer, Streamer};
use std::collections::HashSet;
use std::sync::OnceLock;

static EN_WORDS: &str = include_str!("../data/en.txt");
static RU_WORDS: &str = include_str!("../data/ru.txt");
static EN_EXTRA: &str = include_str!("../data/en_extra.txt");
static RU_EXTRA: &str = include_str!("../data/ru_extra.txt");
static EN_TECH: &str = include_str!("../data/en_tech.txt");
static RU_CLIPPED: &str = include_str!("../data/ru_clipped.txt");
static EN_BRANDS: &str = include_str!("../data/en_brands.txt");
static EN_ABBR: &str = include_str!("../data/en_abbr.txt");
static RU_CONTEXT_SHORT: &str = include_str!("../data/ru_context_short.txt");
static RU_BRANDS: &str = include_str!("../data/ru_brands.txt");
static EN_HYPHEN: &str = include_str!("../data/en_hyphen.txt");
static RU_HYPHEN: &str = include_str!("../data/ru_hyphen.txt");
static EN_FORMS: &[u8] = include_bytes!("../data/en_known.fst");
static RU_FORMS: &[u8] = include_bytes!("../data/ru_known.fst");
static RU_NAMES: &[u8] = include_bytes!("../data/ru_names.fst");

pub const SHORT_MAX: usize = 3;
pub const COMMON_SHORT_RANK: usize = 1000;
const REAL_SHORT_RANK: usize = 5000;

pub struct Lexicon {
    pub lang: Lang,
    morph: &'static Morph,
    words: Vec<String>,
    known: Vec<String>,
    short: HashSet<String>,
    common_short: HashSet<String>,
    short_rank: std::collections::HashMap<String, usize>,
    word_rank: std::collections::HashMap<String, usize>,
    short_keep: HashSet<String>,
    context_short: HashSet<String>,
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

fn set_has(s: &fst::Set<&'static [u8]>, w: &str) -> bool {
    fst_key(w).is_some_and(|k| s.contains(k))
}

fn set_has_prefix(s: &fst::Set<&'static [u8]>, p: &str) -> bool {
    let Some(k) = fst_key(p) else { return false };
    let mut st = s.range().ge(&k).into_stream();
    st.next().is_some_and(|x| x.starts_with(&k))
}

impl Lexicon {
    fn build(lang: Lang, main: &[&str], known: &[&str], ctx_short: &[&str], hyphen: &str, forms: &'static [u8], names: Option<&'static [u8]>) -> Self {
        let words: Vec<String> = main.iter().flat_map(|s| lines(s)).collect();
        let short = words.iter().filter(|w| w.chars().count() <= SHORT_MAX).cloned().collect();
        let known = sorted(known.iter().flat_map(|s| lines(s)).collect());
        let freq = if lang == Lang::Ru { RU_WORDS } else { EN_WORDS };
        let common_short = lines(freq).take(COMMON_SHORT_RANK).filter(|w| w.chars().count() <= SHORT_MAX).collect();
        let mut short_rank = std::collections::HashMap::new();
        let mut word_rank = std::collections::HashMap::new();
        for (i, w) in lines(freq).enumerate() {
            let rank = i + 1;
            if w.chars().count() <= SHORT_MAX {
                short_rank.entry(w.clone()).or_insert(rank);
            }
            word_rank.entry(w).or_insert(rank);
        }
        let short_keep = known.iter().filter(|w| w.chars().count() <= SHORT_MAX).cloned().collect();
        let context_short = ctx_short.iter().flat_map(|s| lines(s)).collect();
        Lexicon {
            common_short,
            short_rank,
            word_rank,
            short_keep,
            context_short,
            lang,
            morph: morph::get(lang),
            words: sorted(words),
            known,
            short,
            hyphen: sorted(lines(hyphen).collect()),
            forms: fst::Set::new(forms).expect("forms fst"),
            names: names.map(|b| fst::Set::new(b).expect("names fst")),
        }
    }

    pub fn is_common_short(&self, w: &str) -> bool {
        self.common_short.contains(w)
    }

    pub fn short_rank(&self, w: &str) -> Option<usize> {
        self.short_rank.get(w).copied()
    }

    pub fn is_kept_short(&self, w: &str) -> bool {
        self.short_keep.contains(w) || self.short_rank(w).is_some_and(|r| r <= REAL_SHORT_RANK) && self.morph.contains(w)
    }

    pub fn is_context_short(&self, w: &str) -> bool {
        self.context_short.contains(w)
    }

    pub fn is_short(&self, w: &str) -> bool {
        self.short.contains(w)
    }

    pub fn is_word(&self, w: &str) -> bool {
        self.morph.contains(w)
            || self.words.binary_search_by(|x| x.as_str().cmp(w)).is_ok()
            || self.known.binary_search_by(|x| x.as_str().cmp(w)).is_ok()
            || set_has(&self.forms, w)
            || self.names.as_ref().is_some_and(|n| set_has(n, w))
    }

    pub fn has_prefix(&self, p: &str) -> bool {
        self.morph.has_prefix(p)
            || range_has(&self.words, p)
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

    pub fn word_rank(&self, w: &str) -> Option<usize> {
        self.word_rank.get(w).copied()
    }

    pub fn is_proper_only(&self, w: &str) -> bool {
        self.names.as_ref().is_some_and(|n| set_has(n, w)) && self.word_rank(w).is_none()
    }

    pub fn nearest_many(&self, w: &str, cap: u32, max: usize) -> Vec<(u32, String)> {
        let mut hits = self.morph.nearest_many(w, cap);
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| self.is_proper_only(&a.1).cmp(&self.is_proper_only(&b.1)))
                .then_with(|| self.word_rank(&a.1).unwrap_or(usize::MAX).cmp(&self.word_rank(&b.1).unwrap_or(usize::MAX)))
                .then_with(|| a.1.cmp(&b.1))
        });
        hits.truncate(max);
        hits
    }

    pub fn nearest(&self, w: &str, cap: u32) -> Option<(u32, String)> {
        self.nearest_many(w, cap, 1).into_iter().next()
    }

    pub fn nearest_hyphen(&self, w: &str, cap: u32) -> Option<(u32, String)> {
        let k = hyphen_key(w)?;
        let limit = (cap + 1) * morph::UNIT;
        let mut best: Option<(u32, String)> = None;
        for h in &self.hyphen {
            if h == w {
                continue;
            }
            let Some(hk) = hyphen_key(h) else { continue };
            let d = morph::dist(&k, &hk, limit);
            if d < limit && best.as_ref().map_or(true, |b| (d, h) < (b.0, &b.1)) {
                best = Some((d, h.clone()));
            }
        }
        best
    }
}

fn hyphen_key(w: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for (i, part) in w.split('-').enumerate() {
        if i > 0 {
            out.push(b'-');
        }
        out.extend(morph::key(part)?);
    }
    Some(out)
}

pub fn get(lang: Lang) -> &'static Lexicon {
    static EN: OnceLock<Lexicon> = OnceLock::new();
    static RU: OnceLock<Lexicon> = OnceLock::new();
    match lang {
        Lang::En => EN.get_or_init(|| Lexicon::build(Lang::En, &[EN_EXTRA, EN_WORDS], &[EN_TECH, EN_BRANDS, EN_ABBR], &[], EN_HYPHEN, EN_FORMS, None)),
        Lang::Ru => RU.get_or_init(|| Lexicon::build(Lang::Ru, &[RU_EXTRA, RU_WORDS], &[RU_CLIPPED, RU_BRANDS], &[RU_CONTEXT_SHORT], RU_HYPHEN, RU_FORMS, Some(RU_NAMES))),
    }
}

pub fn warm() {
    std::thread::spawn(|| {
        get(Lang::Ru);
        get(Lang::En);
    });
}
