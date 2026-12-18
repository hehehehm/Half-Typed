
use crate::brand::{APP_NAME, PANEL_TITLE, POPUP_TITLE, WINDOW_TITLE};
use crate::platform;
use eframe::egui;
use layout_keeper_core::{Config, Hotkey, HotkeyCode, Lang, LogoStyle, TypoLevel};
use crate::icons::{basename, delete_icon_button, IconCache};
use crate::ui_style as st;
use layout_keeper_core::userdict;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[derive(Default, Clone)]
struct Focus {
    app: Option<String>,
    layout: Option<Lang>,
    title: Option<String>,
    domain: Option<String>,
}

pub(crate) fn is_self(app: &str) -> bool {
    let a = app.to_lowercase();
    let name = basename(app).to_lowercase();
    if name.contains("layout-keeper")
        || name.contains("layout_keeper")
        || name.contains("layoutkeeper")
        || name == "typed"
        || name == "typed.exe"
        || a == "app.layoutkeeper"
    {
        return true;
    }
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_lowercase())
        .is_some_and(|p| p == a)
}

const IDLE_FRAME: Duration = Duration::from_millis(250);
const UNDO_DELETE_FOR: Duration = Duration::from_secs(4);

enum PendingDelete {
    Program { id: String, lang: Lang },
    Exception { id: String },
}

const HOME_INNER: [f32; 2] = [920.0, 650.0];
const SECTION_INNER: [f32; 2] = [920.0, 620.0];

pub(crate) fn hide_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
}

pub(crate) fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

struct App {
    path: PathBuf,
    cfg: Config,
    config_text: Option<String>,
    synced: serde_json::Value,
    unsaved: bool,
    last_check: Instant,
    focus: Arc<Mutex<Focus>>,
    status: String,
    qr: std::collections::HashMap<&'static str, egui::TextureHandle>,
    app_draft: String,
    app_mode: AppMode,
    apps_pane: AppsPane,
    tab: Tab,
    vault: crate::vault_ui::VaultUi,
    capturing_hotkey: Option<HotkeySlot>,
    word_draft: String,
    icons: IconCache,
    grow_for_section: bool,
    content_overflow: f32,
    tray: Option<crate::tray::TrayHandle>,
    allow_close: bool,
    ui_visible: bool,
    chrome_ready: bool,
    last_idle_frame: Instant,
    idle_frames: u64,
    welcome_open: bool,
    welcome_dont_show: bool,
    pending_delete: Option<(PendingDelete, Instant)>,
    app_draft_focus: bool,
    logo_textures: [Option<egui::TextureHandle>; 5],
    logo_fade_textures: [Option<egui::TextureHandle>; 3],
    sea_textures: [Option<egui::TextureHandle>; 2],
    #[cfg_attr(not(windows), allow(dead_code))]
    admin_job: Option<(bool, AdminJobResult)>,
    #[cfg_attr(not(windows), allow(dead_code))]
    admin_ensured: bool,
    #[cfg_attr(not(windows), allow(dead_code))]
    daemon_admin: (Option<bool>, bool, Option<Instant>),
    #[cfg_attr(not(windows), allow(dead_code))]
    admin_probe: AdminProbe,
    catalog: crate::app_catalog::AppCatalog,
    suggest_open: bool,
    suggest_sel: usize,
    suggest_lock: Option<String>,
    v5: v5::Ui5,
    panel_only: bool,
    vault_popup: bool,
}

type AdminJobResult = Arc<Mutex<Option<Result<(), String>>>>;
type AdminProbe = Arc<Mutex<(Option<(bool, Option<bool>, bool)>, Option<Instant>, bool)>>;

#[derive(PartialEq, Clone, Copy)]
#[repr(u8)]
enum HotkeySlot {
    Convert,
    Summon,
    Undo,
    Pause,
    Dict,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum AppMode {
    En,
    Ru,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum AppsPane {
    Programs,
    Exceptions,
}

#[derive(Debug, Clone)]
enum SuggestPick {
    None,
    Fill(String),
    Submit(String),
}

#[derive(Debug, Clone, Copy)]
enum SuggestKey {
    Up,
    Down,
    Tab,
    Enter,
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Tab {
    Home,
    Apps,
    Words,
    Vault,
    Settings,
    Donate,
}

const BOOSTY_URL: &str = "https://boosty.to/hehehehm/donate";
const USDT_TRC20: &str = "TExcg4dfgq4BnaEE9ZzdvcATwWQb51vrwx";
const GRAM_TON: &str = "UQCLfvmcU8sMYWE-xya2syD5N39du0qRuZ0ssnaSRi33IkG9";

fn mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

impl App {
    fn save(&mut self) {
        match self.cfg.save_merged(&self.path, &mut self.synced) {
            Ok(text) => {
                self.config_text = Some(text);
                self.unsaved = false;
                self.status.clear();
            }
            Err(e) => {
                self.unsaved = true;
                self.status = format!("Ошибка сохранения: {e}");
            }
        }
    }

    fn add_app_entry(&mut self) -> bool {
        let entry = self.app_draft.trim().to_string();
        if entry.is_empty() {
            return false;
        }
        match self.apps_pane {
            AppsPane::Programs => self.set_app_mode(&entry, self.app_mode),
            AppsPane::Exceptions => {
                self.cfg.add_exception(&entry);
            }
        }
        self.app_draft.clear();
        true
    }

    fn set_app_mode(&mut self, id: &str, mode: AppMode) {
        if self.cfg.exception_mode(id) != Some(layout_keeper_core::ExceptionMode::NoCorrection) {
            self.cfg.remove_exception(id);
        }
        match mode {
            AppMode::En => {
                self.cfg.set_layout(id, Lang::En);
            }
            AppMode::Ru => {
                self.cfg.set_layout(id, Lang::Ru);
            }
        }
    }

    fn remove_app_entry(&mut self, id: &str) {
        self.cfg.remove_app(id);
        self.cfg.remove_exception(id);
    }

    fn remember_deleted_program(&mut self, id: &str) {
        if let Some(&lang) = self.cfg.apps.get(id) {
            self.pending_delete = Some((PendingDelete::Program { id: id.to_string(), lang }, Instant::now()));
        }
    }

    fn remember_deleted_exception(&mut self, id: &str) {
        self.pending_delete = Some((PendingDelete::Exception { id: id.to_string() }, Instant::now()));
    }

    fn expire_pending_delete(&mut self, ctx: &egui::Context) {
        if let Some((_, at)) = &self.pending_delete {
            let left = UNDO_DELETE_FOR.saturating_sub(at.elapsed());
            if left.is_zero() {
                self.pending_delete = None;
            } else {
                ctx.request_repaint_after(left);
            }
        }
    }

    fn restore_deleted(&mut self) {
        let Some((entry, _)) = self.pending_delete.take() else { return };
        match entry {
            PendingDelete::Program { id, lang } => {
                self.cfg.remove_exception(&id);
                self.cfg.set_layout(&id, lang);
            }
            PendingDelete::Exception { id } => {
                self.cfg.add_exception(&id);
            }
        }
        self.save();
    }

    fn add_custom_word(&mut self) -> bool {
        let w = self.word_draft.trim().to_string();
        if let Err(e) = userdict::classify(&w) {
            self.status = e.message_ru().into();
            return false;
        }
        if userdict::contains_word(&self.cfg.custom_words, &w) {
            self.status = "Уже есть".into();
            return false;
        }
        self.cfg.custom_words.push(w);
        self.word_draft.clear();
        true
    }

    fn known_app_entries(&self) -> Vec<crate::app_catalog::AppEntry> {
        use crate::app_catalog::AppEntry;
        let mut v = Vec::with_capacity(self.cfg.apps.len() + self.cfg.exception_apps.len());
        for id in self.cfg.apps.keys() {
            v.push(AppEntry::new(id, ""));
        }
        for id in &self.cfg.exception_apps {
            v.push(AppEntry::new(id, ""));
        }
        v
    }

    fn consume_suggest_key(&mut self, ctx: &egui::Context) -> Option<SuggestKey> {
        if !self.suggest_open {
            return None;
        }
        let none = egui::Modifiers::NONE;
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowDown)) {
            return Some(SuggestKey::Down);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::ArrowUp)) {
            return Some(SuggestKey::Up);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::Tab)) {
            return Some(SuggestKey::Tab);
        }
        if ctx.input_mut(|i| i.consume_key(none, egui::Key::Enter)) {
            return Some(SuggestKey::Enter);
        }
        None
    }

    fn app_suggest(&mut self, ui: &mut egui::Ui, field: &egui::Response, accent: egui::Color32, key: Option<SuggestKey>) -> SuggestPick {
        let draft = self.app_draft.trim().to_string();
        if self.suggest_lock.as_deref() == Some(draft.as_str()) {
            self.suggest_open = false;
            return SuggestPick::None;
        }
        if self.suggest_lock.as_ref().is_some_and(|l| l != &draft) {
            self.suggest_lock = None;
        }
        let known = self.known_app_entries();
        let items = self.catalog.suggest(&self.app_draft, &known);
        let q_ok = draft.chars().count() >= 2;
        if !q_ok || items.is_empty() {
            self.suggest_open = false;
            self.suggest_sel = 0;
            return SuggestPick::None;
        }
        let hover = ui.ctx().input(|i| i.pointer.hover_pos());
        let popup_rect = ui.ctx().memory(|m| m.area_rect(egui::Id::new("typed-app-suggest")));
        let over_popup = hover.is_some_and(|p| popup_rect.is_some_and(|r| r.expand(6.0).contains(p)));
        if !field.has_focus() && !field.lost_focus() && !over_popup {
            self.suggest_open = false;
            return SuggestPick::None;
        }
        self.suggest_open = true;
        if self.suggest_sel >= items.len() {
            self.suggest_sel = 0;
        }

        let mut pick = SuggestPick::None;
        match key {
            Some(SuggestKey::Down) => {
                self.suggest_sel = (self.suggest_sel + 1) % items.len();
            }
            Some(SuggestKey::Up) => {
                self.suggest_sel = if self.suggest_sel == 0 { items.len() - 1 } else { self.suggest_sel - 1 };
            }
            Some(SuggestKey::Tab) => {
                pick = SuggestPick::Fill(items[self.suggest_sel].id.clone());
            }
            Some(SuggestKey::Enter) => {
                pick = SuggestPick::Submit(items[self.suggest_sel].id.clone());
            }
            None => {}
        }

        let screen = ui.ctx().screen_rect();
        let row_h = st::HIT;
        let pad = st::PAD;
        let height = row_h * items.len() as f32 + pad;
        let width = field.rect.width().max(st::HIT * 6.0).min((screen.width() - st::MARGIN * 2.0).max(st::HIT * 4.0));
        let left = field.rect.left().clamp(screen.left() + st::PAD, (screen.right() - width - st::PAD).max(screen.left() + st::PAD));
        let below = field.rect.bottom() + st::GAP;
        let pos = if below + height <= screen.bottom() - st::PAD {
            egui::pos2(left, below)
        } else {
            egui::pos2(left, (field.rect.top() - st::GAP - height).max(screen.top() + st::PAD))
        };

        let t = st::theme(!self.cfg.light_theme);
        let sel = self.suggest_sel;
        let mut clicked = None;
        let mut hover_sel = None;
        let icons = &mut self.icons;
        egui::Area::new(egui::Id::new("typed-app-suggest"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain_to(ui.ctx().screen_rect())
            .show(ui.ctx(), |ui| {
                ui.set_max_width(width);
                ui.set_min_width(width);
                let frame = egui::Frame::none()
                    .fill(t.surface)
                    .stroke(st::hair(t.line))
                    .rounding(st::RADIUS)
                    .inner_margin(egui::Margin::symmetric(st::GAP, st::GAP));
                frame.show(ui, |ui| {
                    ui.set_width((width - st::GAP * 2.0).max(st::HIT));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, e) in items.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), st::HIT), egui::Sense::click());
                        let hover = resp.hovered() || i == sel;
                        if hover {
                            ui.painter().rect_filled(
                                rect,
                                st::RADIUS_SM,
                                if i == sel { st::mix(t.surface_hover, accent, 0.18) } else { t.surface_hover },
                            );
                        }
                        if resp.hovered() {
                            hover_sel = Some(i);
                        }
                        if resp.clicked() {
                            clicked = Some(i);
                        }
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(rect)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        child.spacing_mut().item_spacing.x = st::PAD;
                        child.add_space(st::GAP);
                        icons.show(&mut child, &e.id);
                        let name = if e.display_name.is_empty() { e.exe.as_str() } else { e.display_name.as_str() };
                        child.add(egui::Label::new(egui::RichText::new(name).color(t.ink)).truncate());
                        if e.exe != name {
                            child.add(egui::Label::new(egui::RichText::new(&e.exe).small().color(t.muted)).truncate());
                        }
                    }
                });
            });
        if let Some(i) = hover_sel {
            self.suggest_sel = i;
        }
        if let Some(i) = clicked {
            pick = SuggestPick::Fill(items[i].id.clone());
        }
        match &pick {
            SuggestPick::Fill(id) | SuggestPick::Submit(id) => {
                self.app_draft = id.clone();
                self.suggest_open = false;
                self.suggest_sel = 0;
                self.suggest_lock = Some(id.clone());
            }
            SuggestPick::None => {}
        }
        pick
    }

    fn apps_tab(&mut self, ui: &mut egui::Ui) {
        let accent = Tab::Apps.color();
        let t = st::cur(ui);
        let mut changed = false;
        let suggest_key = self.consume_suggest_key(ui.ctx());

        let n_prog = self.cfg.apps.len();
        let n_exc = self.cfg.exception_apps.len();
        let prog = format!("Программы  {n_prog}");
        let exc = format!("Исключения  {n_exc}");
        st::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(st::ROW);
                if st::segment_strip(
                    ui,
                    &mut self.apps_pane,
                    &[
                        (AppsPane::Programs, prog.as_str(), "Раскладка EN / RU при переходе в программу"),
                        (AppsPane::Exceptions, exc.as_str(), "Typed здесь полностью выключен"),
                    ],
                    ui.available_width(),
                    accent,
                ) {
                    self.app_draft_focus = true;
                }
            });
        });
        ui.add_space(st::PAD);

        match self.apps_pane {
            AppsPane::Programs => {
                let mut go = false;
                let can_add = !self.app_draft.trim().is_empty();
                let focus = self.app_draft_focus;
                let mut field_resp = None;
                st::group(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(st::ROW);
                        ui.spacing_mut().item_spacing.x = st::PAD;
                        let fw = (ui.available_width() - st::HIT * 3.0 - st::PAD * 2.0).max(st::HIT * 2.0);
                        let r = st::field_bg(ui, &mut self.app_draft, "программа или путь", fw, accent);
                        if focus {
                            r.request_focus();
                        }
                        field_resp = Some(r);
                        let _ = st::segment_strip(
                            ui,
                            &mut self.app_mode,
                            &[
                                (AppMode::En, "EN", "Английская раскладка"),
                                (AppMode::Ru, "RU", "Русская раскладка"),
                            ],
                            st::HIT * 2.0,
                            accent,
                        );
                        ui.add_enabled_ui(can_add, |ui| {
                            go |= st::plus_square(ui, accent, "Добавить").clicked();
                        });
                    });
                });
                if focus {
                    self.app_draft_focus = false;
                }
                if let Some(r) = field_resp {
                    match self.app_suggest(ui, &r, accent, suggest_key) {
                        SuggestPick::Submit(_) => go = true,
                        SuggestPick::Fill(_) => {}
                        SuggestPick::None => {
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            go |= can_add && enter && (r.has_focus() || r.lost_focus());
                        }
                    }
                }
                if go {
                    changed |= self.add_app_entry();
                }

                let mut entries: Vec<(String, AppMode)> = self
                    .cfg
                    .apps
                    .iter()
                    .map(|(k, l)| {
                        (k.clone(), match l {
                            Lang::En => AppMode::En,
                            Lang::Ru => AppMode::Ru,
                        })
                    })
                    .collect();
                entries.sort_by(|a, b| basename(&a.0).to_lowercase().cmp(&basename(&b.0).to_lowercase()).then_with(|| a.0.cmp(&b.0)));

                let mut act: Option<(String, Option<AppMode>)> = None;
                let tips: std::collections::HashMap<String, String> = entries
                    .iter()
                    .filter_map(|(id, _)| self.catalog.resolve_path(id).map(|p| (id.clone(), p)))
                    .collect();
                if !entries.is_empty() {
                    ui.add_space(st::PAD);
                    st::group_title(ui, "Раскладка", Some(entries.len()), "EN / RU — раскладка при переключении в программу");
                    let icons = &mut self.icons;
                    st::group(ui, |ui| {
                        for (k, (id, cur)) in entries.into_iter().enumerate() {
                            if k > 0 {
                                st::sep(ui);
                            }
                            let mut mode = cur;
                            st::line_row(
                                ui,
                                |ui| {
                                    let ir = icons.show(ui, &id);
                                    let name = basename(&id);
                                    let shown = if name.is_empty() { id.as_str() } else { name };
                                    let label = ui.add(egui::Label::new(egui::RichText::new(shown).color(t.ink)).truncate());
                                    if let Some(tip) = tips.get(&id) {
                                        ir.on_hover_text(tip);
                                        label.on_hover_text(tip);
                                    }
                                },
                                |ui| {
                                    if delete_icon_button(ui).clicked() {
                                        act = Some((id.clone(), None));
                                    }
                                    ui.add_space(st::INSET);
                                    if st::segment_strip(
                                        ui,
                                        &mut mode,
                                        &[
                                            (AppMode::En, "EN", "Английская раскладка"),
                                            (AppMode::Ru, "RU", "Русская раскладка"),
                                        ],
                                        st::HIT * 2.0,
                                        accent,
                                    ) {
                                        act = Some((id.clone(), Some(mode)));
                                    }
                                },
                            );
                        }
                    });
                }
                if let Some((id, mode)) = act {
                    match mode {
                        Some(m) => self.set_app_mode(&id, m),
                        None => {
                            self.remember_deleted_program(&id);
                            self.remove_app_entry(&id);
                        }
                    }
                    changed = true;
                }
            }
            AppsPane::Exceptions => {
                let focus = self.app_draft_focus;
                let mut go = false;
                let can_add = !self.app_draft.trim().is_empty();
                let mut field_resp = None;
                st::group(ui, |ui| {
                    egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, st::GAP)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = st::PAD;
                            let fw = (ui.available_width() - st::HIT - st::PAD).max(st::HIT * 2.0);
                            let r = st::field_bg(ui, &mut self.app_draft, "программа или путь", fw, accent);
                            if focus {
                                r.request_focus();
                            }
                            field_resp = Some(r);
                            ui.add_enabled_ui(can_add, |ui| {
                                go |= st::plus_square(ui, accent, "Добавить исключение").clicked();
                            });
                        });
                    });
                });
                if focus {
                    self.app_draft_focus = false;
                }
                if let Some(r) = field_resp {
                    match self.app_suggest(ui, &r, accent, suggest_key) {
                        SuggestPick::Submit(_) => go = true,
                        SuggestPick::Fill(_) => {}
                        SuggestPick::None => {
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            go |= can_add && enter && (r.has_focus() || r.lost_focus());
                        }
                    }
                }
                if go {
                    changed |= self.add_app_entry();
                }

                let mut entries: Vec<String> = self.cfg.exception_apps.clone();
                entries.sort_by(|a, b| basename(a).to_lowercase().cmp(&basename(b).to_lowercase()).then_with(|| a.cmp(b)));
                let exc_tips: std::collections::HashMap<String, String> = entries
                    .iter()
                    .filter_map(|id| self.catalog.resolve_path(id).map(|p| (id.clone(), p)))
                    .collect();
                let mut remove = None;
                if !entries.is_empty() {
                    ui.add_space(st::PAD);
                    st::group(ui, |ui| {
                        egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, st::PAD)).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(st::PAD, st::GAP);
                                for id in &entries {
                                    let name = basename(id);
                                    let shown = if name.is_empty() { id.as_str() } else { name };
                                    let resolved = exc_tips.get(id);
                                    let tip = resolved.map(String::as_str).or_else(|| {
                                        (shown != id.as_str()).then_some(id.as_str())
                                    });
                                    if st::chip_with_tip(ui, shown, None, tip) {
                                        remove = Some(id.clone());
                                    }
                                }
                            });
                        });
                    });
                }
                if let Some(id) = remove {
                    self.remember_deleted_exception(&id);
                    self.cfg.remove_exception(&id);
                    changed = true;
                }
            }
        }

        if changed {
            self.save();
        }
    }

    fn words_tab(&mut self, ui: &mut egui::Ui) {
        let accent = Tab::Words.color();
        let mut changed = false;
        st::group(ui, |ui| {
            egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, st::GAP)).show(ui, |ui| {
                if st::add_line_plus(ui, &mut self.word_draft, "слово", "Добавить слово (без пробелов; можно цифры и знаки)", accent) {
                    changed |= self.add_custom_word();
                }
            });
        });

        let groups: [(&str, &str, u8); 3] = [
            ("Свои", "Приоритет выше встроенного словаря", 0),
            ("Пропуск", "Слова, исправление которых вы отменили дважды", 1),
            ("Без опечаток", "Отменена только правка опечаток; раскладка исправляется", 2),
        ];
        for (title, tip, which) in groups {
            let words = match which {
                0 => self.cfg.custom_words.clone(),
                1 => self.cfg.never_correct.clone(),
                _ => self.cfg.never_typo_fix.clone(),
            };
            if words.is_empty() {
                continue;
            }
            ui.add_space(st::PAD);
            st::group_title(ui, title, Some(words.len()), tip);
            let mut remove_at = None;
            st::group(ui, |ui| {
                egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, st::PAD)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(st::PAD, st::GAP);
                        for (i, w) in words.iter().enumerate() {
                            let tag = if which == 0 {
                                Some(match userdict::classify(w) {
                                    Ok(l) => lang_name(l),
                                    Err(_) => "?",
                                })
                            } else {
                                None
                            };
                            if st::chip(ui, w, tag) {
                                remove_at = Some(i);
                            }
                        }
                    });
                });
            });
            if let Some(i) = remove_at {
                let list = match which {
                    0 => &mut self.cfg.custom_words,
                    1 => &mut self.cfg.never_correct,
                    _ => &mut self.cfg.never_typo_fix,
                };
                if i < list.len() {
                    list.remove(i);
                    changed = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }

    fn maybe_reload(&mut self) {
        if self.last_check.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_check = Instant::now();
        if self.unsaved {
            self.save();
            return;
        }
        let Ok(text) = std::fs::read_to_string(&self.path) else { return };
        if self.config_text.as_deref() == Some(text.as_str()) {
            return;
        }
        if let Ok(c) = Config::from_json(&text) {
            self.synced = c.snapshot();
            self.cfg = c;
            self.config_text = Some(text);
        }
    }

    fn hotkey_picker(&mut self, ui: &mut egui::Ui, slot: HotkeySlot, label: &str, presets: &[(Hotkey, &str)]) {
        let accent = Tab::Settings.color();
        let current = match slot {
            HotkeySlot::Convert => self.cfg.hotkey,
            HotkeySlot::Summon => self.cfg.summon_hotkey,
            HotkeySlot::Undo => self.cfg.undo_key,
            HotkeySlot::Pause => self.cfg.pause_hotkey.unwrap_or(Hotkey::Pause),
            HotkeySlot::Dict => self.cfg.dict_hotkey.unwrap_or(Hotkey::Pause),
        };
        let t = st::cur(ui);
        let capturing = self.capturing_hotkey == Some(slot);
        let mut picked = None;
        let mut start_capture = false;
        let label_w = st::text_w(ui, label, st::font_md()) + st::PAD * 2.0;
        st::line_row(
            ui,
            |ui| {
                ui.add(egui::Label::new(egui::RichText::new(label).color(t.ink)).truncate());
            },
            |ui| {
                let max = (ui.available_width() - label_w).max(st::HIT * 2.0);
                if capturing {
                    st::keycaps(ui, "Нажмите сочетание", max, true, accent).on_hover_text("Esc — отмена");
                    return;
                }
                let shown = presets.iter().find(|p| p.0 == current).map(|p| p.1.to_string()).unwrap_or_else(|| current.to_string());
                if slot == HotkeySlot::Undo {
                    let r = st::keycaps(ui, &shown, max, false, accent)
                        .on_hover_text("Нажмите, затем новую клавишу. Esc — отмена");
                    if r.clicked() {
                        start_capture = true;
                    }
                    return;
                }
                let r = st::keycaps(ui, &shown, max, false, accent).on_hover_text("Выбрать или назначить");
                let popup_id = ui.make_persistent_id(("hotkey", slot as u8));
                if r.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup::popup_below_widget(ui, popup_id, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(st::HIT * 6.0);
                    ui.spacing_mut().item_spacing.y = st::GAP;
                    for &(h, name) in presets {
                        ui.horizontal(|ui| {
                            if st::keycaps(ui, name, st::HIT * 8.0, current == h, accent).clicked() {
                                picked = Some(h);
                            }
                        });
                    }
                    if st::link(ui, "Назначить…", accent).clicked() {
                        start_capture = true;
                    }
                });
            },
        );
        if start_capture {
            self.capturing_hotkey = Some(slot);
            self.status = "Нажмите сочетание…".into();
        }
        if let Some(h) = picked {
            match slot {
                HotkeySlot::Convert => self.cfg.hotkey = h,
                HotkeySlot::Summon => {
                    self.cfg.summon_hotkey = h;
                    self.cfg.mark_summon_user_set();
                }
                HotkeySlot::Undo => {
                    self.cfg.undo_key = h;
                    self.cfg.undo_hotkey = h;
                }
                HotkeySlot::Pause => self.cfg.pause_hotkey = Some(h),
                HotkeySlot::Dict => self.cfg.dict_hotkey = Some(h),
            }
            self.save();
        }
    }

    fn donate_tab(&mut self, ui: &mut egui::Ui) {
        let t = st::cur(ui);
        st::group(ui, |ui| {
            st::line_row(
                ui,
                |ui| {
                    ui.label(egui::RichText::new("Boosty").color(t.ink));
                },
                |ui| {
                    if st::primary(ui, "Открыть", Tab::Donate.color()).on_hover_text(BOOSTY_URL).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(BOOSTY_URL));
                    }
                },
            );
        });
        ui.add_space(st::MARGIN);
        st::group(ui, |ui| {
            self.address_block(ui, "USDT · TRC-20", USDT_TRC20, "Только сеть TRON (TRC-20)");
            st::sep(ui);
            self.address_block(ui, "GRAM · TON", GRAM_TON, "Только сеть TON");
        });
    }

    fn address_block(&mut self, ui: &mut egui::Ui, title: &str, addr: &'static str, tip: &str) {
        let t = st::cur(ui);
        let tex = self
            .qr
            .entry(addr)
            .or_insert_with(|| ui.ctx().load_texture(format!("qr-{addr}"), qr_image(addr), egui::TextureOptions::NEAREST))
            .clone();
        let side = st::U * 20.0;
        egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, st::INSET)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = st::MARGIN;
                let (plate, _) = ui.allocate_exact_size(egui::vec2(side + st::PAD, side + st::PAD), egui::Sense::hover());
                ui.painter().rect_filled(plate, st::RADIUS_SM, egui::Color32::WHITE);
                ui.painter().rect_stroke(plate.shrink(0.5), st::RADIUS_SM, st::hair(t.line));
                egui::Image::new(&tex).fit_to_exact_size(egui::vec2(side, side)).paint_at(ui, plate.shrink(st::GAP));
                ui.interact(plate, ui.id().with(("qr", addr)), egui::Sense::hover()).on_hover_text(tip);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = st::GAP;
                    ui.set_max_width(ui.available_width());
                    ui.label(egui::RichText::new(title).color(t.ink)).on_hover_text(tip);
                    ui.add(egui::Label::new(egui::RichText::new(addr).monospace().size(st::FONT_SM).color(t.muted)).wrap_mode(egui::TextWrapMode::Wrap));
                    ui.add_space(st::GAP);
                    if st::secondary(ui, "Копировать").on_hover_text(tip).clicked() {
                        ui.ctx().copy_text(addr.to_owned());
                        self.status = "Скопировано".into();
                    }
                });
            });
        });
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let accent = Tab::Settings.color();
        let t = st::cur(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut changed = false;

        let typo_opts = [
            (TypoLevel::Cautious, level_name(TypoLevel::Cautious), "1 ошибка от 4 букв, 2 от 8, только частые"),
            (TypoLevel::Normal, level_name(TypoLevel::Normal), "1 от 3, 2 от 5, 3 от 9; раскладка + опечатка"),
            (TypoLevel::Aggressive, level_name(TypoLevel::Aggressive), "Смелее при близких вариантах"),
        ];
        let mut typo = self.cfg.typo_level;
        st::group(ui, |ui| {
            changed |= st::toggle_row(ui, &mut self.cfg.autocorrect, "Автоисправление", "Исправляет слова не в той раскладке (зуфсу → peace)", accent);
            st::sep(ui);
            st::line_row(
                ui,
                |ui| {
                    ui.add(egui::Label::new(egui::RichText::new("Смелость").color(t.ink)).truncate())
                        .on_hover_text("Насколько смело исправлять опечатки");
                },
                |ui| {
                    let enabled = self.cfg.autocorrect;
                    let w = (ui.available_width() - st::text_w(ui, "Смелость", st::font_md()) - st::MARGIN).min(st::U * 60.0);
                    ui.add_enabled_ui(enabled, |ui| {
                        if st::segment_strip(ui, &mut typo, &typo_opts, w, accent) {
                            changed = true;
                        }
                    });
                },
            );
        });
        self.cfg.typo_level = typo;

        ui.add_space(st::MARGIN);
        st::group(ui, |ui| {
            self.hotkey_picker(
                ui,
                HotkeySlot::Convert,
                "Конвертация",
                &[(Hotkey::Pause, "Pause"), (Hotkey::ShiftShift, "Shift+Shift"), (Hotkey::CtrlAltSpace, "Ctrl+Alt+Space")],
            );
            st::sep(ui);
            self.hotkey_picker(
                ui,
                HotkeySlot::Summon,
                "Сейф у курсора",
                &[(Hotkey::CTRL_ALT_V, "Ctrl+Alt+V"), (Hotkey::CTRL_SHIFT_V, "Ctrl+Shift+V"), (Hotkey::CTRL_SHIFT_K, "Ctrl+Shift+K"), (Hotkey::CtrlAltSpace, "Ctrl+Alt+Space")],
            );
            st::sep(ui);
            changed |= st::toggle_row(
                ui,
                &mut self.cfg.undo_on_backspace,
                "Отмена исправления",
                "Сразу после исправления выбранная клавиша возвращает набранное слово",
                accent,
            );
            st::sep(ui);
            self.hotkey_picker(
                ui,
                HotkeySlot::Undo,
                "Клавиша",
                &[
                    (Hotkey::BACKSPACE, if cfg!(target_os = "macos") { "Delete" } else { "Backspace" }),
                    (Hotkey::CTRL_ALT_Z, if cfg!(target_os = "macos") { "Ctrl+Option+Z" } else { "Ctrl+Alt+Z" }),
                    (Hotkey::CTRL_ALT_BACKSPACE, if cfg!(target_os = "macos") { "Ctrl+Option+Delete" } else { "Ctrl+Alt+Backspace" }),
                    (Hotkey::SHIFT_PAUSE, "Shift+Pause"),
                ],
            );
        });
        let undo = self.cfg.undo_key;
        if self.cfg.hotkey == self.cfg.summon_hotkey || undo == self.cfg.hotkey || undo == self.cfg.summon_hotkey
            || self.cfg.pause_hotkey.map(|p| p == self.cfg.hotkey || p == self.cfg.summon_hotkey || p == undo).unwrap_or(false)
        {
            ui.add_space(st::GAP);
            ui.horizontal(|ui| {
                ui.add_space(st::INSET);
                st::warn(ui, "Совпадение сочетаний");
            });
        }

        ui.add_space(st::MARGIN);
        st::group(ui, |ui| {
            changed |= st::toggle_row(ui, &mut self.cfg.light_theme, "Светлая тема", "", accent);
            st::sep(ui);
            changed |= self.wallpaper_row(ui);
            #[cfg(windows)]
            {
                st::sep(ui);
                self.admin_section(ui, None);
            }
        });

        ui.add_space(st::MARGIN);
        st::group(ui, |ui| {
            st::line_row(
                ui,
                |ui| {
                    ui.label(egui::RichText::new(APP_NAME).color(t.ink));
                    ui.label(egui::RichText::new(env!("CARGO_PKG_VERSION")).color(t.muted).size(st::FONT_SM))
                        .on_hover_text(format!("{}", self.path.display()));
                },
                |ui| {
                    if st::link(ui, "Приветствие", accent).clicked() {
                        self.welcome_dont_show = self.cfg.hide_welcome;
                        self.welcome_open = true;
                    }
                },
            );
        });

        if changed {
            self.save();
        }
    }

    #[cfg(windows)]
    fn ensure_admin_task(&mut self, ctx: &egui::Context) {
        if self.admin_ensured || self.admin_job.is_some() {
            return;
        }
        self.admin_ensured = true;
        if !self.cfg.run_as_admin {
            return;
        }
        if crate::platform::win_admin::task_exists() && crate::platform::win_admin::task_points_here() {
            return;
        }
        let result: AdminJobResult = Arc::new(Mutex::new(None));
        let slot = result.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = crate::platform::win_admin::run_helper_elevated(true);
            if let Ok(mut g) = slot.lock() {
                *g = Some(r);
            }
            ctx.request_repaint();
        });
        self.admin_job = Some((true, result));
    }

    #[cfg(windows)]
    fn invalidate_admin(&mut self) {
        if let Ok(mut g) = self.admin_probe.lock() {
            g.1 = None;
        }
    }

    #[cfg(windows)]
    fn admin_status(&mut self, ctx: &egui::Context) -> Option<(bool, Option<bool>, bool)> {
        use crate::platform::win_admin;
        let mut g = self.admin_probe.lock().ok()?;
        let stale = g.1.map_or(true, |t| t.elapsed() > Duration::from_secs(5));
        if stale && !g.2 {
            g.2 = true;
            let slot = self.admin_probe.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let here = win_admin::task_points_here();
                let elevated = win_admin::other_instance_elevated();
                if let Ok(mut g) = slot.lock() {
                    *g = (Some((here, elevated, here)), Some(Instant::now()), false);
                }
                ctx.request_repaint();
            });
        }
        g.0
    }

    #[cfg(windows)]
    fn admin_section(&mut self, ui: &mut egui::Ui, v5p: Option<v5::Palette>) {
        use crate::platform::win_admin;
        let accent = if v5p.is_some() { v5::V5_ACC } else { Tab::Settings.color() };
        let done = self.admin_job.as_ref().and_then(|(on, r)| r.lock().ok().and_then(|mut g| g.take()).map(|r| (*on, r)));
        if let Some((on, result)) = done {
            self.admin_job = None;
            self.daemon_admin = (None, true, None);
            self.invalidate_admin();
            match result {
                Ok(()) => {
                    self.cfg.run_as_admin = on;
                    self.save();
                }
                Err(e) if e == "cancelled" => {
                    self.cfg.run_as_admin = false;
                    self.save();
                    self.status = "Отменено".into();
                }
                Err(e) => self.status = format!("Ошибка: {e}"),
            }
        }
        let busy = self.admin_job.is_some();
        let status = self.admin_status(ui.ctx());
        let real = status.map_or(self.cfg.run_as_admin, |s| s.0);
        let mut want = if busy { self.cfg.run_as_admin } else { real };
        let toggled = ui
            .add_enabled_ui(!busy, |ui| match v5p {
                Some(pal) => v5::v5_toggle_row(ui, pal, "Администратор", &mut want),
                None => st::toggle_row(
                    ui,
                    &mut want,
                    "Администратор",
                    "Переключение раскладки в окнах от имени администратора (через Планировщик заданий)",
                    accent,
                ),
            })
            .inner;
        if toggled && !busy {
            let result: AdminJobResult = Arc::new(Mutex::new(None));
            let slot = result.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let r = win_admin::run_helper_elevated(want);
                if let Ok(mut g) = slot.lock() {
                    *g = Some(r);
                }
                ctx.request_repaint();
            });
            self.admin_job = Some((want, result));
        }
        if self.cfg.run_as_admin && !busy {
            if let Some((_, elevated, here)) = status {
                self.daemon_admin = (elevated, here, Some(Instant::now()));
            }
            if !self.daemon_admin.1 {
                let mut refresh = false;
                st::block(ui, |ui| {
                    st::row(
                        ui,
                        egui::Color32::TRANSPARENT,
                        |ui| st::warn(ui, "Задача устарела"),
                        |ui| refresh = st::primary(ui, "Обновить", accent).clicked(),
                    );
                });
                if refresh {
                    let result: AdminJobResult = Arc::new(Mutex::new(None));
                    let slot = result.clone();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let r = win_admin::run_helper_elevated(true);
                        if let Ok(mut g) = slot.lock() {
                            *g = Some(r);
                        }
                        ctx.request_repaint();
                    });
                    self.admin_job = Some((true, result));
                }
            } else if self.daemon_admin.0 == Some(false) {
                let mut restart = false;
                st::block(ui, |ui| {
                    st::row(
                        ui,
                        egui::Color32::TRANSPARENT,
                        |ui| st::warn(ui, "Без прав администратора"),
                        |ui| restart = st::primary(ui, "Перезапустить", accent).clicked(),
                    );
                });
                if restart {
                    crate::platform::stop_daemon();
                    if let Err(e) = win_admin::run_task() {
                        self.status = format!("Ошибка: {e}");
                    }
                    self.daemon_admin = (None, true, None);
                    self.invalidate_admin();
                }
            }
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        st::apply(ctx, !self.cfg.light_theme, self.tab.color());
    }

    fn apply_logo(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_os = "macos"))]
        if let Ok(icon) = eframe::icon_data::from_png_bytes(crate::logos::icon_png(self.cfg.logo)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
        }
        crate::platform::set_dock_icon(crate::logos::icon_png(self.cfg.logo));
        #[cfg(target_os = "macos")]
        let _ = ctx;
        if let Some(tray) = &self.tray {
            tray.set_logo(crate::logos::index(self.cfg.logo));
        }
    }

    fn sea_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        let i = if self.cfg.light_theme { 0 } else { 1 };
        self.sea_textures[i]
            .get_or_insert_with(|| st::load_sea_texture(ctx, !self.cfg.light_theme))
            .clone()
    }

    fn logo_texture(&mut self, ctx: &egui::Context, style: LogoStyle) -> egui::TextureHandle {
        let i = crate::logos::index(style) as usize;
        self.logo_textures[i]
            .get_or_insert_with(|| crate::logos::texture(ctx, style))
            .clone()
    }

    #[allow(dead_code)]
    fn faded_logo_texture(&mut self, ctx: &egui::Context, style: LogoStyle) -> egui::TextureHandle {
        let i = crate::logos::index(style) as usize;
        self.logo_fade_textures[i]
            .get_or_insert_with(|| crate::logos::texture_faded(ctx, style))
            .clone()
    }

    fn go(&mut self, tab: Tab) {
        if self.tab != tab {
            self.status.clear();
            self.tab = tab;
            if tab != Tab::Home {
                self.grow_for_section = true;
            }
            if tab == Tab::Apps {
                self.app_draft_focus = true;
                self.catalog.ensure_scan();
            } else {
                self.suggest_open = false;
            }
        }
    }

    fn header_title_and_count(&self) -> (&'static str, Option<usize>) {
        if self.tab == Tab::Apps && self.apps_pane == AppsPane::Exceptions {
            ("Исключения", Some(self.cfg.exception_apps.len()))
        } else {
            (self.tab.title(), self.section_count(self.tab))
        }
    }

    fn section_tooltip(&self, tab: Tab) -> String {
        match tab {
            Tab::Home => String::new(),
            Tab::Apps => format!("Программы: {} · Исключения: {}", self.cfg.apps.len(), self.cfg.exception_apps.len()),
            Tab::Words => format!("Слова: {}", self.cfg.custom_words.len()),
            Tab::Vault => format!("Сейф: {}", self.vault.state_text()),
            Tab::Settings => {
                if !self.cfg.autocorrect {
                    "Автоисправление выключено".into()
                } else {
                    format!("Смелость: {}", level_name(self.cfg.typo_level))
                }
            }
            Tab::Donate => "Boosty, USDT, GRAM".into(),
        }
    }

    fn section_count(&self, tab: Tab) -> Option<usize> {
        match tab {
            Tab::Apps => Some(self.cfg.apps.len()),
            Tab::Words => Some(self.cfg.custom_words.len()),
            Tab::Vault => self.vault.entry_count(),
            _ => None,
        }
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        let t = st::cur(ui);
        let full = ui.available_width();
        let g = st::PAD;
        let s = st::snap((full - 4.0 * g) / 5.0, st::HIT);
        let row_w = 5.0 * s + 4.0 * g;
        let caption_font = st::font_sm();
        let cap_h = st::MARGIN + st::GAP;
        let block_h = s + st::PAD + cap_h;
        let x_pad = st::snap(((full - row_w) * 0.5).max(0.0), 0.0);
        let top_pad = st::snap(((ui.available_height() - block_h) * 0.5).max(0.0), 0.0);
        let origin = ui.cursor().min + egui::vec2(x_pad, top_pad);
        let mut clicked = None;
        let d = st::snap(s * 0.44, st::U * 6.0).min(st::U * 12.0);
        for (i, &tab) in SECTIONS.iter().enumerate() {
            let x = origin.x + i as f32 * (s + g);
            let rect = egui::Rect::from_min_size(egui::pos2(x, origin.y), egui::vec2(s, s));
            let hit = egui::Rect::from_min_size(rect.min, egui::vec2(s, block_h));
            let resp = ui.interact(hit, ui.id().with(("card", i)), egui::Sense::click());
            let color = tab.color();
            let p = ui.painter();
            let down = resp.is_pointer_button_down_on();
            let fill = if down { t.surface_hover } else if resp.hovered() { st::mix(t.surface, t.surface_hover, 0.6) } else { t.surface };
            let edge = if resp.hovered() { st::mix(t.line, t.muted, 0.45) } else { t.line };
            let r = if down { rect.shrink(1.0) } else { rect };
            st::card_shadow(ui, r);
            p.rect_filled(r, st::RADIUS, fill);
            p.rect_stroke(r.shrink(0.5), st::RADIUS, st::hair(edge));
            st::focus_ring(ui, rect, st::RADIUS, resp.has_focus());
            let c = r.center();
            st::paint_mark(p, c, if down { d - 2.0 } else { d }, color, i);
            if let Some(n) = self.section_count(tab) {
                let ng = st::line_galley(ui, &n.to_string(), caption_font.clone(), t.muted_strong, s / 2.0);
                p.galley(egui::pos2(r.right() - st::PAD - ng.size().x, r.top() + st::PAD), ng, t.muted_strong);
            } else if tab == Tab::Settings && !self.cfg.autocorrect {
                p.circle_stroke(egui::pos2(r.right() - st::PAD - 3.0, r.top() + st::PAD + 3.0), 3.0, st::hair(t.muted));
            }
            let lg = st::line_galley(ui, tab.title(), caption_font.clone(), t.ink, s + g - st::GAP);
            let lp = egui::pos2(rect.center().x - lg.size().x / 2.0, rect.bottom() + st::PAD);
            st::caption_plate(ui, lp, lg.size());
            p.galley(lp, lg, t.ink);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let resp = resp.on_hover_text(self.section_tooltip(tab));
            if resp.clicked() {
                clicked = Some(tab);
            }
        }
        ui.allocate_rect(
            egui::Rect::from_min_max(origin - egui::vec2(x_pad, top_pad), egui::pos2(origin.x - x_pad + full, origin.y + block_h)),
            egui::Sense::hover(),
        );
        if let Some(tab) = clicked {
            self.go(tab);
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab;
        let t = st::cur(ui);
        let rect = ui.max_rect();
        let sea = self.sea_texture(ui.ctx());
        st::paint_photo(ui, rect, &sea, 0.0, egui::Color32::WHITE);
        let p = ui.painter().clone();
        let mut target = None;
        let cy = rect.center().y;

        let cell = st::HIT;
        let nav_w = cell * SECTIONS.len() as f32;
        let nav_left = rect.right() - st::MARGIN - nav_w + st::GAP;
        let nav_plate = egui::Rect::from_x_y_ranges(
            (nav_left - st::GAP)..=(rect.right() - st::PAD),
            (cy - st::HIT / 2.0)..=(cy + st::HIT / 2.0),
        );
        st::frost_plate(ui, nav_plate);

        let back = egui::Rect::from_center_size(egui::pos2(rect.left() + st::PAD + st::HIT / 2.0, cy), egui::Vec2::splat(st::HIT));
        st::frost_plate(ui, back.shrink(1.0));

        for (i, &other) in SECTIONS.iter().enumerate() {
            let c = egui::Rect::from_center_size(egui::pos2(nav_left + cell * (i as f32 + 0.5), cy), egui::vec2(cell, st::HIT));
            let resp = ui.interact(c, ui.id().with(("nav", i)), egui::Sense::click());
            let center = c.center();
            if other == tab {
                p.circle_stroke(center, 7.5, egui::Stroke::new(1.5, st::mix(t.ink, t.bg, 0.2)));
            }
            let rad = if resp.hovered() && other != tab { 5.5 } else { 4.5 };
            p.circle_filled(center, rad, other.color());
            p.circle_stroke(center, rad - 0.25, st::hair(st::shade(other.color(), -0.15)));
            st::focus_ring(ui, egui::Rect::from_center_size(center, egui::Vec2::splat(16.0)), 8.0, resp.has_focus());
            if resp.on_hover_text(other.title()).clicked() && other != tab {
                target = Some(other);
            }
        }

        let (title, title_count) = self.header_title_and_count();
        let plate_left = back.right() + st::PAD;
        let dot_c = egui::pos2(plate_left + st::PAD + 6.0, cy);
        let tx = dot_c.x + 6.0 + st::PAD;
        let max_w = (nav_left - st::PAD - tx).max(st::HIT);
        let title_font = egui::FontId::proportional(st::FONT_LG);
        let g = st::line_galley(ui, title, title_font, t.ink, max_w);
        let tw = g.size().x;
        let th = g.size().y;
        let mut title_right = tx + tw;
        let count_galley = title_count.and_then(|n| {
            let ng = st::line_galley(ui, &n.to_string(), st::font_md(), t.muted_strong, (max_w - tw - st::PAD).max(0.0));
            if tw + st::PAD + ng.size().x <= max_w {
                title_right = tx + tw + st::PAD + ng.size().x;
                Some(ng)
            } else {
                None
            }
        });
        let title_plate = egui::Rect::from_min_max(
            egui::pos2(plate_left, cy - st::HIT / 2.0),
            egui::pos2(title_right + st::PAD, cy + st::HIT / 2.0),
        );
        st::frost_plate(ui, title_plate);
        p.circle_filled(dot_c, 6.0, tab.color());
        p.circle_stroke(dot_c, 5.75, st::hair(st::shade(tab.color(), -0.15)));
        p.galley(egui::pos2(tx, cy - th / 2.0), g, t.ink);
        if let Some(ng) = count_galley {
            p.galley(egui::pos2(tx + tw + st::PAD, cy - ng.size().y / 2.0 + 1.0), ng, t.muted_strong);
        }
        let title_rect = egui::Rect::from_min_max(
            egui::pos2(title_plate.left().max(back.right() + st::GAP), rect.top()),
            egui::pos2(title_right, rect.bottom()),
        );
        ui.interact(title_rect, ui.id().with("title"), egui::Sense::hover()).on_hover_text(self.section_tooltip(tab));

        let r = ui.interact(back, ui.id().with("back"), egui::Sense::click());
        if r.hovered() {
            p.rect_filled(back.shrink(2.0), st::RADIUS_SM, t.surface_hover);
        }
        st::paint_chevron(&p, back.center(), if r.hovered() { t.ink } else { t.muted });
        st::focus_ring(ui, back.shrink(2.0), st::RADIUS_SM, r.has_focus());
        if r.on_hover_text("Назад (Esc)").clicked() {
            target = Some(Tab::Home);
        }

        p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - st::HAIR), egui::vec2(rect.width(), st::HAIR)), 0.0, t.line);
        if let Some(t) = target {
            self.go(t);
        }
    }

    fn wallpaper_row(&mut self, ui: &mut egui::Ui) -> bool {
        let t = st::cur(ui);
        let mut changed = false;
        st::line_row(
            ui,
            |ui| {
                ui.label(egui::RichText::new("Логотип").color(t.ink));
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = st::PAD;
                for &style in LogoStyle::ALL.iter().rev() {
                    if self.wallpaper_tile(ui, style, st::U * 7.0) {
                        changed = true;
                    }
                }
            },
        );
        changed
    }

    fn wallpaper_tile(&mut self, ui: &mut egui::Ui, style: LogoStyle, side: f32) -> bool {
        let t = st::cur(ui);
        let tex = self.logo_texture(ui.ctx(), style);
        let (cell, resp) = ui.allocate_exact_size(egui::vec2(side.max(st::HIT), side.max(st::HIT)), egui::Sense::click());
        let rect = egui::Rect::from_center_size(cell.center(), egui::Vec2::splat(side));
        let selected = self.cfg.logo == style;
        egui::Image::new(&tex).maintain_aspect_ratio(false).rounding(st::RADIUS_SM).paint_at(ui, rect);
        ui.painter().rect_stroke(rect.shrink(0.5), st::RADIUS_SM, st::hair(t.line));
        if selected {
            ui.painter().rect_stroke(rect.expand(2.5), st::RADIUS_SM + 2.5, egui::Stroke::new(2.0, Tab::Settings.color()));
        } else if resp.hovered() {
            ui.painter().rect_stroke(rect.expand(2.0), st::RADIUS_SM + 2.0, st::hair(t.muted));
        }
        st::focus_ring(ui, rect.expand(3.0), st::RADIUS_SM + 3.0, resp.has_focus());
        let resp = resp.on_hover_text(crate::logos::label(style));
        if resp.clicked() && !selected {
            self.cfg.logo = style;
            self.apply_logo(ui.ctx());
            return true;
        }
        false
    }

    fn welcome_panel(&mut self, ui: &mut egui::Ui) {
        let t = st::cur(ui);
        let full = ui.max_rect();
        let m = st::MARGIN;
        let footer = m + st::ROW + st::HAIR * 2.0 + m + st::HIT + m;
        let art = st::snap((full.width() * 0.5).min(full.height() - m - footer), st::HIT * 3.0);
        let art_rect = egui::Rect::from_min_size(egui::pos2(full.right() - m - art, full.top() + m), egui::Vec2::splat(art));
        let tex = self.logo_texture(ui.ctx(), self.cfg.logo);
        egui::Image::new(&tex).maintain_aspect_ratio(false).rounding(st::RADIUS).paint_at(ui, art_rect);
        ui.painter().rect_stroke(art_rect.shrink(0.5), st::RADIUS, st::hair(t.line));

        let left = full.left() + m;
        let col_w = (art_rect.left() - m - left).max(st::HIT * 3.0);
        let p = ui.painter().clone();
        let dot = st::U * 3.0;
        for (i, tab) in SECTIONS.iter().enumerate() {
            let c = egui::pos2(left + dot / 2.0 + i as f32 * (dot + st::GAP * 1.5), full.top() + m + dot / 2.0 + st::GAP);
            p.circle_filled(c, dot / 2.0, tab.color());
        }
        let name_top = full.top() + m + dot + st::MARGIN;
        let g = st::line_galley(ui, APP_NAME, egui::FontId::proportional(st::FONT_XXL * 1.44), t.ink, col_w);
        let name_h = g.size().y;
        p.galley(egui::pos2(left - st::U * 0.5, name_top), g, t.ink);
        let sub = st::line_galley(ui, "Раскладка, опечатки, сейф", st::font_md(), t.muted, col_w);
        let sub_h = sub.size().y;
        p.galley(egui::pos2(left, name_top + name_h + st::GAP), sub, t.muted);
        let vg = st::line_galley(ui, env!("CARGO_PKG_VERSION"), st::font_sm(), t.muted, col_w);
        p.galley(egui::pos2(left, name_top + name_h + st::GAP * 2.0 + sub_h), vg, t.muted);

        let row_top = art_rect.bottom() + m;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(left, row_top), egui::pos2(full.right() - m, full.bottom()))));
        child.spacing_mut().item_spacing = egui::vec2(st::PAD, 0.0);
        let mut changed = false;
        st::group(&mut child, |ui| {
            changed |= self.wallpaper_row(ui);
        });
        child.add_space(m);
        let mut next = false;
        child.horizontal(|ui| {
            ui.set_min_height(st::HIT);
            st::check(ui, &mut self.welcome_dont_show, "Не показывать", st::SEA);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                next = st::primary(ui, "Далее", st::SEA).clicked();
            });
        });
        let used = child.min_rect();
        ui.allocate_rect(egui::Rect::from_min_max(full.min, egui::pos2(full.right(), used.bottom() + m)), egui::Sense::hover());
        if changed {
            self.save();
        }
        if next {
            self.welcome_open = false;
            self.cfg.welcome_gen = layout_keeper_core::config::CURRENT_WELCOME_GEN;
            self.cfg.hide_welcome = self.welcome_dont_show;
            self.save();
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let capturing = self.capturing_hotkey.is_some();
        if let Some(slot) = self.capturing_hotkey {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.capturing_hotkey = None;
                self.status.clear();
            } else if let Some(hk) = read_captured_hotkey(ctx) {
                match slot {
                    HotkeySlot::Convert => self.cfg.hotkey = hk,
                    HotkeySlot::Summon => {
                        self.cfg.summon_hotkey = hk;
                        self.cfg.mark_summon_user_set();
                    }
                    HotkeySlot::Undo => {
                        self.cfg.undo_key = hk;
                        self.cfg.undo_hotkey = hk;
                    }
                    HotkeySlot::Pause => self.cfg.pause_hotkey = Some(hk),
                    HotkeySlot::Dict => self.cfg.dict_hotkey = Some(hk),
                }
                self.capturing_hotkey = None;
                self.save();
            }
        }
        if !capturing && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.suggest_open {
                self.suggest_open = false;
            } else if !self.welcome_open && self.tab != Tab::Home {
                self.go(Tab::Home);
            }
        }
    }

    fn draw(&mut self, ctx: &egui::Context, focus: &Focus) {
        self.draw_v5(ctx, focus);
        return;
        #[allow(unreachable_code)]
        self.handle_shortcuts(ctx);
        if self.tab == Tab::Apps {
            self.catalog.ensure_scan();
        }
        self.catalog.poll(ctx);
        self.expire_pending_delete(ctx);
        self.apply_theme(ctx);
        if self.grow_for_section {
            let rect = ctx.input(|i| i.screen_rect());
            let w = rect.width().max(SECTION_INNER[0]);
            let h = rect.height().max(SECTION_INNER[1]);
            if h > rect.height() + 0.5 {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
            }
            self.grow_for_section = false;
        }
        let t = st::theme(!self.cfg.light_theme);
        if self.welcome_open {
            let lt = st::theme(false);
            st::apply(ctx, false, st::SEA);
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(lt.bg).inner_margin(egui::Margin::ZERO))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        ui.set_min_height(ui.available_height());
                        self.welcome_panel(ui);
                    });
                });
            return;
        }
        if self.tab != Tab::Home {
            egui::TopBottomPanel::top("header")
                .exact_height(st::HEADER)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::none().fill(t.bg))
                .show(ctx, |ui| self.header(ui));
        }
        let undo_toast = self.pending_delete.is_some();
        if undo_toast || !self.status.is_empty() {
            egui::TopBottomPanel::bottom("status")
                .frame(egui::Frame::none().fill(t.bg).inner_margin(egui::Margin::symmetric(st::MARGIN, st::PAD)))
                .show_separator_line(false)
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left(), r.top() - st::PAD), egui::vec2(r.width(), st::HAIR)), 0.0, t.line);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = st::PAD;
                        let (sq, _) = ui.allocate_exact_size(egui::vec2(st::PAD, st::PAD), egui::Sense::hover());
                        ui.painter().circle_filled(sq.center(), st::GAP, self.tab.color());
                        if undo_toast {
                            ui.add(egui::Label::new(egui::RichText::new("Удалено").small().color(t.ink)));
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add(egui::Label::new(egui::RichText::new(" · ").small().color(t.muted)));
                            let undo = ui.add(
                                egui::Label::new(egui::RichText::new("Вернуть").small().color(self.tab.color()).underline())
                                    .sense(egui::Sense::click()),
                            );
                            if undo.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if undo.clicked() {
                                self.restore_deleted();
                            }
                        } else {
                            ui.add(egui::Label::new(egui::RichText::new(&self.status).small().color(t.ink)).truncate());
                        }
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(t.bg).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                if self.tab == Tab::Home {
                    let sea = self.sea_texture(ctx);
                    st::paint_photo(ui, ui.max_rect(), &sea, 0.0, egui::Color32::WHITE);
                }
                let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let margin = if self.tab == Tab::Home {
                        egui::Margin::same(st::PAD)
                    } else {
                        egui::Margin { left: st::MARGIN, right: st::MARGIN, top: st::INSET, bottom: st::MARGIN }
                    };
                    egui::Frame::none().inner_margin(margin).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if self.tab == Tab::Home {
                            ui.set_min_height((ui.available_height() - st::PAD * 2.0).max(60.0));
                        }
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        if !platform::accessibility_trusted() {
                            st::block(ui, |ui| {
                                st::row(
                                    ui,
                                    egui::Color32::TRANSPARENT,
                                    |ui| st::warn(ui, "Нет разрешения «Универсальный доступ»"),
                                    |ui| {
                                        if st::primary(ui, "Открыть", self.tab.color()).clicked() {
                                            platform::open_accessibility_settings();
                                        }
                                    },
                                );
                            });
                            ui.add_space(st::GAP);
                        }
                        match self.tab {
                            Tab::Home => self.home(ui),
                            Tab::Apps => self.apps_tab(ui),
                            Tab::Words => self.words_tab(ui),
                            Tab::Vault => {
                                if self.vault.show(ui, focus.app.clone(), &mut self.cfg.vault_idle_minutes) {
                                    self.save();
                                }
                            }
                            Tab::Settings => self.settings_tab(ui),
                            Tab::Donate => self.donate_tab(ui),
                        }
                    });
                });
                self.content_overflow = (scroll.content_size.x - scroll.inner_rect.width()).max(0.0);
            });
    }

    fn on_exit_impl(&mut self) {
        self.icons.evict();
        self.logo_textures = Default::default();
        self.logo_fade_textures = Default::default();
        self.sea_textures = Default::default();
        self.qr.clear();
        crate::tray::clear_repaint_ctx();
        self.vault.lock();
        #[cfg(not(windows))]
        crate::platform::stop_daemon();
    }

    fn visible_repaint_delay(&self) -> Option<std::time::Duration> {
        if let Some((_, at)) = &self.pending_delete {
            let left = UNDO_DELETE_FOR.saturating_sub(at.elapsed());
            if !left.is_zero() {
                return Some(left);
            }
        }
        if self.vault.is_unlocked() {
            return Some(std::time::Duration::from_secs(60));
        }
        None
    }
}

const SECTIONS: [Tab; 5] = [Tab::Apps, Tab::Words, Tab::Vault, Tab::Settings, Tab::Donate];

impl Tab {
    fn color(self) -> egui::Color32 {
        match self {
            Tab::Home => st::SEA,
            Tab::Apps => st::SUN,
            Tab::Words => st::SAND,
            Tab::Vault => st::SEAFOAM,
            Tab::Settings => st::SEA,
            Tab::Donate => st::CORAL,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Tab::Home => APP_NAME,
            Tab::Apps => "Программы",
            Tab::Words => "Словарь",
            Tab::Vault => "Сейф",
            Tab::Settings => "Настройки",
            Tab::Donate => "О программе",
        }
    }
}

fn level_name(l: TypoLevel) -> &'static str {
    match l {
        TypoLevel::Cautious => "Осторожно",
        TypoLevel::Normal => "Обычно",
        TypoLevel::Aggressive => "Смело",
    }
}

fn lang_name(l: Lang) -> &'static str {
    match l {
        Lang::En => "EN",
        Lang::Ru => "RU",
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        v5::skins::tokens(v5::skins::resolve(&self.cfg.skin), self.cfg.light_theme).pal.bg.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.on_exit_impl();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.maybe_reload();
        if !self.chrome_ready {
            crate::platform::install_dock_reopen_handler();
            crate::platform::ensure_login_item();
            self.apply_logo(ctx);
            self.chrome_ready = true;
            #[cfg(windows)]
            self.ensure_admin_task(ctx);
        }
        crate::tray::set_repaint_ctx(ctx.clone());
        if let Some(tray) = &self.tray {
            while let Some(cmd) = tray.try_recv() {
                match cmd {
                    crate::tray::TrayCmd::Show => {
                        show_window(ctx);
                        self.ui_visible = true;
                    }
                    crate::tray::TrayCmd::ShowVault => {
                        self.tab = Tab::Vault;
                        self.grow_for_section = true;
                        show_window(ctx);
                        self.ui_visible = true;
                    }
                    crate::tray::TrayCmd::Quit => {
                        crate::platform::stop_daemon();
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        let can_hide = self.tray.as_ref().is_some_and(|t| t.is_active()) && !self.allow_close;
        if can_hide && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.icons.evict();
            hide_window(ctx);
            self.ui_visible = false;
            self.vault.lock();
        }
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if cfg!(windows) && minimized && !self.allow_close {
            self.allow_close = true;
            self.vault.lock();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if can_hide && minimized && self.ui_visible {
            self.icons.evict();
            hide_window(ctx);
            self.ui_visible = false;
            self.vault.lock();
        }
        let want_vault = crate::platform::take_open_vault_request();
        let want_show = crate::platform::take_show_gui_request();
        if want_vault {
            self.go(Tab::Vault);
        }
        if want_vault || want_show {
            show_window(ctx);
            self.ui_visible = true;
        }
        if !self.ui_visible || (minimized && !(want_vault || want_show)) {
            let since = self.last_idle_frame.elapsed();
            if since < IDLE_FRAME {
                std::thread::sleep(IDLE_FRAME - since);
            }
            self.last_idle_frame = Instant::now();
            self.idle_frames += 1;
            if self.idle_frames % 240 == 0 {
                log::debug!("hidden GUI woke {} times", self.idle_frames);
            }
            self.vault.tick(ctx, self.cfg.vault_idle_minutes);
            if self.vault.is_unlocked() {
                ctx.request_repaint_after(Duration::from_secs(60));
            }
            return;
        }
        if let Some(d) = self.visible_repaint_delay() {
            ctx.request_repaint_after(d);
        }
        self.icons.poll(ctx);
        let focus = self.focus.lock().map(|f| f.clone()).unwrap_or_default();
        self.vault.tick(ctx, self.cfg.vault_idle_minutes);
        self.draw(ctx, &focus);
    }
}

pub fn run_tray_panel() -> Result<(), String> {
    run_inner(false, false, true, false)
}

pub fn run_vault_popup() -> Result<(), String> {
    run_inner(false, false, false, true)
}

pub fn run(open_vault: bool, start_hidden: bool) -> Result<(), String> {
    run_inner(open_vault, start_hidden, false, false)
}

fn run_inner(open_vault: bool, start_hidden: bool, panel_only: bool, vault_popup: bool) -> Result<(), String> {
    #[cfg(windows)]
    if start_hidden {
        return platform::ensure_daemon_running();
    }
    let main_window = !panel_only && !vault_popup;
    let _ = main_window;
    #[cfg(windows)]
    let _gui_mutex = {
        let mut guard = None;
        for _ in 0..if main_window { 20 } else { 0 } {
            match platform::acquire_gui_mutex() {
                Ok(Some(g)) => {
                    guard = Some(g);
                    break;
                }
                Ok(None) => {
                    if platform::raise_settings_window() {
                        if open_vault {
                            platform::request_open_vault();
                        } else {
                            platform::request_show_gui();
                        }
                        platform::raise_settings_window();
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    log::warn!("cannot take GUI single-instance lock: {e}");
                    break;
                }
            }
        }
        guard
    };
    #[cfg(windows)]
    if main_window {
        let _ = platform::take_show_gui_request();
        let _ = platform::take_open_vault_request();
    }
    #[cfg(target_os = "macos")]
    let _gui_lock = match if main_window { platform::acquire_gui_lock() } else { Ok(None) } {
        Ok(None) if !main_window => None,
        Ok(None) => {
            if open_vault {
                platform::request_open_vault();
            } else {
                platform::request_show_gui();
            }
            return Ok(());
        }
        Ok(Some(guard)) => Some(guard),
        Err(e) => {
            log::warn!("cannot take GUI single-instance lock: {e}");
            None
        }
    };
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(250));
        if platform::gui_wake_pending() {
            crate::tray::wake_gui();
        }
    });
    let daemon_status = match platform::ensure_daemon_running() {
        Ok(()) => String::new(),
        Err(e) => {
            log::warn!("cannot start background daemon: {e}");
            "Не удалось запустить демон. Запустите typed.exe без параметров.".into()
        }
    };
    let path = Config::default_path();
    let cfg = Config::load_or_create(&path).map_err(|e| format!("cannot load config {}: {e}", path.display()))?;
    let focus = Arc::new(Mutex::new(Focus::default()));
    {
        let focus = focus.clone();
        let watch = path.clone();
        std::thread::spawn(move || {
            let mut last_mtime = mtime(&watch);
            loop {
                let (app, layout) = platform::probe();
                let place = match app.as_deref() {
                    Some(a) if !is_self(a) => platform::place_for(Some(a)),
                    _ => platform::Place::default(),
                };
                let mut changed = false;
                if let Ok(mut f) = focus.lock() {
                    match app {
                        Some(a) if !is_self(&a) => {
                            if f.app.as_deref() != Some(a.as_str()) || f.layout != layout || f.domain != place.domain || f.title != place.title {
                                changed = true;
                            }
                            f.app = Some(a);
                            f.layout = layout;
                            f.title = place.title;
                            f.domain = place.domain;
                        }
                        _ => {}
                    }
                }
                let m = mtime(&watch);
                if m.is_some() && m != last_mtime {
                    last_mtime = m;
                    changed = true;
                }
                if changed {
                    crate::tray::wake_gui();
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }
    let welcome_open = !cfg.hide_welcome || cfg.welcome_gen < layout_keeper_core::config::CURRENT_WELCOME_GEN;
    let logo_index = crate::logos::index(cfg.logo);
    let app = App {
        config_text: std::fs::read_to_string(&path).ok(),
        synced: cfg.snapshot(),
        unsaved: false,
        path,
        cfg,
        last_check: Instant::now(),
        focus,
        status: daemon_status,
        qr: Default::default(),
        app_draft: String::new(),
        app_mode: AppMode::Ru,
        apps_pane: AppsPane::Programs,
        tab: if open_vault { Tab::Vault } else { Tab::Home },
        vault: crate::vault_ui::VaultUi::new(),
        capturing_hotkey: None,
        word_draft: String::new(),
        icons: IconCache::default(),
        grow_for_section: false,
        content_overflow: 0.0,
        welcome_open: welcome_open && !panel_only && !vault_popup,
        welcome_dont_show: false,
        pending_delete: None,
        app_draft_focus: false,
        logo_textures: [None, None, None, None, None],
        logo_fade_textures: [None, None, None],
        sea_textures: [None, None],
        admin_job: None,
        admin_ensured: false,
        daemon_admin: (None, true, None),
        admin_probe: Arc::new(Mutex::new((None, None, false))),
        catalog: crate::app_catalog::AppCatalog::new(),
        suggest_open: false,
        suggest_sel: 0,
        suggest_lock: None,
        tray: if cfg!(windows) { None } else { crate::tray::start(logo_index) },
        allow_close: false,
        ui_visible: !start_hidden,
        chrome_ready: false,
        last_idle_frame: Instant::now(),
        idle_frames: 0,
        v5: v5::Ui5::default(),
        panel_only,
        vault_popup,
    };
    let viewport = {
        let mut vp = egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size(HOME_INNER)
            .with_min_inner_size([720.0, 480.0])
            .with_resizable(true);
        if start_hidden {
            vp = vp.with_visible(false);
        }
        if panel_only {
            vp = egui::ViewportBuilder::default()
                .with_title(PANEL_TITLE)
                .with_inner_size(v5::TRAY_SIZE)
                .with_decorations(false)
                .with_always_on_top()
                .with_resizable(false);
        }
        if vault_popup {
            platform::prepare_popup_anchor();
            let anchor = platform::read_fill_anchor();
            let (x, y) = platform::popup_pos(&anchor, 440.0, 360.0);
            vp = egui::ViewportBuilder::default()
                .with_title(POPUP_TITLE)
                .with_inner_size([440.0, 360.0])
                .with_min_inner_size([380.0, 220.0])
                .with_position([x, y])
                .with_decorations(false)
                .with_always_on_top()
                .with_active(true)
                .with_resizable(true);
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Ok(icon) = eframe::icon_data::from_png_bytes(crate::logos::icon_png(app.cfg.logo)) {
                vp.with_icon(std::sync::Arc::new(icon))
            } else {
                vp
            }
        }
        #[cfg(target_os = "macos")]
        {
            vp.with_icon(egui::IconData::default())
        }
    };
    let opts = eframe::NativeOptions {
        viewport,
        vsync: true,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        opts,
        Box::new(|cc| {
            st::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}

fn read_captured_hotkey(ctx: &egui::Context) -> Option<Hotkey> {
    ctx.input(|i| {
        for ev in &i.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = ev
            {
                if *key == egui::Key::Escape {
                    continue;
                }
                if let Some(hk) = hotkey_from_egui(*key, *modifiers) {
                    return Some(hk);
                }
            }
        }
        None
    })
}

fn hotkey_from_egui(key: egui::Key, m: egui::Modifiers) -> Option<Hotkey> {
    use egui::Key;
    let code = match key {
        Key::Space => HotkeyCode::Space,
        Key::Tab => HotkeyCode::Tab,
        Key::Enter => HotkeyCode::Enter,
        Key::Backspace => HotkeyCode::Backspace,
        Key::F1 => HotkeyCode::F(1),
        Key::F2 => HotkeyCode::F(2),
        Key::F3 => HotkeyCode::F(3),
        Key::F4 => HotkeyCode::F(4),
        Key::F5 => HotkeyCode::F(5),
        Key::F6 => HotkeyCode::F(6),
        Key::F7 => HotkeyCode::F(7),
        Key::F8 => HotkeyCode::F(8),
        Key::F9 => HotkeyCode::F(9),
        Key::F10 => HotkeyCode::F(10),
        Key::F11 => HotkeyCode::F(11),
        Key::F12 => HotkeyCode::F(12),
        Key::A => HotkeyCode::Letter('A'),
        Key::B => HotkeyCode::Letter('B'),
        Key::C => HotkeyCode::Letter('C'),
        Key::D => HotkeyCode::Letter('D'),
        Key::E => HotkeyCode::Letter('E'),
        Key::F => HotkeyCode::Letter('F'),
        Key::G => HotkeyCode::Letter('G'),
        Key::H => HotkeyCode::Letter('H'),
        Key::I => HotkeyCode::Letter('I'),
        Key::J => HotkeyCode::Letter('J'),
        Key::K => HotkeyCode::Letter('K'),
        Key::L => HotkeyCode::Letter('L'),
        Key::M => HotkeyCode::Letter('M'),
        Key::N => HotkeyCode::Letter('N'),
        Key::O => HotkeyCode::Letter('O'),
        Key::P => HotkeyCode::Letter('P'),
        Key::Q => HotkeyCode::Letter('Q'),
        Key::R => HotkeyCode::Letter('R'),
        Key::S => HotkeyCode::Letter('S'),
        Key::T => HotkeyCode::Letter('T'),
        Key::U => HotkeyCode::Letter('U'),
        Key::V => HotkeyCode::Letter('V'),
        Key::W => HotkeyCode::Letter('W'),
        Key::X => HotkeyCode::Letter('X'),
        Key::Y => HotkeyCode::Letter('Y'),
        Key::Z => HotkeyCode::Letter('Z'),
        Key::Num0 => HotkeyCode::Digit(0),
        Key::Num1 => HotkeyCode::Digit(1),
        Key::Num2 => HotkeyCode::Digit(2),
        Key::Num3 => HotkeyCode::Digit(3),
        Key::Num4 => HotkeyCode::Digit(4),
        Key::Num5 => HotkeyCode::Digit(5),
        Key::Num6 => HotkeyCode::Digit(6),
        Key::Num7 => HotkeyCode::Digit(7),
        Key::Num8 => HotkeyCode::Digit(8),
        Key::Num9 => HotkeyCode::Digit(9),
        _ => return None,
    };
    let ctrl = if cfg!(target_os = "macos") {
        m.ctrl
    } else {
        m.ctrl || m.command
    };
    let meta = m.mac_cmd || (cfg!(target_os = "macos") && m.command);
    let hk = Hotkey {
        ctrl,
        alt: m.alt,
        shift: m.shift,
        meta,
        key: code,
    };
    hk.is_safe().then_some(hk)
}

pub(crate) fn qr_image(text: &str) -> egui::ColorImage {
    use qrcodegen::{QrCode, QrCodeEcc};
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).expect("address fits in a QR code");
    let border = 2;
    let n = qr.size() + border * 2;
    let mut px = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let dark = qr.get_module(x - border, y - border);
            px.push(if dark { egui::Color32::BLACK } else { egui::Color32::WHITE });
        }
    }
    egui::ColorImage { size: [n as usize, n as usize], pixels: px }
}

#[path = "gui_v5/mod.rs"]
pub(crate) mod v5;
