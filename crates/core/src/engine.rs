use crate::layout::{self, Lang};
use crate::lexicon::{self, Lexicon};
use crate::userdict::UserWords;
use std::collections::HashSet;

pub const USER_WORD: &str = "user dictionary";
pub const MAIN_WORD: &str = "main language";
pub const BACKUP_WORD: &str = "backup language";
pub const LAYOUT_SWITCH: &str = "layout switched while typing";
pub const TYPO_FIX: &str = "typo fix";
pub const NO_MATCH: &str = "no dictionary match";
pub const DISABLED: &str = "autocorrect disabled";
pub const SKIPPED: &str = "skipped token";

const PREFIX_FROM: usize = 3;

#[derive(Debug, Clone)]
pub struct EngineOptions {
    pub autocorrect: bool,
    pub preferred_lang: Option<Lang>,
    pub skip_urls_emails: bool,
    pub skip_tokens_with_digits: bool,
    pub user_words: UserWords,
    pub fix_typos: bool,
    pub never_correct: HashSet<String>,
    pub never_typo: HashSet<String>,
    pub undone_once: HashSet<String>,
    pub undo_on_backspace: bool,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self {
            autocorrect: true,
            preferred_lang: None,
            skip_urls_emails: true,
            skip_tokens_with_digits: true,
            user_words: UserWords::default(),
            fix_typos: true,
            never_correct: HashSet::new(),
            never_typo: HashSet::new(),
            undone_once: HashSet::new(),
            undo_on_backspace: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Boundary(char),
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub delete: usize,
    pub insert: String,
    pub target: Lang,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Keep(&'static str),
    Convert { text: String, target: Lang, reason: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Learned {
    NeverCorrect(String),
    NeverTypo(String),
    UndoneOnce(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    c: char,
    t: Lang,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Live {
    #[default]
    Wait,
    Switched,
    Dead,
}

#[derive(Debug, Clone)]
struct Fix {
    typed: String,
    typed_boundary: String,
    back: Lang,
    typo: bool,
}

#[derive(Debug, Clone)]
struct Done {
    word: String,
    boundary: String,
    fix: Option<Fix>,
    fresh: bool,
}

struct Verdict {
    text: String,
    lang: Lang,
    reason: &'static str,
}

#[derive(Debug, Default)]
pub struct Engine {
    pub options: EngineOptions,
    keys: Vec<Stroke>,
    shown: Vec<char>,
    live: Live,
    switched: Option<Lang>,
    word_main: Option<Lang>,
    os: Option<Lang>,
    run: String,
    last: Option<Done>,
    learned: Vec<Learned>,
    nudge: Option<Lang>,
}

fn script(c: char) -> Option<Lang> {
    if layout::is_latin_letter(c) {
        Some(Lang::En)
    } else if layout::is_cyrillic_letter(c) {
        Some(Lang::Ru)
    } else {
        match (layout::en_to_ru(c).is_some(), layout::ru_to_en(c).is_some()) {
            (true, false) => Some(Lang::En),
            (false, true) => Some(Lang::Ru),
            _ => None,
        }
    }
}

fn read(s: Stroke, l: Lang) -> char {
    if s.t == l {
        s.c
    } else {
        layout::convert_char(s.c, s.t)
    }
}

fn reading(keys: &[Stroke], l: Lang) -> String {
    keys.iter().map(|&s| read(s, l)).collect()
}

fn is_joiner(c: char) -> bool {
    matches!(c, '-' | '\'' | '’')
}

fn looks_like_url(t: &str) -> bool {
    let l = t.to_lowercase();
    l.contains('@') || l.contains("://") || l.starts_with("www.") || l.contains('\\') || l.contains('/')
}

fn with_case(word: &str, pattern: &str) -> String {
    let letters: Vec<char> = pattern.chars().filter(|c| c.is_alphabetic()).collect();
    let upper = letters.iter().filter(|c| c.is_uppercase()).count();
    if letters.len() > 1 && upper == letters.len() {
        return word.chars().flat_map(char::to_uppercase).collect();
    }
    if letters.first().is_some_and(|c| c.is_uppercase()) {
        let mut cs = word.chars();
        return match cs.next() {
            Some(f) => f.to_uppercase().chain(cs).collect(),
            None => String::new(),
        };
    }
    word.to_string()
}

fn edits(a: &[char], b: &[char], cap: usize) -> usize {
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > cap {
        return cap + 1;
    }
    let mut prev2 = vec![0usize; m + 1];
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for i in 1..=n {
        cur[0] = i;
        let mut best = cur[0];
        for j in 1..=m {
            let sub = prev[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut v = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
            best = best.min(v);
        }
        if best > cap {
            return cap + 1;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

fn hyphen_known(lex: &Lexicon, w: &str) -> bool {
    lex.is_hyphen_word(w) || w.split('-').all(|p| !p.is_empty() && lex.is_word(p))
}

fn known(lex: &Lexicon, w: &str) -> bool {
    if w.contains('-') {
        return hyphen_known(lex, w);
    }
    if let Some((head, _)) = w.split_once(['\'', '’']) {
        return !head.is_empty() && lex.is_word(head);
    }
    lex.is_word(w)
}

fn alive(lex: &Lexicon, users: &UserWords, w: &str) -> bool {
    let found = if w.contains('-') { lex.has_hyphen_prefix(w) } else { lex.has_prefix(w) };
    found || users.has_prefix(w, lex.lang)
}

fn correct_prefix(lex: &Lexicon, w: &[char], hyphen: bool) -> usize {
    let mut p = 0;
    while p < w.len() {
        let head: String = w[..=p].iter().collect();
        let ok = if hyphen { lex.has_hyphen_prefix(&head) } else { lex.has_prefix(&head) };
        if !ok {
            break;
        }
        p += 1;
    }
    p
}

fn fix_typo(lex: &Lexicon, w: &str) -> Option<String> {
    let hyphen = w.contains('-');
    let typed: Vec<char> = w.chars().collect();
    let n = typed.len();
    let p = correct_prefix(lex, &typed, hyphen);
    if p == 0 {
        return None;
    }
    let cap = if n <= 5 { 1 } else { 2 };
    let base: String = typed[..p].iter().collect();
    let tail = &typed[p..];
    let mut best: Option<(usize, u32, String)> = None;
    let mut consider = |cand: &str| {
        if cand == w {
            return;
        }
        let cc: Vec<char> = cand.chars().collect();
        if cc.len().abs_diff(n) > cap {
            return;
        }
        let d = edits(tail, &cc[p..], cap);
        if d > cap {
            return;
        }
        let key = (d, lex.order(cand));
        if best.as_ref().map_or(true, |b| key < (b.0, b.1)) {
            best = Some((key.0, key.1, cand.to_string()));
        }
    };
    if hyphen {
        lex.each_hyphen_with_prefix(&base, |c| consider(c));
    } else {
        lex.each_with_prefix(&base, n.saturating_sub(cap), n + cap, |c| consider(c));
    }
    best.map(|b| b.2)
}

pub fn never_key(token: &str) -> String {
    lexicon::normalize(token.trim().trim_matches(|c: char| !c.is_alphanumeric()))
}

impl Engine {
    pub fn new(options: EngineOptions) -> Self {
        Self { options, ..Default::default() }
    }

    pub fn reset(&mut self) {
        self.clear_word();
        self.last = None;
        self.nudge = None;
        self.run.clear();
    }

    fn clear_word(&mut self) {
        self.keys.clear();
        self.shown.clear();
        self.live = Live::Wait;
        self.switched = None;
        self.word_main = None;
    }

    pub fn take_layout_nudge(&mut self) -> Option<Lang> {
        self.nudge.take()
    }

    pub fn take_learned(&mut self) -> Vec<Learned> {
        std::mem::take(&mut self.learned)
    }

    pub fn last_correction(&self) -> Option<(&str, &str)> {
        let last = self.last.as_ref()?;
        let fix = last.fix.as_ref()?;
        (fix.typed != last.word).then_some((fix.typed.as_str(), last.word.as_str()))
    }

    pub fn current_len(&self) -> usize {
        self.keys.len()
    }

    fn stroke_lang(&self, c: char) -> Lang {
        script(c)
            .or_else(|| self.keys.last().map(|s| s.t))
            .or(self.os)
            .or(self.options.preferred_lang)
            .unwrap_or(Lang::En)
    }

    fn main_for(&self, first: Lang) -> Lang {
        self.options.preferred_lang.or(self.word_main).unwrap_or(first)
    }

    fn is_token_char(&self, s: Stroke, main: Lang) -> bool {
        if s.c.is_whitespace() || s.c.is_control() {
            return false;
        }
        if s.c.is_alphabetic() || s.c.is_ascii_digit() || read(s, main).is_alphabetic() {
            return true;
        }
        if self.switched.is_some_and(|b| read(s, b).is_alphabetic()) {
            return true;
        }
        !self.keys.is_empty() && is_joiner(s.c)
    }

    fn remember(&mut self, word: &str) {
        let key = never_key(word);
        self.options.undone_once.remove(&key);
        if !key.is_empty() && self.options.never_correct.insert(key.clone()) {
            self.learned.push(Learned::NeverCorrect(key));
        }
    }

    fn count_undo(&mut self, word: &str, typo: bool) {
        let key = never_key(word);
        if key.is_empty() {
            return;
        }
        let once = if typo { format!("typo:{key}") } else { key.clone() };
        if !self.options.undone_once.remove(&once) {
            self.options.undone_once.insert(once.clone());
            self.learned.push(Learned::UndoneOnce(once));
            return;
        }
        if typo {
            if self.options.never_typo.insert(key.clone()) {
                self.learned.push(Learned::NeverTypo(key));
            }
        } else {
            self.remember(&key);
        }
    }

    fn restore(&mut self) -> Option<(Replacement, String, bool)> {
        let last = self.last.as_mut()?;
        let fix = last.fix.take()?;
        let rest: String = last.boundary.chars().skip(1).collect();
        let boundary = format!("{}{rest}", fix.typed_boundary);
        let rep = Replacement {
            delete: last.word.chars().count() + last.boundary.chars().count(),
            insert: format!("{}{boundary}", fix.typed),
            target: fix.back,
        };
        last.word = fix.typed.clone();
        last.boundary = boundary;
        last.fresh = false;
        self.os = Some(fix.back);
        Some((rep, fix.typed, fix.typo))
    }

    pub fn undo_last(&mut self, _current_layout: Lang) -> Option<Replacement> {
        if !self.keys.is_empty() {
            return None;
        }
        let (rep, typed, _) = self.restore()?;
        self.remember(&typed);
        Some(rep)
    }

    pub fn manual_convert(&mut self, current_layout: Lang) -> Option<Replacement> {
        if !self.keys.is_empty() {
            let text: String = self.shown.iter().collect();
            let from = layout::detect_script(&text).unwrap_or(current_layout);
            let to = from.other();
            let conv = layout::convert(&text, from);
            let rep = Replacement { delete: self.shown.len(), insert: conv.clone(), target: to };
            self.shown = conv.chars().collect();
            self.switched = Some(to);
            self.live = Live::Switched;
            self.os = Some(to);
            return Some(rep);
        }
        let last = self.last.as_mut()?;
        let from = layout::detect_script(&last.word).unwrap_or(current_layout);
        let to = from.other();
        let conv = layout::convert(&last.word, from);
        let rep = Replacement {
            delete: last.word.chars().count() + last.boundary.chars().count(),
            insert: format!("{conv}{}", last.boundary),
            target: to,
        };
        last.fix = Some(Fix { typed: last.word.clone(), typed_boundary: last.boundary.chars().take(1).collect(), back: from, typo: false });
        last.word = conv;
        last.fresh = false;
        self.os = Some(to);
        Some(rep)
    }

    pub fn feed(&mut self, key: Key, modifiers_held: bool) -> Option<Replacement> {
        if modifiers_held {
            self.reset();
            return None;
        }
        if key != Key::Backspace {
            if let Some(l) = self.last.as_mut() {
                l.fresh = false;
            }
        }
        match key {
            Key::Reset => {
                self.reset();
                None
            }
            Key::Backspace => self.backspace(),
            Key::Boundary(c) => self.finish(c, matches!(c, '\n' | '\t' | '\r')),
            Key::Char(c) => self.char_in(c),
        }
    }

    fn backspace(&mut self) -> Option<Replacement> {
        if !self.keys.is_empty() {
            self.keys.pop();
            self.shown.pop();
            if self.keys.is_empty() {
                self.clear_word();
            } else if self.live == Live::Dead {
                self.live = Live::Wait;
            }
            return None;
        }
        let fresh = self.last.as_ref().is_some_and(|l| {
            l.fresh && l.fix.is_some() && l.boundary.chars().count() == 1 && !l.boundary.contains(['\n', '\t', '\r'])
        });
        if fresh && self.options.undo_on_backspace {
            let (rep, typed, typo) = self.restore()?;
            self.count_undo(&typed, typo);
            return Some(rep);
        }
        self.run.pop();
        let reopen = match self.last.as_mut() {
            Some(l) => {
                l.boundary.pop();
                l.boundary.is_empty()
            }
            None => false,
        };
        if reopen {
            if let Some(l) = self.last.take() {
                for c in l.word.chars() {
                    let t = self.stroke_lang(c);
                    self.keys.push(Stroke { c, t });
                    self.shown.push(c);
                }
                self.word_main = self.keys.first().map(|s| s.t);
                self.live = Live::Dead;
            }
        }
        None
    }

    fn char_in(&mut self, c: char) -> Option<Replacement> {
        let t = self.stroke_lang(c);
        let s = Stroke { c, t };
        let main = self.main_for(t);
        if !self.is_token_char(s, main) {
            return self.finish(c, false);
        }
        if self.keys.is_empty() {
            self.word_main = Some(main);
        }
        if script(c).is_some() && self.switched.is_none() {
            self.os = Some(t);
        }
        self.keys.push(s);
        if let Some(b) = self.switched {
            let rc = read(s, b);
            self.shown.push(rc);
            if rc != c {
                self.os = Some(b);
                return Some(Replacement { delete: 1, insert: rc.to_string(), target: b });
            }
            return None;
        }
        self.shown.push(c);
        self.probe(main)
    }

    fn probe(&mut self, main: Lang) -> Option<Replacement> {
        if self.live != Live::Wait || !self.options.autocorrect {
            return None;
        }
        if self.options.skip_tokens_with_digits && self.keys.iter().any(|s| s.c.is_ascii_digit()) {
            return None;
        }
        let back = main.other();
        let letters = self.keys.iter().filter(|&&s| read(s, main).is_alphabetic() || read(s, back).is_alphabetic()).count();
        if letters < PREFIX_FROM {
            return None;
        }
        let rm = lexicon::normalize(&reading(&self.keys, main));
        if alive(lexicon::get(main), &self.options.user_words, &rm) {
            return None;
        }
        let rb_cased = reading(&self.keys, back);
        let rb = lexicon::normalize(&rb_cased);
        if !alive(lexicon::get(back), &self.options.user_words, &rb) {
            self.live = Live::Dead;
            return None;
        }
        self.live = Live::Switched;
        self.switched = Some(back);
        let shown: String = self.shown.iter().collect();
        if shown == rb_cased {
            return None;
        }
        let rep = Replacement { delete: self.shown.len(), insert: rb_cased.clone(), target: back };
        self.shown = rb_cased.chars().collect();
        self.os = Some(back);
        Some(rep)
    }

    fn verdict(&self, keys: &[Stroke], shown: &str, main: Lang, switched: Option<Lang>) -> Option<Verdict> {
        let o = &self.options;
        if !o.autocorrect {
            return None;
        }
        let tail_len = keys.iter().rev().take_while(|s| s.c == '-').count();
        let core = &keys[..keys.len() - tail_len];
        if core.is_empty() {
            return None;
        }
        if o.skip_tokens_with_digits && core.iter().any(|s| s.c.is_ascii_digit()) {
            return None;
        }
        let typed: String = keys.iter().map(|s| s.c).collect();
        if o.never_correct.contains(&never_key(&typed)) || o.never_correct.contains(&never_key(shown)) {
            return None;
        }
        let tail: String = "-".repeat(tail_len);
        let back = main.other();
        let rm_cased = reading(core, main);
        let rb_cased = reading(core, back);
        let rm = lexicon::normalize(&rm_cased);
        let rb = lexicon::normalize(&rb_cased);
        let pick = |text: &str, lang: Lang, reason: &'static str| Some(Verdict { text: format!("{text}{tail}"), lang, reason });
        let shown_core: String = shown.chars().take(shown.chars().count() - tail_len).collect();
        if let Some(sl) = layout::detect_script(&shown_core) {
            if o.user_words.contains(&shown_core, sl) {
                return pick(&shown_core, sl, USER_WORD);
            }
        }
        if o.user_words.contains(&rm, main) {
            return pick(&rm_cased, main, USER_WORD);
        }
        if o.user_words.contains(&rb, back) {
            return pick(&rb_cased, back, USER_WORD);
        }
        let lm = lexicon::get(main);
        let lb = lexicon::get(back);
        let letters = rm.chars().filter(|c| c.is_alphabetic()).count();
        let hyphen = rm.contains('-');
        if !hyphen && letters <= lexicon::SHORT_MAX {
            if lm.is_short(&rm) {
                return pick(&rm_cased, main, MAIN_WORD);
            }
            if lb.is_short(&rb) {
                return pick(&rb_cased, back, BACKUP_WORD);
            }
        } else {
            if known(lm, &rm) {
                return pick(&rm_cased, main, MAIN_WORD);
            }
            if known(lb, &rb) {
                return pick(&rb_cased, back, BACKUP_WORD);
            }
            if o.fix_typos && !o.never_typo.contains(&never_key(&typed)) {
                let lang = switched.unwrap_or_else(|| {
                    let pm = correct_prefix(lm, &rm.chars().collect::<Vec<_>>(), hyphen);
                    let pb = correct_prefix(lb, &rb.chars().collect::<Vec<_>>(), hyphen);
                    if pb > pm { back } else { main }
                });
                let (w, cased) = if lang == main { (&rm, &rm_cased) } else { (&rb, &rb_cased) };
                if let Some(fixed) = fix_typo(lexicon::get(lang), w) {
                    return pick(&with_case(&fixed, cased), lang, TYPO_FIX);
                }
            }
        }
        if switched == Some(back) {
            return pick(&rb_cased, back, LAYOUT_SWITCH);
        }
        None
    }

    fn finish(&mut self, b: char, swallowed: bool) -> Option<Replacement> {
        let tb = self.stroke_lang(b);
        let bs = Stroke { c: b, t: tb };
        let plain = b.is_whitespace() || b.is_control();
        let shown: String = self.shown.iter().collect();
        let raw: String = format!("{}{shown}{b}", self.run);
        if self.options.skip_urls_emails && looks_like_url(&raw) {
            self.close(shown.clone(), b.to_string(), None, b);
            return None;
        }
        if self.keys.is_empty() {
            let main = self.options.preferred_lang.unwrap_or(tb);
            let out = if plain { b } else { read(bs, main) };
            if let Some(l) = self.last.as_mut() {
                l.boundary.push(out);
            }
            self.track_run(&out.to_string(), b);
            if out != b {
                self.os = Some(main);
                return Some(Replacement { delete: usize::from(!swallowed), insert: out.to_string(), target: main });
            }
            return None;
        }
        let first = self.keys[0].t;
        let main = self.main_for(first);
        let keys = std::mem::take(&mut self.keys);
        let v = self.verdict(&keys, &shown, main, self.switched);
        let lang = v.as_ref().map(|v| v.lang).unwrap_or_else(|| layout::detect_script(&shown).unwrap_or(main));
        let text = v.as_ref().map(|v| v.text.clone()).unwrap_or_else(|| shown.clone());
        let reason = v.as_ref().map(|v| v.reason);
        let punct_lang = self.options.preferred_lang.unwrap_or(lang);
        let out = if plain { b } else { read(bs, punct_lang) };
        let typed: String = keys.iter().map(|s| s.c).collect();
        let back = layout::detect_script(&typed).unwrap_or(first);
        let fix = (text != typed).then(|| Fix { typed: typed.clone(), typed_boundary: b.to_string(), back, typo: reason == Some(TYPO_FIX) });
        let target = self.options.preferred_lang.unwrap_or(lang);
        let rep = if text != shown || out != b {
            self.os = Some(target);
            Some(Replacement { delete: self.shown.len() + usize::from(!swallowed), insert: format!("{text}{out}"), target })
        } else {
            if self.os.is_some_and(|l| l != target) {
                self.nudge = Some(target);
                self.os = Some(target);
            }
            None
        };
        self.close(text, out.to_string(), fix, b);
        rep
    }

    fn track_run(&mut self, piece: &str, b: char) {
        if b.is_whitespace() {
            self.run.clear();
        } else {
            self.run.push_str(piece);
        }
    }

    fn close(&mut self, word: String, boundary: String, fix: Option<Fix>, b: char) {
        self.track_run(&format!("{word}{boundary}"), b);
        self.last = Some(Done { word, boundary, fix, fresh: true });
        self.clear_word();
    }

    pub fn decide(&self, token: &str) -> Decision {
        if !self.options.autocorrect {
            return Decision::Keep(DISABLED);
        }
        if token.is_empty() || (self.options.skip_urls_emails && looks_like_url(token)) {
            return Decision::Keep(SKIPPED);
        }
        let fallback = layout::detect_script(token).or(self.options.preferred_lang).unwrap_or(Lang::En);
        let keys: Vec<Stroke> = token.chars().map(|c| Stroke { c, t: script(c).unwrap_or(fallback) }).collect();
        let main = self.options.preferred_lang.unwrap_or(keys[0].t);
        let back = main.other();
        let mut switched = None;
        for k in 1..=keys.len() {
            let part = &keys[..k];
            let letters = part.iter().filter(|&&s| read(s, main).is_alphabetic() || read(s, back).is_alphabetic()).count();
            if letters < PREFIX_FROM {
                continue;
            }
            let rm = lexicon::normalize(&reading(part, main));
            if alive(lexicon::get(main), &self.options.user_words, &rm) {
                continue;
            }
            let rb = lexicon::normalize(&reading(part, back));
            if alive(lexicon::get(back), &self.options.user_words, &rb) {
                switched = Some(back);
            }
            break;
        }
        match self.verdict(&keys, token, main, switched) {
            Some(v) if v.text != token => Decision::Convert { text: v.text, target: v.lang, reason: v.reason },
            Some(v) => Decision::Keep(v.reason),
            None => Decision::Keep(NO_MATCH),
        }
    }
}
