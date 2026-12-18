use super::skins::{ShellLayout, SkinKind, SkinSpec, SkinTokens};
use super::theme::{self, Palette};
use super::VaultPane;
use crate::gui::{App, AppsPane, Focus, Tab};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, Rounding, Stroke, Vec2};
use layout_keeper_core::{Boldness, ExceptionMode, Lang};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSpot {
    Home,
    Programs,
    Exceptions,
    Words,
    Vault,
    Settings,
}

const NAV_ITEMS: [(NavSpot, &str, &str); 6] = [
    (NavSpot::Home, "01", "Главная"),
    (NavSpot::Programs, "02", "Программы"),
    (NavSpot::Exceptions, "03", "Исключения"),
    (NavSpot::Words, "04", "Словарь"),
    (NavSpot::Vault, "05", "Хранилище"),
    (NavSpot::Settings, "06", "Настройки"),
];

const EXC_MODES: [(ExceptionMode, &str); 3] = [
    (ExceptionMode::NoCorrection, "Без исправлений"),
    (ExceptionMode::NoSwitch, "Без смены"),
    (ExceptionMode::All, "Отключить всё"),
];

fn boldness_pct(b: Boldness) -> u8 {
    match b {
        Boldness::Cautious => 35,
        Boldness::Typical => 70,
        Boldness::Bold => 95,
    }
}

fn boldness_from_frac(f: f32) -> Boldness {
    if f < 0.45 {
        Boldness::Cautious
    } else if f < 0.80 {
        Boldness::Typical
    } else {
        Boldness::Bold
    }
}

fn paint_flap_tile(
    p: &egui::Painter,
    rect: Rect,
    ch: char,
    fg: Color32,
    tok: &SkinTokens,
    font_px: f32,
    notches: bool,
) {
    let mid = rect.center().y;
    let top = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, mid));
    let bot = Rect::from_min_max(Pos2::new(rect.min.x, mid), rect.max);
    p.rect_filled(top, Rounding { nw: 2.0, ne: 2.0, sw: 0.0, se: 0.0 }, tok.flap_top);
    p.rect_filled(bot, Rounding { nw: 0.0, ne: 0.0, sw: 2.0, se: 2.0 }, tok.flap_bottom);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        ch.to_string(),
        theme::mono_b(font_px),
        fg,
    );
    let seam = Color32::from_rgba_unmultiplied(0, 0, 0, if notches { 145 } else { 70 });
    p.line_segment([Pos2::new(rect.left(), mid), Pos2::new(rect.right(), mid)], Stroke::new(1.0, seam));
    if notches {
        let nw = 2.0;
        let nh = 3.0;
        p.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), mid - nh / 2.0), Vec2::new(nw, nh)), 0.0, Color32::BLACK);
        p.rect_filled(Rect::from_min_size(Pos2::new(rect.right() - nw, mid - nh / 2.0), Vec2::new(nw, nh)), 0.0, Color32::BLACK);
    }
}

pub(super) fn split_flap_lang(
    ui: &mut egui::Ui,
    lang: Lang,
    tok: &SkinTokens,
    large: bool,
    interactive: bool,
) -> bool {
    let (tw, th, fpx, gap) = if large { (28.0, 38.0, 20.0, 3.0) } else { (22.0, 30.0, 15.0, 3.0) };
    let total = Vec2::new(tw * 2.0 + gap, th);
    let sense = if interactive { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(total, sense);
    let (c0, c1, fg) = match lang {
        Lang::Ru => ('R', 'U', tok.flap_ru),
        Lang::En => ('E', 'N', tok.flap_en),
    };
    let r0 = Rect::from_min_size(rect.min, Vec2::new(tw, th));
    let r1 = Rect::from_min_size(Pos2::new(rect.min.x + tw + gap, rect.min.y), Vec2::new(tw, th));
    paint_flap_tile(ui.painter(), r0, c0, fg, tok, fpx, large);
    paint_flap_tile(ui.painter(), r1, c1, fg, tok, fpx, large);
    if interactive && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(rect.expand(1.0), 2.0, Stroke::new(1.0, tok.pal.acc));
    }
    interactive && resp.clicked()
}

fn paint_hatch(p: &egui::Painter, rect: Rect, color: Color32, step: f32) {
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        let x0 = x.max(rect.left() + 1.0);
        let y0 = rect.bottom() - 1.0 - (x0 - x);
        let x1 = (x + rect.height()).min(rect.right() - 1.0);
        let y1 = rect.bottom() - 1.0 - (x1 - x);
        if y0 >= rect.top() && y1 >= rect.top() && x1 > x0 {
            p.line_segment([Pos2::new(x0, y0), Pos2::new(x1, y1)], Stroke::new(1.0, color));
        }
        x += step;
    }
}

fn paint_hazard_stripe(p: &egui::Painter, rect: Rect, acc: Color32) {
    let clipped = p.with_clip_rect(rect);
    let mut x = rect.left() - rect.height();
    while x < rect.right() + rect.height() {
        let pts = vec![
            Pos2::new(x, rect.bottom()),
            Pos2::new(x + 7.0, rect.bottom()),
            Pos2::new(x + 7.0 + rect.height(), rect.top()),
            Pos2::new(x + rect.height(), rect.top()),
        ];
        clipped.add(egui::Shape::convex_polygon(pts, acc, Stroke::NONE));
        x += 16.0;
    }
}

fn paint_oscilloscope(ui: &mut egui::Ui, tok: &SkinTokens, fixes: u32, switches: u32) {
    let pal = tok.pal;
    let w = ui.available_width();
    let h = 132.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, tok.card_radius, pal.card, Stroke::new(1.0, pal.line));
    p.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 14.0),
        egui::Align2::LEFT_CENTER,
        "СИГНАЛ РАСКЛАДКИ · ПОСЛЕДНИЕ 60 С",
        theme::mono(10.5),
        pal.acc,
    );
    p.text(
        Pos2::new(rect.right() - 12.0, rect.top() + 14.0),
        egui::Align2::RIGHT_CENTER,
        "5 С/ДЕЛ · 2 УРОВНЯ",
        theme::mono(10.0),
        pal.mutd,
    );
    let grid = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 26.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 24.0),
    );
    p.rect_filled(grid, 0.0, pal.side);
    let cols = 12;
    let rows = 4;
    let grid_col = Color32::from_rgba_unmultiplied(pal.line.r(), pal.line.g(), pal.line.b(), 150);
    for i in 1..cols {
        let x = grid.left() + grid.width() * (i as f32 / cols as f32);
        p.line_segment([Pos2::new(x, grid.top()), Pos2::new(x, grid.bottom())], Stroke::new(1.0, grid_col));
    }
    for j in 1..rows {
        let y = grid.top() + grid.height() * (j as f32 / rows as f32);
        p.line_segment([Pos2::new(grid.left(), y), Pos2::new(grid.right(), y)], Stroke::new(1.0, grid_col));
    }
    let y_ru = grid.top() + grid.height() * 0.24;
    let y_en = grid.top() + grid.height() * 0.76;
    let steps: &[(f32, f32)] = &[
        (0.00, y_en),
        (0.16, y_en),
        (0.16, y_ru),
        (0.36, y_ru),
        (0.38, y_ru + 20.0),
        (0.40, y_ru),
        (0.44, y_ru),
        (0.44, y_en),
        (0.62, y_en),
        (0.62, y_ru),
        (0.75, y_ru),
        (0.75, y_en),
        (0.91, y_en),
        (0.91, y_ru),
        (1.00, y_ru),
    ];
    let pts: Vec<Pos2> = steps
        .iter()
        .map(|&(fx, y)| Pos2::new(grid.left() + grid.width() * fx, y))
        .collect();
    let glow = Color32::from_rgba_unmultiplied(pal.acc.r(), pal.acc.g(), pal.acc.b(), 70);
    p.add(egui::Shape::line(pts.clone(), Stroke::new(4.0, glow)));
    p.add(egui::Shape::line(pts, Stroke::new(1.8, pal.acc)));
    for &(fx, y) in &[(0.38, y_ru + 14.0), (0.62, y_ru)] {
        let c = Pos2::new(grid.left() + grid.width() * fx, y);
        let d = 4.5;
        let diamond = vec![
            Pos2::new(c.x, c.y - d),
            Pos2::new(c.x + d, c.y),
            Pos2::new(c.x, c.y + d),
            Pos2::new(c.x - d, c.y),
        ];
        p.add(egui::Shape::convex_polygon(diamond, tok.danger, Stroke::NONE));
    }
    p.text(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 12.0),
        egui::Align2::LEFT_CENTER,
        "уровень RU — верх, EN — низ   ◆ исправление опечатки",
        theme::mono(10.0),
        pal.mutd,
    );
    p.text(
        Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0),
        egui::Align2::RIGHT_CENTER,
        format!("СМЕН: {switches} · ИСПРАВЛЕНИЙ: {fixes}"),
        theme::mono(10.0),
        pal.mutd,
    );
}

fn lang_switch_widget(
    ui: &mut egui::Ui,
    lang: Lang,
    spec: &SkinSpec,
    tok: &SkinTokens,
    id_salt: &str,
) -> Option<Lang> {
    let pal = tok.pal;
    match spec.kind {
        SkinKind::SwissBoard => {
            if split_flap_lang(ui, lang, tok, false, true) {
                Some(lang.other())
            } else {
                None
            }
        }
        SkinKind::Nerv => {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), egui::Sense::click());
            let is_ru = lang == Lang::Ru;
            let bg = if is_ru { pal.acc } else { pal.inset };
            let fg = if is_ru { pal.on_acc } else { pal.acc };
            ui.painter().rect(rect, 0.0, bg, Stroke::new(1.0, pal.acc));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if is_ru { "RU" } else { "EN" },
                theme::mono_b(12.0),
                fg,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() { Some(lang.other()) } else { None }
        }
        SkinKind::Braun => {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(66.0, 26.0), egui::Sense::click());
            ui.painter().rect(rect, 5.0, pal.inset, Stroke::new(1.0, pal.line2));
            let half = rect.width() / 2.0;
            let r_ru = Rect::from_min_size(rect.min + Vec2::splat(2.0), Vec2::new(half - 2.0, rect.height() - 4.0));
            let r_en = Rect::from_min_size(Pos2::new(rect.min.x + half, rect.min.y + 2.0), Vec2::new(half - 2.0, rect.height() - 4.0));
            let active = if lang == Lang::Ru { r_ru } else { r_en };
            ui.painter().rect(active, 4.0, pal.card, Stroke::new(1.0, pal.line2));
            ui.painter().text(
                r_ru.center(),
                egui::Align2::CENTER_CENTER,
                "RU",
                theme::sans_b(11.5),
                if lang == Lang::Ru { pal.acc } else { pal.faint },
            );
            ui.painter().text(
                r_en.center(),
                egui::Align2::CENTER_CENTER,
                "EN",
                theme::sans_b(11.5),
                if lang == Lang::En { pal.ink } else { pal.faint },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() { Some(lang.other()) } else { None }
        }
        SkinKind::Oscilloscope => {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(60.0, 24.0), egui::Sense::click());
            ui.painter().rect(rect, 2.0, pal.inset, Stroke::new(1.0, pal.line));
            let half = rect.width() / 2.0;
            let r_ru = Rect::from_min_size(rect.min, Vec2::new(half, rect.height()));
            let r_en = Rect::from_min_size(Pos2::new(rect.min.x + half, rect.min.y), Vec2::new(half, rect.height()));
            if lang == Lang::Ru {
                ui.painter().rect_filled(r_ru, 1.0, tok.flap_ru);
            } else {
                ui.painter().rect_filled(r_en, 1.0, tok.flap_en);
            }
            ui.painter().text(
                r_ru.center(),
                egui::Align2::CENTER_CENTER,
                "RU",
                theme::mono_b(11.0),
                if lang == Lang::Ru { pal.on_acc } else { pal.faint },
            );
            ui.painter().text(
                r_en.center(),
                egui::Align2::CENTER_CENTER,
                "EN",
                theme::mono_b(11.0),
                if lang == Lang::En { pal.on_acc } else { pal.faint },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() { Some(lang.other()) } else { None }
        }
        SkinKind::EInk => {
            let _ = id_salt;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(58.0, 22.0), egui::Sense::click());
            ui.painter().rect(rect, 0.0, pal.bg, Stroke::new(1.5, pal.ink));
            let half = rect.width() / 2.0;
            let r_ru = Rect::from_min_size(rect.min, Vec2::new(half, rect.height()));
            let r_en = Rect::from_min_size(Pos2::new(rect.min.x + half, rect.min.y), Vec2::new(half, rect.height()));
            if lang == Lang::Ru {
                ui.painter().rect_filled(r_ru, 0.0, pal.ink);
            } else {
                ui.painter().rect_filled(r_en, 0.0, pal.ink);
            }
            ui.painter().text(
                r_ru.center(),
                egui::Align2::CENTER_CENTER,
                "RU",
                theme::mono_b(11.0),
                if lang == Lang::Ru { pal.on_acc } else { pal.ink },
            );
            ui.painter().text(
                r_en.center(),
                egui::Align2::CENTER_CENTER,
                "EN",
                theme::mono_b(11.0),
                if lang == Lang::En { pal.on_acc } else { pal.ink },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() { Some(lang.other()) } else { None }
        }
        SkinKind::Classic => None,
    }
}

fn sensitivity_control(
    ui: &mut egui::Ui,
    boldness: &mut Boldness,
    spec: &SkinSpec,
    tok: &SkinTokens,
) -> bool {
    let pal = tok.pal;
    let pct = boldness_pct(*boldness);
    let mut changed = false;
    match spec.kind {
        SkinKind::Braun => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Чувствительность исправления").font(theme::sans_b(13.5)).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{pct}%")).font(theme::sans_b(16.0)).color(pal.ink));
                });
            });
            ui.add_space(6.0);
            let w = ui.available_width().max(120.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), egui::Sense::click_and_drag());
            let cy = rect.top() + 10.0;
            let track = Rect::from_min_max(Pos2::new(rect.left(), cy - 3.5), Pos2::new(rect.right(), cy + 3.5));
            ui.painter().rect(track, 3.5, tok.meter_off, Stroke::new(1.0, pal.line2));
            let frac = pct as f32 / 100.0;
            let fill = Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * frac, track.max.y));
            ui.painter().rect_filled(fill, 3.5, tok.meter_on);
            let kx = track.left() + track.width() * frac;
            ui.painter().circle_filled(Pos2::new(kx, cy), 9.0, tok.meter_marker);
            ui.painter().line_segment([Pos2::new(kx, cy - 5.0), Pos2::new(kx, cy + 5.0)], Stroke::new(1.5, pal.acc));
            for i in 0..=10 {
                let tx = track.left() + track.width() * (i as f32 / 10.0);
                let th = if i % 5 == 0 { 7.0 } else { 4.0 };
                ui.painter().line_segment([Pos2::new(tx, cy + 12.0), Pos2::new(tx, cy + 12.0 + th)], Stroke::new(1.0, pal.faint));
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
                let px = resp.interact_pointer_pos().unwrap().x;
                let f = ((px - track.left()) / track.width()).clamp(0.0, 1.0);
                let nb = boldness_from_frac(f);
                if nb != *boldness {
                    *boldness = nb;
                    changed = true;
                }
            }
        }
        SkinKind::Oscilloscope => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ЧУВСТВИТЕЛЬНОСТЬ").font(theme::mono(10.5)).color(pal.mutd));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let level = ((pct as f32) / 10.0).round() as u8;
                    ui.label(egui::RichText::new(format!("{level} / 10")).font(theme::mono_b(14.0)).color(tok.danger));
                });
            });
            ui.add_space(6.0);
            let w = ui.available_width().max(120.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), egui::Sense::click_and_drag());
            let knob_c = Pos2::new(rect.left() + 14.0, rect.center().y);
            ui.painter().circle(knob_c, 13.0, pal.inset, Stroke::new(1.0, pal.line2));
            let angle = -2.3 + (pct as f32 / 100.0) * 4.6;
            ui.painter().line_segment(
                [knob_c, knob_c + Vec2::new(angle.sin() * 9.0, -angle.cos() * 9.0)],
                Stroke::new(2.0, tok.danger),
            );
            let bar_x0 = rect.left() + 38.0;
            let bar_w = (rect.right() - bar_x0).max(60.0);
            let segs = 10usize;
            let gap = 4.0;
            let sw = ((bar_w - gap * (segs as f32 - 1.0)) / segs as f32).max(4.0);
            let filled = ((pct as usize) * segs / 100).clamp(1, segs);
            for i in 0..segs {
                let x = bar_x0 + i as f32 * (sw + gap);
                let sh = 8.0 + (i as f32 / (segs as f32 - 1.0)) * 16.0;
                let r = Rect::from_min_size(Pos2::new(x, rect.bottom() - sh), Vec2::new(sw, sh));
                let col = if i < filled { tok.meter_on } else { tok.meter_off };
                ui.painter().rect(r, 1.0, col, Stroke::new(1.0, pal.line));
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
                let px = resp.interact_pointer_pos().unwrap().x;
                let f = ((px - bar_x0) / bar_w).clamp(0.0, 1.0);
                let nb = boldness_from_frac(f);
                if nb != *boldness {
                    *boldness = nb;
                    changed = true;
                }
            }
        }
        _ => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("ЧУВСТВИТЕЛЬНОСТЬ").font(theme::mono_b(10.5)).color(pal.mutd));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let c = if spec.kind == SkinKind::EInk { pal.ink } else { pal.acc };
                    ui.label(egui::RichText::new(format!("{pct}%")).font(theme::sans_b(18.0)).color(c));
                });
            });
            ui.add_space(5.0);
            let w = ui.available_width().max(120.0);
            let segs = 20usize;
            let gap = 3.0;
            let h = 18.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h + 14.0), egui::Sense::click_and_drag());
            let sw = ((w - gap * (segs as f32 - 1.0)) / segs as f32).max(3.0);
            let filled = ((pct as usize) * segs / 100).clamp(1, segs);
            for i in 0..segs {
                let x = rect.left() + i as f32 * (sw + gap);
                let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(sw, h));
                if spec.kind == SkinKind::EInk {
                    ui.painter().rect(r, 0.0, pal.bg, Stroke::new(1.0, pal.ink));
                    if i < filled {
                        paint_hatch(ui.painter(), r, pal.ink, 4.0);
                    }
                } else {
                    let col = if i + 1 == filled {
                        tok.meter_marker
                    } else if i < filled {
                        tok.meter_on
                    } else {
                        tok.meter_off
                    };
                    ui.painter().rect_filled(r, 0.0, col);
                }
            }
            let ly = rect.top() + h + 9.0;
            ui.painter().text(Pos2::new(rect.left(), ly), egui::Align2::LEFT_CENTER, "0", theme::mono(9.5), pal.faint);
            ui.painter().text(Pos2::new(rect.center().x, ly), egui::Align2::CENTER_CENTER, "50", theme::mono(9.5), pal.faint);
            ui.painter().text(Pos2::new(rect.right(), ly), egui::Align2::RIGHT_CENTER, "100", theme::mono(9.5), pal.faint);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
                let px = resp.interact_pointer_pos().unwrap().x;
                let f = ((px - rect.left()) / w).clamp(0.0, 1.0);
                let nb = boldness_from_frac(f);
                if nb != *boldness {
                    *boldness = nb;
                    changed = true;
                }
            }
        }
    }
    changed
}

impl App {
    fn nav_spot(&self) -> NavSpot {
        match self.tab {
            Tab::Home | Tab::Donate => NavSpot::Home,
            Tab::Apps if self.apps_pane == AppsPane::Exceptions => NavSpot::Exceptions,
            Tab::Apps => NavSpot::Programs,
            Tab::Words => NavSpot::Words,
            Tab::Vault => NavSpot::Vault,
            Tab::Settings => NavSpot::Settings,
        }
    }

    fn apply_nav(&mut self, spot: NavSpot) -> Option<Tab> {
        match spot {
            NavSpot::Home => Some(Tab::Home),
            NavSpot::Programs => {
                self.apps_pane = AppsPane::Programs;
                Some(Tab::Apps)
            }
            NavSpot::Exceptions => {
                self.apps_pane = AppsPane::Exceptions;
                Some(Tab::Apps)
            }
            NavSpot::Words => Some(Tab::Words),
            NavSpot::Vault => {
                self.v5.vault_pane = VaultPane::Main;
                Some(Tab::Vault)
            }
            NavSpot::Settings => Some(Tab::Settings),
        }
    }

    pub(super) fn skin_shell(
        &mut self,
        ctx: &egui::Context,
        focus: &Focus,
        spec: &SkinSpec,
        tok: &SkinTokens,
    ) -> Option<Tab> {
        match spec.layout {
            ShellLayout::Editorial => self.editorial_shell(ctx, focus),
            ShellLayout::TopTabs => self.top_tabs_shell(ctx, focus, spec, tok),
            ShellLayout::LeftRail => self.left_rail_shell(ctx, focus, spec, tok),
        }
    }

    fn top_tabs_shell(
        &mut self,
        ctx: &egui::Context,
        focus: &Focus,
        spec: &SkinSpec,
        tok: &SkinTokens,
    ) -> Option<Tab> {
        let pal = tok.pal;
        let mut go = None;
        let active_lang = focus.layout.unwrap_or(Lang::Ru);
        egui::TopBottomPanel::top("skin-top-hdr")
            .exact_height(68.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(tok.header_bg).inner_margin(Margin::symmetric(24.0, 0.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("Typed").font(theme::sans_b(30.0)).color(tok.header_ink));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(spec.header_tag).font(theme::mono(13.0)).color(tok.header_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        split_flap_lang(ui, active_lang, tok, true, false);
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("РАСКЛАДКА").font(theme::mono_b(10.5)).color(tok.header_muted));
                        ui.add_space(18.0);
                        let (st_lab, st_col) = if self.cfg.paused {
                            ("ПАУЗА", tok.header_muted)
                        } else {
                            ("АКТИВЕН", tok.header_rule)
                        };
                        ui.label(egui::RichText::new(st_lab).font(theme::mono_b(12.0)).color(st_col));
                        let (sq, _) = ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                        ui.painter().rect_filled(sq, 0.0, st_col);
                    });
                });
            });
        egui::TopBottomPanel::top("skin-top-rule")
            .exact_height(tok.header_rule_h)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(tok.header_rule))
            .show(ctx, |_| {});
        egui::TopBottomPanel::top("skin-top-nav")
            .exact_height(44.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(tok.nav_bg))
            .show(ctx, |ui| {
                let cur = self.nav_spot();
                let w = ui.available_width();
                let cw = w / NAV_ITEMS.len() as f32;
                let (bar, _) = ui.allocate_exact_size(Vec2::new(w, 44.0), egui::Sense::hover());
                let p = ui.painter();
                for (i, (spot, idx, label)) in NAV_ITEMS.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(bar.left() + i as f32 * cw, bar.top()), Vec2::new(cw, 44.0));
                    let resp = ui.interact(r, ui.id().with(("top-nav", i)), egui::Sense::click());
                    let on = *spot == cur;
                    if on {
                        p.rect_filled(r, 0.0, tok.nav_active_bg);
                    } else if resp.hovered() {
                        p.rect_filled(r, 0.0, tok.panel_alt);
                    }
                    if i > 0 {
                        p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, pal.line));
                    }
                    let fg = if on { tok.nav_active_ink } else if resp.hovered() { pal.ink } else { tok.nav_ink };
                    let idx_col = if on { tok.nav_active_ink } else { tok.nav_muted };
                    let g_idx = ui.fonts(|f| f.layout_no_wrap((*idx).to_owned(), theme::mono_b(10.5), idx_col));
                    let g_lab = ui.fonts(|f| f.layout_no_wrap((*label).to_owned(), if on { theme::sans_b(13.5) } else { theme::font(13.5) }, fg));
                    let tot = g_idx.size().x + 6.0 + g_lab.size().x;
                    let x0 = r.center().x - tot / 2.0;
                    p.galley(Pos2::new(x0, r.center().y - g_idx.size().y / 2.0 + 1.0), g_idx, idx_col);
                    p.galley(Pos2::new(x0 + 20.0, r.center().y - g_lab.size().y / 2.0), g_lab, fg);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        go = self.apply_nav(*spot);
                    }
                }
                p.line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, pal.line));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                self.skin_body(ui, focus, spec, tok);
            });
        go
    }

    fn left_rail_shell(
        &mut self,
        ctx: &egui::Context,
        focus: &Focus,
        spec: &SkinSpec,
        tok: &SkinTokens,
    ) -> Option<Tab> {
        let pal = tok.pal;
        let mut go = None;
        let active_lang = focus.layout.unwrap_or(Lang::Ru);
        egui::TopBottomPanel::top("skin-rail-hdr")
            .exact_height(56.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(tok.header_bg).inner_margin(Margin::symmetric(18.0, 0.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let logo_font = match spec.kind {
                        SkinKind::EInk => theme::serif(28.0),
                        SkinKind::Oscilloscope => theme::mono_b(24.0),
                        _ => theme::sans_b(26.0),
                    };
                    ui.label(egui::RichText::new("Typed").font(logo_font).color(tok.header_ink));
                    ui.add_space(6.0);
                    if spec.kind == SkinKind::EInk {
                        egui::Frame::none()
                            .stroke(Stroke::new(1.0, pal.ink))
                            .inner_margin(Margin::symmetric(5.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(spec.header_tag).font(theme::mono(11.0)).color(pal.ink));
                            });
                    } else {
                        ui.label(egui::RichText::new(spec.header_tag).font(theme::mono(11.5)).color(tok.header_muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match spec.kind {
                            SkinKind::Braun => {
                                let (dial, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
                                ui.painter().circle(dial.center(), 18.0, tok.flap_top, Stroke::new(2.0, pal.line2));
                                ui.painter().text(
                                    dial.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if active_lang == Lang::Ru { "RU" } else { "EN" },
                                    theme::sans_b(12.5),
                                    Color32::WHITE,
                                );
                                ui.add_space(10.0);
                            }
                            _ => {
                                let _ = lang_switch_widget(ui, active_lang, spec, tok, "hdr");
                                ui.add_space(12.0);
                            }
                        }
                        let (st_lab, st_col) = if self.cfg.paused {
                            ("ПАУЗА", pal.faint)
                        } else if spec.kind == SkinKind::Braun {
                            ("работает", pal.acc)
                        } else {
                            ("АКТИВЕН", pal.ok)
                        };
                        ui.label(egui::RichText::new(st_lab).font(theme::mono_b(11.5)).color(st_col));
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                        if spec.kind == SkinKind::Braun || spec.kind == SkinKind::Oscilloscope {
                            ui.painter().circle_filled(dot.center(), 4.5, st_col);
                        } else {
                            ui.painter().rect_filled(dot, 0.0, st_col);
                        }
                    });
                });
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.left() - 18.0, r.bottom()), Pos2::new(r.right() + 18.0, r.bottom())],
                    Stroke::new(tok.header_rule_h, tok.header_rule),
                );
            });

        if spec.kind == SkinKind::Nerv {
            egui::TopBottomPanel::bottom("nerv-status")
                .exact_height(28.0)
                .show_separator_line(false)
                .frame(egui::Frame::none().fill(tok.header_bg).inner_margin(Margin::symmetric(14.0, 0.0)))
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().line_segment(
                        [Pos2::new(r.left() - 14.0, r.top()), Pos2::new(r.right() + 14.0, r.top())],
                        Stroke::new(1.0, pal.line),
                    );
                    ui.horizontal_centered(|ui| {
                        ui.label(egui::RichText::new("ХУК").font(theme::mono(10.0)).color(pal.faint));
                        ui.label(egui::RichText::new(if self.cfg.paused { "ПАУЗА" } else { "OK" }).font(theme::mono_b(10.0)).color(pal.acc));
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("СЛОВАРЬ").font(theme::mono(10.0)).color(pal.faint));
                        ui.label(egui::RichText::new(self.cfg.custom_words.len().to_string()).font(theme::mono_b(10.0)).color(pal.acc));
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new("ХРАНИЛИЩЕ").font(theme::mono(10.0)).color(pal.faint));
                        ui.label(
                            egui::RichText::new(if self.vault.is_unlocked() { "ОТКРЫТО" } else { "ЗАКРЫТО" })
                                .font(theme::mono_b(10.0))
                                .color(pal.acc),
                        );
                    });
                });
        }

        egui::SidePanel::left("skin-rail")
            .exact_width(178.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(tok.nav_bg).inner_margin(Margin::symmetric(10.0, 14.0)))
            .show(ctx, |ui| {
                let cur = self.nav_spot();
                for (i, (spot, idx, label)) in NAV_ITEMS.iter().enumerate() {
                    let on = *spot == cur;
                    let w = ui.available_width();
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), egui::Sense::click());
                    let p = ui.painter();
                    if on {
                        p.rect_filled(r, tok.btn_radius, tok.nav_active_bg);
                        if spec.kind == SkinKind::Nerv {
                            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, pal.acc);
                        } else if spec.kind == SkinKind::Oscilloscope {
                            p.rect_stroke(r, 2.0, Stroke::new(1.0, pal.line2));
                        }
                    } else if resp.hovered() {
                        p.rect_filled(r, tok.btn_radius, tok.panel_alt);
                    }
                    let fg = if on { tok.nav_active_ink } else if resp.hovered() { pal.ink } else { tok.nav_ink };
                    match spec.kind {
                        SkinKind::Braun => {
                            let sq = Rect::from_center_size(Pos2::new(r.left() + 14.0, r.center().y), Vec2::splat(13.0));
                            p.rect(sq, 3.0, if on { pal.acc } else { pal.inset }, Stroke::new(1.0, if on { pal.acc } else { pal.line2 }));
                            p.text(Pos2::new(r.left() + 28.0, r.center().y), egui::Align2::LEFT_CENTER, *label, if on { theme::sans_b(13.5) } else { theme::font(13.5) }, fg);
                        }
                        SkinKind::Oscilloscope => {
                            let c = Pos2::new(r.left() + 14.0, r.center().y);
                            if on {
                                p.circle_filled(c, 4.0, pal.acc);
                            } else {
                                p.circle_stroke(c, 3.5, Stroke::new(1.0, pal.faint));
                            }
                            p.text(Pos2::new(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, *label, theme::font(13.5), fg);
                        }
                        _ => {
                            let idx_c = if on { tok.nav_active_ink } else { tok.nav_muted };
                            p.text(Pos2::new(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, *idx, theme::mono_b(10.5), idx_c);
                            p.text(Pos2::new(r.left() + 34.0, r.center().y), egui::Align2::LEFT_CENTER, *label, if on { theme::sans_b(13.5) } else { theme::font(13.5) }, fg);
                        }
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        go = self.apply_nav(*spot);
                    }
                    if spec.kind == SkinKind::EInk && i + 1 < NAV_ITEMS.len() {
                        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, pal.line));
                    } else {
                        ui.add_space(4.0);
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(format!("СМЕН {}", self.v5.today.switches)).font(theme::mono(10.5)).color(pal.faint));
                    ui.label(egui::RichText::new(format!("ИСПРАВЛЕНО {}", self.v5.today.fixes)).font(theme::mono(10.5)).color(pal.mutd));
                    let r = ui.max_rect();
                    ui.painter().line_segment(
                        [Pos2::new(r.right() + 10.0, r.top() - 800.0), Pos2::new(r.right() + 10.0, r.bottom() + 20.0)],
                        Stroke::new(tok.border_w, pal.line),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                self.skin_body(ui, focus, spec, tok);
            });
        go
    }

    fn skin_body(&mut self, ui: &mut egui::Ui, focus: &Focus, spec: &SkinSpec, tok: &SkinTokens) {
        let pal = tok.pal;
        let salt = format!(
            "skin-scroll-{}-{}-{}-{}",
            spec.id,
            self.tab as u8,
            self.apps_pane as u8,
            self.v5.vault_pane as u8
        );
        egui::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::none()
                    .inner_margin(Margin::symmetric(20.0, 16.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                        match self.tab {
                            Tab::Home => self.skin_home(ui, focus, spec, tok),
                            Tab::Donate => self.about_v5(ui, pal),
                            Tab::Apps => self.apps_v5(ui, pal, focus),
                            Tab::Words => self.words_v5(ui, pal),
                            Tab::Settings => self.settings_v5(ui, pal),
                            Tab::Vault => self.vault_v5(ui, pal, focus),
                        }
                    });
            });
    }

    fn skin_home(&mut self, ui: &mut egui::Ui, _focus: &Focus, spec: &SkinSpec, tok: &SkinTokens) {
        let pal = tok.pal;
        let mut changed = false;
        if spec.kind == SkinKind::Oscilloscope {
            paint_oscilloscope(ui, tok, self.v5.today.fixes, self.v5.today.switches);
            ui.add_space(4.0);
        }
        let full_w = ui.available_width();
        let wide = full_w >= 640.0;
        let left_w = if wide { (full_w - 16.0) * 0.58 } else { full_w };
        let right_w = if wide { (full_w - 16.0) - left_w } else { full_w };

        let render_top_controls = |ui: &mut egui::Ui, cfg: &mut layout_keeper_core::Config, changed: &mut bool| {
            egui::Frame::none()
                .fill(pal.card)
                .stroke(Stroke::new(tok.border_w, pal.line))
                .rounding(Rounding::same(tok.card_radius))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            ui.label(egui::RichText::new("АВТОИСПРАВЛЕНИЕ").font(theme::mono_b(10.5)).color(pal.mutd));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let mut on = !cfg.paused && cfg.autocorrect;
                                if theme::toggle(ui, pal, &mut on) {
                                    cfg.paused = !on;
                                    if on {
                                        cfg.autocorrect = true;
                                    }
                                    *changed = true;
                                }
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(if on { "ВКЛ" } else { "ВЫКЛ" })
                                        .font(theme::sans_b(15.0))
                                        .color(if on { pal.ink } else { pal.mutd }),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            let rem = ui.available_width().max(120.0);
                            ui.set_width(rem);
                            if sensitivity_control(ui, &mut cfg.boldness, spec, tok) {
                                *changed = true;
                            }
                        });
                    });
                });
        };

        if spec.layout == ShellLayout::LeftRail {
            render_top_controls(ui, &mut self.cfg, &mut changed);
            ui.add_space(4.0);
        }

        let mut render_left = |ui: &mut egui::Ui, this: &mut Self, changed: &mut bool| {
            if spec.layout == ShellLayout::TopTabs {
                render_top_controls(ui, &mut this.cfg, changed);
                ui.add_space(6.0);
            }
            egui::Frame::none()
                .fill(pal.card)
                .stroke(Stroke::new(tok.border_w, pal.line))
                .rounding(Rounding::same(tok.card_radius))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let f = match spec.kind {
                            SkinKind::EInk => theme::serif(20.0),
                            SkinKind::Nerv | SkinKind::Oscilloscope => theme::mono_b(14.0),
                            _ => theme::sans_b(18.0),
                        };
                        let title = match spec.kind {
                            SkinKind::Nerv | SkinKind::Oscilloscope => "ПРОГРАММЫ",
                            _ => "Программы",
                        };
                        let tc = match spec.kind {
                            SkinKind::Nerv | SkinKind::Oscilloscope => pal.acc,
                            _ => pal.ink,
                        };
                        ui.label(egui::RichText::new(title).font(f).color(tc));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("РАСКЛАДКА ПРИ ПЕРЕХОДЕ").font(theme::mono(10.0)).color(pal.faint));
                        });
                    });
                    theme::row_sep(ui, pal);
                    let apps: Vec<(String, Lang)> = this
                        .cfg
                        .apps
                        .iter()
                        .take(6)
                        .map(|(k, v)| (k.clone(), *v))
                        .collect();
                    if apps.is_empty() {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Пока нет сохранённых программ. Переключите раскладку в нужном окне или откройте вкладку «Программы».").size(13.0).color(pal.mutd));
                    } else {
                        for (i, (app_id, lang)) in apps.iter().enumerate() {
                            let name = crate::icons::basename(app_id);
                            let paused = this.cfg.exception_mode(app_id).is_some();
                            ui.horizontal(|ui| {
                                ui.set_min_height(38.0);
                                let idx_txt = if spec.kind == SkinKind::Oscilloscope {
                                    format!("CH{}", i + 1)
                                } else {
                                    format!("{:02}", i + 1)
                                };
                                ui.label(egui::RichText::new(idx_txt).font(theme::mono(11.0)).color(pal.faint));
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new(name).font(theme::sans_b(14.5)).color(pal.ink));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if let Some(nl) = lang_switch_widget(ui, *lang, spec, tok, app_id) {
                                        this.cfg.set_layout(app_id, nl);
                                        *changed = true;
                                    }
                                    ui.add_space(10.0);
                                    let (st_t, st_c) = if paused { ("ПАУЗА", pal.faint) } else { ("СЛЕДИМ", pal.ok) };
                                    ui.label(egui::RichText::new(st_t).font(theme::mono_b(10.5)).color(st_c));
                                    let (sq, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                    ui.painter().rect_filled(sq, 0.0, st_c);
                                });
                            });
                            if i + 1 < apps.len() {
                                theme::row_sep(ui, pal);
                            }
                        }
                    }
                    theme::row_sep(ui, pal);
                    ui.horizontal(|ui| {
                        if theme::link(ui, pal, "Открыть все программы →").clicked() {
                            this.apps_pane = AppsPane::Programs;
                            this.go(Tab::Apps);
                        }
                    });
                });
        };

        let mut render_right = |ui: &mut egui::Ui, this: &mut Self, changed: &mut bool| {
            egui::Frame::none()
                .fill(pal.card)
                .stroke(Stroke::new(tok.border_w, if spec.kind == SkinKind::Nerv { tok.danger } else { pal.line }))
                .rounding(Rounding::same(tok.card_radius))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    let exc_list: Vec<(String, ExceptionMode)> = this
                        .cfg
                        .exception_apps
                        .iter()
                        .take(5)
                        .map(|a| (a.clone(), this.cfg.exception_mode(a).unwrap_or(ExceptionMode::All)))
                        .collect();
                    ui.horizontal(|ui| {
                        let f = match spec.kind {
                            SkinKind::EInk => theme::serif(20.0),
                            SkinKind::Nerv | SkinKind::Oscilloscope => theme::mono_b(14.0),
                            _ => theme::sans_b(18.0),
                        };
                        let tc = match spec.kind {
                            SkinKind::Nerv => tok.danger,
                            SkinKind::Oscilloscope => pal.acc,
                            _ => pal.ink,
                        };
                        ui.label(egui::RichText::new(if spec.kind == SkinKind::Nerv || spec.kind == SkinKind::Oscilloscope { "ИСКЛЮЧЕНИЯ" } else { "Исключения" }).font(f).color(tc));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(this.cfg.exception_apps.len().to_string()).font(theme::mono_b(12.0)).color(pal.mutd));
                        });
                    });
                    if spec.kind == SkinKind::Nerv {
                        let w = ui.available_width();
                        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 6.0), egui::Sense::hover());
                        paint_hazard_stripe(ui.painter(), hr, pal.acc);
                    } else {
                        theme::row_sep(ui, pal);
                    }
                    if exc_list.is_empty() {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Исключений нет. Программы с особым режимом появятся здесь.").size(13.0).color(pal.mutd));
                    } else {
                        for (i, (app_id, mode)) in exc_list.iter().enumerate() {
                            let name = crate::icons::basename(app_id);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(name).font(theme::mono_b(13.5)).color(pal.ink));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let hint = match mode {
                                        ExceptionMode::NoCorrection => "исправление отключено",
                                        ExceptionMode::NoSwitch => "смена раскладки отключена",
                                        ExceptionMode::All => "отключено всё",
                                    };
                                    ui.label(egui::RichText::new(hint).font(theme::mono(9.5)).color(pal.faint));
                                });
                            });
                            if let Some(nm) = theme::segment_pick(ui, pal, *mode, &EXC_MODES) {
                                if this.cfg.set_exception_mode(app_id, nm) {
                                    *changed = true;
                                }
                            }
                            if i + 1 < exc_list.len() {
                                theme::row_sep(ui, pal);
                            }
                        }
                    }
                    theme::row_sep(ui, pal);
                    ui.horizontal(|ui| {
                        if theme::link(ui, pal, "Настроить исключения →").clicked() {
                            this.apps_pane = AppsPane::Exceptions;
                            this.go(Tab::Apps);
                        }
                    });
                });
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(tok.panel_alt)
                .stroke(Stroke::new(tok.border_w, pal.line))
                .rounding(Rounding::same(tok.card_radius))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    ui.columns(3, |cols| {
                        cols[0].vertical(|ui| {
                            ui.label(egui::RichText::new(this.v5.today.fixes.to_string()).font(theme::sans_b(22.0)).color(pal.ink));
                            ui.label(egui::RichText::new("ИСПРАВЛЕНО").font(theme::mono(9.5)).color(pal.faint));
                        });
                        cols[1].vertical(|ui| {
                            ui.label(egui::RichText::new(this.v5.today.switches.to_string()).font(theme::sans_b(22.0)).color(pal.ink));
                            ui.label(egui::RichText::new("СМЕН").font(theme::mono(9.5)).color(pal.faint));
                        });
                        cols[2].vertical(|ui| {
                            ui.label(egui::RichText::new(this.v5.today.typos.to_string()).font(theme::sans_b(22.0)).color(pal.acc));
                            ui.label(egui::RichText::new("ОПЕЧАТОК").font(theme::mono(9.5)).color(pal.faint));
                        });
                    });
                });
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    render_left(ui, self, &mut changed);
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    render_right(ui, self, &mut changed);
                });
            });
        } else {
            render_left(ui, self, &mut changed);
            ui.add_space(8.0);
            render_right(ui, self, &mut changed);
        }

        if changed {
            self.save();
        }
    }

    pub(super) fn skin_picker_v5(&mut self, ui: &mut egui::Ui, pal: Palette) -> bool {
        let mut changed = false;
        let current = super::skins::resolve(&self.cfg.skin).id;
        ui.label(egui::RichText::new("Скин интерфейса").font(theme::sans_b(14.0)).color(pal.ink));
        ui.label(egui::RichText::new("Применяется сразу, без перезапуска программы и службы.").size(12.0).color(pal.mutd));
        ui.add_space(6.0);
        let avail = ui.available_width();
        let cols = if avail >= 520.0 { 3 } else { 2 };
        let gap = 8.0;
        let cw = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(120.0);
        for chunk in super::skins::SKINS.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for spec in chunk {
                    let on = spec.id == current;
                    let preview = super::skins::tokens(spec, self.cfg.light_theme);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(cw, 66.0), egui::Sense::click());
                    let p = ui.painter();
                    let stroke = if on {
                        Stroke::new(2.0, pal.acc)
                    } else if resp.hovered() {
                        Stroke::new(1.5, pal.line2)
                    } else {
                        Stroke::new(1.0, pal.line)
                    };
                    p.rect(rect, theme::btn_r(), pal.muted_bg, stroke);
                    let sw = Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), Vec2::new(26.0, 18.0));
                    p.rect(sw, 0.0, preview.pal.bg, Stroke::new(1.0, preview.pal.line2));
                    p.rect_filled(
                        Rect::from_min_size(sw.min + Vec2::new(2.0, 2.0), Vec2::new(8.0, 14.0)),
                        0.0,
                        preview.pal.acc,
                    );
                    p.rect_filled(
                        Rect::from_min_size(sw.min + Vec2::new(12.0, 5.0), Vec2::new(11.0, 3.0)),
                        0.0,
                        preview.pal.ink,
                    );
                    p.rect_filled(
                        Rect::from_min_size(sw.min + Vec2::new(12.0, 10.0), Vec2::new(8.0, 3.0)),
                        0.0,
                        preview.pal.mutd,
                    );
                    p.text(
                        Pos2::new(sw.right() + 8.0, sw.center().y),
                        egui::Align2::LEFT_CENTER,
                        spec.name,
                        theme::sans_b(13.5),
                        if on { pal.acc } else { pal.ink },
                    );
                    let sub = theme::elide(ui, spec.subtitle, 11.0, pal.mutd, cw - 16.0);
                    p.galley(Pos2::new(rect.left() + 8.0, rect.bottom() - 24.0), sub, pal.mutd);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !on {
                        self.cfg.skin = spec.id.to_owned();
                        changed = true;
                    }
                }
            });
            ui.add_space(gap);
        }
        changed
    }
}
