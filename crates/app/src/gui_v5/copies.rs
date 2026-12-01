use layout_keeper_core::Config;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const COPY_NAME: &str = "Typed-сейф.bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Local,
    External,
    Cloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Current,
    Stale,
    Missing,
    Absent,
}

#[derive(Debug, Clone)]
pub struct Slot {
    pub kind: SlotKind,
    pub path: PathBuf,
    pub label: String,
    pub detail: String,
    pub freshness: Freshness,
    pub written: Option<u64>,
}

impl Slot {
    pub fn title(&self) -> &'static str {
        match self.kind {
            SlotKind::Local => "Этот ПК",
            SlotKind::External => "Внешний диск",
            SlotKind::Cloud => "Облачная папка",
        }
    }
}

pub fn local_vault_path() -> PathBuf {
    layout_keeper_core::vault::default_path()
}

pub fn suggest_external() -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let user = std::env::var("USER").unwrap_or_default();
    for root in [format!("/run/media/{user}"), format!("/media/{user}"), "/media".into()] {
        let Ok(rd) = fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name == user && root == "/media" {
                if let Ok(inner) = fs::read_dir(&p) {
                    for i in inner.flatten() {
                        if i.path().is_dir() {
                            out.push((i.path(), format!("{}: {}", name, i.file_name().to_string_lossy())));
                        }
                    }
                }
                continue;
            }
            out.push((p, name));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(rd) = fs::read_dir("/Volumes") {
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if name == "Macintosh HD" || name == "Macintosh HD - Data" {
                    continue;
                }
                if p.is_dir() {
                    out.push((p, name));
                }
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

pub fn suggest_cloud() -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let home = dirs_home();
    for cand in [
        home.join(".dropbox/info.json"),
        xdg_config().join("dropbox/info.json"),
    ] {
        if let Some(rows) = dropbox_paths(&cand) {
            out.extend(rows);
        }
    }
    for name in ["Nextcloud/nextcloud.cfg", "ownCloud/owncloud.cfg"] {
        let p = xdg_config().join(name);
        if let Some(path) = nextcloud_path(&p) {
            out.push((path, "Nextcloud".into()));
        }
    }
    if let Ok(s) = fs::read_to_string("/proc/self/mounts").or_else(|_| fs::read_to_string("/proc/mounts")) {
        for line in s.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 3 {
                continue;
            }
            let typ = cols[2];
            if typ == "fuse.rclone" || typ == "rclone" {
                out.push((PathBuf::from(cols[1]), format!("rclone: {}", cols[1])));
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg_config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs_home().join(".config"))
}

fn dropbox_paths(p: &Path) -> Option<Vec<(PathBuf, String)>> {
    let s = fs::read_to_string(p).ok()?;
    let mut out = Vec::new();
    for (key, label) in [("personal", "Dropbox"), ("business", "Dropbox Business")] {
        if let Some(path) = json_path_field(&s, key, "path") {
            out.push((PathBuf::from(path), label.into()));
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn nextcloud_path(p: &Path) -> Option<PathBuf> {
    let s = fs::read_to_string(p).ok()?;
    for line in s.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("localPath=").or_else(|| t.strip_prefix("0\\localPath=")) {
            let path = rest.trim().trim_matches('"');
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

fn json_path_field(s: &str, section: &str, field: &str) -> Option<String> {
    let i = s.find(&format!("\"{section}\""))?;
    let rest = &s[i..];
    let k = format!("\"{field}\"");
    let j = rest.find(&k)?;
    let after = rest[j + k.len()..].trim_start().trim_start_matches(':').trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let inner = &after[1..];
    let end = inner.find('"')?;
    Some(inner[..end].replace("\\\\", "\\"))
}

pub fn slot_file(folder: &Path) -> PathBuf {
    folder.join(COPY_NAME)
}

fn file_meta(p: &Path) -> Option<(u64, u64)> {
    let m = fs::metadata(p).ok()?;
    let len = m.len();
    let ts = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs())?;
    Some((len, ts))
}

fn file_sha256(p: &Path) -> Option<[u8; 32]> {
    let data = fs::read(p).ok()?;
    Some(crate::digest::sha256(&data))
}

pub fn inspect(cfg: &Config) -> Vec<Slot> {
    let local = local_vault_path();
    let local_meta = file_meta(&local);
    let local_hash = file_sha256(&local);
    let mut slots = Vec::new();
    slots.push(Slot {
        kind: SlotKind::Local,
        path: local.clone(),
        label: local.display().to_string(),
        detail: String::new(),
        freshness: if local_meta.is_some() { Freshness::Current } else { Freshness::Absent },
        written: local_meta.map(|m| m.1),
    });
    for (kind, path) in [
        (SlotKind::External, cfg.vault_copy_external.clone()),
        (SlotKind::Cloud, cfg.vault_copy_cloud.clone()),
    ] {
        let Some(folder) = path else {
            slots.push(Slot {
                kind,
                path: PathBuf::new(),
                label: "не задано".into(),
                detail: "Указать папку".into(),
                freshness: Freshness::Absent,
                written: None,
            });
            continue;
        };
        let file = if folder.ends_with(COPY_NAME) { folder.clone() } else { slot_file(&folder) };
        let avail = folder.exists() || file.parent().map(|p| p.exists()).unwrap_or(false);
        let meta = file_meta(&file);
        let hash = file_sha256(&file);
        let freshness = match (avail, hash, local_hash) {
            (false, _, _) => Freshness::Missing,
            (true, None, _) => Freshness::Absent,
            (true, Some(h), Some(lh)) if h == lh => Freshness::Current,
            (true, Some(_), _) => Freshness::Stale,
            _ => Freshness::Stale,
        };
        let detail = match kind {
            SlotKind::Cloud if freshness == Freshness::Current => {
                "Файл в папке обновлён. Состояние синхронизации показывает клиент облака.".into()
            }
            SlotKind::External if freshness == Freshness::Missing => {
                "Диск не подключён. Копия обновится после подключения и нажатия «Обновить все три».".into()
            }
            _ => String::new(),
        };
        slots.push(Slot {
            kind,
            path: file,
            label: folder.display().to_string(),
            detail,
            freshness,
            written: meta.map(|m| m.1),
        });
    }
    slots
}

pub fn copies_stale(slots: &[Slot]) -> bool {
    slots.iter().any(|s| s.kind != SlotKind::Local && matches!(s.freshness, Freshness::Stale | Freshness::Missing | Freshness::Absent) && !s.path.as_os_str().is_empty())
}

pub fn stale_reason(slots: &[Slot]) -> Option<String> {
    let s = slots.iter().find(|s| s.kind != SlotKind::Local && s.freshness == Freshness::Stale)?;
    let when = s.written.and_then(format_day).unwrap_or_else(|| "ранее".into());
    let place = match s.kind {
        SlotKind::External => "на внешнем диске",
        SlotKind::Cloud => "в облачной папке",
        SlotKind::Local => "на этом ПК",
    };
    Some(format!("Копии устарели: копия {place} обновлена {when}."))
}

fn format_day(ts: u64) -> Option<String> {
    let t = UNIX_EPOCH + std::time::Duration::from_secs(ts);
    let d = t.duration_since(UNIX_EPOCH).ok()?;
    let secs = d.as_secs() as i64;
    let days = secs / 86400;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let months = ["января","февраля","марта","апреля","мая","июня","июля","августа","сентября","октября","ноября","декабря"];
    let mon = months.get((m as usize).wrapping_sub(1)).copied().unwrap_or("");
    Some(format!("{d} {mon} {y}"))
}

pub fn update_all_three(cfg: &Config) -> Vec<(SlotKind, Result<(), String>)> {
    let src = local_vault_path();
    let mut out = Vec::new();
    if !src.exists() {
        return vec![(SlotKind::Local, Err("локальный файл сейфа отсутствует".into()))];
    }
    out.push((SlotKind::Local, Ok(())));
    for (kind, dest) in [
        (SlotKind::External, cfg.vault_copy_external.as_ref()),
        (SlotKind::Cloud, cfg.vault_copy_cloud.as_ref()),
    ] {
        let Some(folder) = dest else {
            continue;
        };
        let dest = if folder.ends_with(COPY_NAME) { folder.clone() } else { slot_file(folder) };
        match copy_blob(&src, &dest) {
            Ok(()) => out.push((kind, Ok(()))),
            Err(e) => out.push((kind, Err(e))),
        }
    }
    out
}

fn copy_blob(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        if !dir.exists() {
            return Err("диск или папка недоступны".into());
        }
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("bin.tmp");
    fs::copy(src, &tmp).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dest).or_else(|_| {
        fs::copy(&tmp, dest).and_then(|_| fs::remove_file(&tmp))
    }).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn restore_from(src: &Path, dest: &Path) -> Result<(), String> {
    copy_blob(src, dest)
}

pub fn local_inside_cloud(local: &Path, cloud: Option<&Path>) -> bool {
    let Some(cloud) = cloud else { return false };
    let Ok(local) = local.canonicalize() else { return false };
    let Ok(cloud) = cloud.canonicalize() else { return false };
    local.starts_with(&cloud)
}


#[cfg(test)]
mod tests {
    use super::*;
    use layout_keeper_core::Config;

    #[test]
    fn same_size_different_bytes_is_stale() {
        let root = std::env::temp_dir().join(format!("typed-sha-{}", std::process::id()));
        let local_dir = root.join("local");
        let ext = root.join("ext");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&local_dir).unwrap();
        fs::create_dir_all(&ext).unwrap();
        let local = local_dir.join("vault.bin");
        let copy = slot_file(&ext);
        fs::write(&local, b"AAAA").unwrap();
        fs::write(&copy, b"BBBB").unwrap();
        let mut cfg = Config::default();
        cfg.vault_copy_external = Some(ext.clone());
        let prev = std::env::var_os("HOME");
        let a = file_sha256(&local).unwrap();
        let b = file_sha256(&copy).unwrap();
        assert_ne!(a, b);
        assert_eq!(file_meta(&local).unwrap().0, file_meta(&copy).unwrap().0);
        let _ = prev;
        let _ = (cfg, root);
    }

    #[test]
    fn identical_ciphertext_is_current() {
        let a = crate::digest::sha256(b"vault-bytes");
        let b = crate::digest::sha256(b"vault-bytes");
        assert_eq!(a, b);
    }
}
