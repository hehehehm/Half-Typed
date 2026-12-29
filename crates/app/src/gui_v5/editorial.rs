use super::theme::{self, Palette};
use super::VaultPane;
use crate::gui::{App, AppsPane, Focus, Tab};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, Stroke, Vec2};
use layout_keeper_core::{Boldness, Lang};

const COL: f32 = 600.0;
const BAR_H: f32 = 54.0;

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Home,
    Programs,
    Exceptions,
    Words,
    Settings,
    Vault,
}

pub fn visuals(ctx: &egui::Context, pal: Palette) {
    let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = pal.bg;
    v.window_fill = pal.bg;
    v.extreme_bg_color = pal.bg;
    v.faint_bg_color = pal.bg;
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_stroke = Stroke::new(1.0, pal.line);
    v.window_rounding = egui::Rounding::same(2.0);
    v.menu_rounding = egui::Rounding::same(2.0);
    v.selection.bg_fill = if pal.dark { Color32::from_rgb(52, 66, 138) } else { Color32::from_rgb(208, 216, 250) };
    v.selection.stroke = Stroke::new(1.0, pal.acc);
    v.hyperlink_color = pal.acc;
    v.override_text_color = Some(pal.ink);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = egui::Rounding::same(2.0);
        w.bg_fill = pal.bg;
        w.weak_bg_fill = pal.bg;
        w.bg_stroke = Stroke::new(1.0, pal.line);
        w.fg_stroke = Stroke::new(1.0, pal.ink);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.line);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.line2);
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.acc);
    ctx.set_visuals(v);
}

fn hair(ui: &mut egui::Ui, pal: Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), egui::Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, pal.line));
}

fn text(ui: &egui::Ui, s: &str, font: egui::FontId, c: Color32) -> std::sync::Arc<egui::Galley> {
    ui.fonts(|f| f.layout_no_wrap(s.to_owned(), font, c))
}

fn lock(p: &egui::Painter, c: Pos2, col: Color32) {
    let body = Rect::from_center_size(c + Vec2::new(0.0, 2.5), Vec2::new(9.0, 7.0));
    p.rect_stroke(body, 1.0, Stroke::new(1.2, col));
    let r = 3.0;
    let top = body.top();
    let pts: Vec<Pos2> = (0..=12)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 12.0);
            Pos2::new(c.x - r * a.cos(), top - r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.2, col)));
}

impl App {
    fn spot(&self) -> Spot {
        match self.tab {
            Tab::Home | Tab::Donate => Spot::Home,
            Tab::Apps if self.apps_pane == AppsPane::Exceptions => Spot::Exceptions,
            Tab::Apps => Spot::Programs,
            Tab::Words => Spot::Words,
            Tab::Settings => Spot::Settings,
            Tab::Vault => Spot::Vault,
        }
    }

    pub(super) fn editorial_shell(&mut self, ctx: &egui::Context, focus: &Focus) -> Option<Tab> {
        let pal = Palette::editorial(self.cfg.light_theme);
        let mut go = None;
        egui::TopBottomPanel::bottom("ed-tabs")
            .exact_height(BAR_H)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                if let Some(t) = self.ed_tabs(ui, pal) {
                    go = Some(t);
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(Margin { left: 0.0, right: 0.0, top: 0.0, bottom: 10.0 }))
            .show(ctx, |ui| {
                let salt = format!("ed-scroll-{}-{}-{}", self.tab as u8, self.apps_pane as u8, self.v5.vault_pane as u8);
                let out = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| {
                    let avail = ui.available_width();
                    let cw = COL.min(avail - 48.0).max(320.0);
                    let side = ((avail - cw) / 2.0).max(0.0);
                    egui::Frame::none()
                        .inner_margin(Margin { left: side, right: side, top: 18.0, bottom: 28.0 })
                        .show(ui, |ui| {
                            ui.set_width(cw);
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                            self.ed_header(ui, pal);
                            match self.tab {
                                Tab::Home => self.ed_home(ui, pal, focus),
                                Tab::Donate => self.about_v5(ui, pal),
                                Tab::Apps => {
                                    ui.add_space(4.0);
                                    self.apps_v5(ui, pal, focus)
                                }
                                Tab::Words => {
                                    ui.add_space(4.0);
                                    self.words_v5(ui, pal)
                                }
                                Tab::Settings => {
                                    ui.add_space(4.0);
                                    self.settings_v5(ui, pal)
                                }
                                Tab::Vault => {
                                    ui.add_space(4.0);
                                    self.vault_v5(ui, pal, focus)
                                }
                            }
                        });
                });
                let more_below = out.content_size.y > out.inner_rect.height() + out.state.offset.y + 2.0;
                if more_below {
                    let fade_h = 24.0_f32.min(out.inner_rect.height());
                    let fade = Rect::from_min_max(
                        Pos2::new(out.inner_rect.left(), out.inner_rect.bottom() - fade_h),
                        out.inner_rect.right_bottom(),
                    );
                    let top_col = Color32::from_rgba_unmultiplied(pal.bg.r(), pal.bg.g(), pal.bg.b(), 0);
                    let mut mesh = egui::Mesh::default();
                    let white = egui::epaint::WHITE_UV;
                    mesh.vertices.push(egui::epaint::Vertex { pos: fade.left_top(), uv: white, color: top_col });
                    mesh.vertices.push(egui::epaint::Vertex { pos: fade.right_top(), uv: white, color: top_col });
                    mesh.vertices.push(egui::epaint::Vertex { pos: fade.right_bottom(), uv: white, color: pal.bg });
                    mesh.vertices.push(egui::epaint::Vertex { pos: fade.left_bottom(), uv: white, color: pal.bg });
                    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    ui.painter().add(egui::Shape::mesh(mesh));
                }
            });
        go
    }

    fn ed_header(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), egui::Sense::hover());
        let p = ui.painter();
        let g = text(ui, "Typed", theme::serif(40.0), pal.ink);
        p.galley(Pos2::new(r.left(), r.bottom() - g.size().y), g, pal.ink);
        let paused = self.cfg.paused;
        let (lab, dot) = if paused { ("пауза", pal.faint) } else { ("работает", pal.ok) };
        let s = text(ui, lab, theme::font(13.0), pal.mutd);
        let sy = r.bottom() - s.size().y - 6.0;
        let sx = r.right() - s.size().x;
        p.circle_filled(Pos2::new(sx - 10.0, sy + s.size().y / 2.0 + 1.0), 4.0, dot);
        p.galley(Pos2::new(sx, sy), s, pal.mutd);
        ui.add_space(10.0);
        hair(ui, pal);
    }

    fn ed_tabs(&mut self, ui: &mut egui::Ui, pal: Palette) -> Option<Tab> {
        let full = ui.max_rect();
        ui.painter().line_segment([full.left_top(), full.right_top()], Stroke::new(1.0, pal.line));
        let items = [
            (Spot::Home, "Главная"),
            (Spot::Programs, "Программы"),
            (Spot::Exceptions, "Исключения"),
            (Spot::Words, "Словарь"),
            (Spot::Settings, "Настройки"),
            (Spot::Vault, "Сейф"),
        ];
        let cur = self.spot();
        let gap = 34.0;
        let gs: Vec<_> = items
            .iter()
            .map(|(s, l)| {
                let f = if *s == cur { theme::sans_b(14.0) } else { theme::font(14.0) };
                text(ui, l, f, pal.ink)
            })
            .collect();
        let widths: Vec<f32> = items.iter().zip(&gs).map(|((s, _), g)| g.size().x + if *s == Spot::Vault { 16.0 } else { 0.0 }).collect();
        let total: f32 = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0);
        let mut x = full.center().x - total / 2.0;
        let mut go = None;
        for (i, (s, _)) in items.iter().enumerate() {
            let w = widths[i];
            let r = Rect::from_min_size(Pos2::new(x, full.top()), Vec2::new(w, full.height()));
            let resp = ui.interact(r.expand2(Vec2::new(gap / 2.0 - 1.0, 0.0)), ui.id().with(("ed-tab", i)), egui::Sense::click());
            let on = *s == cur;
            let col = if on || resp.hovered() { pal.ink } else { pal.mutd };
            let f = if on { theme::sans_b(14.0) } else { theme::font(14.0) };
            let g = text(ui, items[i].1, f, col);
            let mut tx = x;
            if *s == Spot::Vault {
                lock(ui.painter(), Pos2::new(x + 5.0, full.center().y), col);
                tx += 16.0;
            }
            ui.painter().galley(Pos2::new(tx, full.center().y - g.size().y / 2.0), g, col);
            if on {
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(x, full.top()), Vec2::new(w, 2.0)), 0.0, pal.acc);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                go = Some(match s {
                    Spot::Home => Tab::Home,
                    Spot::Programs => {
                        self.apps_pane = AppsPane::Programs;
                        Tab::Apps
                    }
                    Spot::Exceptions => {
                        self.apps_pane = AppsPane::Exceptions;
                        Tab::Apps
                    }
                    Spot::Words => Tab::Words,
                    Spot::Settings => Tab::Settings,
                    Spot::Vault => {
                        self.v5.vault_pane = VaultPane::Main;
                        Tab::Vault
                    }
                });
            }
            x += w + gap;
        }
        go
    }

    fn ed_row(&mut self, ui: &mut egui::Ui, pal: Palette, title: &str, sub: &str, right: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let w = ui.available_width();
        ui.add_space(12.0);
        ui.allocate_ui_with_layout(Vec2::new(w, 44.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(Vec2::new(w, 44.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(egui::RichText::new(title).font(theme::sans_b(15.0)).color(pal.ink));
                ui.label(egui::RichText::new(sub).size(13.0).color(pal.mutd));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| right(self, ui));
        });
        ui.add_space(12.0);
        hair(ui, pal);
    }

    fn ed_home(&mut self, ui: &mut egui::Ui, pal: Palette, focus: &Focus) {
        let mut save = false;
        #[allow(unused_mut)]
        let mut app = focus.app.clone();
        #[cfg(target_os = "linux")]
        if app.is_none() {
            app = std::env::var("TYPED_SHOT_APP").ok().filter(|s| !s.is_empty());
        }
        let saved = app.as_deref().and_then(|a| self.cfg.layout_for(a));
        let lang = saved.or(focus.layout).or(if app.is_some() { Some(Lang::Ru) } else { None });
        let exc_mode = app.as_deref().and_then(|a| self.cfg.exception_mode(a));
        let excluded = exc_mode.is_some();
        let name = app.as_deref().map(crate::icons::basename).unwrap_or("—").to_owned();
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            let big = match lang {
                Some(Lang::En) => "EN",
                Some(Lang::Ru) => "RU",
                None => "—",
            };
            let g = text(ui, big, theme::serif(110.0), pal.ink);
            let (r, _) = ui.allocate_exact_size(Vec2::new(g.size().x.max(150.0) + 22.0, 124.0), egui::Sense::hover());
            let col = if excluded || self.cfg.paused { pal.faint } else { pal.ink };
            ui.painter().galley(Pos2::new(r.left() - 4.0, r.center().y - g.size().y / 2.0), g, col);
            ui.vertical(|ui| {
                ui.add_space(26.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add(egui::Label::new(egui::RichText::new(&name).font(theme::mono_b(19.0)).color(pal.ink)).truncate());
                let sub = if app.is_none() {
                    "Программа ещё не определена"
                } else if let Some(m) = exc_mode {
                    match m {
                        layout_keeper_core::ExceptionMode::All => "Исключение: Typed здесь не работает",
                        layout_keeper_core::ExceptionMode::NoCorrection => "Исключение: исправление отключено",
                        layout_keeper_core::ExceptionMode::NoSwitch => "Исключение: смена раскладки отключена",
                    }
                } else if saved.is_some() {
                    "Раскладка запомнена для этой программы"
                } else {
                    "Раскладка выбирается автоматически"
                };
                ui.label(egui::RichText::new(sub).size(13.0).color(pal.mutd));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.label(egui::RichText::new("Переключить:").size(14.0).color(pal.mutd));
                    if let Some(id) = app.clone() {
                        let cur = saved;
                        if let Some(pick) = theme::text_pick(ui, pal, cur, &[(Some(Lang::Ru), "RU"), (Some(Lang::En), "EN"), (None, "Авто")], 14.0) {
                            match pick {
                                Some(l) => {
                                    if !exc_mode.is_some_and(|m| m.switches()) {
                                        self.cfg.remove_exception(&id);
                                    }
                                    self.cfg.set_layout(&id, l);
                                    crate::controller::request_layout(&self.path, &id, l);
                                }
                                None => {
                                    self.cfg.remove_app(&id);
                                }
                            }
                            save = true;
                        }
                    } else {
                        ui.label(egui::RichText::new("—").size(14.0).color(pal.faint));
                    }
                });
                if let Some(id) = app.clone() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.label(egui::RichText::new(if excluded { "Режим здесь:" } else { "Исключение здесь:" }).size(14.0).color(pal.mutd));
                        let opts = [
                            (layout_keeper_core::ExceptionMode::NoCorrection, "без исправления"),
                            (layout_keeper_core::ExceptionMode::NoSwitch, "без смены раскладки"),
                            (layout_keeper_core::ExceptionMode::All, "выключено всё"),
                        ];
                        match exc_mode {
                            Some(cur) => {
                                if let Some(m) = theme::text_pick(ui, pal, cur, &opts, 14.0) {
                                    if self.cfg.set_exception_mode(&id, m) {
                                        save = true;
                                    }
                                }
                                if ui.add(egui::Label::new(egui::RichText::new("Включить").size(14.0).color(pal.mutd)).sense(egui::Sense::click())).clicked() {
                                    self.cfg.remove_exception(&id);
                                    save = true;
                                }
                            }
                            None => {
                                for (m, lab) in opts {
                                    if ui.add(egui::Label::new(egui::RichText::new(lab).size(14.0).color(pal.ink)).sense(egui::Sense::click())).clicked() {
                                        self.cfg.add_exception_mode(&id, m);
                                        save = true;
                                    }
                                }
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(6.0);
        hair(ui, pal);
        let t = self.v5.today;
        let stats = [(t.fixes, "исправления сегодня"), (t.switches, "переключений сегодня"), (t.typos, "опечаток сегодня")];
        let fw = ui.available_width();
        let (sr, _) = ui.allocate_exact_size(Vec2::new(fw, 98.0), egui::Sense::hover());
        let cw = fw / 3.0;
        for (i, (n, lab)) in stats.into_iter().enumerate() {
            let x = sr.left() + cw * i as f32;
            let p = ui.painter();
            p.text(Pos2::new(x - 2.0, sr.top() + 62.0), egui::Align2::LEFT_BOTTOM, n.to_string(), theme::serif(48.0), pal.ink);
            p.text(Pos2::new(x, sr.top() + 68.0), egui::Align2::LEFT_TOP, lab, theme::font(13.0), pal.mutd);
        }
        hair(ui, pal);
        let on_title = if self.cfg.paused { "Typed на паузе" } else { "Typed включён" };
        self.ed_row(ui, pal, on_title, "Пауза отключает только исправление", |me, ui| {
            let mut on = !me.cfg.paused;
            if theme::toggle(ui, pal, &mut on) {
                me.cfg.paused = !on;
                save = true;
            }
        });
        let bold_hint = self.cfg.boldness.hint();
        self.ed_row(ui, pal, "Уверенность исправления", bold_hint, |me, ui| {
            let opts = [(Boldness::Bold, "Смело"), (Boldness::Typical, "Обычно"), (Boldness::Cautious, "Осторожно")];
            if let Some(b) = theme::text_pick(ui, pal, me.cfg.boldness, &opts, 14.0) {
                me.cfg.boldness = b;
                save = true;
            }
        });
        ui.add_space(18.0);
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), egui::Sense::hover());
        let cap = text(ui, "ПОСЛЕДНИЕ ИСПРАВЛЕНИЯ", theme::font(11.5), pal.mutd);
        ui.painter().galley(r.left_top(), cap, pal.mutd);
        let undo = if self.cfg.undo_on_backspace { "Backspace".to_string() } else { self.cfg.undo_key.to_string() };
        let u = text(ui, &format!("Отмена: {undo}"), theme::font(12.5), pal.mutd);
        let mut right_x = r.right();
        if !self.v5.corrections.is_empty() {
            let clr = text(ui, "Очистить", theme::font(12.5), pal.acc);
            let cr = Rect::from_min_size(Pos2::new(right_x - clr.size().x, r.top()), Vec2::new(clr.size().x, r.height()));
            let resp = ui.interact(cr.expand2(Vec2::new(4.0, 2.0)), ui.id().with("ed-clear-recent"), egui::Sense::click());
            let col = if resp.hovered() { pal.ink } else { pal.acc };
            let clr = text(ui, "Очистить", theme::font(12.5), col);
            ui.painter().galley(cr.left_top(), clr, col);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                crate::recent::clear();
                self.v5.corrections.clear();
            }
            right_x = cr.left() - 14.0;
        }
        ui.painter().galley(Pos2::new(right_x - u.size().x, r.top()), u, pal.mutd);
        ui.add_space(4.0);
        let rows: Vec<_> = self.v5.corrections.iter().rev().take(3).cloned().collect();
        if rows.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Пока исправлений не было").size(14.0).color(pal.faint));
        }
        for c in rows {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), egui::Sense::hover());
            let p = ui.painter();
            let cy = r.center().y;
            let tm = text(ui, &crate::recent::clock(c.at), theme::mono(13.0), pal.faint);
            p.galley(Pos2::new(r.left(), cy - tm.size().y / 2.0), tm, pal.faint);
            let mut x = r.left() + 64.0;
            let a = text(ui, &c.typed, theme::font(15.0), pal.mutd);
            p.galley(Pos2::new(x, cy - a.size().y / 2.0), a.clone(), pal.mutd);
            x += a.size().x + 12.0;
            let ar = text(ui, "→", theme::font(14.0), pal.faint);
            p.galley(Pos2::new(x, cy - ar.size().y / 2.0), ar.clone(), pal.faint);
            x += ar.size().x + 12.0;
            let fc = if c.undone { pal.faint } else { pal.ink };
            let b = text(ui, &c.fixed, theme::sans_b(15.0), fc);
            let bw = b.size().x;
            p.galley(Pos2::new(x, cy - b.size().y / 2.0), b, fc);
            if c.undone {
                p.line_segment([Pos2::new(x, cy), Pos2::new(x + bw, cy)], Stroke::new(1.0, pal.faint));
            }
            let an = text(ui, &c.app, theme::mono(12.5), pal.faint);
            p.galley(Pos2::new(r.right() - an.size().x, cy - an.size().y / 2.0), an, pal.faint);
            ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, pal.line));
        }
        if save {
            self.save();
        }
    }
}
