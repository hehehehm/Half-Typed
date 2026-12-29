
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[no_mangle]
#[used]
pub static NvOptimusEnablement: u32 = 0;

#[cfg(windows)]
#[no_mangle]
#[used]
pub static AmdPowerXpressRequestHighPerformance: u32 = 0;

#[cfg(windows)]
mod aumid;
mod app_id;
mod app_catalog;
mod brand;
mod controller;
mod digest;
mod gui;
mod icons;
mod logos;
mod overlay;
mod picker;
mod platform;
mod recent;
mod selection;
mod session;
mod tray;
mod ui_style;
mod trial;
mod vault_ui;

use controller::Controller;
use layout_keeper_core::{layout, Config, Engine, Hotkey, Lang};
use std::process::ExitCode;

fn usage() -> &'static str {
    "Typed — per-app keyboard layout memory and wrong-layout autocorrect (local only)

USAGE:
  typed [run]                 start the daemon (default)
  typed gui                   open the settings window (run the daemon separately)
  typed vault status          is there an encrypted vault file (manage it in `gui` → Сейф)
  typed status                show config path, settings, focused app/layout
  typed set-app <app-id> <en|ru>
  typed remove-app <app-id>
  typed list-apps
  typed set <autocorrect|auto-learn> <on|off>
  typed set hotkey <Combo>            e.g. Pause, ShiftShift, Ctrl+Shift+P
  typed set summon-hotkey <Combo>     e.g. Ctrl+Shift+V (opens settings on the vault tab)
  typed set undo-hotkey <Combo>       e.g. Ctrl+Alt+Z (undo the last autocorrection, never fix that word again)
  typed set undo-on-backspace on|off  Backspace right after an autocorrection undoes it
  typed convert <text...>     re-type text in the other layout (e.g. ghbdtn -> привет)
  typed check <word>          explain the autocorrect decision for a word
  typed config-path

ENV: LAYOUT_KEEPER_CONFIG=<file> overrides the config path; RUST_LOG=debug for verbose logs."
}

fn load() -> Result<(Config, std::path::PathBuf), String> {
    let path = Config::default_path();
    let cfg = Config::load_or_create(&path).map_err(|e| format!("cannot load config {}: {e}", path.display()))?;
    Ok((cfg, path))
}

fn on_off(s: &str) -> Result<bool, String> {
    match s.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        _ => Err(format!("expected on/off, got '{s}'")),
    }
}

fn default_cmd() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        if std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().contains("Typed.app"))
            .unwrap_or(false)
        {
            return "gui";
        }
    }
    "run"
}

fn real_main() -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        let id: Vec<u16> = aumid::APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start_hidden = args.iter().any(|a| a == "--hidden");
    let cmd = match args.first().map(|s| s.as_str()) {
        Some("--hidden") | Some("--vault") => default_cmd(),
        Some(c) => c,
        None => default_cmd(),
    };
    match cmd {
        "run" => {
            let (cfg, path) = load()?;
            #[cfg(windows)]
            let cfg = {
                let mut cfg = cfg;
                let mut base = cfg.snapshot();
                if cfg.run_as_admin && !(platform::win_admin::task_exists() && platform::win_admin::task_points_here()) {
                    match platform::win_admin::run_helper_elevated(true) {
                        Ok(()) => {}
                        Err(e) if e == "cancelled" => {
                            cfg.run_as_admin = false;
                            let _ = cfg.save_merged(&path, &mut base);
                        }
                        Err(e) => log::warn!("admin task: {e}"),
                    }
                }
                if cfg.run_as_admin && platform::win_admin::hand_over_to_task(&args) {
                    return Ok(());
                }
                cfg
            };
            eprintln!("Typed {} — config: {}", env!("CARGO_PKG_VERSION"), path.display());
            log::info!(
                "autocorrect={} auto_learn={} hotkey={} summon={} remembered_apps={}",
                cfg.autocorrect, cfg.learns_layouts(), cfg.hotkey, cfg.summon_hotkey, cfg.apps.len()
            );
            platform::run(Controller::new(cfg, Some(path)))
        }
        "set-aumid" => {
            #[cfg(windows)]
            {
                let mut bad = 0;
                for p in args.iter().skip(1) {
                    if let Err(e) = aumid::tag_shortcut(p) {
                        eprintln!("{p}: {e}");
                        bad += 1;
                    }
                }
                return if bad == 0 { Ok(()) } else { Err(format!("{bad} shortcut(s) not tagged")) };
            }
            #[cfg(not(windows))]
            Ok(())
        }
        "picker-demo" => {
            let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
            let tag = args.get(2).cloned().unwrap_or_else(|| "shot".into());
            picker::demo(std::path::Path::new(&dir), &tag)
        }
        "gui" | "settings" => {
            let open_vault = args.iter().any(|a| a == "--vault" || a == "vault");
            if args.iter().any(|a| a == "--panel") {
                gui::run_tray_panel()
            } else if args.iter().any(|a| a == "--vault-popup") {
                gui::run_vault_popup()
            } else {
                gui::run(open_vault, start_hidden)
            }
        }
        "vault" => match args.get(1).map(String::as_str) {
            Some("status") | None => {
                let p = layout_keeper_core::vault::default_path();
                let present = p.exists();
                println!("vault file:   {} ({})", p.display(), if present { "present" } else { "absent" });
                println!("encryption:   Argon2id + XChaCha20-Poly1305; unlock and manage it in `typed gui` → Сейф");
                Ok(())
            }
            Some(other) => Err(format!("unknown vault subcommand '{other}' (only `vault status`; secrets are never taken on the command line)")),
        },
        "status" => {
            let (cfg, path) = load()?;
            println!("config:       {}", path.display());
            println!("autocorrect:  {}", cfg.autocorrect);
            println!("auto-learn:   always on");
            println!("hotkey:       {}", cfg.hotkey);
            println!("summon:       {}", cfg.summon_hotkey);
            println!("undo:         {} (enabled: {}, key: {}), never-correct words: {}, never-typo-fix words: {}", cfg.undo_hotkey, if cfg.undo_on_backspace { "on" } else { "off" }, cfg.undo_key, cfg.never_correct.len(), cfg.never_typo_fix.len());
            println!("typos:        always on (level {:?}, context always on)", cfg.typo_level);
            println!("apps:         {} remembered, {} exceptions", cfg.apps.len(), cfg.exception_apps.len());
            let (app, lang) = platform::probe();
            println!("focused app:  {}", app.as_deref().unwrap_or("(unknown)"));
            println!("layout now:   {}", lang.map(|l| l.code()).unwrap_or("(unknown)"));
            Ok(())
        }
        "set-app" => {
            let (id, l) = match (args.get(1), args.get(2)) {
                (Some(i), Some(l)) => (i, l),
                _ => return Err("usage: typed set-app <app-id> <en|ru>".into()),
            };
            let lang = Lang::parse(l).ok_or_else(|| format!("unknown layout '{l}' (en|ru)"))?;
            let (mut cfg, path) = load()?;
            let mut base = cfg.snapshot();
            cfg.set_layout(id, lang);
            cfg.save_merged(&path, &mut base).map_err(|e| e.to_string())?;
            println!("{id} -> {lang}");
            Ok(())
        }
        "remove-app" => {
            let id = args.get(1).ok_or("usage: typed remove-app <app-id>")?;
            let (mut cfg, path) = load()?;
            let mut base = cfg.snapshot();
            if cfg.remove_app(id) {
                cfg.save_merged(&path, &mut base).map_err(|e| e.to_string())?;
                println!("removed {id}");
            } else {
                println!("{id} was not remembered");
            }
            Ok(())
        }
        "list-apps" => {
            let (cfg, _) = load()?;
            if cfg.apps.is_empty() {
                println!("(no apps remembered yet)");
            }
            for (app, l) in &cfg.apps {
                println!("{l}  {app}");
            }
            Ok(())
        }
        "set" => {
            let (key, val) = match (args.get(1), args.get(2)) {
                (Some(k), Some(v)) => (k.as_str(), v.as_str()),
                _ => return Err("usage: typed set <autocorrect|auto-learn|hotkey|summon-hotkey|undo-hotkey|undo-on-backspace|fix-missing-spaces|typo-level|typo-context> <value>".into()),
            };
            let (mut cfg, path) = load()?;
            let mut base = cfg.snapshot();
            match key {
                "autocorrect" => cfg.autocorrect = on_off(val)?,
                "auto-learn" | "auto_learn" => cfg.auto_learn = on_off(val)?,
                "hotkey" => cfg.hotkey = val.parse::<Hotkey>()?,
                "summon-hotkey" | "summon_hotkey" => cfg.summon_hotkey = val.parse::<Hotkey>()?,
                "undo-hotkey" | "undo_hotkey" => cfg.undo_hotkey = val.parse::<Hotkey>()?,
                "undo-key" | "undo_key" => cfg.undo_key = val.parse::<Hotkey>()?,
                "undo-on-backspace" | "undo_on_backspace" => cfg.undo_on_backspace = on_off(val)?,
                "fix-missing-spaces" | "fix_missing_spaces" => cfg.fix_missing_spaces = on_off(val)?,
                "typo-context" | "use_context" => cfg.use_context = on_off(val)?,
                "typo-level" | "typo_level" => {
                    cfg.typo_level = match val {
                        "cautious" => layout_keeper_core::TypoLevel::Cautious,
                        "normal" => layout_keeper_core::TypoLevel::Normal,
                        "aggressive" => layout_keeper_core::TypoLevel::Aggressive,
                        _ => return Err("typo-level: cautious | normal | aggressive".into()),
                    }
                }
                _ => return Err(format!("unknown setting '{key}'")),
            }
            cfg.save_merged(&path, &mut base).map_err(|e| e.to_string())?;
            println!("{key} = {val}");
            Ok(())
        }
        "convert" => {
            let text = args[1..].join(" ");
            let from = layout::detect_script(&text).unwrap_or(Lang::En);
            println!("{}", layout::convert(&text, from));
            Ok(())
        }
        "check" => {
            let w = args.get(1).ok_or("usage: typed check <word>")?;
            let (cfg, _) = load()?;
            println!("{:?}", Engine::new(cfg.engine_options()).decide(w));
            Ok(())
        }
        "config-path" => {
            println!("{}", Config::default_path().display());
            Ok(())
        }
        #[cfg(windows)]
        "admin-task" => platform::win_admin::helper_main(&args),
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(())
        }
        "-V" | "--version" => {
            println!("typed {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => Err(format!("unknown command '{other}'\n\n{}", usage())),
    }
}

#[cfg(windows)]
fn prepare_windows_console() {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::System::Console::{
        AttachConsole, FreeConsole, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    let gui = matches!(
        std::env::args().nth(1).as_deref(),
        Some("gui") | Some("settings")
    );
    if gui {
        unsafe {
            FreeConsole();
        }
        return;
    }
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
    }
    if let Ok(out) = std::fs::OpenOptions::new().read(true).write(true).open("CONOUT$") {
        let handle = out.into_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
        unsafe {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
    if let Ok(inp) = std::fs::OpenOptions::new().read(true).write(true).open("CONIN$") {
        let handle = inp.into_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
        unsafe {
            SetStdHandle(STD_INPUT_HANDLE, handle);
        }
    }
}

fn daemon_log_file() -> Option<std::fs::File> {
    if !cfg!(windows) {
        return None;
    }
    let first = std::env::args().nth(1);
    if !matches!(first.as_deref(), None | Some("run") | Some("--hidden")) {
        return None;
    }
    let dir = Config::default_path().parent()?.to_path_buf();
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("typed.log");
    if std::fs::metadata(&path).map(|m| m.len() > 1024 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("typed.old.log"));
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path).ok()
}

#[cfg(windows)]
fn harden_dll_search_path() {
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x0000_1000;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        fn SetDllDirectoryW(path: *const u16) -> i32;
    }
    unsafe {
        if SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) == 0 {
            let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        }
        let empty = [0u16];
        let _ = SetDllDirectoryW(empty.as_ptr());
    }
}

fn main() -> ExitCode {
    #[cfg(windows)]
    harden_dll_search_path();
    #[cfg(windows)]
    prepare_windows_console();
    let mut logger = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    logger.format_timestamp_secs();
    if let Some(file) = daemon_log_file() {
        logger.target(env_logger::Target::Pipe(Box::new(file)));
    }
    logger.init();
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
