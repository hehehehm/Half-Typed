use layout_keeper_core::{layout, layout::Lang, Config, Engine, EngineOptions, Key};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Mutex;

const DEFAULT_BENCH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/bench/bench.tsv");

#[derive(Clone)]
struct Entry {
    id: String,
    category: String,
    lang: String,
    origin: String,
    source: String,
    input: String,
    expected: String,
}

#[derive(Default, Clone, Copy)]
struct Tally {
    entries: u64,
    entries_ok: u64,
    need: u64,
    fixed: u64,
    wrong: u64,
    missed: u64,
    clean: u64,
    false_fix: u64,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.entries += o.entries;
        self.entries_ok += o.entries_ok;
        self.need += o.need;
        self.fixed += o.fixed;
        self.wrong += o.wrong;
        self.missed += o.missed;
        self.clean += o.clean;
        self.false_fix += o.false_fix;
    }
    fn spoiled(&self) -> u64 {
        self.wrong + self.false_fix
    }
}

fn pct(a: u64, b: u64) -> String {
    if b == 0 {
        "—".into()
    } else {
        format!("{:.1}", 100.0 * a as f64 / b as f64)
    }
}

fn per_mille(a: u64, b: u64) -> String {
    if b == 0 {
        "—".into()
    } else {
        format!("{:.1}", 1000.0 * a as f64 / b as f64)
    }
}

fn load(path: &str) -> Vec<Entry> {
    let text = std::fs::read_to_string(path).expect("bench.tsv");
    text.lines()
        .skip(1)
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            (p.len() == 7).then(|| Entry {
                id: p[0].into(),
                category: p[1].into(),
                lang: p[2].into(),
                origin: p[3].into(),
                source: p[4].into(),
                input: p[5].into(),
                expected: p[6].into(),
            })
        })
        .collect()
}

fn script(c: char) -> Option<Lang> {
    if layout::is_cyrillic_letter(c) {
        Some(Lang::Ru)
    } else if layout::is_latin_letter(c) {
        Some(Lang::En)
    } else {
        None
    }
}

fn produce(os: Lang, us: char) -> char {
    match os {
        Lang::En => us,
        Lang::Ru => layout::en_to_ru(us).unwrap_or(us),
    }
}

fn replay(opts: &EngineOptions, input: &str) -> String {
    let mut e = Engine::new(opts.clone());
    let start = input.chars().find_map(script).unwrap_or(Lang::En);
    let mut os = start;
    let mut user = start;
    let mut out: Vec<char> = Vec::new();
    let keys = input.chars().map(Some).chain([None]);
    for k in keys {
        let key = match k {
            Some(c) => {
                if let Some(s) = script(c) {
                    if s != user {
                        user = s;
                        os = s;
                    }
                }
                let ch = match layout::us_key_for(c, user) {
                    Some(us) => produce(os, us),
                    None => c,
                };
                out.push(ch);
                Key::Char(ch)
            }
            None => Key::Boundary('\n'),
        };
        match e.feed(key, false) {
            Some(r) => {
                let keep = out.len().saturating_sub(r.delete);
                out.truncate(keep);
                out.extend(r.insert.chars());
                os = r.target;
            }
            None => {
                if let Key::Boundary(c) = key {
                    out.push(c);
                }
            }
        }
    }
    out.into_iter().collect::<String>().trim_end().to_string()
}

fn score(input: &str, output: &str, expected: &str) -> (Tally, Vec<(String, String, String, &'static str)>) {
    let mut t = Tally { entries: 1, entries_ok: (output == expected) as u64, ..Default::default() };
    let mut bad = Vec::new();
    let ti: Vec<&str> = input.split_whitespace().collect();
    let to: Vec<&str> = output.split_whitespace().collect();
    let te: Vec<&str> = expected.split_whitespace().collect();
    if ti.len() == te.len() && to.len() == te.len() {
        for i in 0..te.len() {
            let (a, o, x) = (ti[i], to[i], te[i]);
            if a == x {
                t.clean += 1;
                if o != x {
                    t.false_fix += 1;
                    bad.push((a.to_string(), o.to_string(), x.to_string(), "false"));
                }
            } else {
                t.need += 1;
                if o == x {
                    t.fixed += 1;
                } else if o == a {
                    t.missed += 1;
                    bad.push((a.to_string(), o.to_string(), x.to_string(), "miss"));
                } else {
                    t.wrong += 1;
                    bad.push((a.to_string(), o.to_string(), x.to_string(), "wrong"));
                }
            }
        }
    } else if input == expected {
        t.clean += 1;
        if output != expected {
            t.false_fix += 1;
            bad.push((input.into(), output.into(), expected.into(), "false"));
        }
    } else {
        t.need += 1;
        if output == expected {
            t.fixed += 1;
        } else if output == input {
            t.missed += 1;
            bad.push((input.into(), output.into(), expected.into(), "miss"));
        } else {
            t.wrong += 1;
            bad.push((input.into(), output.into(), expected.into(), "wrong"));
        }
    }
    (t, bad)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| DEFAULT_BENCH.into());
    let out_dir = args.get(2).cloned().unwrap_or_else(|| ".".into());
    let label = args.get(3).cloned().unwrap_or_else(|| "run".into());
    let entries = load(&path);
    let opts = Config::default().engine_options();
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let results: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::with_capacity(entries.len()));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= entries.len() {
                    break;
                }
                let mut app = opts.clone();
                if let Some(l) = entries[i].category.strip_prefix("app_").and_then(|c| c.get(..2)) {
                    app.preferred_lang = Some(if l == "ru" { Lang::Ru } else { Lang::En });
                }
                let o = replay(&app, &entries[i].input);
                results.lock().unwrap().push((i, o));
            });
        }
    });
    let mut outputs = vec![String::new(); entries.len()];
    for (i, o) in results.into_inner().unwrap() {
        outputs[i] = o;
    }
    let mut by_cat: BTreeMap<(String, String), Tally> = BTreeMap::new();
    let mut total = Tally::default();
    let mut rows = String::from("id\tcategory\tlang\torigin\tverdict\tinput\toutput\texpected\tbad_tokens\tsource\n");
    let mut tokens = String::from("id\tcategory\tlang\tkind\ttyped\tgot\twanted\n");
    for (e, o) in entries.iter().zip(&outputs) {
        let (t, bad) = score(&e.input, o, &e.expected);
        by_cat.entry((e.category.clone(), e.lang.clone())).or_default().add(&t);
        total.add(&t);
        let verdict = if o == &e.expected { "ok" } else if t.spoiled() > 0 { "spoiled" } else { "missed" };
        let bt: Vec<String> = bad.iter().map(|(a, g, x, k)| format!("{k}:{a}→{g}≠{x}")).collect();
        let _ = writeln!(rows, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", e.id, e.category, e.lang, e.origin, verdict, e.input, o, e.expected, bt.join(" | "), e.source);
        for (a, g, x, k) in &bad {
            let _ = writeln!(tokens, "{}\t{}\t{}\t{}\t{}\t{}\t{}", e.id, e.category, e.lang, k, a, g, x);
        }
    }
    let mut md = String::new();
    let _ = writeln!(md, "label\t{label}");
    let _ = writeln!(md, "entries\t{}", entries.len());
    let _ = writeln!(md, "spoiled_per_100_fixes\t{}", pct(total.spoiled(), total.fixed));
    let _ = writeln!(md, "recall\t{}", pct(total.fixed, total.need));
    let _ = writeln!(md, "false_per_1000_clean\t{}", per_mille(total.false_fix, total.clean));
    let _ = writeln!(md, "totals\tneed={} fixed={} wrong={} missed={} clean={} false={}", total.need, total.fixed, total.wrong, total.missed, total.clean, total.false_fix);
    let _ = writeln!(md);
    let _ = writeln!(md, "category\tlang\tentries\tentries_bad\tneed\tfixed\twrong\tmissed\tclean_words\tfalse\tspoiled_per_100_fixes\trecall_pct\tfalse_per_1000_clean");
    for ((c, l), t) in &by_cat {
        let _ = writeln!(
            md,
            "{c}\t{l}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            t.entries,
            t.entries - t.entries_ok,
            t.need,
            t.fixed,
            t.wrong,
            t.missed,
            t.clean,
            t.false_fix,
            pct(t.spoiled(), t.fixed),
            pct(t.fixed, t.need),
            per_mille(t.false_fix, t.clean)
        );
    }
    std::fs::create_dir_all(&out_dir).expect("out dir");
    std::fs::write(format!("{out_dir}/{label}.summary.tsv"), &md).expect("summary");
    std::fs::write(format!("{out_dir}/{label}.entries.tsv"), &rows).expect("entries");
    std::fs::write(format!("{out_dir}/{label}.tokens.tsv"), &tokens).expect("tokens");
    print!("{md}");
}
