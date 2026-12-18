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
        if self.vault_popup {
            let (_spec, tok) = super::skins::apply_active(&self.cfg.skin, self.cfg.light_theme);
            super::skins::visuals(ctx, &tok);
            let pal = tok.pal;
            let pin_win = !self.v5.popup_recover && !self.vault.is_unlocked();
            let (win_w, margin) = if pin_win { (320.0, 20.0) } else { (420.0, 16.0) };
            let content_h = egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(pal.card)
                        .stroke(Stroke::new(1.0, pal.line))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::same(margin)),
                )
                .show(ctx, |ui| {
                    let scroll = egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .max_height(640.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                            self.vault_popup_v5(ui, pal, focus);
                        });
                    scroll.content_size.y + 2.0 * margin + 2.0
                })
                .inner;
            self.place_vault_popup(ctx, content_h, win_w);
            return;
        }
        if self.panel_only {
            let (_spec, tok) = super::skins::apply_active(&self.cfg.skin, self.cfg.light_theme);
            super::skins::visuals(ctx, &tok);
            let pal = tok.pal;
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(pal.bg)
                        .stroke(Stroke::new(1.0, pal.line))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::same(14.0)),
                )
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
        let (spec, tok) = super::skins::apply_active(&self.cfg.skin, self.cfg.light_theme);
        super::skins::visuals(ctx, &tok);
        let pal = tok.pal;
        crate::picker::set_look(super::skins::picker_look(&self.cfg.skin, self.cfg.light_theme));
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
        let mut go = None;
        if let Some(t) = self.skin_shell(ctx, focus, spec, &tok) {
            if t == Tab::Vault {
                self.v5.vault_pane = VaultPane::Main;
            }
            self.go(t);
        }
        return;
        #[allow(unreachable_code)]
        egui::TopBottomPanel::bottom("dock")
            .exact_height(56.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(pal.side))
            .show(ctx, |ui| {
                if let Some(t) = self.dock(ui, pal) {
                    go = Some(t);
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                super::v17::backdrop(ui, pal, full);
                let salt = format!("v17-scroll-{:?}", self.tab as u8);
                egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| {
                    let avail = ui.available_width();
                    let cw = (avail - 48.0).clamp(320.0, 780.0);
                    let side = ((avail - cw) / 2.0).max(0.0);
                    egui::Frame::none()
                        .inner_margin(Margin { left: side, right: side, top: 18.0, bottom: 28.0 })
                        .show(ui, |ui| {
                            ui.set_width(cw);
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            if let Some(t) = self.header_v17(ui, pal) {
                                go = Some(t);
                            }
                            ui.add_space(6.0);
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
            });
        if let Some(t) = go {
            if t == Tab::Vault {
                self.v5.vault_pane = VaultPane::Main;
            }
            self.go(t);
        }
    }

    fn header_v17(&mut self, ui: &mut egui::Ui, pal: Palette) -> Option<Tab> {
        let mut go = None;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(36.0, 40.0), egui::Sense::hover());
            let c = r.center();
            ui.painter().circle_stroke(c, 11.0, Stroke::new(1.4, pal.acc));
            ui.painter().circle_filled(c, 5.0, pal.acc);
            ui.painter().circle_stroke(c, 17.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(pal.acc.r(), pal.acc.g(), pal.acc.b(), 70)));
            ui.label(egui::RichText::new("Typed").size(30.0).strong().color(pal.ink));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let open = self.vault.is_unlocked();
                let state = self.vault.state_text();
                let text = format!("Сейф · {state}");
                let g = ui.fonts(|f| f.layout_no_wrap(text.clone(), egui::FontId::proportional(12.0), pal.mutd));
                let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 42.0, 28.0), egui::Sense::click());
                let hov = resp.hovered();
                ui.painter().rect(r, 14.0, pal.inset, Stroke::new(1.0, if hov { pal.acc } else { pal.line2 }));
                super::v17::lock_icon(ui.painter(), egui::pos2(r.left() + 16.0, r.center().y - 1.0), 11.0, if open { pal.ok } else { pal.mutd }, open);
                ui.painter().galley(egui::pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, pal.mutd);
                if self.copies_mark_visible() {
                    ui.painter().circle_filled(egui::pos2(r.right() - 4.0, r.top() + 4.0), 3.5, pal.warn);
                }
                if hov {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    go = Some(Tab::Vault);
                }
                ui.add_space(8.0);
                if theme::muted_link(ui, pal, "О программе").clicked() {
                    go = Some(Tab::Donate);
                }
            });
        });
        go
    }

    fn dock(&mut self, ui: &mut egui::Ui, pal: Palette) -> Option<Tab> {
        let rect = ui.max_rect();
        ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, pal.line));
        let items = [(Tab::Home, "Главная"), (Tab::Apps, "Программы"), (Tab::Words, "Словарь"), (Tab::Settings, "Настройки"), (Tab::Vault, "Сейф")];
        let gals: Vec<_> = items
            .iter()
            .map(|(t, l)| {
                let on = self.tab == *t;
                ui.fonts(|f| f.layout_no_wrap((*l).to_owned(), egui::FontId::proportional(14.0), if on { pal.ink } else { pal.faint }))
            })
            .collect();
        let gap = 36.0;
        let widths: Vec<f32> = items.iter().zip(&gals).map(|((t, _), g)| g.size().x + if *t == Tab::Vault { 20.0 } else { 0.0 }).collect();
        let total: f32 = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0);
        let mut x = rect.center().x - total / 2.0;
        let stale = self.copies_mark_visible();
        let mut go = None;
        for (i, (t, _)) in items.iter().enumerate() {
            let w = widths[i];
            let hit = egui::Rect::from_min_max(egui::pos2(x - 10.0, rect.top()), egui::pos2(x + w + 10.0, rect.bottom()));
            let resp = ui.interact(hit, ui.id().with(("dock", i)), egui::Sense::click());
            let on = self.tab == *t;
            let col = if on || resp.hovered() { pal.ink } else { pal.faint };
            let cy = rect.center().y;
            let mut tx = x;
            if *t == Tab::Vault {
                super::v17::lock_icon(ui.painter(), egui::pos2(x + 6.0, cy - 1.0), 11.0, col, self.vault.is_unlocked());
                tx += 20.0;
                if stale {
                    ui.painter().circle_filled(egui::pos2(x + w + 4.0, cy - 9.0), 3.0, pal.warn);
                }
            }
            let g = gals[i].clone();
            ui.painter().galley_with_override_text_color(egui::pos2(tx, cy - g.size().y / 2.0), g, col);
            if on {
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(x - 6.0, rect.top() - 1.0), egui::pos2(x + w + 6.0, rect.top() + 2.0)), 1.5, pal.acc);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                go = Some(*t);
            }
            x += w + gap;
        }
        go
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
            theme::gap(ui);
        }
        let mut save = false;
        let mut lang = focus.layout;
        if let Some(app) = focus.app.as_deref() {
            if let Some(l) = self.cfg.layout_for(app) {
                lang = Some(l);
            }
        }
        let name = focus.app.as_deref().map(crate::icons::basename).unwrap_or("—").to_owned();
        let remembered = focus.app.as_deref().and_then(|a| self.cfg.layout_for(a)).is_some();
        let exc_mode = focus.app.as_deref().and_then(|a| self.cfg.exception_mode(a));
        let excluded = exc_mode.is_some();
        let paused = self.cfg.paused;
        theme::card(ui, pal, |ui| {
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(300.0, 190.0), egui::Sense::hover());
                let (col, lab) = match lang {
                    Some(Lang::En) => (pal.en, "EN"),
                    Some(Lang::Ru) => (pal.ru, "RU"),
                    _ => (pal.mutd, "—"),
                };
                let col = if paused || excluded { pal.line2 } else { col };
                super::v17::field_rings(ui, r.center(), col, lab, pal);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                    ui.horizontal(|ui| {
                        let dot = if paused { pal.mutd } else { pal.ok };
                        super::v17::status_dot(ui, dot);
                        let title = if paused { "Typed на паузе" } else { "Typed работает" };
                        ui.label(egui::RichText::new(title).size(17.0).strong().color(pal.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::secondary(ui, pal, if paused { "Возобновить" } else { "Пауза" }).clicked() {
                                self.cfg.paused = !self.cfg.paused;
                                save = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    super::v17::caption(ui, pal, "Сейчас активно");
                    ui.add(egui::Label::new(egui::RichText::new(&name).size(21.0).monospace().color(pal.ink)).truncate());
                    let sub = if let Some(m) = exc_mode {
                        match m {
                            layout_keeper_core::ExceptionMode::All => "Исключение: Typed здесь не работает",
                            layout_keeper_core::ExceptionMode::NoCorrection => "Исключение: исправление отключено",
                            layout_keeper_core::ExceptionMode::NoSwitch => "Исключение: смена раскладки отключена",
                        }
                    } else if remembered {
                        "Раскладка запомнена для этой программы"
                    } else {
                        "Раскладка ещё не запомнена"
                    };
                    ui.label(egui::RichText::new(sub).size(13.0).color(pal.mutd));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Переключить").size(12.0).color(pal.faint));
                        let mut pick = lang.unwrap_or(Lang::Ru);
                        if let Some(pick) = theme::segment_pick(ui, pal, pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]) {
                            if let Some(app) = focus.app.clone() {
                                self.cfg.set_layout(&app, pick);
                                save = true;
                                crate::controller::request_layout(&self.path, &app, pick);
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let Some(app) = focus.app.clone() else { return };
                        if let Some(cur) = exc_mode {
                            if let Some(m) = super::pages::mode_picker(ui, pal, cur) {
                                if self.cfg.set_exception_mode(&app, m) {
                                    save = true;
                                }
                            }
                            if theme::link(ui, pal, "Включить здесь").clicked() {
                                self.cfg.remove_exception(&app);
                                save = true;
                            }
                        } else if let Some(m) = super::pages::mode_links(ui, pal) {
                            self.cfg.add_exception_mode(&app, m);
                            save = true;
                        }
                    });
                });
            });
        });
        let stats = [
            (self.v5.corrections.iter().filter(|c| !c.undone).count(), "исправлений за сеанс"),
            (self.cfg.apps.len(), "программ с раскладкой"),
            (self.cfg.exception_apps.len(), "исключений"),
        ];
        theme::card(ui, pal, |ui| {
            let w = ui.available_width() / 3.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, (n, l)) in stats.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 64.0), egui::Sense::hover());
                    if i > 0 {
                        ui.painter().line_segment([egui::pos2(r.left(), r.top() + 4.0), egui::pos2(r.left(), r.bottom() - 4.0)], Stroke::new(1.0, pal.line));
                    }
                    let x = r.left() + if i > 0 { 20.0 } else { 0.0 };
                    ui.painter().text(egui::pos2(x, r.top() + 22.0), egui::Align2::LEFT_CENTER, n.to_string(), egui::FontId::proportional(34.0), pal.ink);
                    ui.painter().text(egui::pos2(x, r.top() + 54.0), egui::Align2::LEFT_CENTER, *l, egui::FontId::proportional(12.5), pal.mutd);
                }
            });
        });
        theme::card(ui, pal, |ui| {
            let mut on = !self.cfg.paused;
            if toggle_sub(ui, pal, "Typed включён", "Пауза отключает только исправление, программа остаётся в трее", &mut on) {
                self.cfg.paused = !on;
                save = true;
            }
            theme::row_sep(ui, pal);
            if toggle_sub(ui, pal, "Исправлять опечатки", "Правка слов внутри выбранной раскладки", &mut self.cfg.fix_typos) {
                save = true;
            }
        });
        theme::card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Уверенность исправления").size(14.5).strong().color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("p · mf · f").size(12.0).italics().color(pal.faint));
                });
            });
            if let Some(b) = super::v17::confidence(ui, pal, self.cfg.boldness) {
                self.cfg.boldness = b;
                save = true;
            }
            ui.label(egui::RichText::new(self.cfg.boldness.hint()).size(12.0).color(pal.faint));
        });
        if save {
            self.save();
        }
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
                ui.add_space(12.0);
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
        ui.add_space(12.0);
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
        ui.add_space(12.0);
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

    pub(super) fn vault_v5(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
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
            theme::card(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Сейф открыт").size(18.0).strong().color(pal.ink));
                        ui.label(egui::RichText::new(format!("{n} записей · открыт, пока Windows не заблокирован")).size(13.0).color(pal.mutd));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::secondary(ui, pal, "Запереть").clicked() {
                            self.vault.lock();
                            self.v5.vault_pane = VaultPane::Main;
                        }
                    });
                });
            });
            ui.add_space(12.0);
        }
        let slots = copies::inspect(&self.cfg);
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Копии в трёх местах").size(18.0).strong().color(pal.ink));
            ui.label(egui::RichText::new("Локальный файл, вторая папка и облачная папка на этом компьютере. Обновление только этой кнопкой.").size(13.0).color(pal.mutd));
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
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if theme::link(ui, pal, "Обновить").clicked() {
                        self.v5.copy_note = match copies::update_slot(&self.cfg, s.kind) {
                            Ok(()) => String::new(),
                            Err(e) => format!("{}: {e}", s.title()),
                        };
                        self.cfg.vault_copies_synced_unix = Some(copies::now_unix());
                        self.save();
                    }
                });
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
            ui.label(egui::RichText::new("Облачная папка — каталог, который синхронизирует клиент на этом компьютере. Typed только копирует файл в папку.").size(12.0).color(pal.mutd));
            ui.add_space(12.0);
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
        theme::card(ui, pal, |ui| {
            ui.label(egui::RichText::new("Та же пометка в панели трея и на Главной. Значок трея не меняется, уведомления не показываются.").size(13.0).color(pal.ink));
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

    pub(super) fn vault_recover_unlock(&mut self, ui: &mut egui::Ui, pal: Palette) {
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
                ui.add_space(12.0);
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
            ui.add_space(12.0);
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

fn toggle_sub(ui: &mut egui::Ui, pal: Palette, title: &str, sub: &str, on: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(title).size(14.5).color(pal.ink));
            ui.label(egui::RichText::new(sub).size(12.0).color(pal.faint));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = theme::toggle(ui, pal, on);
        });
    });
    changed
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
            .map(|r| Correction { typed: r.typed, fixed: r.fixed, app: r.app, undone: r.undone, at: r.at })
            .collect();
        let today = crate::recent::today();
        if today != self.v5.today {
            self.v5.today = today;
        }
        if mapped != self.v5.corrections {
            self.v5.corrections = mapped;
        }
    }

    fn place_vault_popup(&mut self, ctx: &egui::Context, content_h: f32, w: f32) {
        self.v5.popup_ticks = self.v5.popup_ticks.saturating_add(1);
        let h = content_h.clamp(120.0, 520.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(w, h)));
        if self.v5.popup_ticks <= 4 {
            let anchor = crate::platform::read_fill_anchor();
            let (x, y) = crate::platform::popup_pos(&anchor, w, h);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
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
        let spec = super::skins::resolve(&self.cfg.skin);
        let tok = super::skins::tokens(spec, self.cfg.light_theme);
        if spec.kind == super::skins::SkinKind::SwissBoard {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Typed").font(theme::sans_b(20.0)).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut on = !self.cfg.paused;
                    if theme::toggle(ui, pal, &mut on) {
                        self.cfg.paused = !on;
                        self.save();
                    }
                    let (st_t, st_c) = if self.cfg.paused { ("ПАУЗА", pal.mutd) } else { ("АКТИВЕН", pal.acc) };
                    ui.label(egui::RichText::new(st_t).font(theme::mono_b(11.0)).color(st_c));
                });
            });
            let w = ui.available_width();
            let (rule, _) = ui.allocate_exact_size(Vec2::new(w, 3.0), egui::Sense::hover());
            ui.painter().rect_filled(rule, 0.0, tok.header_rule);
            ui.add_space(6.0);
        } else {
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
        }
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
            let mut chosen = None;
            if spec.kind == super::skins::SkinKind::SwissBoard {
                if super::shell::split_flap_lang(ui, pick, &tok, false, true) {
                    chosen = Some(pick.other());
                }
            } else {
                chosen = theme::segment_pick(ui, pal, pick, &[(Lang::Ru, "RU"), (Lang::En, "EN")]);
            }
            if let Some(pick) = chosen {
                if let Some(app) = focus.app.clone() {
                    self.cfg.set_layout(&app, pick);
                    self.save();
                    crate::controller::request_layout(&self.path, &app, pick);
                }
            }
            if focus.app.as_deref().is_some_and(|a| self.cfg.layout_for(a).is_some()) {
                ui.label(egui::RichText::new("запомнено").size(12.0).color(pal.mutd));
            }
        });
        if let Some(app) = focus.app.clone() {
            ui.horizontal_wrapped(|ui| {
                if let Some(cur) = self.cfg.exception_mode(&app) {
                    if let Some(m) = super::pages::mode_picker(ui, pal, cur) {
                        if self.cfg.set_exception_mode(&app, m) {
                            self.save();
                        }
                    }
                    if theme::link(ui, pal, "Включить").clicked() {
                        self.cfg.remove_exception(&app);
                        self.save();
                    }
                } else if let Some(m) = super::pages::mode_links(ui, pal) {
                    self.cfg.add_exception_mode(&app, m);
                    self.save();
                }
            });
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
