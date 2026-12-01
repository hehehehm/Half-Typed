use crate::dict::{self, Dictionary};
use crate::layout::Lang;
use crate::layout_model::Evidence;
use crate::ngram::{self, Context, START};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreParams {
    pub error_prior: f32,
    pub threshold: f32,
}

impl Default for ScoreParams {
    fn default() -> Self {
        Self { error_prior: 0.15, threshold: 0.6 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Boldness {
    #[default]
    Cautious,
    Typical,
    Bold,
}

impl Boldness {
    pub fn score(self) -> ScoreParams {
        match self {
            Self::Cautious => ScoreParams { error_prior: 0.08, threshold: 0.75 },
            Self::Typical => ScoreParams { error_prior: 0.15, threshold: 0.6 },
            Self::Bold => ScoreParams { error_prior: 0.30, threshold: 0.45 },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cautious => "Осторожно",
            Self::Typical => "Обычно",
            Self::Bold => "Смело",
        }
    }

    pub fn result_text(self) -> &'static str {
        match self {
            Self::Cautious => {
                "Калибровка завершена. Установлено: «Осторожно» — исправление только при высокой уверенности. Значение можно изменить."
            }
            Self::Typical => {
                "Калибровка завершена. Установлено: «Обычно» — исправление при средней уверенности. Значение можно изменить."
            }
            Self::Bold => {
                "Калибровка завершена. Установлено: «Смело» — исправление при более низкой уверенности. Значение можно изменить."
            }
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Cautious => "Исправление только при высокой уверенности.",
            Self::Typical => "Исправление при средней уверенности.",
            Self::Bold => "Исправление при более низкой уверенности.",
        }
    }
}

pub const SAME_SCRIPT_SHARE: f32 = 0.2;
pub const OTHER_SCRIPT_GAIN: f32 = 3.0;
pub const MAX_PRIOR: f32 = 0.6;
pub const WORD_WEIGHT: f32 = 0.5;
pub const WORD_CLIP: f32 = 6.0;
pub const BACKOFF: f32 = 0.4;
pub const RANK_MASS: f32 = 0.07;
pub const FULL_FORM_P: f32 = 1e-6;
pub const SHORT_UNKNOWN_LETTERS: usize = 3;
pub const SHORT_UNKNOWN_P: f32 = 1e-4;
pub const CONTRACTION_P: f32 = 1e-4;
pub const UNKNOWN_P: f32 = 1e-9;
pub const OOV_MASS: f32 = 0.03;
pub const TYPO_EDITS_PER_LETTER: f32 = 10.0;

impl ScoreParams {
    pub fn context_prior(&self, same: usize, other: usize) -> f32 {
        let e = self.error_prior.clamp(1e-4, MAX_PRIOR);
        if same + other == 0 {
            return e;
        }
        let frac = other as f32 / (same + other) as f32;
        (e * (SAME_SCRIPT_SHARE + OTHER_SCRIPT_GAIN * frac)).clamp(1e-4, MAX_PRIOR)
    }

    pub fn accept(&self, p: f32) -> bool {
        p >= self.threshold
    }
}

pub fn logit(p: f32) -> f32 {
    let p = p.clamp(1e-6, 1.0 - 1e-6);
    (p / (1.0 - p)).ln()
}

pub fn sigmoid(z: f32) -> f32 {
    1.0 / (1.0 + (-z).exp())
}

pub fn word_logp(word: &str, lang: Lang, ctx: &Context) -> f32 {
    let n = Dictionary::normalize(word);
    if n.is_empty() {
        return UNKNOWN_P.ln();
    }
    let g = ngram::get(lang);
    let d = dict::get(lang);
    let uni = g.count(&[n.as_str()]);
    let base = if uni > 0.0 && g.total() > 0.0 {
        (uni / g.total()) as f32
    } else if let Some(r) = d.rank(&n) {
        RANK_MASS / (r as f32 + 10.0)
    } else if lang == Lang::En && n.contains('\'') && !(d.in_full_forms(&n) || d.contains(word)) {
        CONTRACTION_P
    } else {
        let spelled = crate::layout_model::model(lang).map_or(UNKNOWN_P, |m| {
            let chars: Vec<char> = n.chars().collect();
            OOV_MASS * 2f32.powf(m.log2_prob(&chars))
        });
        let floor = if d.in_full_forms(&n) || d.contains(word) {
            FULL_FORM_P
        } else if n.chars().count() <= SHORT_UNKNOWN_LETTERS {
            SHORT_UNKNOWN_P
        } else {
            UNKNOWN_P
        };
        spelled.max(floor)
    };
    let Some(prev) = ctx.prev.as_deref() else { return base.ln() };
    let pc = if prev == START { g.count(&[START]) } else { g.count(&[prev]) };
    let bi = g.count(&[prev, n.as_str()]);
    if pc > 0.0 && bi > 0.0 {
        ((bi / pc) as f32).max(base).ln()
    } else if pc > 0.0 {
        (base * BACKOFF).ln()
    } else {
        base.ln()
    }
}

pub fn is_known(word: &str, lang: Lang) -> bool {
    let d = dict::get(lang);
    let n = Dictionary::normalize(word);
    d.rank(&n).is_some() || d.in_full_forms(&n) || d.contains(word) || ngram::get(lang).count(&[n.as_str()]) > 0.0
}

pub fn word_llr(alt: &str, alt_lang: Lang, alt_ctx: &Context, typed: &str, typed_lang: Lang, typed_ctx: &Context) -> f32 {
    let llr = (word_logp(alt, alt_lang, alt_ctx) - word_logp(typed, typed_lang, typed_ctx)).clamp(-WORD_CLIP, WORD_CLIP);
    llr
}

pub fn word_llr_raw(alt: &str, typed: &str, lang: Lang, ctx: &Context) -> f32 {
    let n = Dictionary::normalize(typed);
    let spelled = crate::layout_model::model(lang).map_or(UNKNOWN_P.ln(), |m| {
        let chars: Vec<char> = n.chars().collect();
        OOV_MASS.ln() + m.log2_prob(&chars) * std::f32::consts::LN_2
    });
    word_logp(alt, lang, ctx) - spelled.max(word_logp(typed, lang, ctx).min(UNKNOWN_P.ln()))
}

pub fn layout_p(ev: &Evidence, word_llr: f32, prior: f32) -> f32 {
    sigmoid(ev.logit + WORD_WEIGHT * word_llr + logit(prior))
}

pub fn typo_p(letters: usize, word_llr: f32, prior: f32) -> f32 {
    let channel = -(TYPO_EDITS_PER_LETTER * letters.max(1) as f32).ln();
    sigmoid(logit(prior) + channel + word_llr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prior_follows_the_sentence() {
        let p = ScoreParams::default();
        assert!((p.context_prior(0, 0) - 0.15).abs() < 1e-6);
        assert!(p.context_prior(3, 0) < 0.05);
        assert!(p.context_prior(0, 3) > 0.4);
        let bold = ScoreParams { error_prior: 0.3, ..p };
        assert!(bold.context_prior(3, 0) > p.context_prior(3, 0));
    }

    #[test]
    fn frequent_words_outweigh_rare_ones() {
        let none = Context::none();
        assert!(word_llr("не", Lang::Ru, &none, "yt", Lang::En, &none) > 3.0);
        assert!(word_llr("ha", Lang::En, &none, "рф", Lang::Ru, &none) < 3.0);
    }

    #[test]
    fn boldness_presets() {
        let c = Boldness::Cautious.score();
        let t = Boldness::Typical.score();
        let b = Boldness::Bold.score();
        assert_eq!(t, ScoreParams::default());
        assert!(c.threshold > t.threshold);
        assert!(b.threshold < t.threshold);
        assert!(c.error_prior < t.error_prior);
        assert!(b.error_prior > t.error_prior);
        assert_eq!(Boldness::default(), Boldness::Cautious);
    }
}
