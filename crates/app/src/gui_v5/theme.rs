use eframe::egui::{self, Color32, FontId, Margin, Rounding, Stroke, Ui, Vec2};

pub const ACC: Color32 = Color32::from_rgb(37, 99, 235);
pub const OK: Color32 = Color32::from_rgb(22, 140, 80);
pub const WARN: Color32 = Color32::from_rgb(200, 120, 0);
pub const TOAST_BG: Color32 = Color32::from_rgb(32, 36, 44);
pub const TOAST_FG: Color32 = Color32::from_rgb(235, 238, 242);
pub const TOAST_LINK: Color32 = Color32::from_rgb(150, 190, 255);
pub const TRAY_ICON: Color32 = Color32::from_rgb(60, 120, 240);

pub const SIDE_W: f32 = 200.0;
pub const WIN: [f32; 2] = [920.0, 650.0];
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
    pub on_acc: Color32,
    pub acc_hover: Color32,
    pub inset: Color32,
    pub line2: Color32,
    pub faint: Color32,
    pub ru: Color32,
    pub en: Color32,
    pub dark: bool,
}

static EDITORIAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_editorial(on: bool) {
    EDITORIAL.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn ed() -> bool {
    EDITORIAL.load(std::sync::atomic::Ordering::Relaxed)
}

pub const ED_ACC: Color32 = Color32::from_rgb(36, 64, 224);

pub fn serif(sz: f32) -> FontId {
    FontId::new(sz, egui::FontFamily::Name("serif".into()))
}

pub fn mono(sz: f32) -> FontId {
    FontId::new(sz, egui::FontFamily::Name("mono".into()))
}

pub fn mono_b(sz: f32) -> FontId {
    FontId::new(sz, egui::FontFamily::Name("mono-b".into()))
}

pub fn sans_b(sz: f32) -> FontId {
    FontId::new(sz, egui::FontFamily::Name("sans-b".into()))
}

impl Palette {
    pub fn editorial(light: bool) -> Self {
        if !light {
            return Self {
                bg: Color32::from_rgb(19, 19, 21),
                side: Color32::from_rgb(19, 19, 21),
                card: Color32::from_rgb(19, 19, 21),
                line: Color32::from_rgb(46, 46, 51),
                ink: Color32::from_rgb(236, 235, 230),
                mutd: Color32::from_rgb(152, 150, 144),
                muted_bg: Color32::from_rgb(19, 19, 21),
                acc: Color32::from_rgb(96, 124, 255),
                acc_soft: Color32::from_rgb(30, 34, 62),
                ok: Color32::from_rgb(70, 196, 118),
                ok_soft: Color32::from_rgb(24, 40, 30),
                warn: Color32::from_rgb(232, 150, 52),
                warn_soft: Color32::from_rgb(44, 34, 20),
                on_acc: Color32::WHITE,
                acc_hover: Color32::from_rgb(126, 150, 255),
                inset: Color32::from_rgb(27, 27, 30),
                line2: Color32::from_rgb(78, 78, 84),
                faint: Color32::from_rgb(104, 103, 108),
                ru: Color32::from_rgb(236, 235, 230),
                en: Color32::from_rgb(236, 235, 230),
                dark: true,
            };
        }
        Self {
            bg: Color32::from_rgb(250, 250, 247),
            side: Color32::from_rgb(250, 250, 247),
            card: Color32::from_rgb(250, 250, 247),
            line: Color32::from_rgb(226, 224, 217),
            ink: Color32::from_rgb(20, 20, 22),
            mutd: Color32::from_rgb(122, 120, 114),
            muted_bg: Color32::from_rgb(250, 250, 247),
            acc: ED_ACC,
            acc_soft: Color32::from_rgb(236, 239, 252),
            ok: Color32::from_rgb(34, 160, 84),
            ok_soft: Color32::from_rgb(236, 246, 239),
            warn: Color32::from_rgb(196, 112, 0),
            warn_soft: Color32::from_rgb(250, 244, 232),
            on_acc: Color32::WHITE,
            acc_hover: Color32::from_rgb(26, 48, 190),
            inset: Color32::from_rgb(250, 250, 247),
            line2: Color32::from_rgb(200, 198, 190),
            faint: Color32::from_rgb(168, 166, 159),
            ru: Color32::from_rgb(20, 20, 22),
            en: Color32::from_rgb(20, 20, 22),
            dark: false,
        }
    }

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
                on_acc: Color32::WHITE,
                acc_hover: HOVER,
                inset: Color32::from_rgb(243, 244, 246),
                line2: Color32::from_rgb(200, 204, 212),
                faint: Color32::from_rgb(150, 156, 166),
                ru: Color32::from_rgb(196, 52, 110),
                en: Color32::from_rgb(52, 110, 196),
                dark: false,
            }
        } else {
            Self {
                bg: Color32::from_rgb(14, 15, 22),
                side: Color32::from_rgb(20, 22, 31),
                card: Color32::from_rgba_unmultiplied(25, 27, 39, 236),
                line: Color32::from_rgb(46, 50, 70),
                ink: Color32::from_rgb(232, 230, 222),
                mutd: Color32::from_rgb(166, 170, 184),
                muted_bg: Color32::from_rgb(31, 34, 49),
                acc: Color32::from_rgb(236, 196, 72),
                acc_soft: Color32::from_rgba_unmultiplied(236, 196, 72, 36),
                ok: Color32::from_rgb(104, 200, 160),
                ok_soft: Color32::from_rgba_unmultiplied(104, 200, 160, 34),
                warn: Color32::from_rgb(236, 168, 72),
                warn_soft: Color32::from_rgba_unmultiplied(236, 168, 72, 30),
                on_acc: Color32::from_rgb(28, 22, 8),
                acc_hover: Color32::from_rgb(246, 212, 104),
                inset: Color32::from_rgb(31, 34, 49),
                line2: Color32::from_rgb(66, 72, 98),
                faint: Color32::from_rgb(110, 116, 138),
                ru: Color32::from_rgb(210, 70, 126),
                en: Color32::from_rgb(92, 143, 214),
                dark: true,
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
    if ed() {
        return egui::Frame::none().inner_margin(Margin::symmetric(0.0, 18.0));
    }
    let fill = if pal.dark { Color32::from_rgba_unmultiplied(14, 14, 22, 120) } else { Color32::from_rgba_unmultiplied(248, 246, 238, 110) };
    let _ = pal.card;
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0, pal.line))
        .rounding(Rounding::same(CARD_R))
        .inner_margin(Margin::same(PAD))
}

pub fn card(ui: &mut Ui, pal: Palette, add: impl FnOnce(&mut Ui)) {
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
    let w = ui.available_width();
    card_frame(pal).show(ui, |ui| {
        ui.set_width(if ed() { w } else { (w - 2.0 * PAD).max(0.0) });
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        add(ui);
    });
    if ed() {
        ui.spacing_mut().item_spacing.y = 0.0;
        row_sep(ui, pal);
        return;
    }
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
        if ed() {
            ui.label(egui::RichText::new(title).font(serif(26.0)).color(pal.ink));
        } else {
            ui.label(egui::RichText::new(title).size(16.0).strong().color(pal.ink));
        }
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
    ui.painter().rect(rect, if ed() { 2.0 } else { 14.0 }, pal.muted_bg, Stroke::new(1.0, pal.line));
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
    if ed() {
        let r = ui.add(
            egui::Button::new(egui::RichText::new(text).color(pal.on_acc).font(sans_b(14.0)))
                .fill(pal.acc)
                .stroke(Stroke::NONE)
                .rounding(Rounding::same(2.0))
                .min_size(Vec2::new(w, ROW)),
        );
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        return r;
    }
    let hover_id = ui.next_auto_id();
    let hovered: bool = ui.ctx().data(|d| d.get_temp(hover_id)).unwrap_or(false);
    let r = ui.add(
        egui::Button::new(egui::RichText::new(text).color(pal.on_acc).size(14.0).strong())
            .fill(if hovered { pal.acc_hover } else { pal.acc })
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
            .fill(pal.inset)
            .stroke(Stroke::new(1.0, pal.line2))
            .rounding(Rounding::same(if ed() { 2.0 } else { BTN_R }))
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
    if ed() {
        return text_pick(ui, pal, value, opts, 14.0);
    }
    let pad = 14.0;
    let h = 30.0;
    let galleys: Vec<_> = opts
        .iter()
        .map(|(v, lab)| {
            let on = value == *v;
            let fg = if on { pal.on_acc } else { pal.mutd };
            ui.fonts(|f| f.layout_no_wrap((*lab).to_owned(), font(13.0), fg))
        })
        .collect();
    let total: f32 = galleys.iter().map(|g| g.size().x + 2.0 * pad).sum::<f32>() + 6.0;
    let avail = ui.available_width();
    let scale = if total > avail && total > 0.0 { (avail / total).max(0.5) } else { 1.0 };
    let (outer, _) = ui.allocate_exact_size(Vec2::new(total * scale, h), egui::Sense::hover());
    ui.painter().rect(outer, SEG_R, pal.inset, Stroke::new(1.0, pal.line));
    let mut x = outer.left() + 3.0;
    let mut picked = None;
    for (i, (v, _)) in opts.iter().enumerate() {
        let g = galleys[i].clone();
        let w = (g.size().x + 2.0 * pad) * scale;
        let r = egui::Rect::from_min_size(egui::pos2(x, outer.top() + 3.0), Vec2::new(w, h - 6.0));
        let resp = ui.interact(r, ui.id().with(("seg", i, opts.len(), outer.left() as i32, outer.top() as i32)), egui::Sense::click());
        let on = value == *v;
        if on {
            ui.painter().rect_filled(r, 6.0, if resp.hovered() { pal.acc_hover } else { pal.acc });
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 6.0, pal.line);
        }
        let fg = if on { pal.on_acc } else if resp.hovered() { pal.ink } else { pal.mutd };
        ui.painter().galley(r.center() - g.size() / 2.0, g, fg);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            picked = Some(*v);
        }
        x += w;
    }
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
    let fill = if *on { pal.acc } else { pal.inset };
    ui.painter().rect(rect, 12.0, fill, if *on { Stroke::NONE } else { Stroke::new(1.0, pal.line2) });
    let x = if *on { rect.right() - 12.0 } else { rect.left() + 12.0 };
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, if *on { pal.on_acc } else { pal.faint });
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
    let lit = ui.is_enabled() && *on;
    let fill = if lit { pal.acc } else { pal.inset };
    ui.painter().rect(track, 12.0, fill, if lit { Stroke::NONE } else { Stroke::new(1.0, pal.line2) });
    let x = if *on { track.right() - 12.0 } else { track.left() + 12.0 };
    ui.painter().circle_filled(egui::pos2(x, track.center().y), 8.0, if lit { pal.on_acc } else { pal.faint });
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
    let br = if ed() { 2.0 } else { BTN_R };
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
        .rounding(Rounding::same(br))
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
        ui.painter().line_segment([c + Vec2::new(-4.0, 1.0), c + Vec2::new(-1.0, 4.0)], Stroke::new(1.8, pal.on_acc));
        ui.painter().line_segment([c + Vec2::new(-1.0, 4.0), c + Vec2::new(5.0, -4.0)], Stroke::new(1.8, pal.on_acc));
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

pub fn text_pick<T: Copy + PartialEq>(ui: &mut Ui, pal: Palette, value: T, opts: &[(T, &str)], size: f32) -> Option<T> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (v, lab) in opts.iter() {
            let on = value == *v;
            let font = if on { sans_b(size) } else { FontId::proportional(size) };
            let sz = ui.fonts(|f| f.layout_no_wrap((*lab).to_owned(), font.clone(), pal.ink)).size();
            let (r, resp) = ui.allocate_exact_size(Vec2::new(sz.x, sz.y + 8.0), egui::Sense::click());
            let fg = if on { pal.acc } else if resp.hovered() { pal.ink } else { pal.mutd };
            ui.painter().text(r.left_top(), egui::Align2::LEFT_TOP, *lab, font, fg);
            if on {
                let y = r.bottom() - 2.0;
                ui.painter().line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], Stroke::new(2.0, pal.acc));
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                picked = Some(*v);
            }
        }
    });
    picked
}

pub fn btn_r() -> f32 {
    if ed() { 2.0 } else { BTN_R }
}

pub fn card_r() -> f32 {
    if ed() { 0.0 } else { CARD_R }
}
