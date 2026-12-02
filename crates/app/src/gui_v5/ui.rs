use super::calib::BLOCKS;
use super::copies::{self, Freshness, SlotKind};
use super::import::{self, Format};
use super::recovery;
use super::theme::{self, Palette, WIN};
use super::{
    needs_permission_step, summon_label, trial_apply, Calib, Correction, KeyMedia, Ui5, VaultPane, WIZARD_TITLES,
};
use crate::gui::{App, Focus, Tab};
use crate::ui_style as st;
use eframe::egui::{self, Color32, Margin, Rounding, Stroke, Vec2};
use layout_keeper_core::Boldness;
use layout_keeper_core::Lang;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

impl App {
    pub(in crate::gui) fn draw_v5(&mut self, ctx: &egui::Context, focus: &Focus) {
        self.pull_corrections();
        self.poll_delivery();
        if self.vault_popup {
            st::apply(ctx, !self.cfg.light_theme, theme::ACC);
            let pal = Palette::new(self.cfg.light_theme);
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(Color32::TRANSPARENT).inner_margin(Margin::same(8.0)))
                .show(ctx, |ui| {
                    self.vault_popup_v5(ui, pal, focus);
                });
            return;
        }
        if self.panel_only {
            st::apply(ctx, !self.cfg.light_theme, theme::ACC);
            let pal = Palette::new(self.cfg.light_theme);
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(pal.bg).inner_margin(Margin::same(16.0)))
                .show(ctx, |ui| {
                    self.paint_tray_panel(ui, pal, focus);
                });
            if self.ui_visible {
                crate::platform::spawn_settings_gui();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        self.handle_shortcuts(ctx);
        if self.tab == Tab::Apps {
            self.catalog.ensure_scan();
        }
        self.catalog.poll(ctx);
        self.expire_pending_delete(ctx);
        st::apply(ctx, !self.cfg.light_theme, theme::ACC);
        let pal = Palette::new(self.cfg.light_theme);
        if self.welcome_open {
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(pal.bg).inner_margin(Margin::same(24.0)))
                .show(ctx, |ui| {
                    self.first_run(ui, pal);
                });
            return;
        }
        if self.cfg.wants_summon_notice() || self.copies_mark_visible() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        egui::SidePanel::left("nav")
            .exact_width(theme::SIDE_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(pal.side).inner_margin(Margin::same(12.0)))
            .show(ctx, |ui| self.sidebar(ui, pal, focus));
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(Margin::symmetric(20.0, 16.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if self.tab == Tab::Home {
                        self.home_v5(ui, pal, focus);
                    } else if self.tab == Tab::Vault {
                        self.vault_v5(ui, pal, focus);
                    } else if self.tab == Tab::Donate {
                        self.about_v5(ui, pal);
                    } else {
                        match self.tab {
                            Tab::Apps => self.apps_v5(ui, pal, focus),
                            Tab::Words => self.words_v5(ui, pal),
                            Tab::Settings => self.settings_v5(ui, pal),
                            _ => {}
                        }
                    }
                });
            });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Typed").size(20.0).strong().color(pal.ink));
        ui.add_space(12.0);
        let items = [(Tab::Home, "Дом"), (Tab::Apps, "Программы"), (Tab::Words, "Словарь"), (Tab::Settings, "Настройки")];
        let mut go = None;
        for (tab, label) in items {
            if nav_item(ui, pal, label, self.tab == tab, None) {
                go = Some(tab);
            }
            ui.add_space(2.0);
        }
        ui.add_space(8.0);
        let (x0, x1) = {
            let r = ui.max_rect();
            (r.left() + 10.0, r.right() - 10.0)
        };
        let y = ui.cursor().min.y;
        ui.painter().line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(1.0, pal.line));
        ui.add_space(10.0);
        let vault_lab = "Сейф";
        let stale = self.copies_mark_visible();
        let status = self.vault.state_text();
        if nav_vault(ui, pal, vault_lab, status, self.tab == Tab::Vault, stale) {
            go = Some(Tab::Vault);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(8.0);
            if nav_item(ui, pal, "О программе", self.tab == Tab::Donate, None) {
                go = Some(Tab::Donate);
            }
        });
        if let Some(t) = go {
            if t == Tab::Vault {
                self.v5.vault_pane = VaultPane::Main;
            }
            self.go(t);
        }
        let _ = focus;
    }

    fn copies_mark_visible(&self) -> bool {
        let slots = copies::inspect(&self.cfg);
        if !copies::copies_stale(&slots) {
            return false;
        }
        let Some(ts) = self.cfg.copies_stale_dismissed_unix else { return true };
        let Some(saved) = self.cfg.copies_stale_dismissed_hash.as_deref() else { return true };
        let Some(hash) = copies::local_hash_hex() else { return true };
        if saved != hash {
            return true;
        }
        copies::now_unix().saturating_sub(ts) >= 86_400
    }

    fn dismiss_copies_mark(&mut self) {
        self.cfg.copies_stale_dismissed_unix = Some(copies::now_unix());
        self.cfg.copies_stale_dismissed_hash = copies::local_hash_hex();
        self.v5.copies_dismissed = true;
        self.save();
    }

    fn vault_mark(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let stale = self.copies_mark_visible();
        let state = self.vault.state_text();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(egui::RichText::new(format!("Сейф: {state}")).size(13.0).color(pal.ink));
            if stale {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, pal.warn);
                ui.label(egui::RichText::new("копии устарели").size(13.0).color(pal.warn));
                if ui.add(egui::Button::new(egui::RichText::new("Скрыть").size(12.0).color(pal.mutd)).fill(egui::Color32::TRANSPARENT).min_size(Vec2::new(0.0, 22.0))).clicked() {
                    self.dismiss_copies_mark();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(summon_label()).size(12.0).color(pal.mutd));
            });
        });
    }

    fn home_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        if self.cfg.wants_summon_notice() {
            self.summon_notice(ui, pal);
            ui.add_space(12.0);
        }
        theme::card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                let col = if self.cfg.paused { pal.mutd } else { pal.ok };
                ui.painter().circle_filled(r.center(), 5.0, col);
                let title = if self.cfg.paused {
                    "Typed на паузе"
                } else {
                    "Typed включён"
                };
                ui.label(egui::RichText::new(title).size(16.0).strong().color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::secondary(ui, pal, if self.cfg.paused { "Возобновить" } else { "Пауза" }).clicked() {
                        self.cfg.paused = !self.cfg.paused;
                        self.save();
                    }
                });
            });
            ui.label(egui::RichText::new("Пауза отключает только исправление.").size(13.0).color(pal.mutd));
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            theme::card(&mut cols[0], pal, |ui| {
                ui.label(egui::RichText::new("Текущая программа").size(13.0).color(pal.mutd));
                let name = focus.app.as_deref().map(crate::icons::basename).unwrap_or("—");
                ui.label(egui::RichText::new(name).size(18.0).strong().color(pal.ink));
                let mut lang = focus.layout;
                if let Some(app) = focus.app.as_deref() {
                    if let Some(l) = self.cfg.layout_for(app) {
                        lang = Some(l);
                    }
                }
                let mut pick = lang.unwrap_or(Lang::Ru);
                if theme::segment(ui, pal, &mut pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]) {
                    if let Some(app) = focus.app.clone() {
                        self.cfg.set_layout(&app, pick);
                        self.save();
                    }
                }
                ui.add_space(6.0);
                let excluded = focus.app.as_deref().map(|a| self.cfg.is_exception(a)).unwrap_or(false);
                let lab = if excluded { "Включить здесь" } else { "Отключить здесь" };
                if theme::link(ui, pal, lab).clicked() {
                    if let Some(app) = focus.app.clone() {
                        if excluded {
                            self.cfg.exception_apps.retain(|e| e.to_lowercase() != app.to_lowercase());
                        } else {
                            self.cfg.add_exception(&app);
                        }
                        self.save();
                    }
                }
            });
            theme::card(&mut cols[1], pal, |ui| {
                ui.label(egui::RichText::new("Смелость исправления").size(13.0).color(pal.mutd));
                ui.add_space(4.0);
                let mut b = self.cfg.boldness;
                if theme::segment(ui, pal, &mut b, &[(Boldness::Cautious, "Осторожно"), (Boldness::Typical, "Обычно"), (Boldness::Bold, "Смело")]) {
                    self.cfg.boldness = b;
                    self.save();
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new(b.hint()).size(13.0).color(pal.mutd));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Исправлять опечатки").size(14.0).color(pal.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::toggle(ui, pal, &mut self.cfg.fix_typos) {
                            self.save();
                        }
                    });
                });
            });
        });
        ui.add_space(12.0);
        theme::card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Последние исправления").size(14.0).strong().color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Отмена: Backspace сразу после исправления").size(12.0).color(pal.mutd));
                });
            });
            ui.add_space(6.0);
            if self.v5.corrections.is_empty() {
                ui.label(egui::RichText::new("Пока нет исправлений в этом сеансе.").size(13.0).color(pal.mutd));
            } else {
                let rows: Vec<Correction> = self.v5.corrections.iter().rev().take(8).cloned().collect();
                for (i, c) in rows.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(Vec2::new(120.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(&c.typed).size(14.0).color(pal.mutd));
                        });
                        ui.allocate_ui_with_layout(Vec2::new(130.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("→").size(14.0).color(pal.mutd));
                            ui.label(egui::RichText::new(&c.fixed).size(14.0).strong().color(pal.ink));
                        });
                        ui.label(egui::RichText::new(&c.app).size(13.0).color(pal.mutd));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if c.undone {
                                ui.label(egui::RichText::new("отменено · слово исключено").size(12.0).color(pal.mutd));
                            } else if theme::link(ui, pal, "Отменить").clicked() {
                                self.cfg.add_never_correct(&c.typed);
                                if let Some(x) = self.v5.corrections.iter_mut().rev().find(|x| x.typed == c.typed && x.fixed == c.fixed) {
                                    x.undone = true;
                                }
                                crate::recent::mark_undone(&c.typed, &c.fixed);
                                self.save();
                            }
                        });
                    });
                }
            }
        });
        ui.add_space(12.0);
        theme::card(ui, pal, |ui| {
            self.vault_mark(ui, pal);
        });
    }

    fn summon_notice(&mut self, ui: &mut egui::Ui, pal: Palette) {
        theme::info_blue(ui, pal, "Сочетание сейфа: Ctrl+Alt+V", "Прежнее сочетание Ctrl+Shift+V больше не перехватывается и доступно программам.");
        ui.add_space(0.0);
        egui::Frame::none()
            .fill(pal.acc_soft)
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(16.0, 0.0))
            .show(ui, |ui| {
                if let Some(note) = self.altgr_line() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(format!("△ {note}")).size(13.0).color(pal.warn));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::primary(ui, pal, "Закрыть").clicked() {
                        self.cfg.dismiss_summon_notice();
                        self.save();
                    }
                    if theme::secondary(ui, pal, "Вернуть Ctrl+Shift+V").clicked() {
                        self.cfg.revert_summon_hotkey();
                        self.save();
                    }
                });
                ui.add_space(16.0);
            });
    }

    fn altgr_line(&self) -> Option<String> {
        if let Some(s) = &self.v5.altgr_note {
            return Some(s.clone());
        }
        if cfg!(target_os = "macos") {
            return None;
        }
        Some("В раскладках, где AltGr+V вводит символ, это нажатие не перехватывается. Сейф: левые Ctrl+Alt+V.".into())
    }

    fn first_run(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if !needs_permission_step() && self.v5.wizard_step == 1 {
            self.v5.wizard_step = 2;
        }
        let max_w = 640.0;
        ui.vertical_centered(|ui| {
            ui.set_max_width(max_w);
            theme::card(ui, pal, |ui| {
                ui.set_min_width((ui.available_width()).min(max_w - 8.0));
                self.wizard_dots(ui, pal);
                ui.add_space(16.0);
                match self.v5.wizard_step {
                    0 => self.wiz_intro(ui, pal),
                    1 => self.wiz_perm(ui, pal),
                    2 => self.wiz_keys(ui, pal),
                    3 => self.wiz_bold(ui, pal),
                    _ => self.wiz_vault(ui, pal),
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        if self.v5.wizard_step > 0 && theme::muted_link(ui, pal, "Назад").clicked() {
                            let mut s = self.v5.wizard_step.saturating_sub(1);
                            if s == 1 && !needs_permission_step() {
                                s = 0;
                            }
                            self.v5.wizard_step = s;
                        }
                        if self.v5.wizard_step < 4 && self.v5.wizard_step != 3 {
                            if theme::muted_link(ui, pal, "«Готово» — остальные параметры по умолчанию").clicked() {
                                self.finish_wizard();
                            }
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let next = if self.v5.wizard_step >= 4 { "Готово" } else { "Дальше" };
                        if theme::primary(ui, pal, next).clicked() {
                            self.wiz_next();
                        }
                        if self.v5.wizard_step == 3 && (self.v5.calib.started || self.v5.calib.done) {
                            if theme::secondary(ui, pal, "Пропустить калибровку").clicked() {
                                self.v5.calib.skipped = true;
                                self.v5.calib.started = false;
                            }
                        } else if self.v5.wizard_step < 4 && theme::secondary(ui, pal, "Готово").clicked() {
                            self.finish_wizard();
                        }
                    });
                });
            });
        });
    }

    fn wizard_dots(&self, ui: &mut egui::Ui, pal: Palette) {
        let step = self.v5.wizard_step;
        let col_w = 88.0;
        let total = col_w * 5.0;
        let start = ui.max_rect().center().x - total / 2.0;
        let y = ui.cursor().min.y + 11.0;
        for i in 0..4u8 {
            let x0 = start + col_w * i as f32 + col_w / 2.0 + 12.0;
            let x1 = start + col_w * (i as f32 + 1.0) + col_w / 2.0 - 12.0;
            let col = if i < step { pal.acc } else { pal.line };
            ui.painter().line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(2.0, col));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let left = start - ui.max_rect().left();
            if left > 0.0 {
                ui.add_space(left);
            }
            for i in 0..5u8 {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.horizontal(|ui| {
                        ui.add_space((col_w - 22.0) / 2.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        let fill = if i <= step { pal.acc } else { pal.line };
                        ui.painter().circle_filled(r.center(), 11.0, fill);
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", i + 1),
                            theme::font(12.0),
                            Color32::WHITE,
                        );
                    });
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        let mut t = egui::RichText::new(WIZARD_TITLES[i as usize])
                            .size(11.0)
                            .color(if i == step { pal.ink } else { pal.mutd });
                        if i == step {
                            t = t.strong();
                        }
                        ui.label(t);
                    });
                });
            }
        });
    }

    fn wiz_next(&mut self) {
        if self.v5.wizard_step >= 4 {
            self.finish_wizard();
            return;
        }
        let mut n = self.v5.wizard_step + 1;
        if n == 1 && !needs_permission_step() {
            n = 2;
        }
        self.v5.wizard_step = n;
    }

    fn finish_wizard(&mut self) {
        self.welcome_open = false;
        self.cfg.welcome_gen = layout_keeper_core::config::CURRENT_WELCOME_GEN;
        self.cfg.hide_welcome = true;
        self.cfg.notice_gen = layout_keeper_core::config::CURRENT_NOTICE_GEN;
        self.save();
    }

    fn wiz_intro(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(egui::RichText::new("Что делает Typed").size(26.0).strong().color(pal.ink));
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Typed исправляет слова, набранные в другой раскладке, и опечатки. Для каждой программы запоминается выбранная раскладка.").size(14.0).color(pal.ink));
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Пауза отключает только исправление. Сейф открывается отдельным сочетанием клавиш и хранит записи локально.").size(14.0).color(pal.ink));
    }

    fn wiz_perm(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(egui::RichText::new("Разрешение системы").size(26.0).strong().color(pal.ink));
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Для исправления текста в других программах требуется разрешение системы на доступ к вводу.").size(14.0).color(pal.ink));
        ui.add_space(10.0);
        if theme::primary(ui, pal, "Открыть параметры системы").clicked() {
            crate::platform::open_accessibility_settings();
        }
        ui.add_space(6.0);
        let ok = crate::platform::accessibility_trusted();
        let t = if ok { "Разрешение получено." } else { "После выдачи разрешения этот шаг можно продолжить." };
        ui.label(egui::RichText::new(t).size(13.0).color(if ok { pal.ok } else { pal.mutd }));
    }

    fn wiz_keys(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(egui::RichText::new("Клавиши").size(26.0).strong().color(pal.ink));
        ui.label(egui::RichText::new("Значения по умолчанию. Для изменения выберите поле.").size(13.0).color(pal.mutd));
        ui.add_space(10.0);
        key_row(ui, pal, "Конвертация (последнее слово)", "Pause · macOS: Shift+Shift");
        key_row(ui, pal, "Отмена исправления", "Backspace сразу");
        key_row(ui, pal, "Сейф у курсора", "Ctrl+Alt+V · macOS: Ctrl+Shift+V");
        let pause = self.cfg.pause_hotkey.as_ref().map(|h| h.to_string()).unwrap_or_else(|| "не задана".into());
        key_row(ui, pal, "Пауза исправления", &pause);
        if let Some(note) = self.altgr_line() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("△ {note}")).size(13.0).color(pal.warn));
        }
        ui.add_space(12.0);
        self.trial_box(ui, pal);
    }

    fn trial_box(&mut self, ui: &mut egui::Ui, pal: Palette) {
        egui::Frame::none()
            .fill(pal.muted_bg)
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Проверка: введите ghbdtn и пробел").size(13.0).color(pal.ink));
                let r = ui.add(egui::TextEdit::singleline(&mut self.v5.trial).desired_width(ui.available_width()).font(theme::font(16.0)));
                if r.changed() {
                    if trial_apply(&mut self.v5.trial) {
                        self.v5.trial_ok = true;
                    }
                }
                if self.v5.trial_ok {
                    ui.label(egui::RichText::new("Исправлено. Backspace сразу после исправления отменяет его.").size(13.0).color(pal.ok));
                }
            });
    }

    fn wiz_bold(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(egui::RichText::new("Смелость").size(26.0).strong().color(pal.ink));
        ui.label(egui::RichText::new("Порог уверенности, при котором Typed вносит исправление.").size(13.0).color(pal.mutd));
        ui.add_space(8.0);
        let mut b = self.cfg.boldness;
        if theme::segment(ui, pal, &mut b, &[(Boldness::Cautious, "Осторожно"), (Boldness::Typical, "Обычно"), (Boldness::Bold, "Смело")]) {
            self.cfg.boldness = b;
            self.save();
        }
        ui.add_space(12.0);
        egui::Frame::none()
            .fill(pal.muted_bg)
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Калибровка по манере набора · необязательно, ~1 мин").size(13.0).strong().color(pal.ink));
                if !self.v5.calib.started && !self.v5.calib.done {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme::primary(ui, pal, "Попробовать").clicked() {
                            self.v5.calib = Calib::default();
                            self.v5.calib.restrict_layouts(true, true);
                            self.v5.calib.started = true;
                        }
                        if theme::secondary(ui, pal, "Пропустить").clicked() {
                            self.v5.calib.skipped = true;
                        }
                    });
                } else if self.v5.calib.started && !self.v5.calib.done {
                    self.calib_block(ui, pal);
                }
                if self.v5.calib.done {
                    if let Some(s) = self.v5.calib.suggested {
                        if !self.v5.calib.applied {
                            self.cfg.boldness = s;
                            self.v5.calib.applied = true;
                            self.save();
                        }
                        ui.add_space(8.0);
                        egui::Frame::none()
                            .stroke(Stroke::new(1.0, pal.ok))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(s.result_text()).size(13.0).color(pal.ok));
                            });
                    }
                }
            });
    }

    fn calib_block(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (i, n) = self.v5.calib.shown_progress();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for k in 0..n {
                let fill = if k < i { pal.acc } else { pal.line };
                let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 6.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 3.0, fill);
            }
            ui.label(egui::RichText::new(format!("{i} из {n}")).size(12.0).color(pal.mutd));
        });
        ui.label(egui::RichText::new("Введите текст; исправлять ошибки не требуется:").size(13.0).color(pal.ink));
        let prompt = self.v5.calib.prompt();
        ui.add_space(4.0);
        egui::Frame::none().fill(pal.card).rounding(Rounding::same(6.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
            ui.label(egui::RichText::new(prompt).size(15.0).color(pal.mutd));
        });
        let before = self.v5.calib.typed.clone();
        let r = ui.add(egui::TextEdit::singleline(&mut self.v5.calib.typed).desired_width(ui.available_width()).font(theme::font(16.0)));
        if r.changed() {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let bs = self.v5.calib.typed.len() < before.len();
            let typed = self.v5.calib.typed.clone();
            self.v5.calib.on_text(typed, now, bs);
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.v5.calib.advance();
        }
        let next_hint = self.v5.calib.blocks.get(self.v5.calib.block + 1).map(|i| BLOCKS[*i].1);
        if let Some(h) = next_hint {
            ui.label(egui::RichText::new(format!("Далее: «{h}».")).size(12.0).color(pal.mutd));
        }
        ui.label(egui::RichText::new("Учитываются только интервалы между нажатиями и удаления. Текст не сохраняется.").size(12.0).color(pal.mutd));
    }

    fn wiz_vault(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(egui::RichText::new("Сейф").size(26.0).strong().color(pal.ink));
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Сейф хранит логины и карты локально. Мастер-пароль не хранится и не восстанавливается. Без пароля сейф открывается только ключом восстановления, если он создан. Без пароля и ключа доступ к данным невозможен, в том числе для Typed.").size(14.0).color(pal.ink));
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Копии размещаются в трёх местах и обновляются только вручную.").size(14.0).color(pal.ink));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, pal, "Создать сейф").clicked() {
                self.finish_wizard();
                self.go(Tab::Vault);
            }
            if theme::secondary(ui, pal, "Позже").clicked() {
                self.finish_wizard();
            }
        });
    }

    fn vault_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        match self.v5.vault_pane {
            VaultPane::Main => self.vault_main_v5(ui, pal, focus),
            VaultPane::Copies => self.vault_copies(ui, pal),
            VaultPane::Recovery => self.vault_recovery(ui, pal),
            VaultPane::Import => self.vault_import(ui, pal),
            VaultPane::RecoverUnlock => self.vault_recover_unlock(ui, pal),
        }
    }

    fn vault_copies(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if self.vault.is_unlocked() {
            let n = self.vault.entry_count().unwrap_or(0);
            let mins = self.cfg.vault_idle_minutes;
            theme::card(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Сейф открыт").size(18.0).strong().color(pal.ink));
                        ui.label(egui::RichText::new(format!("{n} записей · автоблокировка через {mins} мин бездействия")).size(13.0).color(pal.mutd));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::secondary(ui, pal, "Запереть").clicked() {
                            self.vault.lock();
                            self.v5.vault_pane = VaultPane::Main;
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
        let slots = copies::inspect(&self.cfg);
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Копии в трёх местах").size(18.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Локальный файл, вторая папка и облако. Обновление только этой кнопкой. По почте и в Telegram уходит уже зашифрованный файл.").size(13.0).color(pal.mutd));
            if let Some(reason) = copies::stale_reason(&slots) {
                ui.add_space(8.0);
                theme::stale_banner(ui, pal, &reason);
            }
            ui.add_space(8.0);
            for (i, s) in slots.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(s.title()).size(15.0).strong().color(pal.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let col = match s.freshness {
                            Freshness::Current => pal.ok,
                            _ => pal.warn,
                        };
                        ui.label(egui::RichText::new(copies::status_line(s)).size(13.0).color(col));
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, col);
                    });
                });
                if !s.path.as_os_str().is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(&s.label).size(12.0).monospace().color(pal.mutd)).wrap());
                }
                if !s.detail.is_empty() && s.detail != "Указать папку" {
                    ui.label(egui::RichText::new(&s.detail).size(12.0).color(pal.mutd));
                }
                if s.kind != SlotKind::Local {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if theme::link(ui, pal, "Выбрать папку").clicked() {
                            if let Some(p) = pick_folder(if s.kind == SlotKind::External { "Вторая копия" } else { "Облачная папка" }) {
                                if s.kind == SlotKind::External {
                                    self.cfg.vault_copy_external = Some(p);
                                } else {
                                    self.cfg.vault_copy_cloud = Some(p);
                                }
                                self.save();
                            }
                        }
                        let set = if s.kind == SlotKind::External { self.cfg.vault_copy_external.is_some() } else { self.cfg.vault_copy_cloud.is_some() };
                        if set && theme::link(ui, pal, "Очистить").clicked() {
                            if s.kind == SlotKind::External {
                                self.cfg.vault_copy_external = None;
                            } else {
                                self.cfg.vault_copy_cloud = None;
                            }
                            self.save();
                        }
                    });
                    let ideas = if s.kind == SlotKind::External { copies::suggest_external() } else { copies::suggest_cloud() };
                    if !ideas.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (p, name) in ideas.into_iter().take(4) {
                                if theme::link(ui, pal, &name).clicked() {
                                    if s.kind == SlotKind::External {
                                        self.cfg.vault_copy_external = Some(p);
                                    } else {
                                        self.cfg.vault_copy_cloud = Some(p);
                                    }
                                    self.save();
                                }
                            }
                        });
                    }
                }
            }
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("Облако: папка синхронизации").size(14.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Папка выше — каталог Dropbox, Диска или другого клиента. Ниже можно дополнительно отправить тот же зашифрованный файл.").size(12.0).color(pal.mutd));
            theme::caption(ui, pal, "Почта, кому");
            let mut changed = false;
            changed |= theme::field(ui, pal, &mut self.cfg.vault_mail_to, "name@example.com", false).changed();
            theme::caption(ui, pal, "От кого");
            changed |= theme::field(ui, pal, &mut self.cfg.vault_mail_from, "если пусто — логин SMTP", false).changed();
            theme::caption(ui, pal, "Сервер SMTP");
            ui.horizontal(|ui| {
                let port_w = 88.0;
                let host_w = (ui.available_width() - port_w - 8.0).max(120.0);
                ui.allocate_ui_with_layout(Vec2::new(host_w, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    changed |= theme::field(ui, pal, &mut self.cfg.vault_smtp_host, "smtp.example.com", false).changed();
                });
                ui.allocate_ui_with_layout(Vec2::new(port_w, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    changed |= ui.add(egui::DragValue::new(&mut self.cfg.vault_smtp_port).range(1..=65535)).changed();
                });
            });
            theme::caption(ui, pal, "Логин SMTP");
            changed |= theme::field(ui, pal, &mut self.cfg.vault_smtp_user, "", false).changed();
            theme::caption(ui, pal, "Пароль SMTP");
            changed |= theme::field(ui, pal, &mut self.cfg.vault_smtp_pass, "", true).changed();
            if let Some(ts) = self.cfg.vault_copy_mail_unix {
                ui.label(egui::RichText::new(format!("Письмо отправлено {}", copies::format_local(ts))).size(12.0).color(pal.ok));
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Telegram").size(14.0).strong().color(pal.ink));
            theme::caption(ui, pal, "Токен бота");
            changed |= theme::field(ui, pal, &mut self.cfg.vault_tg_token, "", true).changed();
            theme::caption(ui, pal, "Chat id");
            changed |= theme::field(ui, pal, &mut self.cfg.vault_tg_chat, "", false).changed();
            if let Some(ts) = self.cfg.vault_copy_tg_unix {
                ui.label(egui::RichText::new(format!("Файл отправлен {}", copies::format_local(ts))).size(12.0).color(pal.ok));
            }
            if changed {
                self.save();
            }
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                if theme::primary(ui, pal, "Обновить все три").clicked() {
                    self.run_copy_update();
                }
                if theme::secondary(ui, pal, "Восстановить из копии").clicked() {
                    self.restore_vault_copy();
                }
            });
            if !self.v5.copy_note.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.v5.copy_note).size(13.0).color(pal.mutd));
            }
            if copies::local_inside_cloud(&copies::local_vault_path(), self.cfg.vault_copy_cloud.as_deref()) {
                ui.add_space(6.0);
                theme::info_amber(ui, pal, "Папка сейфа лежит внутри синхронизируемой папки, локальная и облачная копии совпадут.", "");
            }
        });
        ui.add_space(10.0);
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Та же пометка в панели трея и на Доме. Значок трея не меняется, уведомления не показываются.").size(13.0).color(pal.ink));
            ui.add_space(8.0);
            egui::Frame::none()
                .stroke(Stroke::new(1.0, pal.line))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    self.vault_mark(ui, pal);
                });
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Скрытая пометка о копиях появится снова, если файл сейфа изменится или пройдут сутки.").size(12.0).color(pal.mutd));
        });
    }

    fn vault_recovery(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.add_space(8.0);
        self.v5.ensure_recovery_secret();
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Ключ восстановления").size(22.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Позволяет открыть сейф без мастер-пароля.").size(13.0).color(pal.mutd));
            ui.add_space(8.0);
            let mut media = self.v5.recovery.media;
            if theme::segment(ui, pal, &mut media, &[(KeyMedia::Drive, "Флешка"), (KeyMedia::Paper, "Бумага")]) {
                self.v5.recovery.media = media;
            }
            ui.add_space(8.0);
            if self.v5.recovery.media == KeyMedia::Drive {
                ui.label(egui::RichText::new("Куда записать").size(13.0).color(pal.mutd));
                let drives = copies::suggest_external();
                if self.v5.recovery.drive.is_none() && !self.v5.recovery.drive_hold {
                    self.v5.recovery.drive = drives.first().map(|d| d.0.clone());
                }
                let current = self.v5.recovery.drive.clone();
                egui::ComboBox::from_id_salt("rec-drive")
                    .selected_text(current.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Указать папку".into()))
                    .show_ui(ui, |ui| {
                        for (p, name) in &drives {
                            if ui.selectable_label(current.as_ref() == Some(p), format!("{} — {}", name, p.display())).clicked() {
                                self.v5.recovery.drive = Some(p.clone());
                                self.v5.recovery.drive_hold = false;
                            }
                        }
                    });
                if theme::link(ui, pal, "Указать папку").clicked() {
                    if let Some(p) = pick_folder("Куда записать ключ") {
                        self.v5.recovery.drive = Some(p);
                        self.v5.recovery.drive_hold = false;
                    }
                }
                let same = self.drive_holds_copy();
                if same {
                    ui.add_space(8.0);
                    let letter = self.v5.recovery.drive.as_ref().and_then(|p| p.to_str()).unwrap_or("");
                    theme::info_amber(
                        ui,
                        pal,
                        &format!("На носителе {letter} находится копия сейфа."),
                        "Ключ и копия на одном носителе позволяют открыть сейф без пароля и вне Typed.",
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("PIN-код").size(14.0).color(pal.ink));
                    let _ = theme::toggle(ui, pal, &mut self.v5.recovery.pin_on);
                    ui.label(egui::RichText::new("включено по умолчанию").size(12.0).color(pal.mutd));
                });
                if self.v5.recovery.pin_on {
                    ui.horizontal(|ui| {
                        let w = 220.0;
                        ui.allocate_ui_with_layout(Vec2::new(w, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            theme::field(ui, pal, &mut self.v5.recovery.pin, "", true);
                        });
                        ui.label(egui::RichText::new("не менее 6 цифр").size(12.0).color(pal.mutd));
                    });
                }
            } else {
                ui.label(egui::RichText::new(&self.v5.recovery.paper).size(16.0).monospace().color(pal.ink));
                ui.label(egui::RichText::new("Снимок или облачная копия кода дают доступ к сейфу тому, кто их получит.").size(12.0).color(pal.mutd));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(egui::RichText::new("Дополнительная проверка: код из приложения").size(15.0).strong().color(pal.ink));
            let b32 = recovery::encode_totp_secret(&self.v5.recovery.totp_secret);
            let url = recovery::otpauth_url(&b32);
            let img = crate::gui::qr_image(&url);
            let tex = ui.ctx().load_texture("totp-qr", img, egui::TextureOptions::NEAREST);
            ui.horizontal(|ui| {
                ui.image((tex.id(), egui::vec2(96.0, 96.0)));
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Отсканируйте в приложении-аутентификаторе и введите код для проверки:").size(13.0).color(pal.ink));
                    ui.add_space(6.0);
                    six_digits(ui, pal, &mut self.v5.recovery.totp_input);
                    if self.v5.recovery.totp_input.len() == 6 {
                        let unix = copies::now_unix();
                        self.v5.recovery.totp_ok = recovery::totp_ok(&self.v5.recovery.totp_secret, &self.v5.recovery.totp_input, unix);
                    }
                    if self.v5.recovery.totp_ok {
                        ui.label(egui::RichText::new("Код принят.").size(13.0).color(pal.ok));
                    }
                    ui.label(egui::RichText::new("Код не шифрует файл. Он запрашивается только при открытии ключом восстановления в Typed.").size(12.0).color(pal.mutd));
                });
            });
            ui.label(egui::RichText::new("Открытие ключом требует кода из приложения. Без пароля и приложения доступа нет.").size(12.0).color(pal.mutd));
            ui.add_space(8.0);
            theme::checkbox(ui, pal, &mut self.v5.recovery.saved, "Ключ сохранён");
            if !self.vault.msg.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                if theme::muted_link(ui, pal, "Позже").clicked() {
                    self.vault.msg.clear();
                    self.v5.vault_pane = VaultPane::Main;
                }
                let label = if self.v5.recovery.media == KeyMedia::Drive {
                    if let Some(p) = &self.v5.recovery.drive {
                        let name = p.file_name().and_then(|s| s.to_str()).or_else(|| p.to_str()).unwrap_or("носитель");
                        format!("Записать на {name}")
                    } else {
                        "Записать ключ".into()
                    }
                } else {
                    "Записать ключ рядом с сейфом".into()
                };
                if theme::secondary(ui, pal, &label).clicked() {
                    self.write_recovery_key();
                }
                if self.v5.recovery.media == KeyMedia::Drive && theme::secondary(ui, pal, "Другой носитель").clicked() {
                    self.v5.recovery.drive = None;
                    self.v5.recovery.drive_hold = true;
                }
            });
        });
    }

    fn drive_holds_copy(&self) -> bool {
        let Some(drive) = &self.v5.recovery.drive else { return false };
        let Some(ext) = &self.cfg.vault_copy_external else { return false };
        drive == ext || ext.starts_with(drive) || copies::slot_file(drive) == *ext
    }

    fn write_recovery_key(&mut self) {
        let pin = if self.v5.recovery.pin_on { self.v5.recovery.pin.clone() } else { String::new() };
        if self.v5.recovery.pin_on && pin.chars().filter(|c| c.is_ascii_digit()).count() < 6 {
            self.vault.msg = "PIN — не меньше 6 цифр.".into();
            return;
        }
        if !self.v5.recovery.saved {
            self.vault.msg = "Отметьте, что ключ сохранён.".into();
            return;
        }
        if self.v5.recovery.media == KeyMedia::Drive && self.v5.recovery.drive.is_none() {
            self.vault.msg = "Выберите папку для ключа.".into();
            return;
        }
        let secret = self.v5.recovery.secret.clone();
        let paper = self.v5.recovery.paper.clone();
        let totp = self.v5.recovery.totp_secret.clone();
        let Some(v) = self.vault.vault.as_mut() else {
            self.vault.msg = "Сначала откройте сейф.".into();
            return;
        };
        if !totp.is_empty() {
            v.data.totp_secret = recovery::encode_paper(&totp);
        }
        if let Err(e) = v.save(&self.vault.path) {
            self.vault.msg = format!("Не удалось сохранить сейф: {e}");
            return;
        }
        let dest = if self.v5.recovery.media == KeyMedia::Drive {
            self.v5.recovery.drive.as_ref().map(|d| d.join(recovery::KEY_FILE_NAME))
        } else {
            Some(recovery::rec_path_next_to(&copies::local_vault_path()))
        };
        let Some(path) = dest else {
            self.vault.msg = "Выберите папку для ключа.".into();
            return;
        };
        if let Err(e) = v.write_recovery(&secret, &pin, &path) {
            self.vault.msg = format!("Не удалось записать ключ: {e}");
            return;
        }
        if self.v5.recovery.media == KeyMedia::Drive {
            let _ = recovery::write_code(&path, &paper);
        }
        let local = recovery::rec_path_next_to(&copies::local_vault_path());
        if path != local {
            let _ = v.write_recovery(&secret, &pin, &local);
        }
        self.vault.msg.clear();
        self.v5.vault_pane = VaultPane::Main;
    }

    fn vault_recover_unlock(&mut self, ui: &mut egui::Ui, pal: Palette) {
        theme::card(ui, pal, |ui| {
            if self.v5.recovery.recover_step == 0 {
                ui.label(egui::RichText::new("Шаг 1 из 2 · Ключ").size(16.0).strong().color(pal.ink));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    if theme::primary(ui, pal, "Носитель с ключом").clicked() {
                        self.v5.recovery.recover_file_mode = true;
                        if let Some(p) = rfd_pick() {
                            let key = recovery::resolve_key(&p);
                            self.v5.recovery.recover_key = Some(key.clone());
                            if let Some(code) = recovery::read_code_near(&key) {
                                self.v5.recovery.recover_paper = code;
                            }
                        }
                    }
                    if theme::secondary(ui, pal, "Код с бумаги").clicked() {
                        self.v5.recovery.recover_file_mode = false;
                        self.v5.recovery.recover_key = None;
                    }
                });
                ui.add_space(6.0);
                if let Some(p) = &self.v5.recovery.recover_key {
                    ui.label(egui::RichText::new(p.display().to_string()).size(12.0).monospace().color(pal.mutd));
                }
                theme::field(ui, pal, &mut self.v5.recovery.recover_paper, "Код с бумаги", false);
                if let Err(e) = recovery::decode_paper(&self.v5.recovery.recover_paper) {
                    if !self.v5.recovery.recover_paper.is_empty() && self.v5.recovery.recover_paper.chars().filter(|c| *c != '-').count() > 8 {
                        ui.label(egui::RichText::new(e).size(12.0).color(pal.warn));
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(Vec2::new(220.0, theme::ROW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        theme::field(ui, pal, &mut self.v5.recovery.recover_pin, "PIN ключа", true);
                    });
                    if theme::primary(ui, pal, "Дальше").clicked() {
                        if recovery::decode_paper(&self.v5.recovery.recover_paper).is_ok() {
                            self.v5.recovery.recover_step = 1;
                        }
                    }
                });
            } else if !self.v5.recovery.offer_new_master {
                ui.label(egui::RichText::new("Шаг 2 из 2 · Код из приложения").size(16.0).strong().color(pal.ink));
                ui.label(egui::RichText::new("Ключ принят. Введите код из приложения:").size(14.0).color(pal.ink));
                six_digits(ui, pal, &mut self.v5.recovery.recover_totp);
                ui.label(egui::RichText::new("До ввода верного кода записи недоступны.").size(12.0).color(pal.mutd));
                ui.label(egui::RichText::new("При утере телефона откройте сейф паролем и привяжите приложение повторно.").size(12.0).color(pal.mutd));
                if theme::primary(ui, pal, "Открыть").clicked() {
                    if let Ok(secret) = recovery::decode_paper(&self.v5.recovery.recover_paper) {
                        let pin = self.v5.recovery.recover_pin.as_str();
                        let path = self.v5.recovery.recover_key.clone().unwrap_or_else(|| recovery::rec_path_next_to(&copies::local_vault_path()));
                        if let Ok(v) = layout_keeper_core::vault::Vault::open_recovery(&secret, pin, &path) {
                            let totp = v.data.totp_secret.clone();
                            let ok = if totp.is_empty() {
                                true
                            } else {
                                let bytes = recovery::decode_paper(&totp).unwrap_or_else(|_| totp.into_bytes());
                                recovery::totp_ok(&bytes, &self.v5.recovery.recover_totp, copies::now_unix())
                                    || recovery::totp_ok(&self.v5.recovery.totp_secret, &self.v5.recovery.recover_totp, copies::now_unix())
                            };
                            if ok {
                                self.vault.msg.clear();
                                self.v5.recovery.secret = secret;
                                self.v5.recovery.pin = pin.to_string();
                                self.vault.take_recovered(v);
                                self.v5.recovery.offer_new_master = true;
                            } else {
                                self.vault.msg = "Код из приложения не подошёл.".into();
                            }
                        } else {
                            self.vault.msg = "Ключ не открылся. Проверьте код, PIN и файл.".into();
                        }
                    }
                }
                if !self.vault.msg.is_empty() {
                    ui.label(egui::RichText::new(&self.vault.msg).size(13.0).color(pal.warn));
                }
            } else {
                ui.label(egui::RichText::new("Задать новый мастер-пароль").size(16.0).strong().color(pal.ink));
                ui.add(egui::TextEdit::singleline(&mut self.v5.recovery.new_master).password(true).desired_width(240.0));
                ui.horizontal(|ui| {
                    if theme::primary(ui, pal, "Сохранить пароль").clicked() && !self.v5.recovery.new_master.is_empty() {
                        self.vault.change_recovered_password(&self.v5.recovery.new_master);
                        self.rewrite_recovery_keys();
                        self.v5.vault_pane = VaultPane::Main;
                        self.v5.recovery.offer_new_master = false;
                    }
                    if theme::secondary(ui, pal, "Позже").clicked() {
                        self.v5.vault_pane = VaultPane::Main;
                        self.v5.recovery.offer_new_master = false;
                    }
                });
            }
        });
    }

    fn vault_import(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if let Some(n) = self.v5.import.done_count {
            theme::card(ui, pal, |ui| {
                ui.label(egui::RichText::new(format!("Импортировано записей: {n}")).size(20.0).strong().color(pal.ink));
                if let Some(p) = &self.v5.import.path {
                    ui.label(egui::RichText::new(format!("Исходный файл остаётся на диске:\n{}", p.display())).size(13.0).color(pal.ink));
                }
                ui.label(egui::RichText::new("Файл содержит пароли в незашифрованном виде.").size(13.0).color(pal.ink));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Удаление: перезапись и удаление без Корзины. На SSD и в APFS перезапись не гарантирует уничтожение данных.").size(13.0).color(pal.mutd));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::secondary(ui, pal, "Удалить файл").clicked() {
                        if let Some(p) = &self.v5.import.path {
                            let _ = import::shred_file(p);
                        }
                        self.v5.import = Default::default();
                        self.v5.vault_pane = VaultPane::Main;
                    }
                    if theme::secondary(ui, pal, "Оставить файл").clicked() {
                        self.v5.import = Default::default();
                        self.v5.vault_pane = VaultPane::Main;
                    }
                });
            });
            return;
        }
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Импорт в сейф").size(22.0).strong().color(pal.ink));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let name = self.v5.import.path.as_ref().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or("файл не выбран");
                ui.add(egui::Label::new(egui::RichText::new(name).size(14.0).color(pal.ink)).truncate());
                if theme::link(ui, pal, "Выбрать…").clicked() {
                    if let Some(p) = rfd_pick() {
                        self.load_import_file(p);
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Формат (определён автоматически, можно изменить)").size(12.0).color(pal.mutd));
            let mut fmt = self.v5.import.format;
            for f in [Format::Bitwarden, Format::KeePass, Format::OnePassword, Format::Browser, Format::OtherCsv] {
                if theme::radio(ui, pal, fmt == f, f.label(), f.hint()).clicked() {
                    fmt = f;
                }
            }
            if fmt != self.v5.import.format {
                self.v5.import.format = fmt;
                if self.v5.import.path.is_some() {
                    self.reload_import_preview();
                }
            }
            let kdbx_file = self.v5.import.path.as_ref().and_then(|p| p.extension()).and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("kdbx")).unwrap_or(false)
                || (self.v5.import.format == Format::KeePass && self.v5.import.path.is_some());
            if kdbx_file {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("KeePass (KDBX)").size(16.0).strong().color(pal.ink));
                ui.label(egui::RichText::new("Пароль базы KeePass:").size(13.0).color(pal.ink));
                let resp = theme::field(ui, pal, &mut self.v5.import.kdbx_pass, "", true);
                ui.label(egui::RichText::new("После чтения затирается в памяти. Файл KDBX зашифрован и остаётся без изменений.").size(12.0).color(pal.mutd));
                if (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || theme::primary(ui, pal, "Прочитать").clicked() {
                    self.reload_import_preview();
                }
            }
            if let Some(pr) = self.v5.import.preview.as_ref() {
                ui.separator();
                ui.label(egui::RichText::new(format!("Найдено {} записи: {} логинов, {} карты.", pr.total(), pr.logins.len(), pr.cards.len())).size(14.0).strong().color(pal.ink));
                if pr.duplicates > 0 {
                    ui.label(egui::RichText::new(format!("{} совпадают с существующими: добавляются с пометкой.", pr.duplicates)).size(13.0).color(pal.mutd));
                }
                if pr.attachments > 0 {
                    ui.label(egui::RichText::new(format!("{} вложения не поддерживаются и не импортируются.", pr.attachments)).size(13.0).color(pal.mutd));
                }
                if pr.totp_notes > 0 {
                    ui.label(egui::RichText::new(format!("{} секрета 2FA записываются в заметки с пометкой «секрет 2FA».", pr.totp_notes)).size(13.0).color(pal.mutd));
                }
                ui.label(egui::RichText::new("Файл обрабатывается в памяти; содержимое в журнал не пишется.").size(12.0).color(pal.mutd));
                if let Some(e) = &pr.error {
                    ui.label(egui::RichText::new(e).size(13.0).color(pal.warn));
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::link(ui, pal, "Отмена").clicked() {
                    self.v5.vault_pane = VaultPane::Main;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let n = self.v5.import.preview.as_ref().map(|p| p.total()).unwrap_or(0);
                    if n > 0 && theme::primary(ui, pal, &format!("Импортировать {n}")).clicked() {
                        if let Some(pr) = self.v5.import.preview.take() {
                            let n = pr.total();
                            self.vault.merge_logins_and_cards(pr.logins, pr.cards);
                            self.v5.import.done_count = Some(n);
                        }
                    }
                });
            });
        });
    }

}

fn nav_item(ui: &mut egui::Ui, pal: Palette, label: &str, on: bool, extra: Option<&str>) -> bool {
    let r = ui.allocate_response(Vec2::new(ui.available_width(), 32.0), egui::Sense::click());
    if on {
        ui.painter().rect_filled(r.rect, 8.0, pal.card);
    }
    ui.painter().text(
        r.rect.left_center() + Vec2::new(14.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        theme::font(15.0),
        pal.ink,
    );
    if let Some(e) = extra {
        ui.painter().text(r.rect.right_center() - Vec2::new(10.0, 0.0), egui::Align2::RIGHT_CENTER, e, theme::font(12.0), pal.mutd);
    }
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

fn nav_vault(ui: &mut egui::Ui, pal: Palette, label: &str, status: &str, on: bool, stale: bool) -> bool {
    let r = ui.allocate_response(Vec2::new(ui.available_width(), 32.0), egui::Sense::click());
    if on {
        ui.painter().rect_filled(r.rect, 8.0, pal.card);
    } else {
        ui.painter().rect_stroke(r.rect, 8.0, Stroke::new(1.0, pal.line));
    }
    ui.painter().text(r.rect.left_center() + Vec2::new(14.0, 0.0), egui::Align2::LEFT_CENTER, label, theme::font(15.0), pal.ink);
    let mut x = r.rect.right() - 12.0;
    if stale {
        ui.painter().circle_filled(egui::pos2(x, r.rect.center().y), 3.5, pal.warn);
        x -= 12.0;
    }
    ui.painter().text(egui::pos2(x, r.rect.center().y), egui::Align2::RIGHT_CENTER, status, theme::font(13.0), pal.ink);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

fn six_digits(ui: &mut egui::Ui, pal: Palette, value: &mut String) {
    value.retain(|c| c.is_ascii_digit());
    if value.len() > 6 {
        value.truncate(6);
    }
    let id = ui.id().with("six-digits");
    let mut focus = ui.memory(|m| m.has_focus(id));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for i in 0..6 {
            let ch = value.chars().nth(i).unwrap_or(' ');
            theme::digit_box(ui, pal, ch, focus && i == value.len().min(5));
        }
        let r = ui.add_sized(Vec2::ZERO, egui::TextEdit::singleline(value).id(id).frame(false));
        if !focus {
            r.request_focus();
        }
        let _ = focus;
    });
}

fn key_row(ui: &mut egui::Ui, pal: Palette, label: &str, value: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.set_min_height(theme::ROW);
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(label).size(14.0).color(pal.ink));
        ui.add_space(12.0);
        let w = ui.available_width().max(200.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, theme::ROW), egui::Sense::hover());
        ui.painter().rect(r, 8.0, pal.muted_bg, Stroke::NONE);
        ui.painter().text(r.left_center() + Vec2::new(12.0, 0.0), egui::Align2::LEFT_CENTER, value, theme::font(13.0), pal.ink);
    });
}

fn rfd_pick() -> Option<std::path::PathBuf> {
    pick_system_file()
}

fn pick_folder(title: &str) -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='{title}'; if($d.ShowDialog() -eq 'OK'){{$d.SelectedPath}}"
        );
        if let Ok(out) = std::process::Command::new("powershell").args(["-NoProfile", "-STA", "-Command", &script]).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(std::path::PathBuf::from(p));
                }
            }
        }
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!("POSIX path of (choose folder with prompt \"{title}\")");
        if let Ok(out) = std::process::Command::new("osascript").args(["-e", &script]).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(std::path::PathBuf::from(p));
                }
            }
        }
        return None;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let candidates: &[(&str, &[&str])] = &[
            ("zenity", &["--file-selection", "--directory", &format!("--title={title}")]),
            ("kdialog", &["--getexistingdirectory", "."]),
            ("yad", &["--file-selection", "--directory", "--title", title]),
        ];
        for (bin, args) in candidates {
            if let Ok(out) = std::process::Command::new(bin).args(*args).output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(std::path::PathBuf::from(p));
                    }
                }
            }
        }
        None
    }
}

fn pick_system_file() -> Option<std::path::PathBuf> {
    let title = "Импорт в сейф";
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Title='{title}'; $d.Filter='Базы и таблицы (*.kdbx;*.csv;*.json)|*.kdbx;*.csv;*.json|Все файлы (*.*)|*.*'; if($d.ShowDialog() -eq 'OK'){{$d.FileName}}"
        );
        if let Ok(out) = std::process::Command::new("powershell").args(["-NoProfile", "-STA", "-Command", &script]).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(std::path::PathBuf::from(p));
                }
            }
        }
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!("POSIX path of (choose file with prompt \"{title}\")");
        if let Ok(out) = std::process::Command::new("osascript").args(["-e", &script]).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(std::path::PathBuf::from(p));
                }
            }
        }
        return None;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = title;
        let candidates: &[(&str, &[&str])] = &[
            ("zenity", &["--file-selection", &format!("--title={title}"), "--file-filter=Базы и таблицы | *.kdbx *.csv *.json"]),
            ("kdialog", &["--getopenfilename", ".", "*.kdbx *.csv *.json"]),
            ("yad", &["--file-selection", "--title=Импорт в сейф"]),
        ];
        for (bin, args) in candidates {
            if let Ok(out) = std::process::Command::new(bin).args(*args).output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(std::path::PathBuf::from(p));
                    }
                }
            }
        }
        None
    }
}

impl App {
    fn load_import_file(&mut self, p: std::path::PathBuf) {
        let hint = std::fs::read(&p).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        self.v5.import.format = import::detect(&p, &hint);
        self.v5.import.path = Some(p);
        self.v5.import.preview = None;
        self.v5.import.kdbx_pass.clear();
        let kdbx = self.v5.import.path.as_ref().and_then(|x| x.extension()).and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("kdbx")).unwrap_or(false);
        if !kdbx {
            self.reload_import_preview();
        }
    }

    fn reload_import_preview(&mut self) {
        let Some(p) = self.v5.import.path.clone() else { return };
        let existing = self.vault.data_ref().cloned().unwrap_or_default();
        self.v5.import.preview = Some(import::parse_file(&p, &self.v5.import.kdbx_pass, &existing));
    }

    fn rewrite_recovery_keys(&mut self) {
        let secret = if !self.v5.recovery.secret.is_empty() {
            self.v5.recovery.secret.clone()
        } else {
            recovery::decode_paper(&self.v5.recovery.recover_paper).unwrap_or_default()
        };
        if secret.is_empty() {
            return;
        }
        let pin = if !self.v5.recovery.pin.is_empty() {
            self.v5.recovery.pin.as_str()
        } else {
            self.v5.recovery.recover_pin.as_str()
        };
        let local = recovery::rec_path_next_to(&copies::local_vault_path());
        let mut paths = vec![local];
        if let Some(d) = &self.v5.recovery.drive {
            paths.push(d.join(recovery::KEY_FILE_NAME));
        }
        if let Some(v) = self.vault.unlocked_vault() {
            for path in paths {
                let _ = v.write_recovery(&secret, pin, &path);
            }
        }
    }

    fn pull_corrections(&mut self) {
        let rows = crate::recent::load();
        let mapped: Vec<Correction> = rows
            .into_iter()
            .map(|r| Correction { typed: r.typed, fixed: r.fixed, app: r.app, undone: r.undone })
            .collect();
        if mapped != self.v5.corrections {
            self.v5.corrections = mapped;
        }
    }

    fn poll_delivery(&mut self) {
        let done = self.v5.delivery_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if done.is_none() {
            return;
        }
        self.v5.delivery_rx = None;
        let Some(d) = done else { return };
        let mut notes: Vec<String> = self
            .v5
            .copy_note
            .split(" · ")
            .filter(|p| p.starts_with("Вторая папка") || p.starts_with("Облачная папка"))
            .map(|s| s.to_string())
            .collect();
        if let Some(r) = d.mail {
            match r {
                Ok(()) => self.cfg.vault_copy_mail_unix = Some(copies::now_unix()),
                Err(e) => notes.push(format!("Почта: {e}")),
            }
        }
        if let Some(r) = d.telegram {
            match r {
                Ok(()) => self.cfg.vault_copy_tg_unix = Some(copies::now_unix()),
                Err(e) => notes.push(format!("Telegram: {e}")),
            }
        }
        self.v5.copy_note = notes.join(" · ");
        self.save();
    }

    fn run_copy_update(&mut self) {
        let rep = copies::update_files(&self.cfg);
        let mut notes = Vec::new();
        if let Some(Err(e)) = rep.external {
            notes.push(format!("Вторая папка: {e}"));
        }
        if let Some(Err(e)) = rep.cloud {
            notes.push(format!("Облачная папка: {e}"));
        }
        self.cfg.vault_copies_synced_unix = Some(copies::now_unix());
        self.v5.copies_dismissed = false;
        if copies::mail_ready(&self.cfg) || copies::tg_ready(&self.cfg) {
            let cfg = self.cfg.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(copies::deliver_remote(&cfg));
            });
            self.v5.delivery_rx = Some(rx);
            if notes.is_empty() {
                notes.push("Отправляю зашифрованный файл…".into());
            }
        }
        self.v5.copy_note = notes.join(" · ");
        self.save();
    }

    fn restore_vault_copy(&mut self) {
        let src = self.cfg.vault_copy_external.clone().or_else(|| self.cfg.vault_copy_cloud.clone());
        let Some(src) = src else {
            self.v5.copy_note = "Папка копии не задана.".into();
            return;
        };
        let file = if src.ends_with(copies::COPY_NAME) { src } else { copies::slot_file(&src) };
        match copies::restore_from(&file, &copies::local_vault_path()) {
            Ok(()) => {
                self.v5.copy_note.clear();
                if self.vault.is_unlocked() {
                    self.vault.lock();
                }
            }
            Err(_) => self.v5.copy_note = "Не удалось прочитать копию.".into(),
        }
    }

    pub(in crate::gui) fn paint_tray_panel(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        if self.cfg.wants_summon_notice() {
            self.summon_notice(ui, pal);
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 5.0, if self.cfg.paused { pal.mutd } else { pal.ok });
            ui.label(egui::RichText::new(if self.cfg.paused { "Typed на паузе" } else { "Typed включён" }).size(16.0).strong().color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = !self.cfg.paused;
                if theme::toggle(ui, pal, &mut on) {
                    self.cfg.paused = !on;
                    self.save();
                }
            });
        });
        ui.label(egui::RichText::new("Пауза отключает только исправление.").size(12.0).color(pal.mutd));
        ui.separator();
        let name = focus.app.as_deref().map(crate::icons::basename).unwrap_or("—");
        ui.label(egui::RichText::new(format!("Сейчас: {name}")).size(14.0).color(pal.ink));
        let mut pick = focus.layout.unwrap_or(Lang::Ru);
        if let Some(app) = focus.app.as_deref() {
            if let Some(l) = self.cfg.layout_for(app) {
                pick = l;
            }
        }
        ui.horizontal(|ui| {
            if theme::segment(ui, pal, &mut pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]) {
                if let Some(app) = focus.app.clone() {
                    self.cfg.set_layout(&app, pick);
                    self.save();
                }
            }
            if focus.app.as_deref().is_some_and(|a| self.cfg.layout_for(a).is_some()) {
                ui.label(egui::RichText::new("запомнено").size(12.0).color(pal.mutd));
            }
        });
        if theme::link(ui, pal, "Отключить в этой программе").clicked() {
            if let Some(app) = focus.app.clone() {
                self.cfg.add_exception(&app);
                self.save();
            }
        }
        ui.separator();
        ui.label(egui::RichText::new("Последние исправления").size(13.0).strong().color(pal.mutd));
        let rows: Vec<_> = self.v5.corrections.iter().rev().take(3).cloned().collect();
        if rows.is_empty() {
            ui.label(egui::RichText::new("Пока нет исправлений в этом сеансе.").size(13.0).color(pal.mutd));
        }
        for c in rows {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{} → {}", c.typed, c.fixed)).size(14.0).color(if c.undone { pal.mutd } else { pal.ink }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if c.undone {
                        ui.label(egui::RichText::new("исключено").size(12.0).color(pal.mutd));
                    } else if theme::link(ui, pal, "Отменить").clicked() {
                        self.cfg.add_never_correct(&c.typed);
                        crate::recent::mark_undone(&c.typed, &c.fixed);
                        if let Some(x) = self.v5.corrections.iter_mut().rev().find(|x| x.typed == c.typed && x.fixed == c.fixed) {
                            x.undone = true;
                        }
                        self.save();
                    }
                });
            });
        }
        ui.separator();
        self.vault_mark(ui, pal);
        ui.separator();
        ui.horizontal(|ui| {
            if theme::link(ui, pal, "Открыть Typed").clicked() {
                self.ui_visible = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::muted_link(ui, pal, "Выход").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}
