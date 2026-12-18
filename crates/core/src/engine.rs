use crate::config::Boldness;
use crate::layout::{self, Lang};
use crate::lexicon::{self, Lexicon};
use crate::morph;
use crate::userdict::UserWords;
use std::collections::HashSet;

pub const USER_WORD: &str = "user dictionary";
pub const MAIN_WORD: &str = "main language";
pub const BACKUP_WORD: &str = "backup language";
pub const LAYOUT_SWITCH: &str = "layout switched while typing";
pub const TYPO_FIX: &str = "typo fix";
const SHORT_TYPO: &str = "short typo fix";
pub const NO_MATCH: &str = "no dictionary match";
pub const DISABLED: &str = "autocorrect disabled";
pub const SKIPPED: &str = "skipped token";

const PREFIX_FROM: usize = 3;
const SHORT_RANK_RATIO: usize = 5;
const SHORT_RANK_UNKNOWN: usize = 20_000;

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
    pub boldness: Boldness,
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
            boldness: Boldness::Typical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Boundary(char),
    Reset,
    Poison,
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
    protected: bool,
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
    tainted: bool,
    stale: bool,
    prior: Vec<Done>,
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

fn capable(s: Stroke) -> bool {
    !s.c.is_alphabetic() && !s.c.is_ascii_digit() && (read(s, Lang::En).is_alphabetic() || read(s, Lang::Ru).is_alphabetic())
}

fn edges(keys: &[Stroke]) -> (usize, usize) {
    let lead = keys.iter().take_while(|&&s| capable(s)).count();
    if lead == keys.len() {
        return (lead, 0);
    }
    let trail = keys.iter().rev().take_while(|&&s| capable(s)).count();
    (lead, trail)
}

fn mixed(keys: &[Stroke]) -> bool {
    keys.iter().any(|s| layout::is_latin_letter(s.c)) && keys.iter().any(|s| layout::is_cyrillic_letter(s.c))
}

fn typed_script(keys: &[Stroke]) -> Option<Lang> {
    if keys.iter().any(|s| layout::is_latin_letter(s.c)) {
        Some(Lang::En)
    } else if keys.iter().any(|s| layout::is_cyrillic_letter(s.c)) {
        Some(Lang::Ru)
    } else {
        None
    }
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

fn fix_typo(lex: &Lexicon, users: &UserWords, w: &str, boldness: Boldness) -> Option<(u32, String)> {
    let n = w.chars().filter(|c| c.is_alphabetic()).count();
    let cap = match boldness {
        Boldness::Cautious => {
            if n < 5 {
                return None;
            }
            1
        }
        Boldness::Typical => {
            if n <= 5 { 1 } else { 2 }
        }
        Boldness::Bold => {
            if n < 5 { 1 } else { 2 }
        }
    };
    let limit = (cap + 1) * morph::UNIT;
    let hyphen = w.contains('-');
    let mut best = if hyphen { lex.nearest_hyphen(w, cap) } else { lex.nearest(w, cap) };
    if let Some(k) = morph::key(w) {
        for u in users.words(lex.lang) {
            if u == w {
                continue;
            }
            let Some(uk) = morph::key(u) else { continue };
            let d = morph::dist(&k, &uk, limit);
            if d < limit && best.as_ref().map_or(true, |b| d <= b.0) {
                best = Some((d, u.to_string()));
            }
        }
    }
    best
}

fn key_pos(c: char) -> Option<(usize, usize)> {
    const ROWS: [&str; 4] = ["1234567890-=", "qwertyuiop[]", "asdfghjkl;'", "zxcvbnm,./"];
    let us = layout::ru_to_en(c).unwrap_or(c).to_ascii_lowercase();
    ROWS.iter().enumerate().find_map(|(r, row)| row.chars().position(|x| x == us).map(|i| (r, i)))
}

fn neighbours(a: char, b: char) -> bool {
    match (key_pos(a), key_pos(b)) {
        (Some((ra, ca)), Some((rb, cb))) => ra == rb && ca.abs_diff(cb) == 1,
        _ => false,
    }
}

fn short_typo(lex: &Lexicon, w: &str) -> Option<String> {
    let cs: Vec<char> = w.chars().collect();
    if cs.len() != 3 || !cs.iter().all(|c| c.is_alphabetic()) {
        return None;
    }
    let abc: Vec<char> = match lex.lang {
        Lang::Ru => ('а'..='я').collect(),
        Lang::En => ('a'..='z').collect(),
    };
    let mut hits = Vec::new();
    for i in 0..3 {
        for &c in &abc {
            if c == cs[i] || !neighbours(c, cs[i]) {
                continue;
            }
            let mut v = cs.clone();
            v[i] = c;
            let cand: String = v.into_iter().collect();
            if lex.is_short(&cand) && !hits.contains(&cand) {
                hits.push(cand);
            }
        }
    }
    (hits.len() == 1).then(|| hits.remove(0))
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
        self.prior.clear();
        self.nudge = None;
        self.run.clear();
    }

    pub fn poison(&mut self) {
        self.live = Live::Dead;
        self.switched = None;
        self.tainted = true;
    }

    fn clear_word(&mut self) {
        self.keys.clear();
        self.shown.clear();
        self.live = Live::Wait;
        self.switched = None;
        self.word_main = None;
        self.tainted = false;
        self.stale = false;
    }

    pub fn note_layout(&mut self, l: Lang) {
        if self.keys.is_empty() {
            self.os = Some(l);
        }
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

    pub fn last_word(&self) -> Option<(String, String)> {
        if !self.keys.is_empty() || self.stale {
            return None;
        }
        let last = self.last.as_ref()?;
        let typed = last.fix.as_ref().map(|f| f.typed.clone()).unwrap_or_else(|| last.word.clone());
        Some((typed, last.word.clone()))
    }

    pub fn replace_last(&mut self, text: &str) -> Option<Replacement> {
        if !self.keys.is_empty() || self.stale || text.is_empty() {
            return None;
        }
        let last = self.last.as_mut()?;
        if last.word == text {
            return None;
        }
        let target = layout::detect_script(text).unwrap_or(Lang::En);
        let rep = Replacement {
            delete: last.word.chars().count() + last.boundary.chars().count(),
            insert: format!("{text}{}", last.boundary),
            target,
        };
        let typed = last.fix.as_ref().map(|f| f.typed.clone()).unwrap_or_else(|| last.word.clone());
        if typed == text {
            last.fix = None;
        } else if last.fix.is_none() {
            let back = layout::detect_script(&typed).unwrap_or(target);
            last.fix = Some(Fix { typed: typed.clone(), typed_boundary: last.boundary.chars().take(1).collect(), back, typo: false });
        }
        last.word = text.to_string();
        last.fresh = false;
        self.os = Some(target);
        Some(rep)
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
        if s.c.is_alphabetic() || s.c.is_ascii_digit() || read(s, main).is_alphabetic() || capable(s) {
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
        self.options.undone_once.remove(&key);
        self.options.undone_once.remove(&format!("typo:{key}"));
        if typo {
            if self.options.never_typo.insert(key.clone()) {
                self.learned.push(Learned::NeverTypo(key));
            }
        } else {
            self.remember(&key);
        }
    }

    fn restore(&mut self) -> Option<(Replacement, Vec<(String, bool)>)> {
        let last = self.last.as_ref()?;
        let back = last.fix.as_ref().or_else(|| self.prior.iter().rev().find_map(|d| d.fix.as_ref())).map(|f| f.back)?;
        let mut delete = 0;
        let mut insert = String::new();
        let mut undone = Vec::new();
        let n = self.prior.len();
        for i in 0..=n {
            let d = if i < n { &mut self.prior[i] } else { self.last.as_mut()? };
            delete += d.word.chars().count() + d.boundary.chars().count();
            match d.fix.take() {
                Some(fix) => {
                    let rest: String = d.boundary.chars().skip(1).collect();
                    let boundary = format!("{}{rest}", fix.typed_boundary);
                    insert.push_str(&fix.typed);
                    insert.push_str(&boundary);
                    d.word = fix.typed.clone();
                    d.boundary = boundary;
                    undone.push((fix.typed, fix.typo));
                }
                None => {
                    insert.push_str(&d.word);
                    insert.push_str(&d.boundary);
                }
            }
            d.fresh = false;
            d.protected = true;
        }
        self.os = Some(back);
        Some((Replacement { delete, insert, target: back }, undone))
    }

    pub fn undo_last(&mut self, _current_layout: Lang) -> Option<Replacement> {
        if !self.keys.is_empty() {
            return None;
        }
        let (rep, undone) = self.restore()?;
        for (typed, typo) in undone {
            if typo {
                self.count_undo(&typed, true);
            }
            self.remember(&typed);
        }
        Some(rep)
    }

    pub fn manual_convert(&mut self, current_layout: Lang) -> Option<Replacement> {
        if self.stale {
            return None;
        }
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

    fn reopen_live(&mut self) {
        let main = self.main_for(self.word_main.unwrap_or(Lang::En));
        let users = &self.options.user_words;
        let open = [main, main.other()].into_iter().any(|l| alive(lexicon::get(l), users, &lexicon::normalize(&reading(&self.keys, l))));
        self.live = if open { Live::Wait } else { Live::Dead };
    }

    fn push_text(&mut self, text: &str) {
        for c in text.chars() {
            let t = self.stroke_lang(c);
            self.keys.push(Stroke { c, t });
            self.shown.push(c);
        }
        self.word_main = self.keys.first().map(|s| s.t);
    }

    pub fn is_stale(&self) -> bool {
        self.stale
    }

    pub fn go_stale(&mut self) {
        if self.keys.is_empty() {
            if let Some(l) = self.last.take() {
                let boundary_kept = l.boundary.is_empty();
                let text = l.fix.as_ref().map(|f| f.typed.clone()).unwrap_or_else(|| l.word.clone());
                if boundary_kept || l.boundary.chars().all(|c| !c.is_whitespace() && !c.is_control()) {
                    self.push_text(&text);
                }
            }
            self.prior.clear();
            self.run.clear();
        }
        self.nudge = None;
        if self.keys.is_empty() {
            return;
        }
        self.stale = true;
        self.tainted = true;
        self.live = Live::Dead;
        self.switched = None;
    }

    pub fn seed(&mut self, left: &str, right: Option<char>) {
        self.reset();
        let tail: Vec<char> = left.chars().rev().take_while(|&c| c.is_alphabetic() || c.is_ascii_digit() || is_joiner(c)).collect();
        let word: String = tail.into_iter().rev().skip_while(|&c| is_joiner(c)).collect();
        if word.is_empty() {
            return;
        }
        self.push_text(&word);
        if right.is_some_and(|c| c.is_alphanumeric()) {
            self.tainted = true;
            self.live = Live::Dead;
            return;
        }
        self.reopen_live();
    }

    pub fn feed(&mut self, key: Key, modifiers_held: bool) -> Option<Replacement> {
        if modifiers_held {
            if let Key::Char(c) = key {
                if matches!(c.to_lowercase().next(), Some('z' | 'y' | 'я' | 'н')) {
                    self.go_stale();
                    return None;
                }
            }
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
            Key::Poison => {
                self.poison();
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
            } else {
                self.live = Live::Dead;
                self.switched = None;
                self.tainted = true;
            }
            return None;
        }
        let fresh = self.last.as_ref().is_some_and(|l| {
            l.fresh && l.fix.is_some() && l.boundary.chars().count() == 1 && !l.boundary.contains(['\n', '\t', '\r'])
        });
        if fresh && self.options.undo_on_backspace {
            let (rep, undone) = self.restore()?;
            for (typed, typo) in undone {
                self.count_undo(&typed, typo);
            }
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
                if l.protected {
                    self.tainted = true;
                    self.live = Live::Dead;
                    self.switched = None;
                } else {
                    self.tainted = false;
                    self.reopen_live();
                }
                self.last = self.prior.pop();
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
        if self.tainted {
            self.live = Live::Dead;
            self.switched = None;
            self.keys.push(s);
            self.shown.push(c);
            return None;
        }
        if self.keys.is_empty() {
            self.word_main = Some(main);
        }
        if script(c).is_some() && self.switched.is_none() {
            self.os = Some(t);
        }
        self.keys.push(s);
        if let Some(b) = self.switched {
            let rc = if capable(s) { c } else { read(s, b) };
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
        if !self.options.never_correct.is_empty() {
            let typed_prefix = never_key(&self.keys.iter().map(|s| s.c).collect::<String>());
            if !typed_prefix.is_empty() && self.options.never_correct.iter().any(|w| w.starts_with(&typed_prefix)) {
                return None;
            }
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
        let (lead, trail) = edges(&self.keys);
        if lead + trail > 0 && lead < self.keys.len() {
            let core = &self.keys[lead..self.keys.len() - trail];
            let rc = lexicon::normalize(&reading(core, main));
            if alive(lexicon::get(main), &self.options.user_words, &rc) {
                return None;
            }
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
        let dash_len = keys.iter().rev().take_while(|s| s.c == '-').count();
        let punct_len = keys[..keys.len() - dash_len]
            .iter()
            .rev()
            .take_while(|s| matches!(s.c, '.' | ',' | ';' | ':' | '!' | '?'))
            .count();
        let mut tail_len = dash_len;
        if punct_len > 0 && keys.len() > dash_len + punct_len {
            let stem = &keys[..keys.len() - dash_len - punct_len];
            let stem_main = lexicon::normalize(&reading(stem, main));
            let stem_back = lexicon::normalize(&reading(stem, main.other()));
            if known(lexicon::get(main), &stem_main) || known(lexicon::get(main.other()), &stem_back) {
                tail_len = dash_len + punct_len;
            }
        }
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
        let tail: String = keys[keys.len() - tail_len..].iter().map(|s| s.c).collect();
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
        let letters = rm.chars().filter(|c| c.is_alphabetic()).count().max(rb.chars().filter(|c| c.is_alphabetic()).count());
        let hyphen = rm.contains('-');
        if !hyphen && letters <= lexicon::SHORT_MAX {
            if let Some(ts) = typed_script(core) {
                let os = ts.other();
                let tl = lexicon::get(ts);
                let ol = lexicon::get(os);
                let typed_read = lexicon::normalize(&reading(core, ts));
                let other_read = lexicon::normalize(&reading(core, os));
                let reason = |l: Lang| if l == main { MAIN_WORD } else { BACKUP_WORD };
                let prev_lang = self.last.as_ref().and_then(|d| layout::detect_script(&d.word));
                if tl.is_common_short(&typed_read)
                    || tl.is_kept_short(&typed_read)
                    || (prev_lang == Some(ts) && tl.is_context_short(&typed_read))
                {
                    return pick(&reading(core, ts), ts, reason(ts));
                }
                if ol.is_short(&other_read) {
                    let or = ol.short_rank(&other_read).unwrap_or(SHORT_RANK_UNKNOWN);
                    let tr = tl.short_rank(&typed_read).unwrap_or(usize::MAX);
                    let allow = match o.boldness {
                        Boldness::Cautious => tr == usize::MAX && or <= lexicon::COMMON_SHORT_RANK,
                        Boldness::Typical => or <= lexicon::COMMON_SHORT_RANK || or.saturating_mul(SHORT_RANK_RATIO) < tr,
                        Boldness::Bold => or <= lexicon::COMMON_SHORT_RANK.saturating_mul(3) || or.saturating_mul(2) < tr || tr == usize::MAX,
                    };
                    if allow {
                        return pick(&reading(core, os), os, reason(os));
                    }
                }
                if tl.is_short(&typed_read) {
                    return pick(&reading(core, ts), ts, reason(ts));
                }
            }
            if lm.is_short(&rm) {
                return pick(&rm_cased, main, MAIN_WORD);
            }
            if lb.is_short(&rb) {
                return pick(&rb_cased, back, BACKUP_WORD);
            }
            if o.fix_typos && o.boldness != Boldness::Cautious && letters == 3 && !mixed(core) && !o.never_typo.contains(&never_key(&typed)) {
                let langs: Vec<Lang> = match switched {
                    Some(l) => vec![l],
                    None => vec![main, back],
                };
                for l in langs {
                    let (w, cased) = if l == main { (&rm, &rm_cased) } else { (&rb, &rb_cased) };
                    if lexicon::get(l).is_word(w) {
                        continue;
                    }
                    if let Some(f) = short_typo(lexicon::get(l), w) {
                        return pick(&with_case(&f, cased), l, SHORT_TYPO);
                    }
                }
            }
        } else {
            if typed_script(core) == Some(back) && letters >= 3 && known(lb, &rb) {
                return pick(&rb_cased, back, BACKUP_WORD);
            }
            if known(lm, &rm) {
                return pick(&rm_cased, main, MAIN_WORD);
            }
            if known(lb, &rb) {
                return pick(&rb_cased, back, BACKUP_WORD);
            }
            let is_alive = alive(lm, &o.user_words, &rm);
            let allow_typo = !is_alive || o.boldness == Boldness::Bold;
            if o.fix_typos && !mixed(core) && !o.never_typo.contains(&never_key(&typed)) && allow_typo && !known(lm, &rm) && !known(lb, &rb) {
                let script = typed_script(core);
                let langs: Vec<Lang> = match switched {
                    Some(l) => vec![l],
                    None => vec![main, back],
                };
                let langs: Vec<Lang> = langs.into_iter().filter(|&l| Some(l) == script || letters >= 4).collect();
                let mut found: Option<(u32, String, Lang)> = None;
                for l in langs {
                    let w = if l == main { &rm } else { &rb };
                    if let Some((d, f)) = fix_typo(lexicon::get(l), &o.user_words, w, o.boldness) {
                        if is_alive && d > morph::UNIT {
                            continue;
                        }
                        if found.as_ref().map_or(true, |b| d < b.0) {
                            found = Some((d, f, l));
                        }
                    }
                }
                if let Some((_, fixed, lang)) = found {
                    let cased = if lang == main { &rm_cased } else { &rb_cased };
                    return pick(&with_case(&fixed, cased), lang, TYPO_FIX);
                }
            }
        }
        if switched == Some(back) {
            return pick(&rb_cased, back, LAYOUT_SWITCH);
        }
        None
    }

    fn judge(&self, keys: &[Stroke], shown: &str, main: Lang) -> Option<Verdict> {
        let (lead, trail) = edges(keys);
        if lead + trail == 0 {
            return self.verdict(keys, shown, main, self.switched);
        }
        if lead == keys.len() {
            return None;
        }
        let full = self.verdict(keys, shown, main, self.switched);
        if full.as_ref().is_some_and(|v| matches!(v.reason, USER_WORD | MAIN_WORD | BACKUP_WORD)) {
            return full;
        }
        if full.as_ref().is_some_and(|v| v.reason == SHORT_TYPO) && keys.len() - lead - trail < 3 {
            return full;
        }
        let chars: Vec<char> = shown.chars().collect();
        let cuts = [(0, trail), (lead, 0), (lead, trail)];
        let mut fallback = None;
        for (i, &(l, t)) in cuts.iter().enumerate() {
            if (l, t) == (0, 0) || (i < 2 && (l, t) == (lead, trail)) {
                continue;
            }
            let end = keys.len() - t;
            if l >= end {
                continue;
            }
            let core = &keys[l..end];
            let core_shown: String = if chars.len() == keys.len() { chars[l..end].iter().collect() } else { reading(core, main) };
            let Some(v) = self.verdict(core, &core_shown, main, self.switched) else { continue };
            let head: String = keys[..l].iter().map(|s| s.c).collect();
            let tail: String = keys[end..].iter().map(|s| s.c).collect();
            let v = Verdict { text: format!("{head}{}{tail}", v.text), lang: v.lang, reason: v.reason };
            if matches!(v.reason, USER_WORD | MAIN_WORD | BACKUP_WORD) {
                return Some(v);
            }
            if (l, t) == (lead, trail) {
                fallback = Some(v);
            }
        }
        fallback.or(full.filter(|v| v.reason == LAYOUT_SWITCH || v.reason == SHORT_TYPO))
    }

    fn finish(&mut self, b: char, swallowed: bool) -> Option<Replacement> {
        if self.tainted {
            let shown: String = self.shown.iter().collect();
            self.tainted = false;
            self.close(shown, b.to_string(), None, b);
            return None;
        }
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
            let joined = self.last.as_ref().filter(|l| !l.boundary.chars().any(|c| c.is_whitespace() || c.is_control())).and_then(|l| layout::detect_script(&l.word));
            let main = joined.or(self.options.preferred_lang).unwrap_or(tb);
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
        let v = self.judge(&keys, &shown, main);
        let lang = v.as_ref().map(|v| v.lang).unwrap_or_else(|| layout::detect_script(&shown).unwrap_or(main));
        let text = v.as_ref().map(|v| v.text.clone()).unwrap_or_else(|| shown.clone());
        let reason = v.as_ref().map(|v| v.reason);
        let punct_lang = lang;
        let out = if plain { b } else { read(bs, punct_lang) };
        let typed: String = keys.iter().map(|s| s.c).collect();
        let back = layout::detect_script(&typed).unwrap_or(first);
        let fix = (text != typed).then(|| Fix { typed: typed.clone(), typed_boundary: b.to_string(), back, typo: reason == Some(TYPO_FIX) || reason == Some(SHORT_TYPO) });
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
        if let Some(prev) = self.last.take() {
            if prev.boundary.chars().any(|c| c.is_whitespace() || c.is_control()) {
                self.prior.clear();
            } else {
                self.prior.push(prev);
            }
        }
        self.last = Some(Done { word, boundary, fix, fresh: true, protected: false });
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
