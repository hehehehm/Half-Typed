use crate::layout::{self, Lang};
use std::sync::OnceLock;

static EN_CHARS: &[u8] = include_bytes!("../data/en_chars.bin");
static RU_CHARS: &[u8] = include_bytes!("../data/ru_chars.bin");

const EN_ALPHA: &str = "abcdefghijklmnopqrstuvwxyz'";
const RU_ALPHA: &str = "абвгдежзийклмнопрстуфхцчшщъыьэюя";
const BUCKETS: usize = 7;
const STEPS_PER_BIT: f32 = 8.0;

pub struct CharModel {
    order: usize,
    size: usize,
    alpha: Vec<char>,
    calib: [(f32, f32); BUCKETS],
    table: &'static [u8],
}

impl CharModel {
    fn parse(bytes: &'static [u8], alpha: &str) -> Option<Self> {
        if bytes.len() < 6 || &bytes[..4] != b"LKCM" {
            return None;
        }
        let order = bytes[4] as usize;
        let size = bytes[5] as usize;
        let alpha: Vec<char> = alpha.chars().collect();
        if size != alpha.len() + 2 || order == 0 {
            return None;
        }
        let head = 6 + BUCKETS * 8;
        let table = bytes.get(head..)?;
        if table.len() != size.pow(order as u32) {
            return None;
        }
        let mut calib = [(0.0, 0.0); BUCKETS];
        for (i, c) in calib.iter_mut().enumerate() {
            let at = 6 + i * 8;
            let f = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
            *c = (f(at), f(at + 4));
        }
        Some(Self { order, size, alpha, calib, table })
    }

    fn boundary(&self) -> usize {
        self.size - 2
    }

    fn other(&self) -> usize {
        self.size - 1
    }

    pub fn is_letter(&self, c: char) -> bool {
        self.alpha.contains(&norm(c))
    }

    fn symbol(&self, c: char) -> usize {
        let c = norm(c);
        self.alpha.iter().position(|&a| a == c).unwrap_or(self.other())
    }

    pub fn log2_prob(&self, word: &[char]) -> f32 {
        let b = self.boundary();
        let mut seq: Vec<usize> = vec![b; self.order - 1];
        seq.extend(word.iter().map(|&c| self.symbol(c)));
        seq.push(b);
        let mut steps: u32 = 0;
        for w in seq.windows(self.order) {
            let mut i = 0usize;
            for &s in w {
                i = i * self.size + s;
            }
            steps += self.table[i] as u32;
        }
        -(steps as f32) / STEPS_PER_BIT
    }
}

fn norm(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    if l == 'ё' { 'е' } else { l }
}

pub fn model(lang: Lang) -> Option<&'static CharModel> {
    static EN: OnceLock<Option<CharModel>> = OnceLock::new();
    static RU: OnceLock<Option<CharModel>> = OnceLock::new();
    match lang {
        Lang::En => EN.get_or_init(|| CharModel::parse(EN_CHARS, EN_ALPHA)).as_ref(),
        Lang::Ru => RU.get_or_init(|| CharModel::parse(RU_CHARS, RU_ALPHA)).as_ref(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Evidence {
    pub letters: usize,
    pub llr_bits: f32,
    pub logit: f32,
}

impl Evidence {
    pub fn p(&self, prior: f32) -> f32 {
        let prior = prior.clamp(1e-4, 1.0 - 1e-4);
        sigmoid(self.logit + (prior / (1.0 - prior)).ln())
    }
}

pub fn sigmoid(z: f32) -> f32 {
    1.0 / (1.0 + (-z).exp())
}

pub const LEAD_SIGN_BITS: f32 = 6.6;
pub const TRAIL_SIGN_BITS: f32 = 3.3;

struct Reading {
    core: Vec<char>,
    sign_bits: f32,
}

fn reading(chars: &[char], other: &[char], m: &CharModel, mo: &CharModel) -> Reading {
    let Some(start) = chars.iter().position(|&c| m.is_letter(c)) else {
        return Reading { core: Vec::new(), sign_bits: 0.0 };
    };
    let end = chars.iter().rposition(|&c| m.is_letter(c)).map_or(start, |e| e + 1);
    let letter_there = |i: usize| other.get(i).is_some_and(|&c| mo.is_letter(c));
    let lead = (0..start).filter(|&i| letter_there(i)).count() as f32;
    let trail = (end..chars.len()).filter(|&i| letter_there(i)).count() as f32;
    Reading { core: chars[start..end].to_vec(), sign_bits: lead * LEAD_SIGN_BITS + trail * TRAIL_SIGN_BITS }
}

fn pair(a: &[char], b: &[char], src: Lang) -> Option<Evidence> {
    let ms = model(src)?;
    let md = model(src.other())?;
    if a.iter().chain(b.iter()).any(|c| c.is_whitespace() || c.is_ascii_digit()) {
        return None;
    }
    let rs = reading(a, b, ms, md);
    let rd = reading(b, a, md, ms);
    let letters = rs.core.len().max(rd.core.len());
    if letters == 0 || rs.core.is_empty() || rd.core.is_empty() {
        return None;
    }
    let llr_bits = (md.log2_prob(&rd.core) - rd.sign_bits) - (ms.log2_prob(&rs.core) - rs.sign_bits);
    let (a, b) = ms.calib[letters.min(BUCKETS) - 1];
    Some(Evidence { letters, llr_bits, logit: a * llr_bits + b })
}

pub fn evidence(token: &str, src: Lang) -> Option<Evidence> {
    let a: Vec<char> = token.chars().collect();
    let b: Vec<char> = a.iter().map(|&c| layout::convert_char(c, src)).collect();
    let ms = model(src)?;
    let mut best = pair(&a, &b, src);
    let mut n = a.len();
    while n > 1 && !ms.is_letter(a[n - 1]) {
        n -= 1;
        if let Some(e) = pair(&a[..n], &b[..n], src) {
            if best.map_or(true, |x| e.llr_bits > x.llr_bits) {
                best = Some(e);
            }
        }
    }
    best
}

pub fn evidence_pair(src_word: &str, src: Lang, dst_word: &str) -> Option<Evidence> {
    let a: Vec<char> = src_word.chars().collect();
    let b: Vec<char> = dst_word.chars().collect();
    if a.len() != b.len() {
        return evidence(src_word, src);
    }
    pair(&a, &b, src)
}

pub fn p_wrong_layout(token: &str, src: Lang, prior: f32) -> Option<f32> {
    evidence(token, src).map(|e| e.p(prior))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: &str) -> f32 {
        let src = layout::detect_script(t).unwrap();
        p_wrong_layout(t, src, 0.5).unwrap()
    }

    #[test]
    fn tables_load() {
        assert!(model(Lang::En).is_some());
        assert!(model(Lang::Ru).is_some());
    }

    #[test]
    fn clear_cases() {
        for w in ["ghbdtn", "Ghbdtn", "руддщ", "ырщг", "ytn", "ghb"] {
            assert!(p(w) > 0.95, "{w} {}", p(w));
        }
        for w in ["привет", "лет", "hello", "show", "aws", "python"] {
            assert!(p(w) < 0.05, "{w} {}", p(w));
        }
    }

    #[test]
    fn short_words_stay_uncertain() {
        assert!(p("еру") > 0.5);
        assert!(p("is") < 0.5);
        for w in ["рф", "ок", "ls", "cd", "пк"] {
            let v = p(w);
            assert!((0.2..0.8).contains(&v), "{w} {v}");
        }
    }

    #[test]
    fn edges_and_signs() {
        assert!(p(";tyobyf/") > 0.9);
        assert!(p("ckjdj,") > 0.9);
        assert!(p("don't") < 0.1);
        assert!(p("вщтэе") > 0.9);
        assert!(evidence("123", Lang::En).is_none());
    }
}
