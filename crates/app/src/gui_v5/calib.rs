use layout_keeper_core::score::Boldness;

pub const BLOCKS: [(&str, &str, bool); 4] = [
    ("ru_phrase", "Съешь же ещё этих мягких французских булок, да выпей чаю", true),
    ("ru_quasi_1", "архивоволокотачирипопиндриковский", true),
    ("ru_quasi_2", "въезжуфыщемцебрюгашэльняя", true),
    ("en_phrase", "The quick brown fox jumps over the lazy dog", false),
];

#[derive(Debug, Clone, Default)]
pub struct Sample {
    pub iki_ms: Vec<f32>,
    pub backspaces: u32,
    pub keys: u32,
}

impl Sample {
    pub fn median_iki(&self) -> Option<f32> {
        let mut v = self.iki_ms.clone();
        if v.is_empty() {
            return None;
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(v[v.len() / 2])
    }

    pub fn backspace_rate(&self) -> f32 {
        if self.keys == 0 {
            0.0
        } else {
            self.backspaces as f32 / self.keys as f32
        }
    }
}

pub fn suggest_boldness(familiar_iki: Option<f32>, quasi_iki: Option<f32>, backspace_rate: f32) -> Boldness {
    let median = familiar_iki.or(quasi_iki).unwrap_or(250.0);
    let ratio = match (quasi_iki, familiar_iki) {
        (Some(q), Some(f)) if f > 1.0 => q / f,
        _ => 1.0,
    };
    let needs_help = median > 350.0 || backspace_rate > 0.09 || ratio > 2.5;
    let fluent = median < 150.0 && backspace_rate < 0.035 && ratio <= 2.5;
    if fluent {
        Boldness::Cautious
    } else if needs_help {
        Boldness::Bold
    } else {
        Boldness::Typical
    }
}

#[derive(Debug, Clone)]
pub struct Calib {
    pub started: bool,
    pub skipped: bool,
    pub done: bool,
    pub block: usize,
    pub blocks: Vec<usize>,
    pub typed: String,
    pub last_key_ms: Option<u128>,
    pub samples: Vec<Sample>,
    pub suggested: Option<Boldness>,
    pub applied: bool,
}

impl Default for Calib {
    fn default() -> Self {
        Self {
            started: false,
            skipped: false,
            done: false,
            block: 0,
            blocks: (0..BLOCKS.len()).collect(),
            typed: String::new(),
            last_key_ms: None,
            samples: vec![Sample::default(); BLOCKS.len()],
            suggested: None,
            applied: false,
        }
    }
}

impl Calib {
    pub fn restrict_layouts(&mut self, has_ru: bool, has_en: bool) {
        self.blocks = BLOCKS
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                if b.2 && has_ru || !b.2 && has_en {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();
        if self.blocks.is_empty() {
            self.blocks = (0..BLOCKS.len()).collect();
        }
        self.samples = vec![Sample::default(); BLOCKS.len()];
        self.block = 0;
        self.typed.clear();
    }

    pub fn current_index(&self) -> Option<usize> {
        self.blocks.get(self.block).copied()
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.block.min(self.blocks.len()) + if self.done { 0 } else { 0 }, self.blocks.len())
    }

    pub fn shown_progress(&self) -> (usize, usize) {
        let n = self.blocks.len().max(1);
        let i = if self.done { n } else { (self.block + 1).min(n) };
        (i, n)
    }

    pub fn prompt(&self) -> &'static str {
        self.current_index().map(|i| BLOCKS[i].1).unwrap_or("")
    }

    pub fn on_text(&mut self, new: String, now_ms: u128, backspace: bool) {
        if let Some(idx) = self.current_index() {
            let s = &mut self.samples[idx];
            s.keys = s.keys.saturating_add(1);
            if backspace {
                s.backspaces = s.backspaces.saturating_add(1);
            }
            if let Some(prev) = self.last_key_ms {
                let dt = now_ms.saturating_sub(prev) as f32;
                if dt > 0.0 && dt < 2000.0 && !backspace {
                    s.iki_ms.push(dt);
                }
            }
        }
        self.last_key_ms = Some(now_ms);
        self.typed = new;
    }

    pub fn advance(&mut self) -> bool {
        self.typed.clear();
        self.last_key_ms = None;
        if self.block + 1 >= self.blocks.len() {
            self.finish();
            true
        } else {
            self.block += 1;
            false
        }
    }

    pub fn finish(&mut self) {
        let familiar: Vec<f32> = self
            .blocks
            .iter()
            .filter(|i| *i == &0 || *i == &3)
            .filter_map(|i| self.samples[*i].median_iki())
            .collect();
        let quasi: Vec<f32> = self
            .blocks
            .iter()
            .filter(|i| *i == &1 || *i == &2)
            .filter_map(|i| self.samples[*i].median_iki())
            .collect();
        let bs: f32 = {
            let (b, k) = self.samples.iter().fold((0u32, 0u32), |a, s| (a.0 + s.backspaces, a.1 + s.keys));
            if k == 0 {
                0.0
            } else {
                b as f32 / k as f32
            }
        };
        let fam = if familiar.is_empty() { None } else { Some(familiar.iter().sum::<f32>() / familiar.len() as f32) };
        let qua = if quasi.is_empty() { None } else { Some(quasi.iter().sum::<f32>() / quasi.len() as f32) };
        self.suggested = Some(suggest_boldness(fam, qua, bs));
        self.done = true;
        self.typed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluent_maps_to_cautious() {
        assert_eq!(suggest_boldness(Some(120.0), Some(200.0), 0.02), Boldness::Cautious);
    }

    #[test]
    fn slow_or_many_backspaces_maps_to_bold() {
        assert_eq!(suggest_boldness(Some(400.0), Some(800.0), 0.05), Boldness::Bold);
        assert_eq!(suggest_boldness(Some(200.0), Some(200.0), 0.12), Boldness::Bold);
        assert_eq!(suggest_boldness(Some(200.0), Some(600.0), 0.02), Boldness::Bold);
    }

    #[test]
    fn mid_maps_to_typical() {
        assert_eq!(suggest_boldness(Some(220.0), Some(300.0), 0.05), Boldness::Typical);
    }
}
