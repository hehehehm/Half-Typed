use eframe::egui::{self, Color32, FontId, Margin, Rounding, Stroke, Ui, Vec2};

pub const ACC: Color32 = Color32::from_rgb(37, 99, 235);
pub const OK: Color32 = Color32::from_rgb(22, 140, 80);
pub const WARN: Color32 = Color32::from_rgb(200, 120, 0);
pub const TOAST_BG: Color32 = Color32::from_rgb(32, 36, 44);
pub const TOAST_FG: Color32 = Color32::from_rgb(235, 238, 242);
pub const TOAST_LINK: Color32 = Color32::from_rgb(150, 190, 255);
pub const TRAY_ICON: Color32 = Color32::from_rgb(60, 120, 240);

pub const SIDE_W: f32 = 200.0;
pub const WIN: [f32; 2] = [920.0, 620.0];
pub const WIN_MIN: [f32; 2] = [720.0, 480.0];
pub const TRAY_SIZE: [f32; 2] = [340.0, 420.0];
pub const CARD_R: f32 = 10.0;
pub const BTN_R: f32 = 8.0;
pub const SEG_R: f32 = 8.0;
pub const PAD: f32 = 16.0;
pub const GAP: f32 = 16.0;
pub const HOVER: Color32 = Color32::from_rgb(29, 78, 216);
pub const NAV_H: f32 = 36.0;
pub const SET_ROW: f32 = 36.0;
pub const ROW: f32 = 32.0;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub line: Color32,
    pub ink: Color32,
    pub mutd: Color32,
    pub muted_bg: Color32,
    pub acc: Color32,
    pub acc_soft: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
}

impl Palette {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                bg: Color32::from_rgb(243, 244, 246),
                side: Color32::from_rgb(234, 236, 240),
                card: Color32::from_rgb(255, 255, 255),
                line: Color32::from_rgb(222, 225, 230),
                ink: Color32::from_rgb(28, 30, 34),
                mutd: Color32::from_rgb(110, 116, 126),
                muted_bg: Color32::from_rgb(243, 244, 246),
                acc: ACC,
                acc_soft: Color32::from_rgb(234, 241, 254),
                ok: OK,
                ok_soft: Color32::from_rgb(232, 246, 237),
                warn: WARN,
                warn_soft: Color32::from_rgb(255, 245, 230),
            }
        } else {
            Self {
                bg: Color32::from_rgb(28, 30, 34),
                side: Color32::from_rgb(36, 38, 44),
                card: Color32::from_rgb(44, 46, 52),
                line: Color32::from_rgb(62, 66, 74),
                ink: Color32::from_rgb(235, 238, 242),
                mutd: Color32::from_rgb(150, 156, 166),
                muted_bg: Color32::from_rgb(38, 40, 46),
                acc: Color32::from_rgb(59, 121, 246),
                acc_soft: Color32::from_rgb(32, 48, 78),
                ok: Color32::from_rgb(70, 180, 110),
                ok_soft: Color32::from_rgb(32, 56, 42),
                warn: Color32::from_rgb(220, 150, 40),
                warn_soft: Color32::from_rgb(62, 48, 24),
            }
        }
    }
}

pub fn font(sz: f32) -> FontId {
    FontId::proportional(sz)
}

pub fn gap(ui: &mut Ui) {
    let sp = ui.spacing().item_spacing.y;
    ui.add_space((GAP - sp).max(0.0));
}

fn card_frame(pal: Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.line))
        .rounding(Rounding::same(CARD_R))
        .inner_margin(Margin::same(PAD))
}

pub fn card(ui: &mut Ui, pal: Palette, add: impl FnOnce(&mut Ui)) {
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
    let w = ui.available_width();
    card_frame(pal).show(ui, |ui| {
        ui.set_width((w - 2.0 * PAD).max(0.0));
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        add(ui);
    });
    gap(ui);
}

fn card_sized(ui: &mut Ui, pal: Palette, w: f32, min_h: f32, add: impl FnOnce(&mut Ui)) -> f32 {
    let mut natural = 0.0;
    card_frame(pal).show(ui, |ui| {
        ui.set_width((w - 2.0 * PAD).max(0.0));
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        let top = ui.min_rect().top();
        add(ui);
        natural = ui.min_rect().bottom() - top + 2.0 * PAD;
        ui.set_min_height((min_h - 2.0 * PAD).max(0.0));
    });
    natural
}

pub fn card_pair(ui: &mut Ui, pal: Palette, salt: &str, mut add: impl FnMut(&mut Ui, usize)) {
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
    let id = ui.id().with(("card-pair", salt));
    let prev: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
    let w = ((ui.available_width() - GAP) / 2.0).floor().max(0.0);
    let mut h1 = 0.0;
    let mut h2 = 0.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        h1 = card_sized(ui, pal, w, prev, |ui| add(ui, 0));
        h2 = card_sized(ui, pal, w, prev, |ui| add(ui, 1));
    });
    let h = f32::max(h1, h2);
    if (h - prev).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, h));
        ui.ctx().request_repaint();
    }
    gap(ui);
}

pub fn card_title(ui: &mut Ui, pal: Palette, title: &str, count: Option<usize>) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(16.0).strong().color(pal.ink));
        if let Some(n) = count {
            ui.label(egui::RichText::new(n.to_string()).size(14.0).color(pal.mutd));
        }
    });
}

pub fn row_sep(ui: &mut Ui, pal: Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), egui::Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, pal.line));
}

pub fn wrap_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(w);
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        add(ui);
    });
}

pub fn chip(ui: &mut Ui, pal: Palette, text: &str, active: Option<&str>) -> (bool, bool) {
    let label = match active {
        Some(a) => format!("{text} · {a}"),
        None => text.to_owned(),
    };
    let max_text = (ui.available_width().max(120.0) - 42.0).max(40.0);
    let galley = elide(ui, &label, 13.0, pal.ink, max_text);
    let w = 10.0 + galley.size().x + 6.0 + 12.0 + 10.0;
    let (rect, body) = ui.allocate_exact_size(Vec2::new(w, 28.0), egui::Sense::click());
    let xr = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(16.0));
    let xresp = ui.interact(xr, ui.id().with(("chip-x", text)), egui::Sense::click());
    ui.painter().rect(rect, 14.0, pal.muted_bg, Stroke::new(1.0, pal.line));
    ui.painter().galley(egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, pal.ink);
    let xc = if xresp.hovered() { pal.ink } else { pal.mutd };
    let c = xr.center();
    let d = 3.5;
    ui.painter().line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], Stroke::new(1.4, xc));
    ui.painter().line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], Stroke::new(1.4, xc));
    if body.hovered() || xresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let removed = xresp.clicked();
    let picked = body.clicked() && !removed && !xresp.hovered();
    (picked, removed)
}

pub fn elide(ui: &Ui, text: &str, size: f32, color: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font(size), color));
    job.wrap = egui::text::TextWrapping {
        max_width: max_w.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

pub fn primary(ui: &mut Ui, pal: Palette, text: &str) -> egui::Response {
    primary_w(ui, pal, text, 0.0)
}

pub fn primary_w(ui: &mut Ui, pal: Palette, text: &str, w: f32) -> egui::Response {
    let hover_id = ui.next_auto_id();
    let hovered: bool = ui.ctx().data(|d| d.get_temp(hover_id)).unwrap_or(false);
    let r = ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).size(14.0))
            .fill(if hovered { HOVER } else { pal.acc })
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(BTN_R))
            .min_size(Vec2::new(w, ROW)),
    );
    ui.ctx().data_mut(|d| d.insert_temp(hover_id, r.hovered()));
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

pub fn secondary(ui: &mut Ui, pal: Palette, text: &str) -> egui::Response {
    let r = ui.add(
        egui::Button::new(egui::RichText::new(text).color(pal.ink).size(14.0))
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.line))
            .rounding(Rounding::same(BTN_R))
            .min_size(Vec2::new(0.0, ROW)),
    );
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

pub fn link(ui: &mut Ui, pal: Palette, text: &str) -> egui::Response {
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font(13.0), pal.acc));
    let size = Vec2::new(galley.size().x + 8.0, 24.0_f32.max(galley.size().y + 4.0));
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    let pos = egui::pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, pal.acc);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

pub fn segment<T: Copy + PartialEq>(ui: &mut Ui, pal: Palette, value: &mut T, opts: &[(T, &str)]) -> bool {
    match segment_pick(ui, pal, *value, opts) {
        Some(v) if v != *value => {
            *value = v;
            true
        }
        _ => false,
    }
}

pub fn segment_pick<T: Copy + PartialEq>(ui: &mut Ui, pal: Palette, value: T, opts: &[(T, &str)]) -> Option<T> {
    let n = opts.len().max(1) as f32;
    let avail = ui.available_width();
    let w = ((avail - 6.0 * (n - 1.0)) / n).min(200.0).max(48.0);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (v, lab) in opts {
            let on = value == *v;
            let (rect, r) = ui.allocate_exact_size(Vec2::new(w, ROW), egui::Sense::click());
            let fill = if on { if r.hovered() { HOVER } else { pal.acc } } else { pal.card };
            let stroke = if on { Stroke::NONE } else { Stroke::new(1.0, if r.hovered() { pal.acc } else { pal.line }) };
            ui.painter().rect(rect, SEG_R, fill, stroke);
            let fg = if on { Color32::WHITE } else { pal.ink };
            let g = elide(ui, lab, 14.0, fg, w - 12.0);
            ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r.clicked() {
                picked = Some(*v);
            }
        }
    });
    picked
}

pub fn info_amber(ui: &mut Ui, pal: Palette, title: &str, body: &str) {
    egui::Frame::none()
        .fill(pal.warn_soft)
        .stroke(Stroke::new(1.0, pal.warn))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).color(pal.warn).size(13.0).strong());
            if !body.is_empty() {
                ui.label(egui::RichText::new(body).color(pal.ink).size(13.0));
            }
        });
}

pub fn stale_banner(ui: &mut Ui, pal: Palette, text: &str) {
    egui::Frame::none()
        .fill(pal.warn_soft)
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, pal.warn);
                ui.label(egui::RichText::new(text).color(pal.warn).size(13.0));
            });
        });
}


pub fn toggle(ui: &mut Ui, pal: Palette, on: &mut bool) -> bool {
    let size = Vec2::new(44.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if *on { pal.acc } else { pal.line };
    ui.painter().rect_filled(rect, 12.0, fill);
    let x = if *on { rect.right() - 12.0 } else { rect.left() + 12.0 };
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

pub fn toggle_row(ui: &mut Ui, pal: Palette, label: &str, on: &mut bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, SET_ROW), egui::Sense::click());
    let g = elide(ui, label, 14.0, pal.ink, (w - 60.0).max(40.0));
    ui.painter().galley(egui::pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, pal.ink);
    let track = egui::Rect::from_center_size(egui::pos2(rect.right() - 22.0, rect.center().y), Vec2::new(44.0, 24.0));
    let fill = if ui.is_enabled() { if *on { pal.acc } else { pal.line } } else { pal.line };
    ui.painter().rect_filled(track, 12.0, fill);
    let x = if *on { track.right() - 12.0 } else { track.left() + 12.0 };
    ui.painter().circle_filled(egui::pos2(x, track.center().y), 9.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

pub fn caption(ui: &mut Ui, pal: Palette, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(12.0).color(pal.mutd));
}

pub fn field(ui: &mut Ui, pal: Palette, value: &mut String, hint: &str, secret: bool) -> egui::Response {
    field_ex(ui, pal, value, hint, secret, ROW, 10.0)
}

pub fn field_ex(ui: &mut Ui, pal: Palette, value: &mut String, hint: &str, secret: bool, h: f32, left: f32) -> egui::Response {
    let id = ui.id().with(("v5-field", ui.next_auto_id()));
    let focused = ui.memory(|m| m.has_focus(id));
    let te = egui::TextEdit::singleline(value)
        .id(id)
        .hint_text(egui::RichText::new(hint).color(pal.mutd))
        .desired_width(f32::INFINITY)
        .password(secret)
        .text_color(pal.ink)
        .vertical_align(egui::Align::Center)
        .frame(false);
    let stroke = if focused { Stroke::new(1.0, pal.acc) } else { Stroke::new(1.0, pal.line) };
    let w = ui.available_width();
    egui::Frame::none()
        .fill(pal.muted_bg)
        .stroke(stroke)
        .rounding(Rounding::same(BTN_R))
        .inner_margin(Margin { left, right: 10.0, top: 4.0, bottom: 4.0 })
        .show(ui, |ui| {
            let iw = (w - left - 10.0).max(20.0);
            ui.set_width(iw);
            ui.add_sized(Vec2::new(iw, h - 8.0), te)
        })
        .inner
}

pub fn search_icon(ui: &Ui, pal: Palette, c: egui::Pos2) {
    let st = Stroke::new(1.5, pal.mutd);
    ui.painter().circle_stroke(c, 5.0, st);
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let a = c + Vec2::new(5.0 * k, 5.0 * k);
    let b = a + Vec2::new(4.0 * k, 4.0 * k);
    ui.painter().line_segment([a, b], st);
}

pub fn search_field(ui: &mut Ui, pal: Palette, value: &mut String, hint: &str) -> egui::Response {
    let r = field_ex(ui, pal, value, hint, false, ROW, 28.0);
    let fr = r.rect;
    search_icon(ui, pal, egui::pos2(fr.left() - 14.0, fr.center().y - 1.0));
    r
}

pub fn search_stub(ui: &mut Ui, pal: Palette, hint: &str) -> egui::Response {
    let w = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, ROW), egui::Sense::click());
    ui.painter().rect(rect, BTN_R, pal.muted_bg, Stroke::new(1.0, if r.hovered() { pal.acc } else { pal.line }));
    search_icon(ui, pal, egui::pos2(rect.left() + 14.0, rect.center().y - 1.0));
    ui.painter().text(egui::pos2(rect.left() + 28.0, rect.center().y), egui::Align2::LEFT_CENTER, hint, font(14.0), pal.mutd);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    r
}

pub fn radio(ui: &mut Ui, pal: Palette, on: bool, label: &str, hint: &str) -> egui::Response {
    let r = ui.allocate_response(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
    let c = r.rect.left_center() + Vec2::new(8.0, 0.0);
    ui.painter().circle_stroke(c, 7.0, Stroke::new(1.5, if on { pal.acc } else { pal.line }));
    if on {
        ui.painter().circle_filled(c, 4.0, pal.acc);
    }
    ui.painter().text(
        c + Vec2::new(18.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        font(14.0),
        pal.ink,
    );
    if !hint.is_empty() {
        ui.painter().text(
            c + Vec2::new(18.0 + 110.0, 0.0),
            egui::Align2::LEFT_CENTER,
            hint,
            font(13.0),
            pal.mutd,
        );
    }
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

pub fn info_blue(ui: &mut Ui, pal: Palette, title: &str, body: &str) {
    egui::Frame::none()
        .fill(pal.acc_soft)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).color(pal.ink).size(16.0).strong());
            if !body.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).color(pal.ink).size(13.0));
            }
        });
}

pub fn muted_link(ui: &mut Ui, pal: Palette, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(egui::RichText::new(text).color(pal.mutd).size(13.0)).sense(egui::Sense::click()));
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

pub fn checkbox(ui: &mut Ui, pal: Palette, on: &mut bool, label: &str) -> bool {
    let r = ui.allocate_response(Vec2::new(ui.available_width(), 22.0), egui::Sense::click());
    let c = r.rect.left_center() + Vec2::new(8.0, 0.0);
    let rect = egui::Rect::from_center_size(c, Vec2::splat(16.0));
    ui.painter().rect(rect, 3.0, if *on { pal.acc } else { pal.card }, Stroke::new(1.5, if *on { pal.acc } else { pal.line }));
    if *on {
        ui.painter().line_segment([c + Vec2::new(-4.0, 1.0), c + Vec2::new(-1.0, 4.0)], Stroke::new(1.8, Color32::WHITE));
        ui.painter().line_segment([c + Vec2::new(-1.0, 4.0), c + Vec2::new(5.0, -4.0)], Stroke::new(1.8, Color32::WHITE));
    }
    ui.painter().text(c + Vec2::new(16.0, 0.0), egui::Align2::LEFT_CENTER, label, font(14.0), pal.ink);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if r.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

pub fn digit_box(ui: &mut Ui, pal: Palette, ch: char, focused: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(36.0, 40.0), egui::Sense::hover());
    let stroke = if focused { Stroke::new(1.5, pal.acc) } else { Stroke::new(1.0, pal.line) };
    ui.painter().rect(r, 6.0, pal.muted_bg, stroke);
    if ch != ' ' && ch != ' ' {
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, ch.to_string(), font(18.0), pal.ink);
    }
}
