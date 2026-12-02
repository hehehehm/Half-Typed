use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 24;

fn path() -> PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("recent.json")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Row {
    typed: String,
    fixed: String,
    app: String,
    undone: bool,
    at: u64,
}

pub fn record(app: &str, typed: &str, fixed: &str) {
    if typed.is_empty() && fixed.is_empty() {
        return;
    }
    let mut rows = read();
    rows.push(Row {
        typed: typed.to_string(),
        fixed: fixed.to_string(),
        app: if app.is_empty() { "—".into() } else { app.to_string() },
        undone: false,
        at: now(),
    });
    if rows.len() > KEEP {
        rows.drain(0..rows.len() - KEEP);
    }
    write(&rows);
}

pub fn mark_undone(typed: &str, fixed: &str) {
    let mut rows = read();
    if let Some(r) = rows.iter_mut().rev().find(|r| r.typed == typed && r.fixed == fixed && !r.undone) {
        r.undone = true;
    }
    write(&rows);
}

#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    pub typed: String,
    pub fixed: String,
    pub app: String,
    pub undone: bool,
}

pub fn load() -> Vec<Item> {
    read()
        .into_iter()
        .map(|r| Item {
            typed: r.typed,
            fixed: r.fixed,
            app: r.app,
            undone: r.undone,
        })
        .collect()
}

fn read() -> Vec<Row> {
    let Ok(s) = std::fs::read_to_string(path()) else { return Vec::new() };
    serde_json::from_str(&s).unwrap_or_default()
}

fn write(rows: &[Row]) {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string(rows) {
        let _ = std::fs::write(p, s);
    }
}
