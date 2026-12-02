use eframe::egui::{self, Color32, FontId, Margin, Rounding, Stroke, Ui, Vec2};

pub const ACC: Color32 = Color32::from_rgb(37, 99, 235);
pub const OK: Color32 = Color32::from_rgb(22, 140, 80);
pub const WARN: Color32 = Color32::from_rgb(200, 120, 0);
pub const TOAST_BG: Color32 = Color32::from_rgb(32, 36, 44);
pub const TOAST_FG: Color32 = Color32::from_rgb(235, 238, 242);
pub const TOAST_LINK: Color32 = Color32::from_rgb(150, 190, 255);
pub const TRAY_ICON: Color32 = Color32::from_rgb(60, 120, 240);

pub const SIDE_W: f32 = 208.0;
pub const WIN: [f32; 2] = [920.0, 620.0];
pub const WIN_MIN: [f32; 2] = [720.0, 480.0];
pub const TRAY_SIZE: [f32; 2] = [340.0, 420.0];
pub const CARD_R: f32 = 12.0;
pub const BTN_R: f32 = 8.0;
pub const SEG_R: f32 = 6.0;
pub const PAD: f32 = 16.0;
pub const GAP: f32 = 8.0;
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
                mutd: Color32::from_rgb(72, 78, 88),
                muted_bg: Color32::from_rgb(244, 246, 250),
                acc: ACC,
                acc_soft: Color32::from_rgb(235, 242, 255),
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

pub fn card(ui: &mut Ui, pal: Palette, add: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.line))
        .rounding(Rounding::same(CARD_R))
        .inner_margin(Margin::same(PAD))
        .outer_margin(Margin { left: 0.0, right: 0.0, top: 0.0, bottom: 12.0 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui);
        });
}

pub fn primary(ui: &mut Ui, pal: Palette, text: &str) -> egui::Response {
    let r = ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).size(14.0))
            .fill(pal.acc)
            .rounding(Rounding::same(BTN_R))
            .min_size(Vec2::new(0.0, ROW)),
    );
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
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (v, lab) in opts {
            let on = *value == *v;
            let fill = if on { pal.acc } else { pal.card };
            let fg = if on { Color32::WHITE } else { pal.ink };
            let stroke = if on { Stroke::NONE } else { Stroke::new(1.0, pal.line) };
            let r = ui.add(
                egui::Button::new(egui::RichText::new(*lab).color(fg).size(14.0).strong())
                    .fill(fill)
                    .stroke(stroke)
                    .rounding(Rounding::same(SEG_R))
                    .min_size(Vec2::new(88.0, 30.0)),
            );
            if r.clicked() && !on {
                *value = *v;
                changed = true;
            }
        }
    });
    changed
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

pub fn caption(ui: &mut Ui, pal: Palette, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(12.0).color(pal.mutd));
}

pub fn field(ui: &mut Ui, pal: Palette, value: &mut String, hint: &str, secret: bool) -> egui::Response {
    let te = egui::TextEdit::singleline(value)
        .hint_text(egui::RichText::new(hint).color(pal.mutd))
        .desired_width(ui.available_width())
        .password(secret)
        .text_color(pal.ink)
        .frame(false);
    let r = egui::Frame::none()
        .fill(pal.muted_bg)
        .stroke(Stroke::new(1.0, pal.line))
        .rounding(Rounding::same(BTN_R))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| ui.add_sized(Vec2::new(ui.available_width(), ROW - 8.0), te))
        .inner;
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
