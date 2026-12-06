use crate::layout::{self, Lang};
use crate::lexicon::{self, normalize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Applied,
    Layout,
    Word,
    Typo,
    Original,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub kind: Kind,
    pub score: u32,
}

fn is_word(w: &str) -> Option<Lang> {
    let n = normalize(w);
    if n.chars().count() < 2 {
        return None;
    }
    let l = layout::detect_script(&n)?;
    lexicon::get(l).is_word(&n).then_some(l)
}

fn shape(like: &str, w: &str) -> String {
    let mut it = like.chars().filter(|c| c.is_alphabetic());
    let first_up = it.next().is_some_and(|c| c.is_uppercase());
    let all_up = first_up && like.chars().filter(|c| c.is_alphabetic()).count() > 1 && like.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    if all_up {
        return w.to_uppercase();
    }
    if first_up {
        let mut c = w.chars();
        return match c.next() {
            Some(f) => f.to_uppercase().chain(c).collect(),
            None => String::new(),
        };
    }
    w.to_string()
}

fn alphabet(l: Lang) -> Vec<char> {
    match l {
        Lang::Ru => ('а'..='я').collect(),
        Lang::En => ('a'..='z').collect(),
    }
}

fn edits(w: &str) -> Vec<(u32, String)> {
    let n = normalize(w);
    let Some(l) = layout::detect_script(&n) else { return Vec::new() };
    let lex = lexicon::get(l);
    let cs: Vec<char> = n.chars().collect();
    let abc = alphabet(l);
    let mut out: Vec<(u32, String)> = Vec::new();
    let mut push = |cost: u32, v: Vec<char>| {
        let s: String = v.into_iter().collect();
        if s != n && s.chars().count() >= 2 && lex.is_word(&s) && !out.iter().any(|(_, x)| *x == s) {
            out.push((cost, s));
        }
    };
    for c in &abc {
        let mut v = cs.clone();
        v.push(*c);
        push(1, v);
    }
    if cs.len() > 3 {
        push(2, cs[..cs.len() - 1].to_vec());
    }
    for i in 0..cs.len().saturating_sub(1) {
        let mut v = cs.clone();
        v.swap(i, i + 1);
        push(3, v);
    }
    for i in 0..cs.len() {
        for c in &abc {
            if *c == cs[i] {
                continue;
            }
            let mut v = cs.clone();
            v[i] = *c;
            push(4, v);
        }
    }
    for i in 0..cs.len() {
        for c in &abc {
            let mut v = cs.clone();
            v.insert(i, *c);
            push(5, v);
        }
    }
    for i in 0..cs.len().saturating_sub(1) {
        let mut v = cs.clone();
        v.remove(i);
        push(6, v);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    out
}

pub fn rank(typed: &str, applied: Option<&str>) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let add = |out: &mut Vec<Candidate>, text: String, kind: Kind, score: u32| {
        if text.is_empty() {
            return;
        }
        let key = normalize(&text);
        if let Some(c) = out.iter_mut().find(|c| normalize(&c.text) == key) {
            if score < c.score {
                c.score = score;
                c.kind = kind;
            }
            return;
        }
        out.push(Candidate { text, kind, score });
    };
    let from = layout::detect_script(typed);
    let conv = from.map(|f| layout::convert(typed, f)).unwrap_or_default();
    if let Some(a) = applied.filter(|a| *a != typed) {
        add(&mut out, a.to_string(), Kind::Applied, 0);
    }
    if is_word(&conv).is_some() {
        add(&mut out, conv.clone(), Kind::Layout, 10);
    }
    if is_word(typed).is_some() {
        add(&mut out, typed.to_string(), Kind::Word, 12);
    }
    for src in [typed, conv.as_str()] {
        let n = normalize(src);
        if n.chars().count() < 3 {
            continue;
        }
        if let Some(l) = layout::detect_script(&n) {
            if let Some((d, w)) = lexicon::get(l).nearest(&n, 2) {
                add(&mut out, shape(src, &w), Kind::Typo, 20 + d.min(50));
            }
        }
    }
    let head = out.iter().min_by_key(|c| c.score).map(|c| c.text.clone());
    if let Some(h) = head {
        for (i, (cost, w)) in edits(&h).into_iter().take(3).enumerate() {
            add(&mut out, shape(&h, &w), Kind::Typo, 30 + cost * 2 + i as u32);
        }
    }
    out.retain(|c| normalize(&c.text) != normalize(typed));
    out.sort_by(|a, b| a.score.cmp(&b.score).then(a.text.cmp(&b.text)));
    out.truncate(4);
    out.push(Candidate { text: typed.to_string(), kind: Kind::Original, score: u32::MAX });
    out
}

pub fn pick(cands: &[Candidate], n: usize) -> Vec<Candidate> {
    let orig = cands.iter().find(|c| c.kind == Kind::Original).cloned();
    let mut v: Vec<Candidate> = cands.iter().filter(|c| c.kind != Kind::Original).take(n.saturating_sub(1)).cloned().collect();
    v.extend(orig);
    v
}

pub fn doubtful(typed: &str, applied: Option<&str>) -> bool {
    if typed.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return false;
    }
    let from = layout::detect_script(typed);
    let conv = from.map(|f| layout::convert(typed, f)).unwrap_or_default();
    let typed_word = is_word(typed).is_some();
    let conv_word = is_word(&conv).is_some();
    match applied {
        Some(a) if a != typed => {
            let a_word = is_word(a).is_some();
            typed_word || !a_word || (a != conv && conv_word)
        }
        _ => conv_word && typed_word,
    }
}
