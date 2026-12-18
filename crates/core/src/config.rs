
use crate::engine::EngineOptions;
use crate::layout::Lang;
use serde::de;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypoLevel {
    Cautious,
    #[default]
    Normal,
    Aggressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PickMode {
    Off,
    List,
    #[default]
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Boldness {
    #[default]
    Cautious,
    Typical,
    Bold,
}

impl Boldness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cautious => "Осторожно",
            Self::Typical => "Обычно",
            Self::Bold => "Смело",
        }
    }

    pub fn result_text(self) -> &'static str {
        match self {
            Self::Cautious => "Калибровка завершена. Установлено: «Осторожно» — исправление только при высокой уверенности. Значение можно изменить.",
            Self::Typical => "Калибровка завершена. Установлено: «Обычно» — исправление при средней уверенности. Значение можно изменить.",
            Self::Bold => "Калибровка завершена. Установлено: «Смело» — исправление при более низкой уверенности. Значение можно изменить.",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Cautious => "Низкая уверенность — без изменений.",
            Self::Typical => "Исправление при средней уверенности.",
            Self::Bold => "Исправление при более низкой уверенности.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyCode {
    Pause,
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Letter(char),
    Digit(u8),
    F(u8),
    BothShifts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    pub key: HotkeyCode,
}

#[allow(non_upper_case_globals)]
impl Hotkey {
    pub const fn new(ctrl: bool, alt: bool, shift: bool, meta: bool, key: HotkeyCode) -> Self {
        Self { ctrl, alt, shift, meta, key }
    }

    pub const Pause: Self = Self::new(false, false, false, false, HotkeyCode::Pause);
    pub const ShiftShift: Self = Self::new(false, false, false, false, HotkeyCode::BothShifts);
    pub const CtrlAltSpace: Self = Self::new(true, true, false, false, HotkeyCode::Space);
    pub const CTRL_SHIFT_K: Self = Self::new(true, false, true, false, HotkeyCode::Letter('K'));
    pub const CTRL_SHIFT_V: Self = Self::new(true, false, true, false, HotkeyCode::Letter('V'));
    pub const CTRL_ALT_V: Self = Self::new(true, true, false, false, HotkeyCode::Letter('V'));
    pub const CTRL_ALT_Z: Self = Self::new(true, true, false, false, HotkeyCode::Letter('Z'));
    pub const CTRL_ALT_BACKSPACE: Self = Self::new(true, true, false, false, HotkeyCode::Backspace);
    pub const SHIFT_PAUSE: Self = Self::new(false, false, true, false, HotkeyCode::Pause);
    pub const BACKSPACE: Self = Self::new(false, false, false, false, HotkeyCode::Backspace);

    pub fn is_plain_backspace(self) -> bool {
        self == Self::BACKSPACE
    }

    pub fn is_both_shifts(self) -> bool {
        matches!(self.key, HotkeyCode::BothShifts)
    }

    pub fn matches(self, key: HotkeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> bool {
        !self.is_both_shifts()
            && self.key == key
            && self.ctrl == ctrl
            && self.alt == alt
            && self.shift == shift
            && self.meta == meta
    }

    pub fn matches_relaxed_shift(self, key: HotkeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> bool {
        self.matches(key, ctrl, alt, if self.shift { shift } else { false }, meta)
    }

    pub fn is_safe(self) -> bool {
        if self.is_both_shifts() || matches!(self.key, HotkeyCode::Pause | HotkeyCode::F(_) | HotkeyCode::Backspace) {
            return true;
        }
        self.ctrl || self.alt || self.meta
    }
}

impl Default for Hotkey {
    fn default() -> Self {
        if cfg!(target_os = "macos") {
            Hotkey::ShiftShift
        } else {
            Hotkey::Pause
        }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_both_shifts() {
            return f.write_str("Shift+Shift");
        }
        let mut out = String::new();
        if self.ctrl {
            out.push_str("Ctrl+");
        }
        if self.shift {
            out.push_str("Shift+");
        }
        if self.alt {
            out.push_str("Alt+");
        }
        if self.meta {
            out.push_str("Win+");
        }
        match self.key {
            HotkeyCode::Pause => out.push_str("Pause"),
            HotkeyCode::Space => out.push_str("Space"),
            HotkeyCode::Tab => out.push_str("Tab"),
            HotkeyCode::Enter => out.push_str("Enter"),
            HotkeyCode::Escape => out.push_str("Esc"),
            HotkeyCode::Backspace => out.push_str("Backspace"),
            HotkeyCode::Letter(c) => out.push(c.to_ascii_uppercase()),
            HotkeyCode::Digit(d) => out.push(char::from(b'0' + d)),
            HotkeyCode::F(n) => out.push_str(&format!("F{n}")),
            HotkeyCode::BothShifts => out.push_str("Shift"),
        }
        f.write_str(&out)
    }
}

impl FromStr for Hotkey {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let compact: String = s
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
            .collect::<String>()
            .to_ascii_lowercase();
        match compact.as_str() {
            "pause" | "break" | "pausebreak" => return Ok(Self::Pause),
            "shiftshift" | "shift+shift" => return Ok(Self::ShiftShift),
            "ctrlaltspace" | "ctrl+alt+space" | "ctrl+option+space" => return Ok(Self::CtrlAltSpace),
            _ => {}
        }

        let tokens: Vec<&str> = s
            .split(|c: char| c == '+' || c == '-')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.is_empty() {
            return Err(format!("unknown hotkey '{s}'"));
        }

        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut meta = false;
        let mut shift_count = 0usize;
        let mut key = None;
        for tok in &tokens {
            let t = tok.to_ascii_lowercase();
            match t.as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" | "option" => alt = true,
                "shift" => {
                    shift = true;
                    shift_count += 1;
                }
                "win" | "super" | "meta" | "cmd" | "command" => meta = true,
                "pause" | "break" => key = Some(HotkeyCode::Pause),
                "space" => key = Some(HotkeyCode::Space),
                "tab" => key = Some(HotkeyCode::Tab),
                "enter" | "return" => key = Some(HotkeyCode::Enter),
                "esc" | "escape" => key = Some(HotkeyCode::Escape),
                "backspace" | "bksp" => key = Some(HotkeyCode::Backspace),
                t if t.len() == 1 && t.as_bytes()[0].is_ascii_alphabetic() => {
                    key = Some(HotkeyCode::Letter((t.as_bytes()[0] as char).to_ascii_uppercase()));
                }
                t if t.len() == 1 && t.as_bytes()[0].is_ascii_digit() => {
                    key = Some(HotkeyCode::Digit(t.as_bytes()[0] - b'0'));
                }
                t if t.starts_with('f') => {
                    let n: u8 = t[1..].parse().map_err(|_| format!("unknown hotkey '{s}'"))?;
                    if !(1..=12).contains(&n) {
                        return Err(format!("unknown hotkey '{s}'"));
                    }
                    key = Some(HotkeyCode::F(n));
                }
                _ => return Err(format!("unknown hotkey '{s}'")),
            }
        }
        if shift_count >= 2 && key.is_none() {
            return Ok(Self::ShiftShift);
        }
        let Some(key) = key else {
            return Err(format!("unknown hotkey '{s}'"));
        };
        let hk = Self { ctrl, alt, shift, meta, key };
        if !hk.is_safe() {
            return Err(format!(
                "hotkey '{s}' would steal ordinary typing; add Ctrl, Alt or Win"
            ));
        }
        Ok(hk)
    }
}

impl Serialize for Hotkey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Hotkey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(de::Error::custom)
    }
}

pub fn default_exceptions() -> Vec<String> {
    [
        "keepass", "1password", "bitwarden", "lastpass", "dashlane", "enpass", "pass-", "seahorse",
        "com.apple.keychainaccess",
        "terminal", "konsole", "xterm", "alacritty", "kitty", "wezterm", "foot", "tilix", "terminator",
        "urxvt", "iterm", "warp", "ghostty", "putty", "mobaxterm", "cmd.exe", "powershell", "pwsh", "conhost",
        "windowsterminal", "mintty",
        "mstsc", "remmina", "vncviewer", "virtualbox", "vmware", "parallels",
        "steam_app_",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogoStyle {
    Beach,
    Artdeco,
    Ukiyoe,
    Poster,
    Porthole,
}

impl Default for LogoStyle {
    fn default() -> Self {
        Self::Beach
    }
}

impl LogoStyle {
    pub const ALL: [LogoStyle; 5] = [
        LogoStyle::Beach,
        LogoStyle::Artdeco,
        LogoStyle::Ukiyoe,
        LogoStyle::Poster,
        LogoStyle::Porthole,
    ];
}

impl<'de> Deserialize<'de> for LogoStyle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(match s.to_ascii_lowercase().as_str() {
            "beach" | "water" => LogoStyle::Beach,
            "artdeco" | "art_deco" => LogoStyle::Artdeco,
            "ukiyoe" => LogoStyle::Ukiyoe,
            "poster" => LogoStyle::Poster,
            "porthole" => LogoStyle::Porthole,
            _ => LogoStyle::Beach,
        })
    }
}

pub const CURRENT_WELCOME_GEN: u32 = 3;
pub const CURRENT_NOTICE_GEN: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionMode {
    #[default]
    All,
    NoCorrection,
    NoSwitch,
}

impl ExceptionMode {
    pub const ALL: [ExceptionMode; 3] = [ExceptionMode::NoCorrection, ExceptionMode::NoSwitch, ExceptionMode::All];

    pub fn corrects(self) -> bool {
        self == ExceptionMode::NoSwitch
    }

    pub fn switches(self) -> bool {
        self == ExceptionMode::NoCorrection
    }

    pub fn label(self) -> &'static str {
        match self {
            ExceptionMode::All => "Отключить всё",
            ExceptionMode::NoCorrection => "Отключить исправление",
            ExceptionMode::NoSwitch => "Отключить смену раскладки",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ExceptionMode::All => "всё",
            ExceptionMode::NoCorrection => "без исправления",
            ExceptionMode::NoSwitch => "без смены раскладки",
        }
    }
}

fn entry_matches(entry: &str, app_id: &str) -> bool {
    if entry.is_empty() {
        return false;
    }
    let a = app_id.to_lowercase();
    let exe = exe_name(app_id);
    let el = entry.to_lowercase();
    a.contains(&el) || (!exe.is_empty() && exe_name(entry) == exe)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub apps: BTreeMap<String, Lang>,
    pub auto_learn: bool,
    pub autocorrect: bool,
    #[serde(default = "default_convert_single_letters")]
    pub convert_single_letters: bool,
    #[serde(default = "default_true")]
    pub fix_typos: bool,
    pub exception_apps: Vec<String>,
    #[serde(default)]
    pub exception_modes: BTreeMap<String, ExceptionMode>,
    pub hotkey: Hotkey,
    #[serde(default = "default_summon_hotkey")]
    pub summon_hotkey: Hotkey,
    pub skip_urls_emails: bool,
    pub skip_tokens_with_digits: bool,
    pub min_word_len: usize,
    pub vault_idle_minutes: u32,
    #[serde(default)]
    pub custom_words: Vec<String>,
    #[serde(default)]
    pub light_theme: bool,
    #[serde(default = "default_skin")]
    pub skin: String,
    #[serde(default, alias = "logo_style")]
    pub logo: LogoStyle,
    #[serde(default)]
    pub hide_welcome: bool,
    #[serde(default)]
    pub welcome_gen: u32,
    #[serde(default)]
    pub app_launches: BTreeMap<String, u32>,
    #[serde(default)]
    pub hidden_apps: Vec<String>,
    #[serde(default = "default_undo_hotkey")]
    pub undo_hotkey: Hotkey,
    #[serde(default = "default_true")]
    pub undo_on_backspace: bool,
    #[serde(default)]
    pub pick_mode: PickMode,
    #[serde(default = "default_undo_key")]
    pub undo_key: Hotkey,
    #[serde(default)]
    pub never_correct: Vec<String>,
    #[serde(default)]
    pub typo_level: TypoLevel,
    #[serde(default)]
    pub never_typo_fix: Vec<String>,
    #[serde(default)]
    pub undone_once: Vec<String>,
    #[serde(default = "default_true")]
    pub use_context: bool,
    #[serde(default = "default_true")]
    pub fix_missing_spaces: bool,
    #[serde(default)]
    pub run_as_admin: bool,
    #[serde(default)]
    pub pause_hotkey: Option<Hotkey>,
    #[serde(default = "default_dict_hotkey")]
    pub dict_hotkey: Option<Hotkey>,
    #[serde(default)]
    pub summon_hotkey_user_set: bool,
    #[serde(default)]
    pub notice_gen: u32,
    #[serde(default)]
    pub summon_migrated: bool,
    #[serde(default)]
    pub boldness: Boldness,
    #[serde(default)]
    pub vault_copy_external: Option<std::path::PathBuf>,
    #[serde(default)]
    pub vault_copy_cloud: Option<std::path::PathBuf>,
    #[serde(default)]
    pub vault_copies_synced_unix: Option<u64>,
    #[serde(default)]
    pub copies_stale_dismissed_unix: Option<u64>,
    #[serde(default)]
    pub copies_stale_dismissed_hash: Option<String>,
    #[serde(default)]
    pub paused: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            apps: BTreeMap::new(),
            auto_learn: true,
            autocorrect: true,
            convert_single_letters: default_convert_single_letters(),
            fix_typos: true,
            exception_apps: default_exceptions(),
            exception_modes: BTreeMap::new(),
            hotkey: Hotkey::default(),
            summon_hotkey: default_summon_hotkey(),
            skip_urls_emails: true,
            skip_tokens_with_digits: true,
            min_word_len: 2,
            vault_idle_minutes: 10,
            custom_words: Vec::new(),
            light_theme: false,
            skin: default_skin(),
            logo: LogoStyle::default(),
            hide_welcome: false,
            welcome_gen: 0,
            app_launches: BTreeMap::new(),
            hidden_apps: Vec::new(),
            undo_hotkey: default_undo_hotkey(),
            undo_on_backspace: true,
            dict_hotkey: default_dict_hotkey(),
            pick_mode: PickMode::default(),
            undo_key: default_undo_key(),
            never_correct: Vec::new(),
            typo_level: TypoLevel::default(),
            never_typo_fix: Vec::new(),
            undone_once: Vec::new(),
            use_context: true,
            fix_missing_spaces: true,
            run_as_admin: false,
            pause_hotkey: None,
            summon_hotkey_user_set: false,
            notice_gen: 0,
            summon_migrated: false,
            boldness: Boldness::default(),
            vault_copy_external: None,
            vault_copy_cloud: None,
            vault_copies_synced_unix: None,
            copies_stale_dismissed_unix: None,
            copies_stale_dismissed_hash: None,
            paused: false,
        }
    }
}

fn default_skin() -> String {
    "classic".to_owned()
}

fn default_convert_single_letters() -> bool {
    true
}

fn default_undo_hotkey() -> Hotkey {
    Hotkey::BACKSPACE
}

fn default_dict_hotkey() -> Option<Hotkey> {
    Some(Hotkey::new(true, true, false, false, HotkeyCode::Letter('d')))
}

fn default_undo_key() -> Hotkey {
    Hotkey::BACKSPACE
}

fn default_true() -> bool {
    true
}

fn default_summon_hotkey() -> Hotkey {
    if cfg!(target_os = "macos") {
        Hotkey::CTRL_SHIFT_V
    } else {
        Hotkey::CTRL_ALT_V
    }
}

const LEGACY_MIGRATE_FILES: &[&str] = &["config.json", "vault.bin", "typed.chk"];

fn migrate_legacy_dir(old_dir: &Path, new_dir: &Path) {
    if !old_dir.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(new_dir);
    for name in LEGACY_MIGRATE_FILES {
        let src = old_dir.join(name);
        let dst = new_dir.join(name);
        if src.exists() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

impl Config {
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os("LAYOUT_KEEPER_CONFIG") {
            return PathBuf::from(p);
        }
        match dirs::config_dir() {
            Some(base) => {
                let new_dir = base.join("typed");
                migrate_legacy_dir(&base.join("layout-keeper"), &new_dir);
                new_dir.join("config.json")
            }
            None => {
                let new_path = PathBuf::from("typed.json");
                let old_path = PathBuf::from("layout-keeper.json");
                if !new_path.exists() && old_path.exists() {
                    let _ = std::fs::copy(&old_path, &new_path);
                }
                new_path
            }
        }
    }

    pub fn load_or_create(path: &Path) -> io::Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(s) => match Self::from_json(&s) {
                Ok(c) => Ok(c),
                Err(e) => {
                    log::error!("config {} is invalid ({e}); keeping a copy as config.bad.json", path.display());
                    Self::quarantine(path);
                    let bak = path.with_extension("json.bak");
                    if let Some(c) = std::fs::read_to_string(&bak).ok().and_then(|b| Self::from_json(&b).ok()) {
                        log::warn!("restored settings from {}", bak.display());
                        return Ok(c);
                    }
                    let mut c = Config::default();
                    c.notice_gen = CURRENT_NOTICE_GEN;
                    Ok(c)
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut c = Config::default();
                c.notice_gen = CURRENT_NOTICE_GEN;
                c.save(path)?;
                Ok(c)
            }
            Err(e) => Err(e),
        }
    }

    pub fn quarantine(path: &Path) {
        let bad = path.with_file_name("config.bad.json");
        let target = if bad.exists() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            path.with_file_name(format!("config.bad.{stamp}.json"))
        } else {
            bad
        };
        if let Err(e) = std::fs::copy(path, &target) {
            log::error!("cannot back up invalid config to {}: {e}", target.display());
        }
    }

    pub fn from_json(s: &str) -> io::Result<Config> {
        let mut c: Config = serde_json::from_str(s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        c.dedupe_app_lists();
        c.apply_summon_migration();
        Ok(c)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("config serializes")
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_text(path, &self.to_json())
    }

    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    pub fn save_merged(&mut self, path: &Path, synced: &mut serde_json::Value) -> io::Result<String> {
        let _guard = FileLock::acquire(path).ok_or_else(|| io::Error::new(io::ErrorKind::WouldBlock, "config file is locked by another Typed process"))?;
        let theirs_text = std::fs::read_to_string(path).ok();
        let theirs = theirs_text.as_deref().and_then(|t| Config::from_json(t).ok());
        let mine = self.snapshot();
        let merged = match &theirs {
            Some(t) => {
                let base = if synced.is_null() { t.snapshot() } else { synced.clone() };
                let v = merge_values(Some(&base), Some(&mine), Some(&t.snapshot())).unwrap_or(mine.clone());
                Config::from_json(&v.to_string()).unwrap_or_else(|_| self.clone())
            }
            None => self.clone(),
        };
        let text = merged.to_json();
        if theirs_text.as_deref() != Some(text.as_str()) {
            write_text(path, &text)?;
        }
        *synced = merged.snapshot();
        *self = merged;
        Ok(text)
    }

    pub fn is_exception(&self, app_id: &str) -> bool {
        self.exception_apps.iter().any(|e| entry_matches(e, app_id))
    }

    pub fn exception_mode(&self, app_id: &str) -> Option<ExceptionMode> {
        let e = self.exception_apps.iter().find(|e| entry_matches(e, app_id))?;
        Some(self.exception_modes.get(&e.to_lowercase()).copied().unwrap_or_default())
    }

    pub fn set_exception_mode(&mut self, app_id: &str, mode: ExceptionMode) -> bool {
        let Some(e) = self.exception_apps.iter().find(|e| entry_matches(e, app_id)).cloned() else {
            return false;
        };
        let key = e.to_lowercase();
        let changed = if mode == ExceptionMode::All {
            self.exception_modes.remove(&key).is_some()
        } else {
            self.exception_modes.insert(key, mode) != Some(mode)
        };
        if mode != ExceptionMode::NoCorrection {
            self.remove_app(&e);
        }
        changed
    }

    pub fn add_exception_mode(&mut self, app_id: &str, mode: ExceptionMode) -> bool {
        let added = self.add_exception(app_id);
        let set = self.set_exception_mode(app_id, mode);
        added || set
    }

    pub fn layout_for(&self, app_id: &str) -> Option<Lang> {
        let id = normalize_app_id(app_id);
        if let Some(l) = self.apps.get(&id) {
            return Some(*l);
        }
        let exe = exe_name(&id);
        if exe.is_empty() {
            return None;
        }
        self.apps.iter().find(|(k, _)| exe_name(k) == exe).map(|(_, l)| *l)
    }

    pub fn set_layout(&mut self, app_id: &str, lang: Lang) -> bool {
        let key = storage_app_id(app_id);
        let exe = exe_name(&key);
        let mut changed = false;
        if !exe.is_empty() {
            let drop: Vec<String> = self
                .apps
                .keys()
                .filter(|k| *k != &key && exe_name(k) == exe)
                .cloned()
                .collect();
            for k in drop {
                self.apps.remove(&k);
                changed = true;
            }
        }
        changed | (self.apps.insert(key, lang) != Some(lang))
    }

    pub fn prefer_app_path(&mut self, app_id: &str) -> bool {
        let key = storage_app_id(app_id);
        if !is_path_id(&key) {
            return false;
        }
        let exe = exe_name(&key);
        if exe.is_empty() {
            return false;
        }
        let mut changed = false;
        let app_keys: Vec<String> = self
            .apps
            .keys()
            .filter(|k| exe_name(k) == exe && *k != &key)
            .cloned()
            .collect();
        for k in app_keys {
            if let Some(lang) = self.apps.remove(&k) {
                self.apps.insert(key.clone(), lang);
                changed = true;
            }
        }
        if self.apps.contains_key(&exe) && exe != key {
            if let Some(lang) = self.apps.remove(&exe) {
                self.apps.insert(key.clone(), lang);
                changed = true;
            }
        }
        let exc_keys: Vec<String> = self
            .exception_apps
            .iter()
            .filter(|e| exe_name(e) == exe && *e != &key)
            .cloned()
            .collect();
        if !exc_keys.is_empty() {
            self.exception_apps.retain(|e| exe_name(e) != exe);
            self.exception_apps.push(key);
            changed = true;
        }
        changed
    }

    pub fn is_user_hidden(&self, app_id: &str) -> bool {
        let id = normalize_app_id(app_id);
        let exe = exe_name(&id);
        self.hidden_apps.iter().any(|h| *h == id || (!exe.is_empty() && exe_name(h) == exe))
    }

    pub fn set_user_hidden(&mut self, app_id: &str, hidden: bool) -> bool {
        let id = normalize_app_id(app_id);
        let exe = exe_name(&id);
        let had = self.is_user_hidden(&id);
        if hidden && !had {
            self.hidden_apps.push(id);
            true
        } else if !hidden && had {
            self.hidden_apps.retain(|h| *h != id && (exe.is_empty() || exe_name(h) != exe));
            true
        } else {
            false
        }
    }

    pub fn remove_app(&mut self, app_id: &str) -> bool {
        let id = normalize_app_id(app_id);
        let exe = exe_name(&id);
        let keys: Vec<String> = self
            .apps
            .keys()
            .filter(|k| *k == &id || (!exe.is_empty() && exe_name(k) == exe))
            .cloned()
            .collect();
        let mut changed = false;
        for k in &keys {
            self.app_launches.remove(k);
            self.hidden_apps.retain(|h| h != k && (exe.is_empty() || exe_name(h) != exe));
            changed |= self.apps.remove(k).is_some();
        }
        changed
    }

    pub fn add_exception(&mut self, app_id: &str) -> bool {
        let key = storage_app_id(app_id);
        if key.is_empty() {
            return false;
        }
        let exe = exe_name(&key);
        let changed = self.remove_app(&key);
        if self.exception_apps.iter().any(|e| {
            e.eq_ignore_ascii_case(&key) || (!exe.is_empty() && exe_name(e) == exe)
        }) {
            return changed;
        }
        self.exception_apps.push(key);
        true
    }

    pub fn remove_exception(&mut self, app_id: &str) -> bool {
        let id = normalize_app_id(app_id);
        let exe = exe_name(&id);
        let before = self.exception_apps.len();
        self.exception_apps.retain(|e| {
            e.to_lowercase() != id && (exe.is_empty() || exe_name(e) != exe)
        });
        self.prune_modes();
        self.exception_apps.len() != before
    }

    fn prune_modes(&mut self) {
        let keep: Vec<String> = self.exception_apps.iter().map(|e| e.to_lowercase()).collect();
        self.exception_modes.retain(|k, m| *m != ExceptionMode::All && keep.contains(k));
    }

    pub fn dedupe_app_lists(&mut self) {
        let mut apps: BTreeMap<String, Lang> = BTreeMap::new();
        for (k, lang) in std::mem::take(&mut self.apps) {
            let key = storage_app_id(&k);
            if key.is_empty() {
                continue;
            }
            let exe = exe_name(&key);
            if !exe.is_empty() {
                if let Some(existing) = apps.keys().find(|e| exe_name(e) == exe).cloned() {
                    if is_path_id(&key) && !is_path_id(&existing) {
                        apps.remove(&existing);
                        apps.insert(key, lang);
                    } else {
                        apps.insert(existing, lang);
                    }
                    continue;
                }
            }
            apps.insert(key, lang);
        }
        let mut seen = std::collections::HashSet::new();
        let mut exceptions: Vec<String> = Vec::new();
        for e in std::mem::take(&mut self.exception_apps) {
            if e.trim().is_empty() {
                continue;
            }
            let key = storage_app_id(&e);
            let exe = exe_name(&key);
            let dedupe_key = if exe.is_empty() { key.clone() } else { exe };
            if let Some(i) = exceptions.iter().position(|old| {
                let oe = exe_name(old);
                (!oe.is_empty() && oe == exe_name(&key)) || old == &key
            }) {
                if is_path_id(&key) && !is_path_id(&exceptions[i]) {
                    exceptions[i] = key;
                }
                continue;
            }
            if !seen.insert(dedupe_key) {
                continue;
            }
            exceptions.push(key);
        }
        apps.retain(|k, _| {
            let exe = exe_name(k);
            !exceptions.iter().any(|e| {
                let same = (!exe.is_empty() && exe_name(e) == exe) || e.eq_ignore_ascii_case(k);
                same && self.exception_modes.get(&e.to_lowercase()).copied().unwrap_or_default() != ExceptionMode::NoCorrection
            })
        });
        let old_modes = std::mem::take(&mut self.exception_modes);
        self.apps = apps;
        self.exception_apps = exceptions;
        for (k, m) in old_modes {
            if m == ExceptionMode::All {
                continue;
            }
            if let Some(e) = self.exception_apps.iter().find(|e| entry_matches(e, &k)).cloned() {
                self.exception_modes.entry(e.to_lowercase()).or_insert(m);
            }
        }
    }

    pub fn launch_count(&self, app_id: &str) -> u32 {
        self.app_launches.get(&normalize_app_id(app_id)).copied().unwrap_or(0)
    }

    pub fn record_launch(&mut self, app_id: &str) -> u32 {
        let id = normalize_app_id(app_id);
        let entry = self.app_launches.entry(id).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry
    }

    pub fn apply_summon_migration(&mut self) -> bool {
        if cfg!(target_os = "macos") {
            return false;
        }
        if !self.summon_hotkey_user_set && self.summon_hotkey == Hotkey::CTRL_SHIFT_V {
            self.summon_hotkey = Hotkey::CTRL_ALT_V;
            self.summon_migrated = true;
            true
        } else {
            false
        }
    }

    pub fn wants_summon_notice(&self) -> bool {
        if cfg!(target_os = "macos") {
            return false;
        }
        self.summon_migrated && self.notice_gen < CURRENT_NOTICE_GEN
    }

    pub fn dismiss_summon_notice(&mut self) {
        self.notice_gen = CURRENT_NOTICE_GEN;
    }

    pub fn revert_summon_hotkey(&mut self) {
        self.summon_hotkey = Hotkey::CTRL_SHIFT_V;
        self.summon_hotkey_user_set = true;
        self.notice_gen = CURRENT_NOTICE_GEN;
    }

    pub fn mark_summon_user_set(&mut self) {
        self.summon_hotkey_user_set = true;
    }

    pub fn engine_options(&self) -> EngineOptions {
        EngineOptions {
            autocorrect: self.autocorrect,
            preferred_lang: None,
            skip_urls_emails: self.skip_urls_emails,
            skip_tokens_with_digits: self.skip_tokens_with_digits,
            user_words: crate::userdict::UserWords::from_words(&self.custom_words),
            fix_typos: self.fix_typos,
            never_correct: self.never_correct.iter().map(|w| crate::engine::never_key(w)).filter(|w| !w.is_empty()).collect(),
            never_typo: self.never_typo_fix.iter().map(|w| crate::engine::never_key(w)).filter(|w| !w.is_empty()).collect(),
            undone_once: self.undone_once.iter().cloned().collect(),
            undo_on_backspace: self.undo_on_backspace,
            boldness: self.boldness,
        }
    }

    pub fn learns_layouts(&self) -> bool {
        true
    }

    pub fn add_never_typo(&mut self, word: &str) -> bool {
        let key = crate::engine::never_key(word);
        if key.is_empty() || self.never_typo_fix.iter().any(|w| crate::engine::never_key(w) == key) {
            return false;
        }
        self.never_typo_fix.push(key);
        true
    }

    pub fn apply_learn(&mut self, l: &crate::engine::Learned) -> bool {
        use crate::engine::Learned;
        match l {
            Learned::NeverCorrect(w) => {
                let key = crate::engine::never_key(w);
                self.undone_once.retain(|u| u != &key);
                self.add_never_correct(w)
            }
            Learned::NeverTypo(w) => {
                let key = format!("typo:{}", crate::engine::never_key(w));
                self.undone_once.retain(|u| u != &key);
                self.add_never_typo(w)
            }
            Learned::UndoneOnce(key) => {
                if self.undone_once.contains(key) {
                    return false;
                }
                self.undone_once.push(key.clone());
                if self.undone_once.len() > UNDONE_ONCE_MAX {
                    self.undone_once.remove(0);
                }
                true
            }
        }
    }

    pub fn add_never_correct(&mut self, word: &str) -> bool {
        let key = crate::engine::never_key(word);
        if key.is_empty() || self.never_correct.iter().any(|w| crate::engine::never_key(w) == key) {
            return false;
        }
        self.never_correct.push(key);
        true
    }
}

pub const UNDONE_ONCE_MAX: usize = 200;

pub fn normalize_app_id(id: &str) -> String {
    id.trim().to_lowercase()
}

pub fn exe_name(id: &str) -> String {
    let t = id.trim().trim_end_matches(['/', '\\']);
    t.rsplit(['/', '\\']).next().unwrap_or(t).to_lowercase()
}

fn is_path_id(id: &str) -> bool {
    id.contains('/') || id.contains('\\')
}

/// Basename of a path, otherwise the normalised id (bundle id, WM_CLASS, bare exe).
/// Used for matching; storage uses [`storage_app_id`] so icon extraction can keep the path.
pub fn canonical_app_id(id: &str) -> String {
    let n = normalize_app_id(id);
    if is_path_id(&n) {
        exe_name(&n)
    } else {
        n
    }
}

/// Id stored in `apps` / `exception_apps`: keep a full path when we have one,
/// otherwise the normalised bare id.
pub fn storage_app_id(id: &str) -> String {
    let n = normalize_app_id(id);
    n.trim_end_matches(['/', '\\']).to_string()
}

pub fn is_path_app_id(id: &str) -> bool {
    is_path_id(id)
}

#[cfg(test)]
mod exception_mode_tests {
    use super::*;

    #[test]
    fn old_config_entries_mean_all() {
        let c = Config::from_json(r#"{"exception_apps":["foo.exe"]}"#).unwrap();
        assert_eq!(c.exception_mode("C:\\x\\foo.exe"), Some(ExceptionMode::All));
        assert_eq!(c.exception_mode("bar.exe"), None);
    }

    #[test]
    fn modes_roundtrip_and_follow_removal() {
        let mut c = Config::default();
        c.add_exception_mode("foo.exe", ExceptionMode::NoSwitch);
        let back = Config::from_json(&c.to_json()).unwrap();
        assert_eq!(back.exception_mode("foo.exe"), Some(ExceptionMode::NoSwitch));
        assert!(c.set_exception_mode("foo.exe", ExceptionMode::NoCorrection));
        assert_eq!(c.exception_mode("foo.exe"), Some(ExceptionMode::NoCorrection));
        c.remove_exception("foo.exe");
        assert!(c.exception_modes.is_empty());
    }
}

#[cfg(test)]
mod persist_tests {
    use super::*;

    #[test]
    fn full_roundtrip_through_disk() {
        let dir = std::env::temp_dir().join(format!("typed-persist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.json");
        let mut c = Config::load_or_create(&path).unwrap();
        c.set_layout("C:\\Program Files\\Telegram\\telegram.exe", Lang::Ru);
        c.set_layout("notepad.exe", Lang::En);
        c.add_exception_mode("void.exe", ExceptionMode::NoCorrection);
        c.add_exception_mode("C:\\Games\\game.exe", ExceptionMode::NoSwitch);
        c.add_exception("all.exe");
        c.save(&path).unwrap();
        let back = Config::load_or_create(&path).unwrap();
        assert_eq!(back.apps, c.apps);
        assert_eq!(back.exception_apps, c.exception_apps);
        assert_eq!(back.exception_modes, c.exception_modes);
        assert_eq!(back.exception_mode("void.exe"), Some(ExceptionMode::NoCorrection));
        assert_eq!(back.exception_mode("game.exe"), Some(ExceptionMode::NoSwitch));
        assert_eq!(back.exception_mode("all.exe"), Some(ExceptionMode::All));
        assert_eq!(back.layout_for("telegram.exe"), Some(Lang::Ru));
        c.add_exception_mode("second.exe", ExceptionMode::NoCorrection);
        c.save(&path).unwrap();
        let again = Config::load_or_create(&path).unwrap();
        assert_eq!(again.exception_modes, c.exception_modes);
        assert!(dir.join("config.json.bak").exists());
        assert!(std::fs::read_dir(&dir).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn invalid_file_is_backed_up_not_overwritten_by_defaults() {
        let dir = std::env::temp_dir().join(format!("typed-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{ not json").unwrap();
        let c = Config::load_or_create(&path).unwrap();
        assert!(c.apps.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
        assert_eq!(std::fs::read_to_string(dir.join("config.bad.json")).unwrap(), "{ not json");
    }

    #[test]
    fn invalid_file_restores_from_backup() {
        let dir = std::env::temp_dir().join(format!("typed-bak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.json");
        let mut c = Config::default();
        c.add_exception_mode("void.exe", ExceptionMode::NoCorrection);
        c.save(&path).unwrap();
        c.set_layout("a.exe", Lang::Ru);
        c.save(&path).unwrap();
        std::fs::write(&path, "garbage").unwrap();
        let back = Config::load_or_create(&path).unwrap();
        assert_eq!(back.exception_mode("void.exe"), Some(ExceptionMode::NoCorrection));
    }
}

fn write_text(path: &Path, data: &str) -> io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
    }
    if let Ok(old) = std::fs::read_to_string(path) {
        if serde_json::from_str::<serde_json::Value>(&old).is_ok() && old != data {
            let _ = std::fs::write(path.with_extension("json.bak"), old);
        }
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
    }
    let mut renamed = false;
    for attempt in 0..8u64 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => {
                renamed = true;
                break;
            }
            Err(e) => {
                log::warn!("config rename attempt {attempt} failed: {e}");
                std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
            }
        }
    }
    if !renamed {
        let r = std::fs::write(path, data);
        let _ = std::fs::remove_file(&tmp);
        r?;
    }
    match std::fs::read_to_string(path) {
        Ok(back) if back == data => Ok(()),
        _ => {
            std::fs::write(path, data)?;
            match std::fs::read_to_string(path) {
                Ok(back) if back == data => Ok(()),
                _ => Err(io::Error::new(io::ErrorKind::Other, "config file did not keep the written text")),
            }
        }
    }
}

struct FileLock(Option<PathBuf>);

impl FileLock {
    fn acquire(path: &Path) -> Option<FileLock> {
        let lock = path.with_extension("json.lock");
        if let Some(dir) = lock.parent() {
            if !dir.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(dir);
            }
        }
        for _ in 0..400 {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
                Ok(_) => return Some(FileLock(Some(lock))),
                Err(_) => {
                    let stale = std::fs::metadata(&lock)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > std::time::Duration::from_secs(5));
                    if stale {
                        let _ = std::fs::remove_file(&lock);
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                }
            }
        }
        None
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn merge_values(
    base: Option<&serde_json::Value>,
    mine: Option<&serde_json::Value>,
    theirs: Option<&serde_json::Value>,
) -> Option<serde_json::Value> {
    use serde_json::Value;
    if mine == base {
        return theirs.cloned();
    }
    if theirs == base || mine == theirs {
        return mine.cloned();
    }
    match (mine, theirs) {
        (Some(Value::Object(m)), Some(Value::Object(t))) => {
            let empty = serde_json::Map::new();
            let b = match base {
                Some(Value::Object(b)) => b,
                _ => &empty,
            };
            let mut keys: Vec<&String> = m.keys().chain(t.keys()).chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            let mut out = serde_json::Map::new();
            for k in keys {
                if let Some(v) = merge_values(b.get(k), m.get(k), t.get(k)) {
                    out.insert(k.clone(), v);
                }
            }
            Some(Value::Object(out))
        }
        (Some(Value::Array(m)), Some(Value::Array(t))) if m.iter().chain(t.iter()).all(|v| !v.is_array() && !v.is_object()) => {
            let empty = Vec::new();
            let b = match base {
                Some(Value::Array(b)) => b,
                _ => &empty,
            };
            let mut out: Vec<Value> = t.iter().filter(|v| !(b.contains(v) && !m.contains(v))).cloned().collect();
            for v in m {
                if !b.contains(v) && !out.contains(v) {
                    out.push(v.clone());
                }
            }
            Some(Value::Array(out))
        }
        _ => mine.cloned(),
    }
}
