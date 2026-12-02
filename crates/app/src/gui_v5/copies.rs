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
    #[cfg(windows)]
    {
        let home = std::env::var_os("SystemDrive").map(PathBuf::from);
        for letter in b'A'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", letter as char));
            if !p.exists() {
                continue;
            }
            if home.as_ref().is_some_and(|h| p.starts_with(h)) {
                continue;
            }
            out.push((p.clone(), format!("{}:", letter as char)));
        }
    }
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
    for (rel, label) in [
        ("Dropbox", "Dropbox"),
        ("Nextcloud", "Nextcloud"),
        ("ownCloud", "ownCloud"),
        ("Yandex.Disk", "Яндекс Диск"),
        ("YandexDisk", "Яндекс Диск"),
        ("Google Drive", "Google Drive"),
        ("OneDrive", "OneDrive"),
        ("OneDrive - Personal", "OneDrive"),
    ] {
        push_dir(&mut out, home.join(rel), label);
    }
    if let Some(p) = std::env::var_os("OneDrive") {
        push_dir(&mut out, PathBuf::from(p), "OneDrive");
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(rd) = fs::read_dir(home.join("Library/CloudStorage")) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    out.push((e.path(), name));
                }
            }
        }
    }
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

fn push_dir(out: &mut Vec<(PathBuf, String)>, path: PathBuf, label: &str) {
    if path.is_dir() {
        out.push((path, label.into()));
    }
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

fn copy_blob(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        if !dir.exists() {
            return Err("диск или папка недоступны".into());
        }
        fs::create_dir_all(dir).map_err(|_| "не удалось записать".to_string())?;
    }
    let tmp = dest.with_extension("bin.tmp");
    fs::copy(src, &tmp).map_err(|_| "не удалось записать".to_string())?;
    fs::rename(&tmp, dest).or_else(|_| {
        fs::copy(&tmp, dest).and_then(|_| fs::remove_file(&tmp))
    }).map_err(|_| "не удалось записать".to_string())?;
    Ok(())
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn local_hash_hex() -> Option<String> {
    file_sha256(&local_vault_path()).map(|h| h.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn format_local(ts: u64) -> String {
    let (y, m, d, hh, mm) = ymd_hm(ts).unwrap_or((0, 1, 1, 0, 0));
    let months = ["января","февраля","марта","апреля","мая","июня","июля","августа","сентября","октября","ноября","декабря"];
    let mon = months.get(m.wrapping_sub(1) as usize).copied().unwrap_or("");
    if y == 0 {
        format_day(ts).unwrap_or_else(|| "—".into())
    } else {
        format!("{d} {mon} {y}, {hh:02}:{mm:02}")
    }
}

fn ymd_hm(ts: u64) -> Option<(i32, u32, u32, u32, u32)> {
    #[cfg(unix)]
    {
        let t = ts as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
            return None;
        }
        return Some((tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32));
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
        let ticks = ts.saturating_add(11_644_473_600).saturating_mul(10_000_000);
        let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe {
            if FileTimeToSystemTime(&file, &mut utc) == 0 {
                return None;
            }
            if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
                return None;
            }
        }
        return Some((local.wYear as i32, local.wMonth as u32, local.wDay as u32, local.wHour as u32, local.wMinute as u32));
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = ts;
        None
    }
}

pub fn status_line(slot: &Slot) -> String {
    if slot.path.as_os_str().is_empty() && slot.freshness == Freshness::Absent {
        return "не задано".into();
    }
    let when = slot.written.map(format_local);
    match slot.freshness {
        Freshness::Current => match when {
            Some(t) => format!("актуальна · {t}"),
            None => "актуальна".into(),
        },
        Freshness::Stale => match when {
            Some(t) => format!("устарела · {t}"),
            None => "устарела".into(),
        },
        Freshness::Missing => "папка недоступна".into(),
        Freshness::Absent => "копии ещё нет".into(),
    }
}

#[derive(Debug)]
pub struct FileUpdate {
    pub external: Option<Result<(), String>>,
    pub cloud: Option<Result<(), String>>,
}

pub fn update_files(cfg: &Config) -> FileUpdate {
    let src = local_vault_path();
    if !src.exists() {
        return FileUpdate {
            external: cfg.vault_copy_external.as_ref().map(|_| Err("сейф ещё не создан".into())),
            cloud: cfg.vault_copy_cloud.as_ref().map(|_| Err("сейф ещё не создан".into())),
        };
    }
    let copy_one = |folder: &Path| {
        let dest = if folder.ends_with(COPY_NAME) { folder.to_path_buf() } else { slot_file(folder) };
        copy_blob(&src, &dest)
    };
    FileUpdate {
        external: cfg.vault_copy_external.as_deref().map(&copy_one),
        cloud: cfg.vault_copy_cloud.as_deref().map(&copy_one),
    }
}

pub fn mail_ready(cfg: &Config) -> bool {
    !cfg.vault_mail_to.trim().is_empty() && !cfg.vault_smtp_host.trim().is_empty() && !cfg.vault_smtp_user.trim().is_empty()
}

pub fn tg_ready(cfg: &Config) -> bool {
    !cfg.vault_tg_token.trim().is_empty() && !cfg.vault_tg_chat.trim().is_empty()
}

#[derive(Debug)]
pub struct Delivery {
    pub mail: Option<Result<(), String>>,
    pub telegram: Option<Result<(), String>>,
}

pub fn deliver_remote(cfg: &Config) -> Delivery {
    let src = local_vault_path();
    if !src.exists() {
        let miss = Some(Err("сейф ещё не создан".into()));
        return Delivery {
            mail: if mail_ready(cfg) { miss.clone() } else { None },
            telegram: if tg_ready(cfg) { miss } else { None },
        };
    }
    Delivery {
        mail: if mail_ready(cfg) { Some(send_mail(cfg, &src)) } else { None },
        telegram: if tg_ready(cfg) { Some(send_telegram(cfg, &src)) } else { None },
    }
}

fn send_mail(cfg: &Config, src: &Path) -> Result<(), String> {
    let bytes = fs::read(src).map_err(|_| "не удалось прочитать сейф".to_string())?;
    let from = if cfg.vault_mail_from.trim().is_empty() { cfg.vault_smtp_user.trim() } else { cfg.vault_mail_from.trim() };
    let to = cfg.vault_mail_to.trim();
    let mut body = String::new();
    body.push_str(&format!("From: {from}\r\nTo: {to}\r\nSubject: Typed vault\r\n"));
    body.push_str("MIME-Version: 1.0\r\n");
    body.push_str("Content-Type: application/octet-stream; name=\"Typed-vault.bin\"\r\n");
    body.push_str("Content-Transfer-Encoding: base64\r\n");
    body.push_str("Content-Disposition: attachment; filename=\"Typed-vault.bin\"\r\n\r\n");
    body.push_str(&b64(&bytes));
    body.push_str("\r\n");
    let mime = std::env::temp_dir().join(format!("typed-vault-{}.eml", now_unix()));
    fs::write(&mime, body.as_bytes()).map_err(|_| "не удалось подготовить письмо".to_string())?;
    let port = if cfg.vault_smtp_port == 0 { 465 } else { cfg.vault_smtp_port };
    let scheme = if port == 465 { "smtps" } else { "smtp" };
    let url = format!("{scheme}://{}:{port}", cfg.vault_smtp_host.trim());
    let user = format!("{}:{}", cfg.vault_smtp_user.trim(), cfg.vault_smtp_pass);
    let cfg_body = format!(
        "silent\nshow-error\nssl-reqd\nmax-time = 25\nurl = \"{}\"\nuser = \"{}\"\nmail-from = \"{}\"\nmail-rcpt = \"{}\"\nupload-file = \"{}\"\n",
        q(&url),
        q(&user),
        q(from),
        q(to),
        q(&curl_path(&mime))
    );
    let res = curl_config(&cfg_body);
    let _ = fs::remove_file(&mime);
    res.map_err(|_| "почта не приняла файл".to_string())
}

fn send_telegram(cfg: &Config, src: &Path) -> Result<(), String> {
    let token = cfg.vault_tg_token.trim();
    let chat = cfg.vault_tg_chat.trim();
    let url = format!("https://api.telegram.org/bot{token}/sendDocument");
    let cfg_body = format!(
        "silent\nshow-error\nmax-time = 40\nrequest = POST\nurl = \"{}\"\nform = \"chat_id={}\"\nform = \"document=@{}\"\n",
        q(&url),
        q(chat),
        q(&curl_path(src))
    );
    curl_config(&cfg_body).map_err(|_| "Telegram не принял файл".to_string())
}

fn curl_config(body: &str) -> Result<(), ()> {
    let path = std::env::temp_dir().join(format!("typed-curl-{}.cfg", now_unix()));
    if fs::write(&path, body).is_err() {
        return Err(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    let out = std::process::Command::new("curl").arg("--config").arg(&path).output();
    let _ = fs::remove_file(&path);
    match out {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err(()),
    }
}

fn q(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], "")
}

fn curl_path(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

fn b64(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut raw = String::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | data[i + 2] as u32;
        raw.push(A[((n >> 18) & 63) as usize] as char);
        raw.push(A[((n >> 12) & 63) as usize] as char);
        raw.push(A[((n >> 6) & 63) as usize] as char);
        raw.push(A[(n & 63) as usize] as char);
        i += 3;
    }
    if i < data.len() {
        let rem = data.len() - i;
        let mut n = (data[i] as u32) << 16;
        if rem == 2 {
            n |= (data[i + 1] as u32) << 8;
        }
        raw.push(A[((n >> 18) & 63) as usize] as char);
        raw.push(A[((n >> 12) & 63) as usize] as char);
        if rem == 2 {
            raw.push(A[((n >> 6) & 63) as usize] as char);
            raw.push('=');
        } else {
            raw.push('=');
            raw.push('=');
        }
    }
    let mut out = String::new();
    for (n, ch) in raw.chars().enumerate() {
        if n > 0 && n % 76 == 0 {
            out.push_str("\r\n");
        }
        out.push(ch);
    }
    out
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
