
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{probe, type_text, window_title};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub mod win_admin;
#[cfg(target_os = "windows")]
mod win_secure;

pub fn is_secret_field() -> bool {
    #[cfg(target_os = "windows")]
    {
        return win_secure::active();
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
#[cfg(target_os = "windows")]
pub use windows::{acquire_gui_mutex, capture_fill_anchor, ensure_daemon_running, probe, raise_settings_window, run, stop_daemon, type_text, window_title};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{
    accessibility_trusted, app_display_name, app_icon_rgba, ensure_login_item,
    install_dock_reopen_handler, open_accessibility_settings, probe, set_dock_icon, type_text, window_title,
};

#[cfg(not(target_os = "macos"))]
pub fn accessibility_trusted() -> bool {
    true
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub fn prompt_accessibility() -> bool {
    true
}

#[cfg(not(target_os = "macos"))]
pub fn open_accessibility_settings() {}

#[cfg(not(target_os = "macos"))]
pub fn set_dock_icon(_png: &[u8]) {}

#[cfg(not(target_os = "macos"))]
pub fn install_dock_reopen_handler() {}

#[cfg(not(target_os = "macos"))]
pub fn ensure_login_item() {}

#[cfg(not(target_os = "macos"))]
pub fn app_display_name(_id: &str) -> Option<String> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod unsupported {
    use crate::controller::Controller;
    use layout_keeper_core::Lang;
    pub fn run(_c: Controller) -> Result<(), String> {
        Err("this OS is not supported by the desktop daemon (see README / mobile/README.md)".into())
    }
    pub fn probe() -> (Option<String>, Option<Lang>) {
        (None, None)
    }
    pub fn type_text(_t: &str) -> Result<(), String> {
        Err("unsupported OS".into())
    }
    pub fn window_title() -> Option<String> {
        None
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub use unsupported::{probe, run, type_text, window_title};

const BROWSERS: &[&str] = &[
    "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "browser", "safari", "chromium", "chromium-browser", "google-chrome", "arc", "thorium",
    "librewolf", "waterfox", "floorp", "zen", "yandex-browser", "microsoft-edge", "brave-browser", "com.apple.safari", "com.google.chrome",
    "org.mozilla.firefox", "com.microsoft.edgemac", "company.thebrowser.browser", "ru.yandex.desktop.yandex-browser", "com.brave.browser",
    "com.operasoftware.opera", "com.vivaldi.vivaldi",
];

const ZONES: &[&str] = &[
    "com", "net", "org", "ru", "su", "io", "dev", "app", "ai", "co", "me", "info", "biz", "us", "uk", "de", "fr", "eu", "by", "kz", "ua", "gov", "edu", "tv", "xyz",
    "online", "site", "tech", "cloud", "pro", "store", "shop", "today", "news", "blog", "page", "team", "work", "tools", "email", "live", "space", "website", "inc",
    "ca", "au", "nl", "it", "es", "pl", "cz", "ch", "at", "se", "no", "fi", "dk", "jp", "cn", "in", "br", "il", "tr", "ge", "am", "uz", "lt", "lv", "ee",
];

fn domain_like(token: &str) -> Option<String> {
    let t = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '/' && c != ':');
    let d = layout_keeper_core::vault::clean_domain(t);
    let labels: Vec<&str> = d.split('.').collect();
    if labels.len() < 2 || d.len() > 253 {
        return None;
    }
    let ok = labels.iter().all(|l| {
        !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    let zone = labels.last().copied().unwrap_or("");
    (ok && ZONES.contains(&zone) && labels[labels.len() - 2].chars().any(|c| c.is_ascii_alphabetic())).then_some(d)
}

fn is_browser(app: Option<&str>) -> bool {
    let app = app.unwrap_or("").to_lowercase();
    let name = app.rsplit(['/', '\\']).next().unwrap_or(&app).to_string();
    let stem = name.strip_suffix(".exe").unwrap_or(&name);
    BROWSERS.contains(&stem)
}

pub fn domain_from_title(app: Option<&str>, title: Option<&str>) -> Option<String> {
    if !is_browser(app) {
        return None;
    }
    let mut found: Vec<String> = Vec::new();
    for tok in title?.split(|c: char| c.is_whitespace() || matches!(c, '|' | '·' | '—' | '–' | '(' | ')' | '[' | ']' | '«' | '»' | '"' | ',')) {
        if let Some(d) = domain_like(tok) {
            if !found.contains(&d) {
                found.push(d);
            }
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

#[derive(Default, Clone)]
pub struct Place {
    pub title: Option<String>,
    pub domain: Option<String>,
}

pub fn place_for(app: Option<&str>) -> Place {
    let title = window_title();
    let domain = read_browser_domain(app).or_else(|| domain_from_title(app, title.as_deref()));
    Place { title, domain }
}

#[derive(Clone, Copy, Debug)]
pub struct FillAnchor {
    pub hwnd: isize,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub near: bool,
    pub work: [i32; 4],
}

impl Default for FillAnchor {
    fn default() -> Self {
        Self { hwnd: 0, x: 0, y: 0, scale: 1.0, near: false, work: [0, 0, 1920, 1080] }
    }
}

fn anchor_path() -> std::path::PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("fill-target")
}

pub fn read_fill_anchor() -> FillAnchor {
    let Ok(s) = std::fs::read_to_string(anchor_path()) else { return FillAnchor::default() };
    let mut n = s.split_whitespace();
    let hwnd = n.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let x = n.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let y = n.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let scale_i: i32 = n.next().and_then(|v| v.parse().ok()).unwrap_or(1000);
    let near = n.next().is_some_and(|v| v == "1");
    let wl = n.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let wt = n.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let wr = n.next().and_then(|v| v.parse().ok()).unwrap_or(1920);
    let wb = n.next().and_then(|v| v.parse().ok()).unwrap_or(1080);
    let scale = if scale_i > 0 { scale_i as f32 / 1000.0 } else { 1.0 };
    FillAnchor { hwnd, x, y, scale, near, work: [wl, wt, wr, wb] }
}

pub fn write_fill_anchor(a: &FillAnchor) {
    let p = anchor_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let scale_i = (a.scale * 1000.0).round() as i32;
    let body = format!(
        "{} {} {} {} {} {} {} {} {}\n",
        a.hwnd, a.x, a.y, scale_i, if a.near { 1 } else { 0 }, a.work[0], a.work[1], a.work[2], a.work[3]
    );
    let _ = std::fs::write(p, body);
}

pub fn popup_pos(a: &FillAnchor, w: f32, h: f32) -> (f32, f32) {
    let scale = if a.scale > 0.5 { a.scale } else { 1.0 };
    let l = |p: i32| p as f32 / scale;
    let wl = l(a.work[0]);
    let wt = l(a.work[1]);
    let wr = l(a.work[2]).max(wl + w);
    let wb = l(a.work[3]).max(wt + h);
    let (mut x, mut y) = if a.near {
        (l(a.x) + 8.0, l(a.y) + 12.0)
    } else {
        (wl + (wr - wl - w) / 2.0, wt + (wb - wt - h) / 2.0)
    };
    if x + w > wr - 8.0 {
        x = wr - w - 8.0;
    }
    if y + h > wb - 8.0 {
        y = wb - h - 8.0;
    }
    if x < wl + 4.0 {
        x = wl + 4.0;
    }
    if y < wt + 4.0 {
        y = wt + 4.0;
    }
    (x, y)
}

pub fn anchor_is_fresh() -> bool {
    std::fs::metadata(anchor_path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d.as_secs() < 4)
}

pub fn prepare_popup_anchor() {
    #[cfg(windows)]
    {
        if !anchor_is_fresh() {
            capture_fill_anchor();
        }
    }
}

pub fn type_into_previous(text: &str, from_popup: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::type_into_previous(text, from_popup)
    }
    #[cfg(not(windows))]
    {
        let _ = from_popup;
        std::thread::sleep(std::time::Duration::from_millis(250));
        let (app, _) = probe();
        if let Some(a) = app.as_deref() {
            let name = a.rsplit(['/', '\\']).next().unwrap_or(a).to_lowercase();
            if name == "typed" || name == "typed.exe" || name.contains("layout-keeper") || name.contains("layoutkeeper") {
                return Err("Окно Typed всё ещё активно. Перейдите в поле и повторите.".into());
            }
        }
        type_text(text)
    }
}

fn read_browser_domain(app: Option<&str>) -> Option<String> {
    if !is_browser(app) {
        return None;
    }
    #[cfg(windows)]
    {
        return win_secure::browser_domain();
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn vault_request_path() -> std::path::PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("open-vault")
}

pub fn request_open_vault() {
    let p = vault_request_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&p, b"") {
        log::warn!("cannot request vault tab: {e}");
    }
}

pub fn take_open_vault_request() -> bool {
    let p = vault_request_path();
    if p.exists() {
        let _ = std::fs::remove_file(&p);
        true
    } else {
        false
    }
}

fn show_gui_request_path() -> std::path::PathBuf {
    layout_keeper_core::Config::default_path().with_file_name("show-gui")
}

#[allow(dead_code)]
pub fn request_show_gui() {
    let p = show_gui_request_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&p, b"") {
        log::warn!("cannot request settings window: {e}");
    }
}

pub fn take_show_gui_request() -> bool {
    let p = show_gui_request_path();
    if p.exists() {
        let _ = std::fs::remove_file(&p);
        true
    } else {
        false
    }
}

pub fn gui_wake_pending() -> bool {
    vault_request_path().exists() || show_gui_request_path().exists()
}

#[cfg(target_os = "macos")]
pub fn acquire_gui_lock() -> Result<Option<std::fs::File>, String> {
    let path = layout_keeper_core::Config::default_path().with_file_name("gui.lock");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    daemon_lock::acquire_at(&path)
}

#[allow(dead_code)]
pub fn spawn_settings_gui() {
    spawn_settings_gui_inner(false);
}

#[allow(dead_code)]
pub fn spawn_settings_gui_vault() {
    spawn_settings_gui_inner(true);
}

pub fn spawn_settings_gui_panel() {
    spawn_settings_gui_inner_mode("panel");
}

pub fn spawn_settings_gui_vault_popup() {
    spawn_settings_gui_inner_mode("vault-popup");
}

fn spawn_settings_gui_inner(vault: bool) {
    if vault {
        spawn_settings_gui_inner_mode("vault");
    } else {
        spawn_settings_gui_inner_mode("gui");
    }
}

fn spawn_settings_gui_inner_mode(mode: &str) {
    if cfg!(test) {
        return;
    }
    match std::env::current_exe() {
        Ok(exe) => {
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("gui");
            if mode == "vault" {
                cmd.arg("--vault");
            } else if mode == "panel" {
                cmd.arg("--panel");
            } else if mode == "vault-popup" {
                cmd.arg("--vault-popup");
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            if let Err(e) = cmd.spawn() {
                log::warn!("cannot start settings window: {e}");
            }
        }
        Err(e) => log::warn!("cannot find own executable: {e}"),
    }
}

#[cfg(not(target_os = "macos"))]
fn spawn_daemon() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(&exe);
    if let Some(parent) = exe.parent() { cmd.current_dir(parent); }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || { let _ = child.wait(); });
    Ok(())
}

#[cfg(unix)]
mod daemon_lock {
    use std::fs::{File, OpenOptions};
    use std::os::fd::AsRawFd;
    use std::path::Path;

    pub fn acquire_at(path: &Path) -> Result<Option<File>, String> {
        let file = OpenOptions::new().read(true).write(true).create(true)
            .truncate(false).open(path).map_err(|e| e.to_string())?;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(Some(file));
        }
        let e = std::io::Error::last_os_error();
        if e.kind() == std::io::ErrorKind::WouldBlock { Ok(None) } else { Err(e.to_string()) }
    }

    pub fn acquire() -> Result<Option<File>, String> {
        let path = layout_keeper_core::Config::default_path().with_file_name("daemon.lock");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        acquire_at(&path)
    }
}

#[cfg(unix)]
pub fn daemon_is_running() -> Result<bool, String> {
    Ok(daemon_lock::acquire()?.is_none())
}

#[cfg(target_os = "linux")]
pub fn ensure_daemon_running() -> Result<(), String> {
    if !daemon_is_running()? { spawn_daemon()?; }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn ensure_daemon_running() -> Result<(), String> {
    stop_daemon();
    for _ in 0..20 {
        if !daemon_is_running()? {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    if daemon_is_running()? {
        stop_daemon_force();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::Builder::new()
        .name("typed-keys".into())
        .spawn(|| {
            let path = layout_keeper_core::Config::default_path();
            match layout_keeper_core::Config::load_or_create(&path) {
                Ok(cfg) => {
                    if let Err(e) = run(crate::controller::Controller::new(cfg, Some(path))) {
                        log::error!("typed key loop: {e}");
                    }
                }
                Err(e) => log::error!("cannot load config for key loop: {e}"),
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(unix)]
fn process_command_line(pid: u32) -> String {
    let output = std::process::Command::new("ps")
        .args(["-ww", "-p", &pid.to_string(), "-o", "command="])
        .output();
    match output {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

#[cfg(unix)]
fn is_typed_gui_process(pid: u32) -> bool {
    let cmd = process_command_line(pid);
    cmd.split_whitespace().any(|a| a == "gui" || a == "settings")
}

#[cfg(unix)]
fn stop_daemon_signal(sig: i32) {
    let me = std::process::id();
    for name in ["typed", "layout-keeper", "layout-keeper-bin"] {
        let output = std::process::Command::new("pgrep").arg("-x").arg(name).output();
        let Ok(output) = output else {
            continue;
        };
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Ok(pid) = line.trim().parse::<u32>() else {
                continue;
            };
            if pid == me || is_typed_gui_process(pid) {
                continue;
            }
            unsafe {
                libc::kill(pid as i32, sig);
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn stop_daemon_force() {
    stop_daemon_signal(libc::SIGKILL);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn run(ctl: crate::controller::Controller) -> Result<(), String> {
    let Some(_guard) = daemon_lock::acquire()? else {
        log::info!("Typed daemon already running");
        return Ok(());
    };
    #[cfg(target_os = "linux")]
    { linux::run(ctl) }
    #[cfg(target_os = "macos")]
    { macos::run(ctl) }
}

#[cfg(unix)]
pub fn stop_daemon() {
    stop_daemon_signal(libc::SIGTERM);
}

#[cfg(not(any(unix, windows)))]
pub fn ensure_daemon_running() -> Result<(), String> {
    Err("background daemon is unsupported on this OS".into())
}

#[cfg(not(any(unix, windows)))]
pub fn stop_daemon() {}
