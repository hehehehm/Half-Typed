use super::theme::{self, Palette};
use super::VaultPane;
use crate::gui::{App, AppMode, AppsPane, Focus, HotkeySlot, PendingDelete, Tab};
use crate::icons::basename;
use crate::vault_ui::Edit;
use eframe::egui::{self, Rounding, Stroke, Vec2};
use layout_keeper_core::Boldness;
use layout_keeper_core::{userdict, Lang};
use layout_keeper_core::vault::{Card, Login};
use zeroize::Zeroizing;

impl App {
    pub(super) fn apps_v5(&mut self, ui: &mut egui::Ui, pal: Palette, _focus: &Focus) {
        let mut changed = false;
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Программы").size(18.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Раскладка при переходе в программу, либо полное отключение Typed.").size(13.0).color(pal.mutd));
            ui.add_space(12.0);
            let n_prog = self.cfg.apps.len();
            let n_exc = self.cfg.exception_apps.len();
            let lab_p = format!("Программы {n_prog}");
            let lab_e = format!("Исключения {n_exc}");
            let mut pane = self.apps_pane;
            if theme::segment(ui, pal, &mut pane, &[(AppsPane::Programs, lab_p.as_str()), (AppsPane::Exceptions, lab_e.as_str())]) {
                self.apps_pane = pane;
                self.app_draft_focus = true;
            }
            ui.add_space(8.0);
            let suggest_key = self.consume_suggest_key(ui.ctx());
            let mut submit = false;
            let mut field_resp = None;
            ui.horizontal(|ui| {
                let btn_w = 128.0;
                let field_w = (ui.available_width() - btn_w - 8.0).max(80.0);
                let r = ui.allocate_ui_with_layout(Vec2::new(field_w, theme::ROW + 4.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    theme::field(ui, pal, &mut self.app_draft, "программа или путь", false)
                }).inner;
                if self.app_draft_focus {
                    r.request_focus();
                    self.app_draft_focus = false;
                }
                field_resp = Some(r);
                if theme::primary(ui, pal, "Добавить").clicked() || submit {
                    changed |= self.add_app_entry();
                }
            });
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
            if self.apps_pane == AppsPane::Programs {
                ui.add_space(6.0);
                let mut mode = self.app_mode;
                if theme::segment(ui, pal, &mut mode, &[(AppMode::Ru, "RU"), (AppMode::En, "EN")]) {
                    self.app_mode = mode;
                }
            }
        });
        ui.add_space(12.0);
        match self.apps_pane {
            AppsPane::Programs => {
                let mut entries: Vec<(String, Lang)> = self.cfg.apps.iter().map(|(k, l)| (k.clone(), *l)).collect();
                entries.sort_by(|a, b| basename(&a.0).to_lowercase().cmp(&basename(&b.0).to_lowercase()));
                theme::card(ui, pal, |ui| {
                    if entries.is_empty() {
                        ui.label(egui::RichText::new("Пока нет программ. Добавьте имя или путь.").size(13.0).color(pal.mutd));
                    }
                    let mut drop = None;
                    let mut set = None;
                    for (i, (id, lang)) in entries.iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(egui::RichText::new(basename(id)).size(14.0).color(pal.ink)).truncate());
                            if basename(id) != id {
                                ui.add(egui::Label::new(egui::RichText::new(id).size(12.0).color(pal.mutd)).truncate());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::link(ui, pal, "Убрать").clicked() {
                                    self.remember_deleted_program(id);
                                    drop = Some(id.clone());
                                }
                                let mut pick = *lang;
                                if theme::segment(ui, pal, &mut pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]) {
                                    set = Some((id.clone(), pick));
                                }
                            });
                        });
                    }
                    if let Some(id) = drop {
                        self.remove_app_entry(&id);
                        changed = true;
                    }
                    if let Some((id, lang)) = set {
                        self.cfg.set_layout(&id, lang);
                        changed = true;
                    }
                });
            }
            AppsPane::Exceptions => {
                let mut list: Vec<String> = self.cfg.exception_apps.iter().cloned().collect();
                list.sort_by(|a, b| basename(a).to_lowercase().cmp(&basename(b).to_lowercase()));
                theme::card(ui, pal, |ui| {
                    if list.is_empty() {
                        ui.label(egui::RichText::new("Нет исключений. В этих программах Typed полностью выключен.").size(13.0).color(pal.mutd));
                    }
                    let mut drop = None;
                    let labels: Vec<String> = list.iter().map(|id| basename(id).to_string()).collect();
                    chip_row(ui, pal, &labels, &mut drop);
                    if let Some(name) = drop.clone() {
                        drop = list.iter().find(|id| basename(id) == name).cloned();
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
                    ui.label(egui::RichText::new(format!("Удалено: {id}")).size(13.0).color(pal.ink));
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
            ui.label(egui::RichText::new("Словарь").size(18.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Свои слова, пропуск исправления и слова без правки опечаток.").size(13.0).color(pal.mutd));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let r = theme::field(ui, pal, &mut self.word_draft, "слово", false);
                let _ = r;
                if theme::primary(ui, pal, "Добавить").clicked() {
                    let _ = self.add_custom_word(); self.save();
                }
            });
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
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).size(15.0).strong().color(pal.ink));
                ui.label(egui::RichText::new(format!("{}", list.len())).size(13.0).color(pal.mutd));
            });
            ui.label(egui::RichText::new(hint).size(12.0).color(pal.mutd));
            ui.add_space(6.0);
            if list.is_empty() {
                ui.label(egui::RichText::new("Пока пусто.").size(13.0).color(pal.mutd));
            }
            let mut drop = None;
            if which == 0 {
                for (i, w) in list.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(w).size(14.0).color(pal.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::link(ui, pal, "Убрать").clicked() {
                                drop = Some(w.clone());
                            }
                        });
                    });
                }
            } else {
                chip_row(ui, pal, &list, &mut drop);
            }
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
            ui.label(egui::RichText::new("Исправление").size(16.0).strong().color(pal.ink));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Исправлять раскладку").size(14.0).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= theme::toggle(ui, pal, &mut self.cfg.autocorrect);
                });
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Смелость исправления").size(14.0).color(pal.ink));
            let mut b = self.cfg.boldness;
            if theme::segment(ui, pal, &mut b, &[(Boldness::Cautious, "Осторожно"), (Boldness::Typical, "Обычно"), (Boldness::Bold, "Смело")]) {
                self.cfg.boldness = b;
                changed = true;
            }
            ui.label(egui::RichText::new(self.cfg.boldness.hint()).size(13.0).color(pal.mutd));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Исправлять опечатки").size(14.0).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= theme::toggle(ui, pal, &mut self.cfg.fix_typos);
                });
            });
        });
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Клавиши").size(16.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Значения по умолчанию. Для изменения выберите поле.").size(13.0).color(pal.mutd));
            ui.add_space(8.0);
            self.hotkey_row_v5(ui, pal, "Конвертация (последнее слово)", HotkeySlot::Convert);
            self.hotkey_row_v5(ui, pal, "Отмена исправления", HotkeySlot::Undo);
            self.hotkey_row_v5(ui, pal, "Сейф у курсора", HotkeySlot::Summon);
            self.hotkey_row_v5(ui, pal, "Пауза исправления", HotkeySlot::Pause);
            ui.add_space(6.0);
            if settings_toggle_row(ui, pal, "Backspace сразу после исправления отменяет его", &mut self.cfg.undo_on_backspace) {
                changed = true;
            }
        });
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Оформление").size(16.0).strong().color(pal.ink));
            ui.add_space(8.0);
            if settings_toggle_row(ui, pal, "Светлая тема", &mut self.cfg.light_theme) {
                changed = true;
            }
            ui.add_space(8.0);
            if self.wallpaper_row(ui) {
                changed = true;
            }
            ui.add_space(8.0);
            #[cfg(windows)]
            {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Запуск от администратора настраивается здесь, если нужна подстановка в окна с повышенными правами.").size(13.0).color(pal.mutd));
                self.admin_section(ui);
            }
        });
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Программа").size(16.0).strong().color(pal.ink));
            ui.label(egui::RichText::new(format!("Typed {}", env!("CARGO_PKG_VERSION"))).size(13.0).color(pal.mutd));
            ui.label(egui::RichText::new(self.path.display().to_string()).size(12.0).color(pal.mutd));
            ui.add_space(8.0);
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

    fn hotkey_row_v5(&mut self, ui: &mut egui::Ui, pal: Palette, label: &str, slot: HotkeySlot) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(14.0).color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = match slot {
                    HotkeySlot::Convert => self.cfg.hotkey.to_string(),
                    HotkeySlot::Summon => super::summon_label().to_string(),
                    HotkeySlot::Undo => self.cfg.undo_key.to_string(),
                    HotkeySlot::Pause => self.cfg.pause_hotkey.map(|h| h.to_string()).unwrap_or_else(|| "не задана".into()),
                };
                let capturing = self.capturing_hotkey == Some(slot);
                let shown = if capturing { "нажмите сочетание…".to_string() } else { text };
                let r = ui.add_sized(
                    Vec2::new(240.0, theme::ROW),
                    egui::Button::new(egui::RichText::new(shown).color(pal.ink).size(13.0))
                        .fill(pal.muted_bg)
                        .stroke(Stroke::new(1.0, pal.line))
                        .rounding(Rounding::same(theme::BTN_R)),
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
                }
                self.capturing_hotkey = None;
                self.save();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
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
                        ui.label(egui::RichText::new(format!("{n} записей · открыт, пока Windows не заблокирован")).size(13.0).color(pal.mutd));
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
            ui.add_space(12.0);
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
            ui.add_space(12.0);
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

    fn submit_vault_lock_form(&mut self) {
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
        ui.add_space(12.0);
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
                    theme::field(ui, pal, &mut l.password, "", true);
                    theme::caption(ui, pal, "Приложение");
                    theme::field(ui, pal, &mut l.app_match, "фрагмент пути", false);
                    theme::caption(ui, pal, "Адрес сайта");
                    theme::field(ui, pal, &mut l.domain, "mail.example.com", false);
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
                l.domain = layout_keeper_core::vault::clean_domain(&l.domain);
                l.title_match = l.title_match.trim().to_string();
                l.app_match = l.app_match.trim().to_string();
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
            ui.label(egui::RichText::new("Сейф заперт").size(18.0).strong().color(pal.ink));
            ui.add_space(8.0);
            if self.vault.pin_ready() && !self.v5.master_unlock {
                let field = theme::field(ui, pal, &mut self.vault.pin_draft, "PIN", true);
                if self.v5.search_focus {
                    field.request_focus();
                    self.v5.search_focus = false;
                }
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
                let field = theme::field(ui, pal, &mut self.vault.pw1, "Мастер-пароль", true);
                if self.v5.search_focus {
                    field.request_focus();
                    self.v5.search_focus = false;
                }
                ui.add_space(8.0);
                if theme::primary(ui, pal, "Открыть").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.submit_vault_lock_form();
                }
                if self.vault.pin_ready() && theme::link(ui, pal, "PIN").clicked() {
                    self.v5.master_unlock = false;
                }
            }
            if !self.vault.msg.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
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
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("⌕").size(16.0).color(pal.mutd));
                let search = theme::field(ui, pal, &mut self.v5.vault_search, "поиск", false);
                if self.v5.search_focus {
                    search.request_focus();
                    self.v5.search_focus = false;
                }
                if search.changed() {
                    self.v5.popup_sel = 0;
                }
            });
        } else if theme::link(ui, pal, "⌕").clicked() {
            self.v5.search_open = true;
            self.v5.search_focus = true;
        }
        ui.add_space(8.0);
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
            ui.label(egui::RichText::new(if q.is_empty() { "В сейфе пока нет записей." } else { "Ничего не найдено." }).size(13.0).color(pal.mutd));
        }
        let mut clicked: Option<usize> = None;
        if let Some(v) = self.vault.unlocked_vault() {
            let list = egui::ScrollArea::vertical().id_salt("vault-popup-list").max_height(132.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            let tile = ((ui.available_width() - 16.0) / 3.0).max(96.0);
            for (n, row) in rows.iter().enumerate() {
                let (rank, title, sub) = match row {
                    Row::Login(r, i) => {
                        let l = &v.data.logins[*i];
                        (*r, l.label.clone(), l.username.clone())
                    }
                    Row::Card(i) => {
                        let c = &v.data.cards[*i];
                        (0, format!("Карта · {}", c.label), c.masked())
                    }
                };
                let selected = n == self.v5.popup_sel;
                let frame = egui::Frame::none()
                    .fill(if selected || rank > 0 { pal.acc_soft } else { pal.card })
                    .stroke(Stroke::new(1.0, if selected { pal.acc } else { pal.line }))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0));
                let resp = ui.allocate_ui(egui::vec2(tile, 56.0), |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(title).size(13.0).color(pal.ink));
                        ui.label(egui::RichText::new(sub).size(11.0).color(pal.mutd));
                    }).response
                }).inner.interact(egui::Sense::click());
                if resp.clicked() {
                    clicked = Some(n);
                }
                if selected {
                    ui.scroll_to_rect(resp.rect, Some(egui::Align::Center));
                }
            }
            });
            });
            let _ = list;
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
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            let login = matches!(rows.get(self.v5.popup_sel), Some(Row::Login(_, _)));
            if login && (if self.v5.popup_mode == 2 { theme::primary(ui, pal, "Логин и пароль") } else { theme::secondary(ui, pal, "Логин и пароль") }).clicked() {
                self.v5.popup_mode = 2;
                act = Some(Kind::Both);
            }
            if login && (if self.v5.popup_mode == 1 { theme::primary(ui, pal, "Только имя") } else { theme::secondary(ui, pal, "Только имя") }).clicked() {
                self.v5.popup_mode = 1;
                act = Some(Kind::User);
            }
            if login && (if self.v5.popup_mode == 0 { theme::primary(ui, pal, "Только пароль") } else { theme::secondary(ui, pal, "Только пароль") }).clicked() {
                self.v5.popup_mode = 0;
                act = Some(Kind::Pass);
            }
            if matches!(rows.get(self.v5.popup_sel), Some(Row::Card(_))) && theme::primary(ui, pal, "Номер").clicked() {
                act = Some(Kind::Num);
            }
        });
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
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Enter — логин, Tab и пароль. Ctrl+1 — только имя. Ctrl+2 — только пароль.").size(12.0).color(pal.mutd));
        ui.label(egui::RichText::new("Стрелки выбирают строку. Печать идёт в прежнее окно, без буфера обмена.").size(12.0).color(pal.mutd));
        ui.add_space(6.0);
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

fn chip_row(ui: &mut egui::Ui, pal: Palette, items: &[String], drop: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for item in items {
            egui::Frame::none()
                .fill(pal.muted_bg)
                .stroke(Stroke::new(1.0, pal.line))
                .rounding(egui::Rounding::same(14.0))
                .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(egui::RichText::new(item).size(13.0).color(pal.ink));
                        if ui.add(egui::Button::new(egui::RichText::new("×").size(13.0).color(pal.mutd)).fill(egui::Color32::TRANSPARENT).min_size(egui::vec2(16.0, 16.0))).clicked() {
                            *drop = Some(item.clone());
                        }
                    });
                });
        }
    });
}

fn settings_toggle_row(ui: &mut egui::Ui, pal: Palette, label: &str, on: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let lab = ui.add(egui::Label::new(egui::RichText::new(label).size(14.0).color(pal.ink)).sense(egui::Sense::click()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed |= theme::toggle(ui, pal, on);
        });
        if lab.clicked() {
            *on = !*on;
            changed = true;
        }
    });
    changed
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
