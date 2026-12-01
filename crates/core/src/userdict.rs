
use crate::lexicon::normalize;
use crate::layout::{self, Lang};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordError {
    Empty,
    Phrase,
    NotLetters,
    MixedScript,
}

impl WordError {
    pub fn message_ru(self) -> &'static str {
        match self {
            WordError::Empty => "Пустое слово",
            WordError::Phrase => "Только одно слово: словосочетания пока не поддерживаются",
            WordError::NotLetters => "Нужна хотя бы одна буква",
            WordError::MixedScript => "Слово должно быть целиком латиницей или целиком кириллицей",
        }
    }
}

pub fn classify(word: &str) -> Result<Lang, WordError> {
    let w = word.trim();
    if w.is_empty() {
        return Err(WordError::Empty);
    }
    if w.chars().any(char::is_whitespace) {
        return Err(WordError::Phrase);
    }
    if !w.chars().any(|c| c.is_alphabetic()) {
        return Err(WordError::NotLetters);
    }
    if w.chars().any(|c| c.is_alphabetic() && !layout::is_latin_letter(c) && !layout::is_cyrillic_letter(c)) {
        return Err(WordError::MixedScript);
    }
    layout::detect_script(w).ok_or(WordError::MixedScript)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserWords {
    en: HashSet<String>,
    ru: HashSet<String>,
}

impl UserWords {
    pub fn from_words<S: AsRef<str>>(words: &[S]) -> Self {
        let mut u = UserWords::default();
        for w in words {
            if let Ok(lang) = classify(w.as_ref()) {
                let key = normalize(w.as_ref().trim());
                match lang {
                    Lang::En => u.en.insert(key),
                    Lang::Ru => u.ru.insert(key),
                };
            }
        }
        u
    }

    pub fn contains(&self, word: &str, lang: Lang) -> bool {
        let set = match lang {
            Lang::En => &self.en,
            Lang::Ru => &self.ru,
        };
        !set.is_empty() && set.contains(&normalize(word))
    }

    pub fn has_prefix(&self, prefix: &str, lang: Lang) -> bool {
        let set = match lang {
            Lang::En => &self.en,
            Lang::Ru => &self.ru,
        };
        let p = normalize(prefix);
        set.iter().any(|w| w.starts_with(&p))
    }

    pub fn words(&self, lang: Lang) -> impl Iterator<Item = &str> {
        match lang {
            Lang::En => &self.en,
            Lang::Ru => &self.ru,
        }
        .iter()
        .map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.en.len() + self.ru.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub fn contains_word(list: &[String], word: &str) -> bool {
    let n = normalize(word.trim());
    list.iter().any(|w| normalize(w.trim()) == n)
}
