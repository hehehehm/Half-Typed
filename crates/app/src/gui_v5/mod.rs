mod calib;
mod copies;
mod import;
mod kdbx;
mod recovery;
mod theme;
mod ui;
mod pages;
mod v17;
mod field;
mod editorial;
pub mod skins;
mod shell;

pub use calib::Calib;
pub use copies::{copies_stale, inspect as inspect_copies, stale_reason};
pub use theme::{toggle_row as v5_toggle_row, Palette, ACC as V5_ACC, TRAY_SIZE, WIN, WIN_MIN};
use layout_keeper_core::Boldness;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    pub typed: String,
    pub fixed: String,
    pub app: String,
    pub undone: bool,
    pub at: u64,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultPane {
    Main,
    Copies,
    Recovery,
    Import,
    RecoverUnlock,
}

impl Default for VaultPane {
    fn default() -> Self {
        Self::Main
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMedia {
    Drive,
    Paper,
}

impl Default for KeyMedia {
    fn default() -> Self {
        Self::Drive
    }
}

pub struct RecoveryUi {
    pub media: KeyMedia,
    pub pin_on: bool,
    pub pin: String,
    pub saved: bool,
    pub totp_secret: Vec<u8>,
    pub totp_input: String,
    pub totp_ok: bool,
    pub paper: String,
    pub secret: Vec<u8>,
    pub drive: Option<std::path::PathBuf>,
    pub drive_hold: bool,
    pub recover_key: Option<std::path::PathBuf>,
    pub recover_file_mode: bool,
    pub generated: bool,
    pub recover_step: u8,
    pub recover_pin: String,
    pub recover_paper: String,
    pub recover_totp: String,
    pub new_master: String,
    pub offer_new_master: bool,
}

impl Default for RecoveryUi {
    fn default() -> Self {
        Self {
            media: KeyMedia::Drive,
            pin_on: true,
            pin: String::new(),
            saved: false,
            totp_secret: Vec::new(),
            totp_input: String::new(),
            totp_ok: false,
            paper: String::new(),
            secret: Vec::new(),
            drive: None,
            drive_hold: false,
            recover_key: None,
            recover_file_mode: true,
            generated: false,
            recover_step: 0,
            recover_pin: String::new(),
            recover_paper: String::new(),
            recover_totp: String::new(),
            new_master: String::new(),
            offer_new_master: false,
        }
    }
}

pub struct ImportUi {
    pub path: Option<std::path::PathBuf>,
    pub format: import::Format,
    pub preview: Option<import::Preview>,
    pub asked_delete: bool,
    pub kdbx_pass: String,
    pub done_count: Option<usize>,
}

impl Default for ImportUi {
    fn default() -> Self {
        Self {
            path: None,
            format: import::Format::Bitwarden,
            preview: None,
            asked_delete: false,
            kdbx_pass: String::new(),
            done_count: None,
        }
    }
}

pub struct Ui5 {
    pub wizard_step: u8,
    pub trial: String,
    pub trial_ok: bool,
    pub calib: Calib,
    pub vault_pane: VaultPane,
    pub recovery: RecoveryUi,
    pub import: ImportUi,
    pub corrections: Vec<Correction>,
    pub today: crate::recent::Today,
    pub show_pass: bool,
    pub toast: Option<(String, String, std::time::Instant)>,
    pub copies_dismissed: bool,
    pub tray_open: bool,
    pub vault_search: String,
    pub popup_sel: usize,
    pub popup_ticks: u8,
    pub search_focus: bool,
    pub popup_recover: bool,
    pub popup_mode: u8,
    pub search_open: bool,
    pub master_unlock: bool,
    pub copy_note: String,
    pub altgr_note: Option<String>,
    pub osc_layouts: Vec<(std::time::Instant, layout_keeper_core::Lang)>,
    pub osc_fixes: Vec<(std::time::Instant, bool)>,
    pub osc_last_fixes: u32,
    pub osc_last_typos: u32,
    pub osc_last_corr_len: usize,
}

impl Default for Ui5 {
    fn default() -> Self {
        Self {
            wizard_step: 0,
            trial: String::new(),
            trial_ok: false,
            calib: Calib::default(),
            vault_pane: VaultPane::Main,
            recovery: RecoveryUi::default(),
            import: ImportUi::default(),
            corrections: Vec::new(),
            today: crate::recent::Today::default(),
            show_pass: false,
            toast: None,
            copies_dismissed: false,
            tray_open: false,
            vault_search: String::new(),
            popup_sel: 0,
            popup_ticks: 0,
            search_focus: true,
            popup_recover: false,
            popup_mode: 0,
            search_open: false,
            master_unlock: false,
            copy_note: String::new(),
            altgr_note: None,
            osc_layouts: Vec::new(),
            osc_fixes: Vec::new(),
            osc_last_fixes: 0,
            osc_last_typos: 0,
            osc_last_corr_len: 0,
        }
    }
}

impl Ui5 {
    pub(in crate::gui) fn ensure_recovery_secret(&mut self) {
        if !self.recovery.generated {
            let s = recovery::generate_secret();
            self.recovery.secret = s.to_vec();
            self.recovery.paper = recovery::encode_paper(&s);
            self.recovery.totp_secret = recovery::generate_totp_secret().to_vec();
            self.recovery.generated = true;
        }
    }
}

pub fn needs_permission_step() -> bool {
    cfg!(target_os = "macos") && !crate::platform::accessibility_trusted()
}

pub fn summon_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Ctrl+Shift+V"
    } else {
        "Ctrl+Alt+V"
    }
}

pub const WIZARD_TITLES: [&str; 5] = ["Что делает", "Разрешение", "Клавиши", "Смелость", "Сейф"];

pub fn trial_apply(text: &mut String) -> bool {
    let engine = layout_keeper_core::Engine::new(layout_keeper_core::EngineOptions {
        fix_typos: true,
        ..Default::default()
    });
    let ends = text.ends_with(' ') || text.ends_with('.') || text.ends_with(',') || text.ends_with('?') || text.ends_with('!');
    if !ends {
        return false;
    }
    let punct = text.chars().last().unwrap();
    let body = &text[..text.len() - punct.len_utf8()];
    let Some(word) = body.split_whitespace().last() else { return false };
    match engine.decide(word) {
        layout_keeper_core::Decision::Convert { text: to, .. } => {
            let prefix_len = body.len() - word.len();
            let mut n = body[..prefix_len].to_string();
            n.push_str(&to);
            n.push(punct);
            *text = n;
            true
        }
        _ => false,
    }
}
