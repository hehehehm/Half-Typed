use super::theme::{self, Palette};
use super::VaultPane;
use crate::gui::{App, AppMode, AppsPane, Focus, HotkeySlot, PendingDelete, Tab};
use crate::icons::basename;
use crate::vault_ui::Edit;
use eframe::egui::{self, Rounding, Stroke, Vec2};
use layout_keeper_core::{Boldness, PickMode};
use layout_keeper_core::{userdict, ExceptionMode, Lang};
use layout_keeper_core::vault::{Card, Login};
use zeroize::Zeroizing;

const MODE_OPTS: [(ExceptionMode, &str); 3] = [
    (ExceptionMode::NoCorrection, "без исправления"),
    (ExceptionMode::NoSwitch, "без смены раскладки"),
    (ExceptionMode::All, "выключено всё"),
];

pub(super) fn mode_hint(m: ExceptionMode) -> &'static str {
    match m {
        ExceptionMode::All => "отключено всё",
        ExceptionMode::NoCorrection => "исправление отключено, раскладка работает",
        ExceptionMode::NoSwitch => "смена раскладки отключена, исправление работает",
    }
}

pub(super) fn mode_picker(ui: &mut egui::Ui, pal: Palette, current: ExceptionMode) -> Option<ExceptionMode> {
    ui.label(egui::RichText::new("Режим:").size(12.0).color(pal.faint));
    theme::segment_pick(ui, pal, current, &MODE_OPTS)
}

pub(super) fn mode_links(ui: &mut egui::Ui, pal: Palette) -> Option<ExceptionMode> {
    let mut out = None;
    ui.label(egui::RichText::new("Отключить здесь:").size(12.0).color(pal.faint));
    for (m, lab) in MODE_OPTS {
        if theme::link(ui, pal, lab).clicked() {
            out = Some(m);
        }
    }
    out
}

impl App {
    pub(super) fn apps_v5(&mut self, ui: &mut egui::Ui, pal: Palette, _focus: &Focus) {
        let mut changed = false;
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Программы", None);
            ui.label(egui::RichText::new("Раскладка при переходе в программу, либо полное отключение Typed.").size(12.0).color(pal.mutd));
            let n_prog = self.cfg.apps.keys().filter(|k| !self.cfg.is_exception(k)).count();
            let n_exc = self.cfg.exception_apps.len();
            let lab_p = format!("Программы {n_prog}");
            let lab_e = format!("Исключения {n_exc}");
            let mut pane = self.apps_pane;
            if theme::segment(ui, pal, &mut pane, &[(AppsPane::Programs, lab_p.as_str()), (AppsPane::Exceptions, lab_e.as_str())]) {
                self.apps_pane = pane;
                self.app_draft_focus = true;
            }
            if self.apps_pane == AppsPane::Programs {
                let mut mode = self.app_mode;
                if theme::segment(ui, pal, &mut mode, &[(AppMode::Ru, "RU"), (AppMode::En, "EN")]) {
                    self.app_mode = mode;
                }
            }
            let suggest_key = self.consume_suggest_key(ui.ctx());
            let mut submit = false;
            let mut field_resp = None;
            let mut add_clicked = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let btn_w = 96.0;
                let field_w = (ui.available_width() - btn_w - 8.0).max(80.0);
                let r = ui.allocate_ui_with_layout(Vec2::new(field_w, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    theme::field(ui, pal, &mut self.app_draft, "программа или путь", false)
                }).inner;
                if self.app_draft_focus {
                    r.request_focus();
                    self.app_draft_focus = false;
                }
                field_resp = Some(r);
                add_clicked = theme::primary_w(ui, pal, "Добавить", btn_w).clicked();
            });
            if add_clicked {
                changed |= self.add_app_entry();
            }
            if let Some(r) = field_resp {
                match self.app_suggest(ui, &r, pal.acc, suggest_key) {
                    crate::gui::SuggestPick::Submit(_) => submit = true,
                    crate::gui::SuggestPick::Fill(_) => {}
                    crate::gui::SuggestPick::None => {}
                }
            }
            if submit {
                changed |= self.add_app_entry();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.app_draft.trim().is_empty() && !submit {
                changed |= self.add_app_entry();
            }
        });
        match self.apps_pane {
            AppsPane::Programs => {
                let mut entries: Vec<(String, Lang)> = self
                    .cfg
                    .apps
                    .iter()
                    .filter(|(k, _)| !self.cfg.is_exception(k))
                    .map(|(k, l)| (k.clone(), *l))
                    .collect();
                entries.sort_by(|a, b| basename(&a.0).to_lowercase().cmp(&basename(&b.0).to_lowercase()));
                let (hidden, shown): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(id, _)| self.cfg.is_user_hidden(id) || crate::app_id::is_hidden_app(id));
                let mut drop = None;
                let mut set = None;
                let mut hide: Option<(String, bool)> = None;
                let user_hidden: Vec<bool> = hidden.iter().map(|(id, _)| self.cfg.is_user_hidden(id)).collect();
                theme::card(ui, pal, |ui| {
                    theme::card_title(ui, pal, "Программы", Some(shown.len()));
                    ui.label(egui::RichText::new("Раскладка по умолчанию для каждой программы.").size(12.0).color(pal.mutd));
                    if shown.is_empty() {
                        ui.label(egui::RichText::new("Пока нет программ. Добавьте имя или путь.").size(14.0).color(pal.mutd));
                    }
                    for (id, lang) in &shown {
                        theme::row_sep(ui, pal);
                        program_row(ui, pal, id, *lang, &mut set, &mut drop, "Убрать", Some(("Скрыть", true)), &mut hide);
                    }
                });
                let open_id = ui.id().with("v17-hidden-open");
                let mut open: bool = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(false);
                theme::card(ui, pal, |ui| {
                    let r = ui.horizontal(|ui| {
                        let (cr, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                        let c = cr.center();
                        let st = egui::Stroke::new(1.5, pal.acc);
                        if open {
                            ui.painter().line_segment([c + Vec2::new(-4.0, -2.0), c + Vec2::new(0.0, 2.0)], st);
                            ui.painter().line_segment([c + Vec2::new(0.0, 2.0), c + Vec2::new(4.0, -2.0)], st);
                        } else {
                            ui.painter().line_segment([c + Vec2::new(-2.0, -4.0), c + Vec2::new(2.0, 0.0)], st);
                            ui.painter().line_segment([c + Vec2::new(2.0, 0.0), c + Vec2::new(-2.0, 4.0)], st);
                        }
                        ui.label(egui::RichText::new("Скрытые и системные").size(14.5).strong().color(pal.ink));
                        ui.label(egui::RichText::new(hidden.len().to_string()).size(13.0).color(pal.faint));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("Спрятаны вами или системные").size(12.0).color(pal.faint));
                        });
                    });
                    let hit = ui.interact(r.response.rect, ui.id().with("v17-hidden-hit"), egui::Sense::click());
                    if hit.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if hit.clicked() {
                        open = !open;
                        ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
                    }
                    if open {
                        if hidden.is_empty() {
                            theme::row_sep(ui, pal);
                            ui.label(egui::RichText::new("Нет скрытых программ.").size(13.0).color(pal.faint));
                        }
                        for (i, (id, lang)) in hidden.iter().enumerate() {
                            theme::row_sep(ui, pal);
                            let back = if user_hidden[i] { Some(("Вернуть", false)) } else { None };
                            program_row(ui, pal, id, *lang, &mut set, &mut drop, "Убрать", back, &mut hide);
                        }
                    }
                });
                if let Some((id, h)) = hide {
                    if self.cfg.set_user_hidden(&id, h) {
                        changed = true;
                    }
                }
                if let Some(id) = drop {
                    self.remember_deleted_program(&id);
                    self.remove_app_entry(&id);
                    changed = true;
                }
                if let Some((id, lang)) = set {
                    self.cfg.set_layout(&id, lang);
                    changed = true;
                    crate::controller::request_layout(&self.path, &id, lang);
                }
            }
            AppsPane::Exceptions => {
                let mut list: Vec<String> = self.cfg.exception_apps.iter().cloned().collect();
                list.sort_by(|a, b| basename(a).to_lowercase().cmp(&basename(b).to_lowercase()));
                theme::card(ui, pal, |ui| {
                    theme::card_title(ui, pal, "Исключения", Some(list.len()));
                    ui.label(egui::RichText::new("Для каждой программы можно отключить исправление, смену раскладки или всё сразу.").size(12.0).color(pal.mutd));
                    if list.is_empty() {
                        ui.label(egui::RichText::new("Нет исключений.").size(14.0).color(pal.mutd));
                    }
                    let mut drop = None;
                    let mut set_mode = None;
                    let mut set_lang: Option<(String, Option<Lang>)> = None;
                    for id in &list {
                        theme::row_sep(ui, pal);
                        let mode = self.cfg.exception_mode(id).unwrap_or_default();
                        ui.horizontal(|ui| {
                            app_badge(ui, pal, id);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(egui::RichText::new(basename(id)).size(14.0).monospace().color(pal.ink));
                                ui.label(egui::RichText::new(mode_hint(mode)).size(11.5).color(pal.faint));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::secondary(ui, pal, "Вернуть").clicked() {
                                    drop = Some(id.clone());
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(40.0);
                            if let Some(m) = mode_picker(ui, pal, mode) {
                                set_mode = Some((id.clone(), m));
                            }
                            if mode == ExceptionMode::NoCorrection {
                                ui.add_space(24.0);
                                ui.label(egui::RichText::new("Раскладка:").size(12.0).color(pal.faint));
                                let cur = self.cfg.layout_for(id);
                                let opts = [(Some(Lang::Ru), "RU"), (Some(Lang::En), "EN"), (None, "Авто")];
                                if let Some(pick) = theme::segment_pick(ui, pal, cur, &opts) {
                                    set_lang = Some((id.clone(), pick));
                                }
                            }
                        });
                    }
                    if let Some((id, m)) = set_mode {
                        if self.cfg.set_exception_mode(&id, m) {
                            changed = true;
                        }
                    }
                    if let Some((id, pick)) = set_lang {
                        match pick {
                            Some(l) => {
                                if self.cfg.set_layout(&id, l) {
                                    changed = true;
                                }
                                crate::controller::request_layout(&self.path, &id, l);
                            }
                            None => {
                                if self.cfg.remove_app(&id) {
                                    changed = true;
                                }
                            }
                        }
                    }
                    if let Some(id) = drop {
                        self.remember_deleted_exception(&id);
                        self.remove_app_entry(&id);
                        changed = true;
                    }
                });
            }
        }
        if let Some((PendingDelete::Program { id, .. } | PendingDelete::Exception { id }, _)) = &self.pending_delete {
            let id = id.clone();
            theme::card(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Удалено: {id}")).size(14.0).color(pal.ink));
                    if theme::link(ui, pal, "Отменить").clicked() {
                        self.restore_deleted();
                    }
                });
            });
        }
        if changed {
            self.save();
        }
    }

    pub(super) fn words_v5(&mut self, ui: &mut egui::Ui, pal: Palette) {
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Словарь", None);
            ui.label(egui::RichText::new("Свои слова, пропуск исправления и слова без правки опечаток.").size(12.0).color(pal.mutd));
            let mut add = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let btn_w = 96.0;
                let field_w = (ui.available_width() - btn_w - 8.0).max(80.0);
                ui.allocate_ui_with_layout(Vec2::new(field_w, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    theme::field(ui, pal, &mut self.word_draft, "слово", false)
                });
                add = theme::primary_w(ui, pal, "Добавить", btn_w).clicked();
            });
            if add {
                let _ = self.add_custom_word();
                self.save();
            }
        });
        self.word_group_v5(ui, pal, "Свои", "Добавляются в словарь и могут исправляться.", 0);
        self.word_group_v5(ui, pal, "Пропуск", "Эти слова Typed не исправляет.", 1);
        self.word_group_v5(ui, pal, "Без опечаток", "Раскладку правит, опечатки не трогает.", 2);
    }

    fn word_group_v5(&mut self, ui: &mut egui::Ui, pal: Palette, title: &str, hint: &str, which: u8) {
        let list: Vec<String> = match which {
            0 => self.cfg.custom_words.clone(),
            1 => self.cfg.never_correct.clone(),
            _ => self.cfg.never_typo_fix.clone(),
        };
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, title, Some(list.len()));
            ui.label(egui::RichText::new(hint).size(12.0).color(pal.mutd));
            if list.is_empty() {
                ui.label(egui::RichText::new("Пока пусто.").size(14.0).color(pal.mutd));
            }
            let mut drop = None;
            chip_row(ui, pal, &list, &mut drop);
            if let Some(w) = drop {
                let slot = match which {
                    0 => &mut self.cfg.custom_words,
                    1 => &mut self.cfg.never_correct,
                    _ => &mut self.cfg.never_typo_fix,
                };
                slot.retain(|x| x != &w);
                self.save();
            }
        });
    }

    pub(super) fn settings_v5(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let mut changed = false;
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Исправление", None);
            changed |= theme::toggle_row(ui, pal, "Исправлять раскладку", &mut self.cfg.autocorrect);
            theme::row_sep(ui, pal);
            ui.label(egui::RichText::new("Смелость исправления").size(14.0).color(pal.ink));
            let mut b = self.cfg.boldness;
            if theme::segment(ui, pal, &mut b, &[(Boldness::Cautious, "Осторожно"), (Boldness::Typical, "Обычно"), (Boldness::Bold, "Смело")]) {
                self.cfg.boldness = b;
                changed = true;
            }
            ui.label(egui::RichText::new(self.cfg.boldness.hint()).size(12.0).color(pal.mutd));
            theme::row_sep(ui, pal);
            changed |= theme::toggle_row(ui, pal, "Исправлять опечатки", &mut self.cfg.fix_typos);
            theme::row_sep(ui, pal);
            ui.label(egui::RichText::new("Выбор варианта").size(14.0).color(pal.ink));
            let mut pm = self.cfg.pick_mode;
            if theme::segment(ui, pal, &mut pm, &[(PickMode::Off, "Выкл"), (PickMode::List, "Список у курсора"), (PickMode::Bar, "Полоса после исправления")]) {
                self.cfg.pick_mode = pm;
                changed = true;
            }
            let hint = match self.cfg.pick_mode {
                PickMode::Off => "Варианты не показываются.",
                PickMode::List => "При сомнении под курсором появляется список: Tab — следующий, Enter — выбрать, Esc — оставить.",
                PickMode::Bar => "После исправления у курсора видна полоса вариантов, Alt+1…3 заменяет слово.",
            };
            ui.label(egui::RichText::new(hint).size(12.0).color(pal.mutd));
        });
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Клавиши", None);
            ui.label(egui::RichText::new("Значения по умолчанию. Для изменения выберите поле.").size(12.0).color(pal.mutd));
            self.hotkey_row_v5(ui, pal, "Конвертация (последнее слово)", HotkeySlot::Convert);
            theme::row_sep(ui, pal);
            self.hotkey_row_v5(ui, pal, "Отмена исправления", HotkeySlot::Undo);
            theme::row_sep(ui, pal);
            self.hotkey_row_v5(ui, pal, "Сейф у курсора", HotkeySlot::Summon);
            theme::row_sep(ui, pal);
            self.hotkey_row_v5(ui, pal, "Пауза исправления", HotkeySlot::Pause);
            theme::row_sep(ui, pal);
            self.hotkey_row_v5(ui, pal, "Выделенное слово в словарь", HotkeySlot::Dict);
            theme::row_sep(ui, pal);
            changed |= theme::toggle_row(ui, pal, "Backspace сразу после исправления отменяет его", &mut self.cfg.undo_on_backspace);
        });
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Оформление", None);
            if self.skin_picker_v5(ui, pal) {
                changed = true;
            }
            theme::row_sep(ui, pal);
            let active_skin = super::skins::resolve(&self.cfg.skin);
            if active_skin.has_light {
                changed |= theme::toggle_row(ui, pal, "Светлая тема", &mut self.cfg.light_theme);
            } else {
                ui.label(egui::RichText::new(format!("Скин «{}» использует фиксированную палитру.", active_skin.name)).size(12.0).color(pal.mutd));
            }
            theme::row_sep(ui, pal);
            if self.logo_row_v5(ui, pal) {
                changed = true;
            }
            #[cfg(windows)]
            {
                theme::row_sep(ui, pal);
                ui.label(egui::RichText::new("Запуск от администратора нужен для подстановки в окна с повышенными правами.").size(12.0).color(pal.mutd));
                self.admin_section(ui, Some(pal));
            }
        });
        theme::card(ui, pal, |ui| {
            theme::card_title(ui, pal, "Программа", None);
            ui.label(egui::RichText::new(format!("Typed {}", env!("CARGO_PKG_VERSION"))).size(14.0).color(pal.mutd));
            ui.label(egui::RichText::new(self.path.display().to_string()).size(12.0).color(pal.mutd));
            if theme::secondary(ui, pal, "Показать мастер первого запуска").clicked() {
                self.welcome_dont_show = self.cfg.hide_welcome;
                self.welcome_open = true;
                self.v5.wizard_step = 0;
            }
        });
        if changed {
            self.save();
        }
    }

    fn logo_row_v5(&mut self, ui: &mut egui::Ui, pal: Palette) -> bool {
        let mut changed = false;
        let row_w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(row_w, 44.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(Vec2::new(row_w, 44.0));
            ui.label(egui::RichText::new("Логотип").size(14.0).color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for &style in layout_keeper_core::LogoStyle::ALL.iter().rev() {
                    let tex = self.logo_texture(ui.ctx(), style);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                    let selected = self.cfg.logo == style;
                    egui::Image::new(&tex).maintain_aspect_ratio(false).rounding(8.0).paint_at(ui, rect);
                    if selected {
                        ui.painter().rect_stroke(rect, 8.0, Stroke::new(2.0, pal.acc));
                    } else {
                        ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, if resp.hovered() { pal.acc } else { pal.line }));
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let resp = resp.on_hover_text(crate::logos::label(style));
                    if resp.clicked() && !selected {
                        self.cfg.logo = style;
                        self.apply_logo(ui.ctx());
                        changed = true;
                    }
                }
            });
        });
        changed
    }

    fn hotkey_row_v5(&mut self, ui: &mut egui::Ui, pal: Palette, label: &str, slot: HotkeySlot) {
        let row_w = ui.available_width();
        ui.allocate_ui_with_layout(Vec2::new(row_w, theme::SET_ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(Vec2::new(row_w, theme::SET_ROW));
            ui.label(egui::RichText::new(label).size(14.0).color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = match slot {
                    HotkeySlot::Convert => self.cfg.hotkey.to_string(),
                    HotkeySlot::Summon => super::summon_label().to_string(),
                    HotkeySlot::Undo => self.cfg.undo_key.to_string(),
                    HotkeySlot::Pause => self.cfg.pause_hotkey.map(|h| h.to_string()).unwrap_or_else(|| "не задана".into()),
                    HotkeySlot::Dict => self.cfg.dict_hotkey.map(|h| h.to_string()).unwrap_or_else(|| "не задана".into()),
                };
                let capturing = self.capturing_hotkey == Some(slot);
                let shown = if capturing { "нажмите сочетание…".to_string() } else { text };
                let bw = ui.available_width().min(240.0).max(120.0);
                let r = ui.add_sized(
                    Vec2::new(bw, theme::ROW),
                    egui::Button::new(egui::RichText::new(shown).color(pal.ink).size(13.0))
                        .fill(pal.muted_bg)
                        .stroke(Stroke::new(1.0, pal.line))
                        .rounding(Rounding::same(theme::btn_r())),
                );
                if r.clicked() {
                    self.capturing_hotkey = if capturing { None } else { Some(slot) };
                }
            });
        });
        if self.capturing_hotkey == Some(slot) {
            if let Some(hk) = crate::gui::read_captured_hotkey(ui.ctx()) {
                match slot {
                    HotkeySlot::Convert => self.cfg.hotkey = hk,
                    HotkeySlot::Summon => {
                        self.cfg.summon_hotkey = hk;
                        self.cfg.mark_summon_user_set();
                    }
                    HotkeySlot::Undo => self.cfg.undo_key = hk,
                    HotkeySlot::Pause => self.cfg.pause_hotkey = Some(hk),
                    HotkeySlot::Dict => self.cfg.dict_hotkey = Some(hk),
                }
                self.capturing_hotkey = None;
                self.save();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if slot == HotkeySlot::Dict {
                    self.cfg.dict_hotkey = None;
                    self.save();
                }
                if slot == HotkeySlot::Pause {
                    self.cfg.pause_hotkey = None;
                    self.save();
                }
                self.capturing_hotkey = None;
            }
        }
    }

    pub(super) fn about_v5(&mut self, ui: &mut egui::Ui, pal: Palette) {
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("О программе").size(22.0).strong().color(pal.ink));
            ui.label(egui::RichText::new(format!("Typed {}", env!("CARGO_PKG_VERSION"))).size(14.0).color(pal.mutd));
            ui.add_space(12.0);
            ui.label(egui::RichText::new("Поддержать").size(16.0).strong().color(pal.ink));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Boosty").size(14.0).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::secondary(ui, pal, "Открыть").clicked() {
                        self.donate_open_boosty();
                    }
                });
            });
            ui.add_space(12.0);
            self.donate_addresses_v5(ui, pal);
        });
    }

    fn donate_open_boosty(&mut self) {
        open_url(crate::gui::BOOSTY_URL);
    }

    fn donate_addresses_v5(&mut self, ui: &mut egui::Ui, pal: Palette) {
        for (name, addr) in [("USDT · TRC-20", crate::gui::USDT_TRC20), ("GRAM · TON", crate::gui::GRAM_TON)] {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let img = crate::gui::qr_image(addr);
                let tex = ui.ctx().load_texture(name, img, egui::TextureOptions::NEAREST);
                ui.image((tex.id(), Vec2::splat(88.0)));
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(name).size(14.0).strong().color(pal.ink));
                    ui.label(egui::RichText::new(addr).size(11.0).monospace().color(pal.mutd));
                    if theme::secondary(ui, pal, "Копировать").clicked() {
                        ui.ctx().copy_text(addr.to_string());
                    }
                });
            });
        }
    }

    pub(super) fn vault_main_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        if !matches!(self.vault.edit, Edit::None) {
            self.vault_editor_v5(ui, pal);
            return;
        }
        let state = self.vault.state_text();
        if self.vault.is_unlocked() {
            let n = self.vault.entry_count().unwrap_or(0);
            theme::card(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Сейф открыт").size(18.0).strong().color(pal.ink));
                        let mins = self.cfg.vault_idle_minutes;
                        let note = if mins == 0 { "запрётся при блокировке Windows".to_string() } else { format!("запрётся через {mins} мин без действий или при блокировке Windows") };
                        ui.label(egui::RichText::new(format!("{n} записей · {note}")).size(13.0).color(pal.mutd));
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Автоблокировка, мин").size(13.0).color(pal.mutd));
                            let r = ui.add(egui::DragValue::new(&mut self.cfg.vault_idle_minutes).range(0..=120).speed(0.2));
                            if r.changed() {
                                self.save();
                            }
                            ui.label(egui::RichText::new("0 — выключено").size(12.0).color(pal.mutd));
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::secondary(ui, pal, "Запереть").clicked() {
                            self.vault.lock();
                        }
                    });
                });
            });
            theme::card(ui, pal, |ui| {
                ui.label(egui::RichText::new("Короткий PIN").size(15.0).strong().color(pal.ink));
                ui.label(egui::RichText::new("Хранится только на этом компьютере. После блокировки Windows или сна им можно открыть сейф. Пять ошибок — снова мастер-пароль.").size(12.0).color(pal.mutd));
                ui.add_space(6.0);
                theme::field(ui, pal, &mut self.vault.pin_draft, "4–8 цифр", true);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if theme::secondary(ui, pal, "Запомнить PIN").clicked() {
                        let pin = self.vault.pin_draft.clone();
                        let _ = self.vault.save_pin(&pin);
                    }
                    if crate::session::pin_path().is_file() && theme::link(ui, pal, "Убрать PIN").clicked() {
                        self.vault.clear_pin();
                    }
                });
                if !self.vault.msg.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
                }
            });
            
            let slots = super::copies::inspect(&self.cfg);
            let placed = slots.iter().filter(|s| s.kind != super::copies::SlotKind::Local && !s.path.as_os_str().is_empty()).count();
            let stale = super::copies::copies_stale(&slots);
            theme::card(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Резервные копии").size(14.5).strong().color(pal.ink));
                    let (txt, col) = if placed == 0 {
                        ("ещё не настроены".to_owned(), pal.faint)
                    } else if stale {
                        (super::copies::stale_reason(&slots).unwrap_or_else(|| "копии устарели".into()), pal.warn)
                    } else {
                        (format!("мест: {} · актуальны", placed + 1), pal.ok)
                    };
                    ui.label(egui::RichText::new(txt).size(12.0).color(col));
                });
                ui.horizontal(|ui| {
                    if theme::secondary(ui, pal, "Копии в трёх местах").clicked() {
                        self.v5.vault_pane = VaultPane::Copies;
                    }
                    if theme::secondary(ui, pal, "Ключ восстановления").clicked() {
                        self.v5.ensure_recovery_secret();
                        self.v5.vault_pane = VaultPane::Recovery;
                    }
                    if theme::secondary(ui, pal, "Импорт…").clicked() {
                        self.v5.vault_pane = VaultPane::Import;
                    }
                });
            });
            self.vault_list_v5(ui, pal, focus);
            return;
        }
        let exists = self.vault.path.exists();
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new(if exists { "Сейф заперт" } else { "Создать сейф" }).size(18.0).strong().color(pal.ink));
            ui.add_space(8.0);
            if exists {
                if theme::link(ui, pal, "Открыть ключом восстановления").clicked() {
                    self.v5.vault_pane = VaultPane::RecoverUnlock;
                }
                ui.add_space(8.0);
                if self.vault.pin_ready() && !self.v5.master_unlock {
                    let field = theme::field(ui, pal, &mut self.vault.pin_draft, "PIN", true);
                    field.request_focus();
                    ui.add_space(8.0);
                    if theme::primary(ui, pal, "Открыть").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let pin = self.vault.pin_draft.clone();
                        let _ = self.vault.unlock_pin(&pin);
                        self.vault.pin_draft.clear();
                    }
                    if theme::link(ui, pal, "Мастер-пароль").clicked() {
                        self.v5.master_unlock = true;
                    }
                } else {
                    let _ = theme::field(ui, pal, &mut self.vault.pw1, "Мастер-пароль", true);
                    ui.add_space(8.0);
                    if theme::primary(ui, pal, "Открыть").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.submit_vault_lock_form();
                    }
                    if self.vault.pin_ready() && theme::link(ui, pal, "PIN").clicked() {
                        self.v5.master_unlock = false;
                    }
                }
            } else {
                ui.label(egui::RichText::new("Мастер-пароль нельзя восстановить. Сначала запишите ключ восстановления.").size(13.0).color(pal.mutd));
                ui.add_space(8.0);
                let _ = theme::field(ui, pal, &mut self.vault.pw1, "новый пароль (8+)", true);
                ui.add_space(6.0);
                let _ = theme::field(ui, pal, &mut self.vault.pw2, "повтор", true);
                ui.add_space(8.0);
                if theme::primary(ui, pal, "Создать").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.submit_vault_lock_form();
                }
            }
            if !self.vault.msg.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
            }
        });
        let _ = state;
    }

    pub(in crate::gui) fn submit_vault_lock_form(&mut self) {
        use layout_keeper_core::vault::Vault;
        if self.vault.pw1.is_empty() {
            return;
        }
        if self.vault.path.exists() {
            match Vault::open(&self.vault.path, &self.vault.pw1) {
                Ok(v) => self.vault.set_unlocked(v),
                Err(e) => self.vault.msg = format!("Ошибка: {e}"),
            }
        } else if self.vault.pw1 != self.vault.pw2 {
            self.vault.msg = "Не совпадают".into();
        } else if self.vault.pw1.chars().count() < 8 {
            self.vault.msg = "Короче 8 символов".into();
        } else {
            match Vault::create(&self.vault.pw1) {
                Ok(v) => {
                    self.vault.set_unlocked(v);
                    if let Err(e) = self.vault.unlocked_vault().unwrap().save(&self.vault.path) {
                        self.vault.msg = format!("Ошибка: {e}");
                    }
                }
                Err(e) => self.vault.msg = format!("Ошибка: {e}"),
            }
        }
        self.vault.pw1.clear();
        self.vault.pw2.clear();
    }

    fn vault_list_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        let ctx = ui.ctx().clone();
        let app = focus.app.clone();
        let n_logins = self.vault.unlocked_vault().map(|v| v.data.logins.len()).unwrap_or(0);
        theme::card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Логины").size(15.0).strong().color(pal.ink));
                ui.label(egui::RichText::new(format!("{n_logins}")).size(13.0).color(pal.mutd));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::link(ui, pal, "Добавить логин").clicked() {
                        let mut l = Login::default();
                        if let Some(a) = &app {
                            l.app_match = a.clone();
                        }
                        if let Some(d) = &focus.domain {
                            l.domain = d.clone();
                        }
                        self.vault.edit = Edit::Login(None, l);
                    }
                });
            });
            ui.label(egui::RichText::new("Кнопки печатают в окно, которое было активно перед Typed.").size(12.0).color(pal.mutd));
            if !self.vault.msg.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
            }
            ui.add_space(6.0);
            let mut action: Option<(usize, &'static str)> = None;
            if let Some(v) = self.vault.unlocked_vault() {
                let mut order: Vec<usize> = (0..v.data.logins.len()).collect();
                let rank = |i: usize| v.data.logins[i].rank(app.as_deref(), focus.title.as_deref(), focus.domain.as_deref());
                let is_match = |i: usize| rank(i) > 0;
                order.sort_by_key(|&i| std::cmp::Reverse(rank(i)));
                for (k, &i) in order.iter().enumerate() {
                    if k > 0 {
                        ui.separator();
                    }
                    let l = &v.data.logins[i];
                    let revealed = self.vault.reveal == Some(i);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if is_match(i) {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0, pal.acc);
                        }
                        ui.label(egui::RichText::new(&l.label).size(14.0).color(pal.ink));
                        ui.label(egui::RichText::new(&l.username).size(13.0).color(pal.mutd));
                        if revealed {
                            ui.label(egui::RichText::new(&l.password).size(13.0).monospace().color(pal.ink));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                        if theme::primary(ui, pal, "Логин").clicked() {
                            action = Some((i, "both"));
                        }
                        if theme::secondary(ui, pal, "Пароль").clicked() {
                            action = Some((i, "pass"));
                        }
                        if theme::secondary(ui, pal, "Имя").clicked() {
                            action = Some((i, "user"));
                        }
                        if theme::link(ui, pal, if revealed { "Скрыть" } else { "Показать" }).clicked() {
                            action = Some((i, if revealed { "hide" } else { "show" }));
                        }
                        if theme::link(ui, pal, "Изменить").clicked() {
                            action = Some((i, "edit"));
                        }
                        if theme::link(ui, pal, "Удалить").clicked() {
                            action = Some((i, "del"));
                        }
                    });
                }
            }
            if let Some((i, a)) = action {
                let l = self.vault.unlocked_vault().unwrap().data.logins[i].clone();
                match a {
                    "show" => self.vault.reveal = Some(i),
                    "hide" => self.vault.reveal = None,
                    "both" => { let _ = self.vault.fill(&ctx, Zeroizing::new(format!("{}\t{}", l.username, l.password)), false); }
                    "pass" => { let _ = self.vault.fill(&ctx, Zeroizing::new(l.password.clone()), false); }
                    "user" => { let _ = self.vault.fill(&ctx, Zeroizing::new(l.username.clone()), false); }
                    "edit" => self.vault.edit = Edit::Login(Some(i), l),
                    "del" => self.vault.confirm_delete = Some((true, i)),
                    _ => {}
                }
            }
        });
        theme::gap(ui);
        let n_cards = self.vault.unlocked_vault().map(|v| v.data.cards.len()).unwrap_or(0);
        theme::card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Карты").size(15.0).strong().color(pal.ink));
                ui.label(egui::RichText::new(format!("{n_cards}")).size(13.0).color(pal.mutd));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::link(ui, pal, "Добавить карту").clicked() {
                        self.vault.edit = Edit::Card(None, Card::default());
                    }
                });
            });
            let mut caction: Option<(usize, &'static str)> = None;
            if let Some(v) = self.vault.unlocked_vault() {
                for i in 0..v.data.cards.len() {
                    if i > 0 {
                        ui.separator();
                    }
                    let c = &v.data.cards[i];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(egui::RichText::new(&c.label).size(14.0).color(pal.ink));
                        ui.label(egui::RichText::new(format!("{} · {}", c.masked(), c.expiry)).size(13.0).monospace().color(pal.mutd));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                        if theme::primary(ui, pal, "Номер").clicked() {
                            caction = Some((i, "num"));
                        }
                        if theme::secondary(ui, pal, "Срок").clicked() {
                            caction = Some((i, "exp"));
                        }
                        if theme::secondary(ui, pal, "Имя").clicked() {
                            caction = Some((i, "name"));
                        }
                        if !c.cvc.is_empty() && theme::secondary(ui, pal, "CVC").clicked() {
                            caction = Some((i, "cvc"));
                        }
                        if theme::link(ui, pal, "Изменить").clicked() {
                            caction = Some((i, "edit"));
                        }
                        if theme::link(ui, pal, "Удалить").clicked() {
                            caction = Some((i, "del"));
                        }
                    });
                }
            }
            if let Some((i, a)) = caction {
                let c = self.vault.unlocked_vault().unwrap().data.cards[i].clone();
                let text = match a {
                    "num" => Some(c.number.chars().filter(|ch| ch.is_ascii_digit()).collect::<String>()),
                    "exp" => Some(c.expiry.clone()),
                    "name" => Some(c.holder.clone()),
                    "cvc" => Some(c.cvc.clone()),
                    "edit" => {
                        self.vault.edit = Edit::Card(Some(i), c);
                        None
                    }
                    "del" => {
                        self.vault.confirm_delete = Some((false, i));
                        None
                    }
                    _ => None,
                };
                if let Some(t) = text {
                    let _ = self.vault.fill(&ctx, Zeroizing::new(t), false);
                }
            }
            if let Some((is_login, i)) = self.vault.confirm_delete {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Удалить запись?").size(14.0).color(pal.ink));
                    if theme::secondary(ui, pal, "Нет").clicked() {
                        self.vault.confirm_delete = None;
                    }
                    if theme::primary(ui, pal, "Удалить").clicked() {
                        if let Some(v) = self.vault.vault.as_mut() {
                            if is_login && i < v.data.logins.len() {
                                v.data.logins.remove(i);
                            } else if !is_login && i < v.data.cards.len() {
                                v.data.cards.remove(i);
                            }
                        }
                        self.vault.confirm_delete = None;
                        self.vault.reveal = None;
                        self.vault.save();
                    }
                });
            }
        });
    }

    fn vault_editor_v5(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let mut done: Option<bool> = None;
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new(match self.vault.edit {
                Edit::Login(..) => "Запись",
                Edit::Card(..) => "Карта",
                Edit::None => "",
            }).size(18.0).strong().color(pal.ink));
            ui.add_space(8.0);
            match &mut self.vault.edit {
                Edit::Login(_, l) => {
                    theme::caption(ui, pal, "Название");
                    theme::field(ui, pal, &mut l.label, "", false);
                    theme::caption(ui, pal, "Логин");
                    theme::field(ui, pal, &mut l.username, "", false);
                    theme::caption(ui, pal, "Пароль");
                    let shown = &mut self.v5.show_pass;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let fw = (ui.available_width() - 40.0).max(80.0);
                        ui.allocate_ui_with_layout(Vec2::new(fw, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            theme::field(ui, pal, &mut l.password, "", !*shown);
                        });
                        if eye_button(ui, pal, *shown).on_hover_text(if *shown { "Скрыть пароль" } else { "Показать пароль" }).clicked() {
                            *shown = !*shown;
                        }
                    });
                    theme::caption(ui, pal, "Приложения");
                    theme::field(ui, pal, &mut l.app_match, "фрагменты пути через запятую: telegram, chrome", false);
                    theme::caption(ui, pal, "Адреса сайтов");
                    theme::field(ui, pal, &mut l.domain, "через запятую: mail.example.com, example.org", false);
                    theme::caption(ui, pal, "Заголовок окна");
                    theme::field(ui, pal, &mut l.title_match, "фрагмент заголовка, необязательно", false);
                    ui.label(egui::RichText::new("Заголовок хранится в сейфе только если вы его вписали. Адрес и заголовок не пишутся в журнал.").size(11.0).color(pal.mutd));
                    theme::caption(ui, pal, "Заметки");
                    ui.add(egui::TextEdit::multiline(&mut l.notes).desired_rows(2).desired_width(f32::INFINITY));
                }
                Edit::Card(_, c) => {
                    theme::caption(ui, pal, "Название");
                    theme::field(ui, pal, &mut c.label, "", false);
                    theme::caption(ui, pal, "Номер");
                    theme::field(ui, pal, &mut c.number, "", true);
                    theme::caption(ui, pal, "ММ/ГГ");
                    theme::field(ui, pal, &mut c.expiry, "", false);
                    theme::caption(ui, pal, "Владелец");
                    theme::field(ui, pal, &mut c.holder, "", false);
                    theme::caption(ui, pal, "CVC");
                    theme::field(ui, pal, &mut c.cvc, "", true);
                }
                Edit::None => {}
            }
            if !self.vault.msg.is_empty() {
                ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if theme::link(ui, pal, "Отмена").clicked() {
                    done = Some(false);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::primary(ui, pal, "Сохранить").clicked() {
                        done = Some(true);
                    }
                });
            });
        });
        let Some(save) = done else { return };
        if !save {
            self.vault.edit = Edit::None;
            return;
        }
        let edit = std::mem::replace(&mut self.vault.edit, Edit::None);
        let Some(v) = self.vault.vault.as_mut() else { return };
        match edit {
            Edit::Login(idx, mut l) => {
                if l.label.trim().is_empty() && l.username.trim().is_empty() {
                    self.vault.msg = "Укажите название или имя пользователя.".into();
                    self.vault.edit = Edit::Login(idx, l);
                    return;
                }
                l.domain = layout_keeper_core::vault::clean_domains(&l.domain);
                l.title_match = l.title_match.trim().to_string();
                l.app_match = layout_keeper_core::vault::clean_apps(&l.app_match);
                self.v5.show_pass = false;
                match idx {
                    Some(i) if i < v.data.logins.len() => v.data.logins[i] = l,
                    _ => v.data.logins.push(l),
                }
                self.vault.save();
            }
            Edit::Card(idx, c) => {
                let digits = c.number.chars().filter(|ch| ch.is_ascii_digit()).count();
                let exp_ok = {
                    let b = c.expiry.as_bytes();
                    b.len() == 5 && b[2] == b'/' && c.expiry[..2].parse::<u8>().is_ok_and(|m| (1..=12).contains(&m)) && c.expiry[3..].parse::<u8>().is_ok()
                };
                if !(12..=19).contains(&digits) || !exp_ok {
                    self.vault.msg = "Проверьте номер (12–19 цифр) и срок в формате ММ/ГГ.".into();
                    self.vault.edit = Edit::Card(idx, c);
                    return;
                }
                match idx {
                    Some(i) if i < v.data.cards.len() => v.data.cards[i] = c,
                    _ => v.data.cards.push(c),
                }
                self.vault.save();
            }
            Edit::None => {}
        }
    }

    pub(super) fn vault_popup_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        let close = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if close {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.vault.adopt_session();
        if self.v5.popup_recover {
            if theme::link(ui, pal, "Назад").clicked() {
                self.v5.popup_recover = false;
                return;
            }
            ui.spacing_mut().item_spacing.y = 8.0;
            self.vault_recover_unlock(ui, pal);
            return;
        }
        if !self.vault.path.exists() {
            ui.label(egui::RichText::new("Сейф ещё не создан").size(18.0).strong().color(pal.ink));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Создайте мастер-пароль в основном окне.").size(13.0).color(pal.mutd));
            ui.add_space(12.0);
            if theme::primary(ui, pal, "Создать сейф").clicked() {
                crate::platform::spawn_settings_gui_vault();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if !self.vault.is_unlocked() {
            ui.label(egui::RichText::new("Сейф заперт").size(16.0).strong().color(pal.ink));
            ui.add_space(12.0);
            let use_pin = self.vault.pin_ready() && !self.v5.master_unlock;
            let field = if use_pin {
                theme::field_ex(ui, pal, &mut self.vault.pin_draft, "PIN", true, 36.0, 10.0)
            } else {
                theme::field_ex(ui, pal, &mut self.vault.pw1, "Мастер-пароль", true, 36.0, 10.0)
            };
            if self.v5.search_focus {
                field.request_focus();
                self.v5.search_focus = false;
            }
            ui.add_space(12.0);
            let w = ui.available_width();
            if theme::primary_w(ui, pal, "Открыть", w).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if use_pin {
                    let pin = self.vault.pin_draft.clone();
                    let _ = self.vault.unlock_pin(&pin);
                    self.vault.pin_draft.clear();
                } else {
                    self.submit_vault_lock_form();
                }
            }
            if !self.vault.msg.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.vault.msg).size(12.0).color(pal.warn));
            }
            ui.add_space(12.0);
            if use_pin {
                if theme::link(ui, pal, "Мастер-пароль").clicked() {
                    self.v5.master_unlock = true;
                    self.v5.search_focus = true;
                }
            } else if self.vault.pin_ready() {
                if theme::link(ui, pal, "PIN").clicked() {
                    self.v5.master_unlock = false;
                    self.v5.search_focus = true;
                }
            }
            ui.add_space(6.0);
            if theme::link(ui, pal, "Открыть ключом восстановления").clicked() {
                self.v5.popup_recover = true;
                self.v5.recovery.recover_step = 0;
            }
            return;
        }
        let mut typed = String::new();
        if !self.v5.search_open {
            ui.input_mut(|i| {
                i.events.retain(|ev| match ev {
                    egui::Event::Text(t) => {
                        typed.push_str(t);
                        false
                    }
                    _ => true,
                });
            });
        }
        if !self.v5.search_open && !typed.is_empty() {
            self.v5.search_open = true;
            self.v5.vault_search.push_str(&typed);
            self.v5.search_focus = true;
            self.v5.popup_sel = 0;
        }
        if self.v5.search_open {
            let search = theme::search_field(ui, pal, &mut self.v5.vault_search, "Поиск");
            if self.v5.search_focus {
                search.request_focus();
                self.v5.search_focus = false;
            }
            if search.changed() {
                self.v5.popup_sel = 0;
            }
        } else if theme::search_stub(ui, pal, "Поиск").clicked() {
            self.v5.search_open = true;
            self.v5.search_focus = true;
        }
        ui.add_space(12.0);
        let q = self.v5.vault_search.to_lowercase();
        let app = focus.app.clone();
        let ctx = ui.ctx().clone();
        enum Row { Login(u8, usize), Card(usize) }
        let mut rows: Vec<Row> = Vec::new();
        if let Some(v) = self.vault.unlocked_vault() {
            let mut order: Vec<(u8, usize)> = Vec::new();
            for (i, l) in v.data.logins.iter().enumerate() {
                let blob = format!("{} {} {} {}", l.label, l.username, l.notes, l.domain).to_lowercase();
                if !q.is_empty() && !blob.contains(&q) {
                    continue;
                }
                order.push((l.rank(app.as_deref(), focus.title.as_deref(), focus.domain.as_deref()), i));
            }
            order.sort_by_key(|&(r, i)| (std::cmp::Reverse(r), i));
            for (r, i) in order {
                rows.push(Row::Login(r, i));
            }
            for (i, c) in v.data.cards.iter().enumerate() {
                let blob = format!("{} {}", c.label, c.number).to_lowercase();
                if q.is_empty() || blob.contains(&q) {
                    rows.push(Row::Card(i));
                }
            }
        }
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        let right = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight));
        let left = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft));
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let only_user = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num1));
        let only_pass = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num2));
        if !rows.is_empty() {
            if down {
                self.v5.popup_sel = (self.v5.popup_sel + 3).min(rows.len() - 1);
            }
            if up {
                self.v5.popup_sel = self.v5.popup_sel.saturating_sub(3);
            }
            if right {
                self.v5.popup_sel = (self.v5.popup_sel + 1).min(rows.len() - 1);
            }
            if left {
                self.v5.popup_sel = self.v5.popup_sel.saturating_sub(1);
            }
            if self.v5.popup_sel >= rows.len() {
                self.v5.popup_sel = 0;
            }
        }
        #[derive(Clone, Copy)]
        enum Kind { Both, User, Pass, Num }
        let mut act: Option<Kind> = None;
        if rows.is_empty() {
            ui.label(egui::RichText::new(if q.is_empty() { "В сейфе пока нет записей." } else { "Ничего не найдено." }).size(14.0).color(pal.mutd));
        }
        let mut clicked: Option<usize> = None;
        if let Some(v) = self.vault.unlocked_vault() {
            if !rows.is_empty() {
                let tile_h = 56.0;
                let n_rows = rows.len().div_ceil(3).min(2) as f32;
                let max_h = n_rows * tile_h + (n_rows - 1.0).max(0.0) * 8.0;
                egui::ScrollArea::vertical().id_salt("vault-popup-list").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    let tile = ((ui.available_width() - 16.0) / 3.0).floor().max(60.0);
                    for (ri, chunk) in rows.chunks(3).enumerate() {
                        ui.horizontal(|ui| {
                            for (ci, row) in chunk.iter().enumerate() {
                                let n = ri * 3 + ci;
                                let (title, sub) = match row {
                                    Row::Login(_, i) => {
                                        let l = &v.data.logins[*i];
                                        (l.label.clone(), l.username.clone())
                                    }
                                    Row::Card(i) => {
                                        let c = &v.data.cards[*i];
                                        (format!("Карта · {}", c.label), c.masked())
                                    }
                                };
                                let selected = n == self.v5.popup_sel;
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(tile, tile_h), egui::Sense::click());
                                let (fill, stroke) = if selected {
                                    (pal.acc_soft, Stroke::new(1.5, pal.acc))
                                } else {
                                    (pal.card, Stroke::new(1.0, if resp.hovered() { pal.acc } else { pal.line }))
                                };
                                ui.painter().rect(rect, 8.0, fill, stroke);
                                let inner = tile - 20.0;
                                let g1 = theme::elide(ui, &title, 14.0, pal.ink, inner);
                                let g2 = theme::elide(ui, &sub, 12.0, pal.mutd, inner);
                                let total = g1.size().y + 2.0 + g2.size().y;
                                let y0 = rect.center().y - total / 2.0;
                                let h1 = g1.size().y;
                                ui.painter().galley(egui::pos2(rect.left() + 10.0, y0), g1, pal.ink);
                                ui.painter().galley(egui::pos2(rect.left() + 10.0, y0 + h1 + 2.0), g2, pal.mutd);
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    clicked = Some(n);
                                }
                                if selected {
                                    ui.scroll_to_rect(rect, None);
                                }
                            }
                        });
                    }
                });
            }
        }
        if let Some(n) = clicked {
            self.v5.popup_sel = n;
            act = Some(match rows.get(n) {
                Some(Row::Card(_)) => Kind::Num,
                _ => match self.v5.popup_mode { 1 => Kind::User, 2 => Kind::Both, _ => Kind::Pass },
            });
        } else if !rows.is_empty() && (enter || only_user || only_pass) {
            act = Some(match rows.get(self.v5.popup_sel) {
                Some(Row::Card(_)) => Kind::Num,
                _ if only_user => Kind::User,
                _ if only_pass => Kind::Pass,
                _ => match self.v5.popup_mode { 1 => Kind::User, 2 => Kind::Both, _ => Kind::Pass },
            });
        }
        ui.add_space(12.0);
        let login = matches!(rows.get(self.v5.popup_sel), Some(Row::Login(_, _)));
        let card_sel = matches!(rows.get(self.v5.popup_sel), Some(Row::Card(_)));
        if login {
            if let Some(m) = theme::segment_pick(ui, pal, self.v5.popup_mode, &[(2u8, "Логин и пароль"), (1u8, "Только имя"), (0u8, "Только пароль")]) {
                self.v5.popup_mode = m;
                act = Some(match m { 1 => Kind::User, 2 => Kind::Both, _ => Kind::Pass });
            }
        } else if card_sel {
            let w = ui.available_width();
            if theme::primary_w(ui, pal, "Номер", w).clicked() {
                act = Some(Kind::Num);
            }
        }
        let text = if let (Some(kind), Some(v)) = (act, self.vault.unlocked_vault()) {
            rows.get(self.v5.popup_sel).map(|row| match (row, kind) {
                (Row::Login(_, i), Kind::Both) => {
                    let l = &v.data.logins[*i];
                    format!("{}\t{}", l.username, l.password)
                }
                (Row::Login(_, i), Kind::User) => v.data.logins[*i].username.clone(),
                (Row::Login(_, i), Kind::Pass) => v.data.logins[*i].password.clone(),
                (Row::Card(i), _) => v.data.cards[*i].number.chars().filter(|ch| ch.is_ascii_digit()).collect(),
                _ => String::new(),
            })
        } else {
            None
        };
        let typed_ok = if let Some(text) = text {
            self.vault.fill(&ctx, Zeroizing::new(text), true)
        } else {
            false
        };
        if typed_ok {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !self.vault.msg.is_empty() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&self.vault.msg).size(12.0).color(pal.warn));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Enter — по режиму. Ctrl+1 — только имя, Ctrl+2 — только пароль. Стрелки выбирают. Печать в прежнее окно, без буфера обмена.").size(12.0).color(pal.mutd));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme::link(ui, pal, "Открыть сейф").clicked() {
                crate::platform::spawn_settings_gui_vault();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::link(ui, pal, "Запереть").clicked() {
                    self.vault.lock();
                }
            });
        });
    }
}

fn app_badge(ui: &mut egui::Ui, pal: Palette, id: &str) {
    let name = basename(id);
    let letter: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let hue = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let cols = [pal.en, pal.acc, pal.ru, pal.ok];
    let col = cols[(hue % 4) as usize];
    let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
    let fill = egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 40);
    let edge = egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150);
    ui.painter().rect(r, 9.0, fill, egui::Stroke::new(1.0, edge));
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(15.0), pal.ink);
}

fn program_row(ui: &mut egui::Ui, pal: Palette, id: &str, lang: Lang, set: &mut Option<(String, Lang)>, drop: &mut Option<String>, remove: &str, toggle: Option<(&str, bool)>, hide: &mut Option<(String, bool)>) {
    ui.horizontal(|ui| {
        app_badge(ui, pal, id);
        let name_w = (ui.available_width() - 340.0).max(100.0);
        ui.allocate_ui_with_layout(Vec2::new(name_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_width(name_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(egui::RichText::new(basename(id)).size(14.0).monospace().color(pal.ink)).truncate());
            if id != basename(id) {
                ui.add(egui::Label::new(egui::RichText::new(id).size(11.5).color(pal.faint)).truncate());
            }
        });
        let mut pick = lang;
        if let Some(pick) = theme::segment_pick(ui, pal, pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]) {
            *set = Some((id.to_owned(), pick));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::muted_link(ui, pal, remove).clicked() {
                *drop = Some(id.to_owned());
            }
            if let Some((label, to)) = toggle {
                ui.add_space(8.0);
                if theme::muted_link(ui, pal, label).clicked() {
                    *hide = Some((id.to_owned(), to));
                }
            }
        });
    });
}

fn chip_row(ui: &mut egui::Ui, pal: Palette, items: &[String], drop: &mut Option<String>) {
    theme::wrap_row(ui, |ui| {
        for item in items {
            let (_, removed) = theme::chip(ui, pal, item, None);
            if removed {
                *drop = Some(item.clone());
            }
        }
    });
}

fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn eye_button(ui: &mut egui::Ui, pal: Palette, shown: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(32.0, theme::ROW), egui::Sense::click());
    let col = if resp.hovered() { pal.acc } else { pal.mutd };
    let c = r.center();
    let p = ui.painter();
    let pts: Vec<egui::Pos2> = (0..=24)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / 24.0;
            egui::pos2(c.x + 9.0 * t.cos(), c.y + 5.0 * t.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.4, col)));
    p.circle_filled(c, 2.6, col);
    if !shown {
        p.line_segment([c + Vec2::new(-9.0, 7.0), c + Vec2::new(9.0, -7.0)], Stroke::new(1.4, col));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
