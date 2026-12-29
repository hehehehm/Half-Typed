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
    #[serde(default)]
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
    bump(typed, fixed);
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Today {
    pub day: u64,
    pub fixes: u32,
    pub switches: u32,
    pub typos: u32,
}

fn stats_path() -> PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("stats.json")
}

pub fn is_switch(typed: &str, fixed: &str) -> bool {
    let Some(from) = layout_keeper_core::layout::detect_script(typed) else { return false };
    layout_keeper_core::layout::convert(typed, from).to_lowercase() == fixed.to_lowercase()
}

fn add(t: Today, day: u64, typed: &str, fixed: &str) -> Today {
    let mut t = if t.day == day { t } else { Today { day, ..Today::default() } };
    t.fixes += 1;
    if is_switch(typed, fixed) {
        t.switches += 1;
    } else {
        t.typos += 1;
    }
    t
}

fn bump(typed: &str, fixed: &str) {
    let day = local_secs(now()) / 86_400;
    let t = add(read_stats(), day, typed, fixed);
    if let Ok(s) = serde_json::to_string(&t) {
        let _ = std::fs::write(stats_path(), s);
    }
}

fn read_stats() -> Today {
    std::fs::read_to_string(stats_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn today() -> Today {
    let t = read_stats();
    let day = local_secs(now()) / 86_400;
    if t.day == day { t } else { Today { day, ..Today::default() } }
}

#[cfg(windows)]
fn offset_secs() -> i64 {
    use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    let (mut l, mut u) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    unsafe {
        GetLocalTime(&mut l);
        GetSystemTime(&mut u);
    }
    let dl = (l.wYear, l.wMonth, l.wDay);
    let du = (u.wYear, u.wMonth, u.wDay);
    let day = if dl > du { 1440 } else if dl < du { -1440 } else { 0 };
    let m = day + (l.wHour as i64 * 60 + l.wMinute as i64) - (u.wHour as i64 * 60 + u.wMinute as i64);
    let m = (m as f64 / 15.0).round() as i64 * 15;
    m * 60
}

#[cfg(not(windows))]
fn offset_secs() -> i64 {
    std::env::var("TYPED_UTC_OFFSET_MIN").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) * 60
}

fn local_secs(at: u64) -> u64 {
    (at as i64 + offset_secs()).max(0) as u64
}

pub fn clock(at: u64) -> String {
    if at == 0 {
        return String::new();
    }
    let s = local_secs(at) % 86_400;
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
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
    pub at: u64,
}

pub fn clear() {
    let _ = std::fs::remove_file(path());
}

pub fn load() -> Vec<Item> {
    read()
        .into_iter()
        .map(|r| Item {
            typed: r.typed,
            fixed: r.fixed,
            app: r.app,
            undone: r.undone,
            at: r.at,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_split_and_roll() {
        let t = add(Today::default(), 10, "ghbdtn", "привет");
        assert_eq!((t.day, t.fixes, t.switches, t.typos), (10, 1, 1, 0));
        let t = add(t, 10, "превет", "привет");
        assert_eq!((t.fixes, t.switches, t.typos), (2, 1, 1));
        let t = add(t, 11, "ghbdtn", "привет");
        assert_eq!((t.day, t.fixes, t.switches, t.typos), (11, 1, 1, 0));
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(0), "");
        assert_eq!(clock(86_400 + 3600 * 9 + 60 * 5).len(), 5);
    }
}
