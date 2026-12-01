
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub fn other(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::En,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }
    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "eng" | "english" | "us" => Some(Lang::En),
            "ru" | "rus" | "russian" => Some(Lang::Ru),
            _ => None,
        }
    }
}

impl fmt::Display for Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

const PAIRS: &[(char, char)] = &[
    ('`', 'ё'), ('~', 'Ё'),
    ('q', 'й'), ('w', 'ц'), ('e', 'у'), ('r', 'к'), ('t', 'е'), ('y', 'н'),
    ('u', 'г'), ('i', 'ш'), ('o', 'щ'), ('p', 'з'), ('[', 'х'), (']', 'ъ'),
    ('a', 'ф'), ('s', 'ы'), ('d', 'в'), ('f', 'а'), ('g', 'п'), ('h', 'р'),
    ('j', 'о'), ('k', 'л'), ('l', 'д'), (';', 'ж'), ('\'', 'э'),
    ('z', 'я'), ('x', 'ч'), ('c', 'с'), ('v', 'м'), ('b', 'и'), ('n', 'т'),
    ('m', 'ь'), (',', 'б'), ('.', 'ю'), ('/', '.'),
    ('Q', 'Й'), ('W', 'Ц'), ('E', 'У'), ('R', 'К'), ('T', 'Е'), ('Y', 'Н'),
    ('U', 'Г'), ('I', 'Ш'), ('O', 'Щ'), ('P', 'З'), ('{', 'Х'), ('}', 'Ъ'),
    ('A', 'Ф'), ('S', 'Ы'), ('D', 'В'), ('F', 'А'), ('G', 'П'), ('H', 'Р'),
    ('J', 'О'), ('K', 'Л'), ('L', 'Д'), (':', 'Ж'), ('"', 'Э'),
    ('Z', 'Я'), ('X', 'Ч'), ('C', 'С'), ('V', 'М'), ('B', 'И'), ('N', 'Т'),
    ('M', 'Ь'), ('<', 'Б'), ('>', 'Ю'), ('?', ','),
    ('@', '"'), ('#', '№'), ('$', ';'), ('^', ':'), ('&', '?'),
];

pub fn en_to_ru(c: char) -> Option<char> {
    PAIRS.iter().find(|p| p.0 == c).map(|p| p.1)
}

pub fn ru_to_en(c: char) -> Option<char> {
    PAIRS.iter().find(|p| p.1 == c).map(|p| p.0)
}

pub fn convert_char(c: char, from: Lang) -> char {
    match from {
        Lang::En => en_to_ru(c),
        Lang::Ru => ru_to_en(c),
    }
    .unwrap_or(c)
}

pub fn convert(s: &str, from: Lang) -> String {
    s.chars().map(|c| convert_char(c, from)).collect()
}

pub fn convert_punctuation(s: &str, from: Lang) -> String {
    s.chars().map(|c| {
        let mapped = convert_char(c, from);
        if !c.is_alphabetic() && !mapped.is_alphabetic() { mapped } else { c }
    }).collect()
}

pub fn convert_text(text: &str) -> Option<(String, Lang)> {
    let lat = text.chars().filter(|&c| is_latin_letter(c)).count();
    let cyr = text.chars().filter(|&c| is_cyrillic_letter(c)).count();
    let from = match (lat, cyr) {
        (0, 0) => return None,
        (l, c) if l >= c => Lang::En,
        _ => Lang::Ru,
    };
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if detect_script(word).map_or(true, |s| s == from) {
            out.push_str(&convert(word, from));
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_whitespace() {
            flush(&mut word, &mut out);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    Some((out, from.other()))
}

pub fn is_latin_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

pub fn is_cyrillic_letter(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

pub fn detect_script(s: &str) -> Option<Lang> {
    let lat = s.chars().filter(|&c| is_latin_letter(c)).count();
    let cyr = s.chars().filter(|&c| is_cyrillic_letter(c)).count();
    match (lat, cyr) {
        (0, 0) => None,
        (_, 0) => Some(Lang::En),
        (0, _) => Some(Lang::Ru),
        _ => None,
    }
}

pub fn is_word_char(c: char) -> bool {
    if c.is_alphanumeric() {
        return true;
    }
    en_to_ru(c).is_some_and(|r| r.is_alphabetic()) || ru_to_en(c).is_some_and(|e| e.is_alphabetic())
}

pub fn us_key_for(c: char, target: Lang) -> Option<char> {
    match target {
        Lang::En => (c.is_ascii_graphic() || c == ' ').then_some(c),
        Lang::Ru => {
            if let Some(e) = ru_to_en(c) {
                Some(e)
            } else if en_to_ru(c).is_none() && (c.is_ascii_graphic() || c == ' ') {
                Some(c)
            } else {
                None
            }
        }
    }
}
