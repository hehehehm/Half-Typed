use crate::layout::Lang;
use fst::raw::{Fst, Node};
use fst::{IntoStreamer, Map, MapBuilder, Streamer};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

static RU_AFF: &str = include_str!("../data/hunspell/ru_RU.aff");
static RU_DIC: &str = include_str!("../data/hunspell/ru_RU.dic");
static EN_AFF: &str = include_str!("../data/hunspell/en_US.aff");
static EN_DIC: &str = include_str!("../data/hunspell/en_US.dic");

pub const UNIT: u32 = 16;
pub const PEN_GAP: u32 = 1;
pub const PEN_FAR: u32 = 2;

#[derive(Clone)]
enum Slot {
    Any,
    Set(Vec<u8>, bool),
}

#[derive(Clone)]
struct Rule {
    strip: Vec<u8>,
    add: Vec<u8>,
    cond: Vec<Slot>,
}

#[derive(Default)]
struct Class {
    cross: bool,
    prefix: bool,
    rules: Vec<Rule>,
}

pub struct Morph {
    bases: Map<Vec<u8>>,
    sets: Vec<Vec<u32>>,
    adds: Vec<Vec<u8>>,
}

pub fn key(w: &str) -> Option<Vec<u8>> {
    w.chars()
        .map(|c| {
            let c = if c == 'ё' || c == 'Ё' { 'е' } else { c.to_lowercase().next().unwrap_or(c) };
            match c {
                'a'..='z' => Some(c as u8),
                'а'..='я' => Some((c as u32 - 'а' as u32 + 0xE0) as u8),
                _ => None,
            }
        })
        .collect()
}

pub fn word(k: &[u8]) -> String {
    k.iter().map(|&b| if b >= 0xE0 { char::from_u32(b as u32 - 0xE0 + 'а' as u32).unwrap_or('?') } else { b as char }).collect()
}

fn piece(s: &str) -> Option<Vec<u8>> {
    if s == "0" {
        Some(Vec::new())
    } else {
        key(s)
    }
}

fn cond(s: &str) -> Vec<Slot> {
    let mut out = Vec::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '.' {
            out.push(Slot::Any);
            i += 1;
        } else if cs[i] == '[' {
            let mut j = i + 1;
            let neg = cs.get(j) == Some(&'^');
            if neg {
                j += 1;
            }
            let mut set = Vec::new();
            while j < cs.len() && cs[j] != ']' {
                if let Some(k) = key(&cs[j].to_string()) {
                    set.extend(k);
                }
                j += 1;
            }
            out.push(Slot::Set(set, neg));
            i = j + 1;
        } else {
            out.push(Slot::Set(key(&cs[i].to_string()).unwrap_or_default(), false));
            i += 1;
        }
    }
    out
}

fn fits(slots: &[Slot], part: &[u8]) -> bool {
    slots.len() <= part.len()
        && slots.iter().zip(part).all(|(s, &b)| match s {
            Slot::Any => true,
            Slot::Set(v, neg) => v.contains(&b) != *neg,
        })
}

fn suffix_ok(r: &Rule, stem: &[u8]) -> bool {
    stem.ends_with(&r.strip) && stem.len() > r.strip.len() && stem.len() >= r.cond.len() && fits(&r.cond, &stem[stem.len() - r.cond.len()..])
}

fn prefix_ok(r: &Rule, stem: &[u8]) -> bool {
    stem.starts_with(&r.strip) && stem.len() > r.strip.len() && fits(&r.cond, stem)
}

struct Aff {
    classes: HashMap<char, Class>,
    only_compound: Option<char>,
    no_suggest: Option<char>,
    need_affix: Option<char>,
}

fn parse_aff(src: &str) -> Aff {
    let mut classes: HashMap<char, Class> = HashMap::new();
    let flag_of = |s: &str| s.chars().next();
    let mut only_compound = None;
    let mut no_suggest = None;
    let mut need_affix = None;
    for line in src.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() {
            continue;
        }
        match f[0] {
            "ONLYINCOMPOUND" if f.len() > 1 => only_compound = flag_of(f[1]),
            "NOSUGGEST" if f.len() > 1 => no_suggest = flag_of(f[1]),
            "NEEDAFFIX" if f.len() > 1 => need_affix = flag_of(f[1]),
            "SFX" | "PFX" if f.len() >= 4 => {
                let Some(fl) = flag_of(f[1]) else { continue };
                let c = classes.entry(fl).or_default();
                c.prefix = f[0] == "PFX";
                if f.len() == 4 && (f[2] == "Y" || f[2] == "N") && f[3].parse::<usize>().is_ok() {
                    c.cross = f[2] == "Y";
                    continue;
                }
                let add_raw = f[3].split('/').next().unwrap_or("");
                let (Some(strip), Some(add)) = (piece(f[2]), piece(add_raw)) else { continue };
                let cd = if f.len() > 4 { cond(f[4]) } else { Vec::new() };
                c.rules.push(Rule { strip, add, cond: cd });
            }
            _ => {}
        }
    }
    Aff { classes, only_compound, no_suggest, need_affix }
}

impl Morph {
    fn build(aff_src: &str, dic_src: &str) -> Self {
        let aff = parse_aff(aff_src);
        let mut adds: Vec<Vec<u8>> = vec![Vec::new()];
        let mut add_id: HashMap<Vec<u8>, u32> = HashMap::new();
        add_id.insert(Vec::new(), 0);
        let mut bases: HashMap<Vec<u8>, BTreeSet<u32>> = HashMap::new();
        let mut put = |base: Vec<u8>, add: &[u8], adds: &mut Vec<Vec<u8>>| {
            if base.is_empty() {
                return;
            }
            let id = *add_id.entry(add.to_vec()).or_insert_with(|| {
                adds.push(add.to_vec());
                (adds.len() - 1) as u32
            });
            bases.entry(base).or_default().insert(id);
        };
        for line in dic_src.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (w, flags) = match line.split_once('/') {
                Some((w, f)) => (w, f.split_whitespace().next().unwrap_or("")),
                None => (line.split_whitespace().next().unwrap_or(""), ""),
            };
            let Some(stem) = key(w) else { continue };
            if flags.chars().any(|c| Some(c) == aff.no_suggest || Some(c) == aff.only_compound) {
                continue;
            }
            if !flags.chars().any(|c| Some(c) == aff.need_affix) {
                put(stem.clone(), &[], &mut adds);
            }
            let sfx: Vec<&Class> = flags.chars().filter_map(|c| aff.classes.get(&c)).filter(|c| !c.prefix).collect();
            let pfx: Vec<&Class> = flags.chars().filter_map(|c| aff.classes.get(&c)).filter(|c| c.prefix).collect();
            for c in &sfx {
                for r in &c.rules {
                    if suffix_ok(r, &stem) {
                        put(stem[..stem.len() - r.strip.len()].to_vec(), &r.add, &mut adds);
                    }
                }
            }
            for p in &pfx {
                for pr in &p.rules {
                    if !prefix_ok(pr, &stem) {
                        continue;
                    }
                    let mut ps = pr.add.clone();
                    ps.extend_from_slice(&stem[pr.strip.len()..]);
                    put(ps.clone(), &[], &mut adds);
                    if !p.cross {
                        continue;
                    }
                    for c in sfx.iter().filter(|c| c.cross) {
                        for r in &c.rules {
                            if suffix_ok(r, &stem) && stem.len() >= pr.strip.len() + r.strip.len() {
                                put(ps[..ps.len() - r.strip.len()].to_vec(), &r.add, &mut adds);
                            }
                        }
                    }
                }
            }
        }
        let mut keys: Vec<(Vec<u8>, BTreeSet<u32>)> = bases.into_iter().collect();
        keys.sort_by(|a, b| a.0.cmp(&b.0));
        let mut sets: Vec<Vec<u32>> = Vec::new();
        let mut set_id: HashMap<Vec<u32>, u64> = HashMap::new();
        let mut mb = MapBuilder::memory();
        for (k, s) in keys {
            let v: Vec<u32> = s.into_iter().collect();
            let id = *set_id.entry(v.clone()).or_insert_with(|| {
                sets.push(v);
                (sets.len() - 1) as u64
            });
            let _ = mb.insert(&k, id);
        }
        let bytes = mb.into_inner().unwrap_or_default();
        let bases = Map::new(bytes).expect("morph fst");
        Morph { bases, sets, adds }
    }

    fn set_at(&self, base: &[u8]) -> Option<&[u32]> {
        self.bases.get(base).map(|v| self.sets[v as usize].as_slice())
    }

    pub fn contains(&self, w: &str) -> bool {
        let Some(k) = key(w) else { return false };
        (1..=k.len()).any(|i| self.set_at(&k[..i]).is_some_and(|s| s.iter().any(|&a| self.adds[a as usize] == k[i..])))
    }

    pub fn has_prefix(&self, p: &str) -> bool {
        let Some(k) = key(p) else { return false };
        let mut st = self.bases.range().ge(&k).into_stream();
        if st.next().is_some_and(|(x, _)| x.starts_with(&k)) {
            return true;
        }
        (1..k.len()).any(|i| self.set_at(&k[..i]).is_some_and(|s| s.iter().any(|&a| self.adds[a as usize].starts_with(&k[i..]))))
    }

    pub fn nearest(&self, w: &str, cap: u32) -> Option<(u32, String)> {
        let target = key(w)?;
        let mut s = Search { m: self, w: &target, cap, rows: vec![(0..=target.len() as u32).map(|i| i * (UNIT + PEN_GAP)).collect()], path: Vec::new(), best: None };
        let f: &Fst<Vec<u8>> = self.bases.as_fst();
        s.walk(f, f.root(), 0);
        s.best.map(|(c, f)| (c, word(&f)))
    }

    pub fn nearest_many(&self, w: &str, cap: u32) -> Vec<(u32, String)> {
        let Some(target) = key(w) else { return Vec::new() };
        let mut s = SearchMany {
            m: self,
            w: &target,
            cap,
            rows: vec![(0..=target.len() as u32).map(|i| i * (UNIT + PEN_GAP)).collect()],
            path: Vec::new(),
            found: HashMap::new(),
        };
        let f: &Fst<Vec<u8>> = self.bases.as_fst();
        s.walk(f, f.root(), 0);
        s.found.into_iter().map(|(f, c)| (c, word(&f))).collect()
    }
}

struct SearchMany<'a> {
    m: &'a Morph,
    w: &'a [u8],
    cap: u32,
    rows: Vec<Vec<u32>>,
    path: Vec<u8>,
    found: HashMap<Vec<u8>, u32>,
}

impl SearchMany<'_> {
    fn walk(&mut self, f: &Fst<Vec<u8>>, node: Node, out: u64) {
        if node.is_final() {
            let id = out + node.final_output().value();
            self.finish(id as usize);
        }
        let limit = (self.cap + 1) * UNIT;
        for t in node.transitions() {
            if self.path.len() >= self.w.len() + self.cap as usize {
                break;
            }
            let row = next_row(&self.rows, &self.path, t.inp, self.w);
            if row.iter().copied().min().unwrap_or(u32::MAX) >= limit {
                continue;
            }
            self.rows.push(row);
            self.path.push(t.inp);
            self.walk(f, f.node(t.addr), out + t.out.value());
            self.path.pop();
            self.rows.pop();
        }
    }

    fn finish(&mut self, set: usize) {
        let limit = (self.cap + 1) * UNIT;
        let row = self.rows.last().expect("row").clone();
        let n = self.w.len();
        for &a in &self.m.sets[set] {
            let add = &self.m.adds[a as usize];
            let mut cost = u32::MAX;
            for (i, &r) in row.iter().enumerate() {
                if r >= limit {
                    continue;
                }
                let d = r + dist(&self.w[i..n], add, limit - r);
                cost = cost.min(d);
            }
            if cost >= limit {
                continue;
            }
            let mut form = self.path.clone();
            form.extend_from_slice(add);
            if form == self.w {
                continue;
            }
            self.found.entry(form).and_modify(|c| *c = (*c).min(cost)).or_insert(cost);
        }
    }
}

struct Search<'a> {
    m: &'a Morph,
    w: &'a [u8],
    cap: u32,
    rows: Vec<Vec<u32>>,
    path: Vec<u8>,
    best: Option<(u32, Vec<u8>)>,
}

impl Search<'_> {
    fn walk(&mut self, f: &Fst<Vec<u8>>, node: Node, out: u64) {
        if node.is_final() {
            let id = out + node.final_output().value();
            self.finish(id as usize);
        }
        let limit = (self.cap + 1) * UNIT;
        for t in node.transitions() {
            if self.path.len() >= self.w.len() + self.cap as usize {
                break;
            }
            let row = next_row(&self.rows, &self.path, t.inp, self.w);
            if row.iter().copied().min().unwrap_or(u32::MAX) >= limit {
                continue;
            }
            self.rows.push(row);
            self.path.push(t.inp);
            self.walk(f, f.node(t.addr), out + t.out.value());
            self.path.pop();
            self.rows.pop();
        }
    }

    fn finish(&mut self, set: usize) {
        let limit = (self.cap + 1) * UNIT;
        let row = self.rows.last().expect("row").clone();
        let n = self.w.len();
        for &a in &self.m.sets[set] {
            let add = &self.m.adds[a as usize];
            let mut cost = u32::MAX;
            for (i, &r) in row.iter().enumerate() {
                if r >= limit {
                    continue;
                }
                let d = r + dist(&self.w[i..n], add, limit - r);
                cost = cost.min(d);
            }
            if cost >= limit {
                continue;
            }
            let mut form = self.path.clone();
            form.extend_from_slice(add);
            if form == self.w {
                continue;
            }
            if self.best.as_ref().map_or(true, |(c, b)| (cost, &form) < (*c, b)) {
                self.best = Some((cost, form));
            }
        }
    }
}

const ROWS: [&[u8]; 3] = [b"qwertyuiop[]", b"asdfghjkl;'", b"zxcvbnm,./"];

fn spot(b: u8) -> Option<(usize, usize)> {
    let c = if b >= 0xE0 { crate::layout::ru_to_en(char::from_u32(b as u32 - 0xE0 + 'а' as u32)?)? } else { b as char };
    ROWS.iter().enumerate().find_map(|(r, row)| row.iter().position(|&x| x as char == c).map(|i| (r, i)))
}

fn near(a: u8, b: u8) -> bool {
    let (Some((ra, ia)), Some((rb, ib))) = (spot(a), spot(b)) else { return false };
    if ra == rb {
        return ia.abs_diff(ib) == 1;
    }
    if ra.abs_diff(rb) != 1 {
        return false;
    }
    let (li, hi) = if ra > rb { (ia, ib) } else { (ib, ia) };
    hi == li || hi == li + 1
}

fn sub_cost(a: u8, b: u8) -> u32 {
    if a == b {
        0
    } else if near(a, b) {
        UNIT
    } else {
        UNIT + PEN_FAR
    }
}

fn next_row(rows: &[Vec<u32>], path: &[u8], c: u8, w: &[u8]) -> Vec<u32> {
    let prev = rows.last().expect("row");
    let d = path.len() + 1;
    let gap = UNIT + PEN_GAP;
    let mut row = vec![0u32; w.len() + 1];
    row[0] = d as u32 * gap;
    for j in 1..=w.len() {
        let mut v = (prev[j - 1] + sub_cost(c, w[j - 1])).min(prev[j] + gap).min(row[j - 1] + gap);
        if d > 1 && j > 1 && c == w[j - 2] && path[d - 2] == w[j - 1] {
            v = v.min(rows[rows.len() - 2][j - 2] + UNIT);
        }
        row[j] = v;
    }
    row
}

pub fn dist(a: &[u8], b: &[u8], limit: u32) -> u32 {
    let gap = UNIT + PEN_GAP;
    let (n, m) = (a.len(), b.len());
    if (n.abs_diff(m) as u32) * gap >= limit {
        return limit;
    }
    let mut prev2 = vec![0u32; m + 1];
    let mut prev: Vec<u32> = (0..=m as u32).map(|j| j * gap).collect();
    let mut cur = vec![0u32; m + 1];
    for i in 1..=n {
        cur[0] = i as u32 * gap;
        let mut lo = cur[0];
        for j in 1..=m {
            let mut v = (prev[j - 1] + sub_cost(a[i - 1], b[j - 1])).min(prev[j] + gap).min(cur[j - 1] + gap);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + UNIT);
            }
            cur[j] = v;
            lo = lo.min(v);
        }
        if lo >= limit {
            return limit;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m].min(limit)
}

pub fn get(lang: Lang) -> &'static Morph {
    static EN: OnceLock<Morph> = OnceLock::new();
    static RU: OnceLock<Morph> = OnceLock::new();
    match lang {
        Lang::En => EN.get_or_init(|| Morph::build(EN_AFF, EN_DIC)),
        Lang::Ru => RU.get_or_init(|| Morph::build(RU_AFF, RU_DIC)),
    }
}

