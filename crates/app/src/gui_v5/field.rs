use super::theme::Palette;
use layout_keeper_core::Boldness;
use layout_keeper_core::Lang;
use zeroize::Zeroizing;
use crate::gui::Tab;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::Arc;

pub const PING: Color32 = Color32::from_rgb(204, 162, 88);
pub const ECHO: Color32 = Color32::from_rgb(245, 236, 200);
pub const RU: Color32 = Color32::from_rgb(188, 70, 82);
pub const EN: Color32 = Color32::from_rgb(58, 140, 148);
pub const DANGER: Color32 = Color32::from_rgb(200, 52, 48);

#[derive(Clone, Copy)]
pub struct Ink {
    pub light: bool,
    pub pale: Color32,
    pub note: Color32,
    pub halo: Color32,
    pub plate: Color32,
    pub plate_line: Color32,
}

impl Ink {
    pub fn new(pal: Palette) -> Self {
        if pal.dark {
            Self {
                light: false,
                pale: Color32::from_rgb(226, 224, 214),
                note: Color32::from_rgb(196, 198, 190),
                halo: Color32::from_rgba_unmultiplied(8, 7, 10, 190),
                plate: Color32::from_rgba_unmultiplied(16, 15, 24, 205),
                plate_line: Color32::from_rgba_unmultiplied(176, 190, 152, 150),
            }
        } else {
            Self {
                light: true,
                pale: Color32::from_rgb(22, 26, 30),
                note: Color32::from_rgb(44, 52, 60),
                halo: Color32::from_rgba_unmultiplied(244, 242, 234, 200),
                plate: Color32::from_rgba_unmultiplied(246, 244, 236, 215),
                plate_line: Color32::from_rgba_unmultiplied(50, 100, 96, 190),
            }
        }
    }
}

pub fn serif(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("serif".into()))
}

pub fn background(ui: &egui::Ui, pal: Palette, rect: Rect) {
    let dark = pal.dark;
    let key = egui::Id::new(("field-bg", dark));
    let cached: Option<egui::TextureHandle> = ui.ctx().data(|d| d.get_temp(key));
    let tex = match cached {
        Some(t) => t,
        None => {
            let bytes: &[u8] = if dark { include_bytes!("../../../../assets/bg-field-dark.jpg") } else { include_bytes!("../../../../assets/bg-field-light.jpg") };
            let img = image::load_from_memory(bytes).expect("field background").to_rgb8();
            let ci = egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw());
            let t = ui.ctx().load_texture(if dark { "field-dark" } else { "field-light" }, ci, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    let mut mesh = egui::Mesh::with_texture(tex.id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    ui.painter().add(egui::Shape::mesh(mesh));
}

#[derive(Clone, Copy)]
pub struct Map {
    pub origin: Pos2,
    pub sx: f32,
    pub sy: f32,
    pub s: f32,
}

impl Map {
    pub fn new(rect: Rect, dw: f32, dh: f32) -> Self {
        let sx = rect.width() / dw;
        let sy = rect.height() / dh;
        Self { origin: rect.min, sx, sy, s: sx.min(sy) }
    }
    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.origin.x + x * self.sx, self.origin.y + y * self.sy)
    }
    pub fn r(&self, v: f32) -> f32 {
        v * self.s
    }
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
    }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u64 << 31) as f32)
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn path_wob(x0: f32, y0: f32, x1: f32, y1: f32, seed: u64, wob: f32, steps: usize) -> Vec<Pos2> {
    let mut rng = Rng::new(seed);
    let mut pts = Vec::new();
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let env = (t * std::f32::consts::PI).sin();
        let off = (rng.range(-1.0, 1.0) * wob + (t * 9.0 + seed as f32).sin() * wob * 0.5) * env;
        pts.push(Pos2::new(x0 + dx * t + nx * off, y0 + dy * t + ny * off));
    }
    pts
}

pub fn track(p: &egui::Painter, pts: &[Pos2], col: Color32, wd: f32, ticks: bool, s: f32) {
    if pts.len() < 2 {
        return;
    }
    let _ = ticks;
    let a = pts[0];
    let b = pts[pts.len() - 1];
    if (b.y - a.y).abs() > (b.x - a.x).abs() {
        let x = (a.x + b.x) / 2.0;
        p.line_segment([Pos2::new(x, a.y), Pos2::new(x, b.y)], Stroke::new(wd * s, alpha(SILVER, 120)));
    } else {
        let y = (a.y + b.y) / 2.0;
        staff(p, Pos2::new(a.x.min(b.x), y), (b.x - a.x).abs(), 5, 3.0 * s, staff_col(false), wd * 0.6, false);
    }
    return;
    #[allow(unreachable_code)]
    if pts.len() < 3 {
        return;
    }
    let step = (pts.len() / 14).max(1);
    let mut i = 1;
    while i < pts.len() - 1 {
        let a = pts[i - 1];
        let b = pts[i + 1];
        let ang = (b.y - a.y).atan2(b.x - a.x);
        let n = Vec2::new(-ang.sin(), ang.cos()) * 5.0 * s;
        p.line_segment([pts[i] - n, pts[i] + n], Stroke::new(0.8 * s, mix(col, ECHO, 0.35)));
        i += step;
    }
}

pub fn ellipse(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, fill: Color32, stroke: Stroke) -> egui::Shape {
    let n = 40;
    let pts: Vec<Pos2> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Pos2::new(c.x + rx * a.cos(), c.y + ry * a.sin())
        })
        .collect();
    let mut path = egui::epaint::PathShape::closed_line(pts.clone(), stroke);
    if fill != Color32::TRANSPARENT {
        let mut m = egui::Mesh::default();
        let ci = m.vertices.len() as u32;
        m.colored_vertex(c, fill);
        for q in &pts {
            m.colored_vertex(*q, fill);
        }
        for i in 0..n as u32 {
            m.add_triangle(ci, ci + 1 + i, ci + 1 + (i + 1) % n as u32);
        }
        p.add(egui::Shape::mesh(m));
    }
    path.stroke = stroke.into();
    egui::Shape::Path(path)
}

pub fn el(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, fill: Option<Color32>, out: Option<(Color32, f32)>) {
    let stroke = out.map(|(c, w)| Stroke::new(w, c)).unwrap_or(Stroke::NONE);
    let sh = ellipse(p, c, rx, ry, fill.unwrap_or(Color32::TRANSPARENT), stroke);
    p.add(sh);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Ru,
    En,
    Auto,
}

pub fn kind_col(k: Kind) -> Color32 {
    match k {
        Kind::Ru => RU,
        Kind::En => EN,
        Kind::Auto => mix(RU, EN, 0.5),
    }
}

pub fn contact(p: &egui::Painter, c: Pos2, r: f32, k: Kind, active: bool, light: bool) {
    let mag = if light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
    let silver = if light { Color32::from_rgb(70, 84, 116) } else { SILVER };
    let col = if active { mag } else { silver };
    p.circle_filled(c, r * 1.7, alpha(col, 30));
    p.circle_stroke(c, r * 1.15, Stroke::new(0.9, alpha(col, 170)));
    match k {
        Kind::Auto => {
            p.circle_stroke(c, r * 0.7, Stroke::new(1.1, col));
            p.circle_filled(c, r * 0.25, col);
        }
        _ => {
            p.circle_stroke(c, r * 0.62, Stroke::new(1.2, col));
            p.circle_filled(c, r * 0.3, col);
            let sgn = if k == Kind::Ru { -1.0 } else { 1.0 };
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let t = i as f32 / 14.0;
                    let a = sgn * t * 1.3 * std::f32::consts::TAU - 1.2;
                    let q = r * (0.45 + 0.5 * t);
                    Pos2::new(c.x + q * a.cos(), c.y + q * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.0, alpha(col, 220))));
        }
    }
}

pub fn bloom(p: &egui::Painter, c: Pos2, r: f32, col: Color32, ring: bool, light: bool) {
    let base = if light { Color32::from_rgb(236, 234, 222) } else { Color32::from_rgb(14, 15, 22) };
    for i in (1..=4).rev() {
        let kk = i as f32;
        let rr = r * kk / 3.2;
        if light {
            let deep = mix(col, Color32::from_rgb(150, 100, 0), 0.6);
            el(p, c, rr, rr * 0.85, Some(alpha(mix(deep, Color32::from_rgb(214, 160, 30), (kk - 1.0) * 0.25), (240.0 - kk * 20.0) as u8)), None);
            if kk == 4.0 {
                el(p, c, rr, rr * 0.85, None, Some((Color32::from_rgba_unmultiplied(140, 100, 10, 200), 1.0)));
            }
        } else {
            el(p, c, rr, rr * 0.85, Some(alpha(mix(col, base, 0.15 + kk * 0.12), 90)), None);
        }
    }
    el(p, c, r * 0.35, r * 0.28, Some(mix(col, ECHO, 0.25)), None);
    if ring {
        el(p, c, r * 1.25, r * 1.1, None, Some((mix(PING, ECHO, 0.3), 1.15)));
    }
}

pub fn shadow(p: &egui::Painter, c: Pos2, rx: f32, ry: f32, light: bool) {
    let fill = if light { Color32::from_rgba_unmultiplied(40, 40, 52, 150) } else { Color32::from_rgb(16, 15, 22) };
    el(p, c, rx, ry, Some(fill), Some((Color32::from_rgba_unmultiplied(110, 116, 128, 170), 1.0)));
    for k in [0.72f32, 0.48] {
        el(p, c, rx * k, ry * k, None, Some((Color32::from_rgba_unmultiplied(110, 116, 128, 110), 0.6)));
    }
}

pub fn text(p: &egui::Painter, pos: Pos2, anchor: Align2, s: &str, font: FontId, col: Color32, ink: Ink) -> Rect {
    let g = p.layout_no_wrap(s.to_owned(), font, col);
    let r = anchor.anchor_size(pos, g.size());
    let mut ds = Vec::new();
    for rad in [1.0f32, 2.0] {
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            ds.push(Vec2::new(a.cos() * rad, a.sin() * rad));
        }
    }
    for d in ds {
        p.galley_with_override_text_color(r.min + d, g.clone(), ink.halo);
    }
    p.galley_with_override_text_color(r.min, g, col);
    r
}

pub fn label(ui: &egui::Ui, pos: Pos2, anchor: Align2, s: &str, sz: f32, col: Color32, ink: Ink) -> Rect {
    text(ui.painter(), pos, anchor, s, FontId::proportional(sz), col, ink)
}

pub fn multiline(ui: &egui::Ui, pos: Pos2, anchor: Align2, s: &str, sz: f32, col: Color32, ink: Ink) -> Rect {
    let lines: Vec<&str> = s.split('\n').collect();
    let lh = sz * 1.35;
    let total = lh * lines.len() as f32;
    let top = match anchor {
        Align2::CENTER_BOTTOM | Align2::LEFT_BOTTOM | Align2::RIGHT_BOTTOM => pos.y - total,
        Align2::CENTER_CENTER | Align2::LEFT_CENTER | Align2::RIGHT_CENTER => pos.y - total / 2.0,
        _ => pos.y,
    };
    let mut out = Rect::NOTHING;
    for (i, l) in lines.iter().enumerate() {
        let y = top + lh * i as f32 + lh / 2.0;
        let a = Align2([anchor.0[0], egui::Align::Center]);
        let r = label(ui, Pos2::new(pos.x, y), a, l, sz, col, ink);
        out = out.union(r);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    L,
    R,
    T,
    B,
}

pub fn annotation(ui: &egui::Ui, at: Pos2, side: Side, s: &str, sz: f32, lead: f32, col: Color32, ink: Ink) -> Rect {
    let p = ui.painter();
    match side {
        Side::L => {
            p.line_segment([at, Pos2::new(at.x - lead, at.y)], Stroke::new(0.7, col));
            multiline(ui, Pos2::new(at.x - lead - 3.0, at.y), Align2::RIGHT_CENTER, s, sz, col, ink)
        }
        Side::R => {
            p.line_segment([at, Pos2::new(at.x + lead, at.y)], Stroke::new(0.7, col));
            multiline(ui, Pos2::new(at.x + lead + 3.0, at.y), Align2::LEFT_CENTER, s, sz, col, ink)
        }
        Side::T => {
            p.line_segment([at, Pos2::new(at.x, at.y - lead)], Stroke::new(0.7, col));
            multiline(ui, Pos2::new(at.x, at.y - lead - 6.0), Align2::CENTER_BOTTOM, s, sz, col, ink)
        }
        Side::B => {
            p.line_segment([at, Pos2::new(at.x, at.y + lead)], Stroke::new(0.7, col));
            multiline(ui, Pos2::new(at.x, at.y + lead + 6.0), Align2::CENTER_TOP, s, sz, col, ink)
        }
    }
}

pub fn hit(ui: &mut egui::Ui, c: Pos2, r: f32, id: &str) -> egui::Response {
    let rect = Rect::from_center_size(c, Vec2::splat(r * 2.0));
    let resp = ui.interact(rect, ui.id().with(("field", id)), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn hover_ring(ui: &egui::Ui, c: Pos2, r: f32, resp: &egui::Response) {
    if resp.hovered() {
        el(ui.painter(), c, r * 1.5, r * 0.95, None, Some((alpha(PING, 200), 1.2)));
    }
}

pub fn head(ui: &egui::Ui, m: &Map, x: f32, y: f32, sub: Option<&str>, ink: Ink) {
    let p = ui.painter();
    let at = m.p(x, y);
    let dot = Pos2::new(at.x - m.r(15.0), at.y - m.r(1.0));
    p.circle_filled(dot, m.r(7.0), PING);
    p.circle_stroke(dot, m.r(11.0), Stroke::new(0.9, mix(PING, ECHO, 0.3)));
    text(p, Pos2::new(at.x, at.y - m.r(6.0)), Align2::LEFT_CENTER, "Typed", serif(m.r(40.0)), ink.pale, ink);
    if let Some(s) = sub {
        label(ui, Pos2::new(at.x, at.y + m.r(22.0)), Align2::LEFT_CENTER, s, m.r(11.5).max(9.0), mix(ink.note, PING, 0.15), ink);
    }
}

pub fn nav(ui: &mut egui::Ui, m: &Map, current: Tab, ink: Ink) -> Option<Tab> {
    let items = [(Tab::Home, "главная"), (Tab::Apps, "программы"), (Tab::Words, "словарь"), (Tab::Settings, "настройки"), (Tab::Vault, "сейф")];
    let right = m.p(936.0, 40.0);
    let y = right.y;
    let sz = m.r(12.5).max(10.5);
    let gap = m.r(14.0);
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, l)| ui.fonts(|f| f.layout_no_wrap((*l).to_owned(), FontId::proportional(sz), ink.pale)).size().x)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0) + m.r(10.0) * (items.len() as f32 - 1.0);
    let mut x = right.x - total;
    let mut go = None;
    for (i, (t, l)) in items.iter().enumerate() {
        let w = widths[i];
        let c = Pos2::new(x + w / 2.0, y);
        let rect = Rect::from_center_size(c, Vec2::new(w + 8.0, sz + 12.0));
        let resp = ui.interact(rect, ui.id().with(("field-nav", i)), Sense::click());
        let on = *t == current;
        let col = if on { PING } else if resp.hovered() { ink.pale } else { ink.note };
        label(ui, c, Align2::CENTER_CENTER, l, sz, col, ink);
        if on {
            let yy = y + sz * 0.75;
            track(ui.painter(), &[Pos2::new(x, yy), Pos2::new(x + w, yy)], PING, 1.2, false, m.s);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            go = Some(*t);
        }
        x += w + gap;
        if i + 1 < items.len() {
            let mid = x - gap / 2.0;
            ui.painter().circle_filled(Pos2::new(mid, y), m.r(1.6), mix(ink.note, PING, 0.3));
            x += m.r(10.0);
        }
    }
    go
}


pub const BRASS: Color32 = Color32::from_rgb(204, 162, 88);
pub const CORAL: Color32 = Color32::from_rgb(188, 70, 82);
pub const AQUA: Color32 = Color32::from_rgb(58, 140, 148);
pub const COPPER: Color32 = Color32::from_rgb(176, 114, 64);
pub const ROSE: Color32 = Color32::from_rgb(196, 120, 130);
pub const DUST: Color32 = Color32::from_rgb(86, 82, 70);
pub const MAGENTA: Color32 = Color32::from_rgb(255, 62, 148);
pub const SILVER: Color32 = Color32::from_rgb(196, 206, 220);

pub fn pole(p: &egui::Painter, c: Pos2, r: f32, col: Color32, on: bool, light: bool) {
    let base = if light { Color32::from_rgb(236, 238, 244) } else { Color32::from_rgb(7, 8, 14) };
    p.circle_filled(c, r * 1.9, alpha(col, if light { 40 } else { 34 }));
    p.circle_filled(c, r * 1.35, alpha(col, if light { 60 } else { 50 }));
    if on {
        p.circle_filled(c, r, mix(base, col, 0.55));
        p.circle_stroke(c, r, Stroke::new(1.4, col));
        p.circle_filled(c, r * 0.38, col);
    } else {
        p.circle_stroke(c, r, Stroke::new(1.2, col));
        p.line_segment([Pos2::new(c.x - r * 0.7, c.y - r * 0.7), Pos2::new(c.x + r * 0.7, c.y + r * 0.7)], Stroke::new(1.0, col));
    }
}

pub fn gyre(p: &egui::Painter, c: Pos2, r: f32, layout: &str, active: bool, mag: Color32, silver: Color32, light: bool) {
    let col = if active { mag } else { silver };
    let lobes: Vec<(f32, f32)> = if layout == "AUTO" { vec![(-0.36, -1.0), (0.36, 1.0)] } else if layout == "RU" { vec![(0.0, -1.0)] } else { vec![(0.0, 1.0)] };
    for (off, sign) in lobes {
        let lc = Pos2::new(c.x + off * r, c.y);
        let rr = if layout == "AUTO" { r * 0.6 } else { r };
        for k in 0..3 {
            let rad = rr * (0.45 + k as f32 * 0.24);
            let pts: Vec<Pos2> = (0..=48)
                .map(|i| {
                    let t = i as f32 / 48.0;
                    let a = sign * t * 2.2 * std::f32::consts::TAU + k as f32 * 0.9;
                    let q = rad * (1.0 - 0.55 * t);
                    Pos2::new(lc.x + q * a.cos(), lc.y + q * 0.92 * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(if k == 0 { 1.4 } else { 0.9 }, alpha(col, 210 - k as u8 * 40))));
        }
    }
    p.circle_stroke(c, r * 1.06, Stroke::new(0.9, alpha(silver, 150)));
    if active {
        p.circle_stroke(c, r * 1.18, Stroke::new(1.1, alpha(col, 170)));
    }
    let _ = light;
}

pub fn root_stream(p: &egui::Painter, m: &Map, pts: &[(f32, f32)], live: bool, mag: Color32, silver: Color32) {
    let col = if live { mag } else { alpha(silver, 150) };
    let mapped: Vec<Pos2> = pts.iter().map(|(x, y)| m.p(*x, *y)).collect();
    let mut out = Vec::new();
    for i in 0..mapped.len() - 1 {
        let a = mapped[i];
        let b = mapped[i + 1];
        for k in 0..=8 {
            let t = k as f32 / 8.0;
            let wob = (t * std::f32::consts::PI).sin() * 3.0 * m.s * if i % 2 == 0 { 1.0 } else { -1.0 };
            out.push(Pos2::new(a.x + (b.x - a.x) * t + wob, a.y + (b.y - a.y) * t));
        }
    }
    p.add(egui::Shape::line(out, Stroke::new(if live { 2.2 } else { 1.2 }, col)));
}

pub fn staff_col(light: bool) -> Color32 {
    if light { Color32::from_rgb(150, 104, 52) } else { mix(COPPER, BRASS, 0.28) }
}

pub fn staff(p: &egui::Painter, a: Pos2, w: f32, n: usize, gap: f32, col: Color32, wd: f32, bars: bool) -> f32 {
    let half = (n as f32 - 1.0) / 2.0 * gap;
    for i in 0..n {
        let yy = a.y - half + i as f32 * gap;
        p.line_segment([Pos2::new(a.x, yy), Pos2::new(a.x + w, yy)], Stroke::new(wd, col));
    }
    if bars {
        p.line_segment([Pos2::new(a.x, a.y - half), Pos2::new(a.x, a.y + half)], Stroke::new(wd * 1.3, col));
        p.line_segment([Pos2::new(a.x + w, a.y - half), Pos2::new(a.x + w, a.y + half)], Stroke::new(wd * 1.3, col));
    }
    half
}

pub fn nhead(p: &egui::Painter, c: Pos2, r: f32, filled: bool, col: Color32) {
    if filled {
        el(p, c, r * 1.2, r * 0.78, Some(col), None);
    } else {
        el(p, c, r * 1.2, r * 0.78, None, Some((col, 1.05)));
    }
}

pub fn stemmed(p: &egui::Painter, c: Pos2, up: bool, filled: bool, col: Color32, h: f32, r: f32) -> Pos2 {
    nhead(p, c, r, filled, col);
    if up {
        let tip = Pos2::new(c.x + r * 1.05, c.y - h);
        p.line_segment([Pos2::new(c.x + r * 1.05, c.y), tip], Stroke::new(1.05, col));
        tip
    } else {
        let tip = Pos2::new(c.x - r * 1.05, c.y + h);
        p.line_segment([Pos2::new(c.x - r * 1.05, c.y), tip], Stroke::new(1.05, col));
        tip
    }
}

pub fn beam(p: &egui::Painter, tips: &[Pos2], col: Color32, wd: f32) {
    if tips.len() < 2 {
        return;
    }
    p.line_segment([tips[0], tips[tips.len() - 1]], Stroke::new(wd, col));
}

pub fn bracket(p: &egui::Painter, x0: f32, x1: f32, y: f32, h: f32, col: Color32) {
    let pts = [Pos2::new(x0, y + h), Pos2::new(x0, y), Pos2::new(x1, y), Pos2::new(x1, y + h)];
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.1, col)));
}

pub fn slur(p: &egui::Painter, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32, arch: f32) {
    let pts: Vec<Pos2> = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            Pos2::new(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t + arch * (t * std::f32::consts::PI).sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.15, col)));
}

pub fn mordent(p: &egui::Painter, c: Pos2, col: Color32, w: f32) {
    let pts = [
        Pos2::new(c.x - w, c.y),
        Pos2::new(c.x - w * 0.5, c.y - 4.0),
        Pos2::new(c.x, c.y + 3.0),
        Pos2::new(c.x + w * 0.5, c.y - 4.0),
        Pos2::new(c.x + w, c.y),
    ];
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.2, col)));
}

pub fn qrest(p: &egui::Painter, c: Pos2, col: Color32, s: f32) {
    let pts = [
        Pos2::new(c.x - 2.0 * s / 11.0, c.y - s * 0.45),
        Pos2::new(c.x + 3.0 * s / 11.0, c.y - s * 0.15),
        Pos2::new(c.x - 3.0 * s / 11.0, c.y + s * 0.1),
        Pos2::new(c.x + 2.0 * s / 11.0, c.y + s * 0.45),
    ];
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.5, col)));
}

pub fn fermata(p: &egui::Painter, c: Pos2, col: Color32, r: f32) {
    let pts: Vec<Pos2> = (0..=16)
        .map(|i| {
            let a = std::f32::consts::PI * (200.0 + 140.0 * i as f32 / 16.0) / 180.0;
            Pos2::new(c.x + r * a.cos(), c.y + r * 0.6 * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.2, col)));
    p.circle_filled(Pos2::new(c.x, c.y - r * 0.1), 2.0, col);
}

pub fn word_motif(p: &egui::Painter, c: Pos2, group: u8, s: f32) {
    let mag = MAGENTA;
    let silver = SILVER;
    match group {
        0 => {
            gyre(p, Pos2::new(c.x - 9.0 * s, c.y), 16.0 * s, "RU", true, mag, silver, false);
            gyre(p, Pos2::new(c.x + 9.0 * s, c.y), 16.0 * s, "EN", true, mag, silver, false);
        }
        1 => {
            gyre(p, c, 22.0 * s, "EN", false, mag, silver, false);
        }
        _ => {
            gyre(p, c, 18.0 * s, "EN", false, mag, silver, false);
            p.circle_stroke(c, 24.0 * s, Stroke::new(0.9, mix(Color32::from_rgb(96, 220, 168), silver, 0.3)));
        }
    }
}

pub fn brace(p: &egui::Painter, x: f32, y0: f32, y1: f32, w: f32, col: Color32) {
    let n = 40;
    let mid = (y0 + y1) * 0.5;
    let mut pts = Vec::new();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let y = y0 + (y1 - y0) * t;
        let d = (t - 0.5).abs() * 2.0;
        let bulge = (1.0 - d).powf(0.45) * 0.45 - d.powf(2.2) * 0.55;
        pts.push(Pos2::new(x - bulge * w, y));
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.0, col)));
    p.circle_filled(Pos2::new(x - w * 0.1, mid), 3.0, col);
}

pub fn coda(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c, r, Stroke::new(1.15, col));
    let d = r * 0.85;
    p.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], Stroke::new(1.15, col));
    p.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], Stroke::new(1.15, col));
    p.line_segment([Pos2::new(c.x, c.y - r * 1.5), Pos2::new(c.x, c.y + r * 1.5)], Stroke::new(1.0, col));
    p.line_segment([Pos2::new(c.x - r * 1.5, c.y), Pos2::new(c.x + r * 1.5, c.y)], Stroke::new(1.0, col));
}

pub fn ostinato(p: &egui::Painter, m: &Map, x: f32, y: f32, w: f32, gap: f32, seed: u64, light: bool) {
    let mut rng = Rng::new(seed);
    let n = 22;
    let mut ups: Vec<Pos2> = Vec::new();
    let mut dns: Vec<Pos2> = Vec::new();
    let dim = if light { 0.25 } else { 0.0 };
    for i in 0..n {
        let xx = x + 14.0 + i as f32 * (w - 28.0) / (n as f32 - 1.0) + rng.range(-1.2, 1.2);
        let k = (rng.next() * 5.0).floor() as i32 - 2;
        let yy = y + k as f32 * gap * 0.5;
        let up = k <= 0;
        let col = mix(mix(CORAL, AQUA, 0.25 + 0.15 * (k + 2) as f32 / 4.0), Color32::from_rgb(90, 60, 50), dim);
        let c = m.p(xx, yy);
        let tip = stemmed(p, c, up, true, col, 18.0 * m.s, 4.2 * m.s);
        if up { ups.push(tip) } else { dns.push(tip) }
        if i > 0 && i % 4 == 0 {
            if ups.len() >= 2 {
                beam(p, &ups[ups.len().saturating_sub(4)..], mix(CORAL, AQUA, 0.3), 2.4 * m.s);
            }
            if dns.len() >= 2 {
                beam(p, &dns[dns.len().saturating_sub(4)..], mix(CORAL, AQUA, 0.3), 2.4 * m.s);
            }
            ups.clear();
            dns.clear();
        }
    }
}


pub fn layout_voice(p: &egui::Painter, m: &Map, x: f32, y: f32, gap: f32, layout: &str, active: bool) {
    let s = m.s;
    let mut rng = Rng::new(122);
    let pick = |rng: &mut Rng, opts: &[f32]| opts[(rng.next() * opts.len() as f32) as usize % opts.len()];
    let col = match layout {
        "RU" => if active { CORAL } else { Color32::from_rgb(110, 48, 56) },
        "EN" => if active { AQUA } else { Color32::from_rgb(36, 84, 90) },
        _ => mix(CORAL, AQUA, 0.45),
    };
    let mut tips = Vec::new();
    for i in 0..6 {
        let xx = x + i as f32 * 16.0;
        if layout == "RU" {
            let yy = y + gap * pick(&mut rng, &[0.5, 1.0, 1.5]);
            tips.push(stemmed(p, m.p(xx, yy), false, active, col, 16.0 * s, 3.8 * s));
        } else if layout == "EN" {
            let yy = y - gap * pick(&mut rng, &[0.5, 1.0, 1.5]);
            tips.push(stemmed(p, m.p(xx, yy), true, active, col, 16.0 * s, 3.8 * s));
        } else {
            let yy1 = y + gap * pick(&mut rng, &[0.5, 1.0]);
            let yy2 = y - gap * pick(&mut rng, &[0.5, 1.0]);
            stemmed(p, m.p(xx, yy1), false, active, if active { CORAL } else { Color32::from_rgb(110, 48, 56) }, 14.0 * s, 3.4 * s);
            tips.push(stemmed(p, m.p(xx, yy2), true, active, if active { AQUA } else { Color32::from_rgb(36, 84, 90) }, 14.0 * s, 3.4 * s));
        }
    }
    if layout == "RU" && tips.len() >= 3 {
        beam(p, &tips[tips.len() - 3..], col, 2.6 * s);
    } else if layout == "EN" && tips.len() >= 3 {
        beam(p, &tips[..3], col, 2.6 * s);
    }
}

fn map_pts(m: &Map, pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.into_iter().map(|q| m.p(q.x, q.y)).collect()
}

fn kind_of(l: Option<Lang>) -> Kind {
    match l {
        Some(Lang::Ru) => Kind::Ru,
        Some(Lang::En) => Kind::En,
        None => Kind::Auto,
    }
}

fn lang_name(l: Option<Lang>) -> &'static str {
    match l {
        Some(Lang::Ru) => "RU",
        Some(Lang::En) => "EN",
        None => "Авто",
    }
}

impl crate::gui::App {
    pub(super) fn field_shell(&mut self, ctx: &egui::Context, focus: &crate::gui::Focus, pal: Palette) -> Option<Tab> {
        let mut go = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let full = ui.max_rect();
                background(ui, pal, full);
                let ink = Ink::new(pal);
                let m = Map::new(full, 960.0, 640.0);
                let subtab = self.tab == Tab::Vault && self.v5.vault_pane != super::VaultPane::Main;
                let custom = !subtab && self.tab != Tab::Donate;
                if custom && self.tab == Tab::Home {
                    if let Some(t) = self.field_home(ui, &m, focus, ink) {
                        go = Some(t);
                    }
                } else if custom && self.tab == Tab::Words {
                    self.field_words(ui, &m, ink);
                } else if custom && self.tab == Tab::Settings {
                    self.field_settings(ui, &m, ink);
                } else if custom && self.tab == Tab::Vault {
                    self.field_vault(ui, &m, ink);
                } else if custom && self.tab == Tab::Apps {
                    if let Some(t) = self.field_programs(ui, &m, ink) {
                        go = Some(t);
                    }
                } else {
                    let top = m.r(84.0);
                    let content = Rect::from_min_max(Pos2::new(full.left(), full.top() + top), full.max);
                    let plate = content.shrink2(Vec2::new(m.r(40.0), m.r(8.0))).with_max_y(full.bottom() - m.r(16.0));
                    let inner = plate.shrink(m.r(18.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
                    egui::ScrollArea::vertical().id_salt(format!("field-scroll-{:?}-{:?}", self.tab as u8, self.v5.vault_pane as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
                        ui.set_width(ui.available_width());
                        if self.tab == Tab::Vault {
                            self.vault_v5(ui, pal, focus);
                        } else if self.tab == Tab::Donate {
                            self.about_v5(ui, pal);
                        } else if self.tab == Tab::Words {
                            self.words_v5(ui, pal);
                        } else if self.tab == Tab::Settings {
                            self.settings_v5(ui, pal);
                        }
                    });
                }
                let sub = match self.tab {
                    Tab::Home => "ядро поля  ·  текущая память  ·  узлы давления как сжатые вихри",
                    Tab::Apps => "программы как вихри  ·  скрытые — в клетке Фарадея",
                    Tab::Words => "словарь  ·  узлы слов",
                    Tab::Settings => "настройки  ·  поле параметров",
                    Tab::Vault => "сейф как магнитная ловушка  ·  записи — сгустки",
                    Tab::Donate => "о программе",
                };
                head(ui, &m, 48.0, 40.0, Some(sub), ink);
                if let Some(t) = nav(ui, &m, self.tab, ink) {
                    go = Some(t);
                }
            });
        go
    }

    fn field_home(&mut self, ui: &mut egui::Ui, m: &Map, focus: &crate::gui::Focus, ink: Ink) -> Option<Tab> {
        let mut save = false;
        let mut go = None;
        let p = ui.painter().clone();
        let s = m.s;
        let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
        let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };

        let core = m.p(470.0, 345.0);
        for (rr, col, wd) in [(175.0, alpha(silver, 120), 1.0), (95.0, alpha(silver, 140), 1.0), (130.0, mag, 2.4)] {
            p.circle_stroke(core, m.r(rr), Stroke::new(wd, col));
        }
        pole(&p, core, m.r(13.0), mag, true, ink.light);
        p.line_segment([Pos2::new(core.x - m.r(6.0), core.y), Pos2::new(core.x + m.r(6.0), core.y)], Stroke::new(1.4, Color32::from_rgb(240, 236, 244)));
        p.line_segment([Pos2::new(core.x, core.y - m.r(6.0)), Pos2::new(core.x, core.y + m.r(6.0))], Stroke::new(1.4, Color32::from_rgb(240, 236, 244)));

        let paused = self.cfg.paused;
        let tresp = hit(ui, core, m.r(22.0), "typed-core");
        if tresp.clicked() {
            self.cfg.paused = !paused;
            save = true;
        }
        let status = if paused { "Typed на паузе  ·  ядро затихло" } else { "Typed включён  ·  ядро — плотный источник, пульс ровный" };
        label(ui, m.p(470.0, 118.0), Align2::CENTER_CENTER, status, m.r(13.0).max(11.0), if paused { ink.note } else { ink.pale }, ink);

        let app = focus.app.clone();
        let mut lang = focus.layout;
        if let Some(a) = app.as_deref() {
            if let Some(l) = self.cfg.layout_for(a) {
                lang = Some(l);
            }
        }
        let remembered = app.as_deref().and_then(|a| self.cfg.layout_for(a)).is_some();
        let name = app.as_deref().map(crate::icons::basename).unwrap_or("нет активной программы").to_owned();
        let lay = match lang {
            Some(Lang::Ru) => "RU",
            Some(Lang::En) => "EN",
            None => "AUTO",
        };
        let sat = m.p(740.0, 300.0);
        gyre(&p, sat, m.r(52.0), lay, true, mag, silver, ink.light);
        let l1 = if remembered { format!("{name} · раскладка запомнена") } else { format!("{name} · раскладка не запомнена") };
        let twist = match lang {
            Some(Lang::Ru) => "кручение влево = RU",
            Some(Lang::En) => "кручение вправо = EN",
            None => "два вихря = Авто",
        };
        annotation(ui, m.p(740.0, 362.0), Side::B, &format!("{l1}\n{twist}"), m.r(12.0).max(10.0), m.r(8.0), ink.pale, ink);
        for (i, (l, lab)) in [(Lang::Ru, "RU"), (Lang::En, "EN")].iter().enumerate() {
            let hc = m.p(706.0 + i as f32 * 68.0, 420.0);
            let on = lang == Some(*l);
            let rect = Rect::from_center_size(hc, Vec2::new(m.r(40.0), m.r(22.0)));
            let resp = ui.interact(rect, ui.id().with(("field-lang", i)), Sense::click());
            let col = if on { mag } else if resp.hovered() { ink.pale } else { ink.note };
            label(ui, hc, Align2::CENTER_CENTER, lab, m.r(14.0).max(11.0), col, ink);
            if on {
                el(ui.painter(), hc, m.r(19.0), m.r(11.0), None, Some((mag, 1.1)));
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                if let Some(a) = app.clone() {
                    self.cfg.set_layout(&a, *l);
                    save = true;
                    crate::controller::request_layout(&self.path, &a, *l);
                }
            }
        }

        let typo = m.p(310.0, 255.0);
        let fix = self.cfg.fix_typos;
        pole(&p, typo, m.r(11.0), if fix { mag } else { alpha(silver, 150) }, fix, ink.light);
        p.circle_stroke(typo, m.r(24.0), Stroke::new(0.9, if fix { mag } else { alpha(silver, 120) }));
        annotation(ui, Pos2::new(typo.x - m.r(28.0), typo.y), Side::L, if fix { "опечатки · сжатие = вкл" } else { "опечатки · сжатие снято" }, m.r(12.0).max(10.0), m.r(6.0), ink.pale, ink);
        if hit(ui, typo, m.r(24.0), "typo").clicked() {
            self.cfg.fix_typos = !fix;
            save = true;
        }

        let memc = m.p(520.0, 145.0);
        let mem = self.cfg.auto_learn;
        pole(&p, memc, m.r(10.0), if mem { mag } else { alpha(silver, 150) }, mem, ink.light);
        p.circle_stroke(memc, m.r(22.0), Stroke::new(0.9, if mem { mag } else { alpha(silver, 120) }));
        annotation(ui, Pos2::new(memc.x + m.r(26.0), memc.y - m.r(6.0)), Side::R, if mem { "память раскладки · сжатие = вкл" } else { "память раскладки · сжатие снято" }, m.r(12.0).max(10.0), m.r(6.0), ink.pale, ink);
        if hit(ui, memc, m.r(22.0), "mem").clicked() {
            self.cfg.auto_learn = !mem;
            save = true;
        }

        let rings = [(64.0, Boldness::Cautious), (88.0, Boldness::Typical), (112.0, Boldness::Bold)];
        for (i, (rr, b)) in rings.iter().enumerate() {
            let on = self.cfg.boldness == *b;
            if on {
                p.circle_stroke(core, m.r(*rr), Stroke::new(2.0, mag));
            }
            let hc = Pos2::new(core.x + m.r(*rr) * 0.7071, core.y + m.r(*rr) * 0.7071);
            let resp = hit(ui, hc, m.r(14.0), &format!("conf{i}"));
            if resp.clicked() {
                self.cfg.boldness = *b;
                save = true;
            }
        }
        let bname = match self.cfg.boldness {
            Boldness::Cautious => "осторожно",
            Boldness::Typical => "обычно",
            Boldness::Bold => "смело",
        };
        annotation(ui, m.p(560.0, 440.0), Side::R, &format!("уверенность · {bname}\nсреднее кольцо сжато"), m.r(11.5).max(9.5), m.r(8.0), ink.pale, ink);

        let ac = self.cfg.autocorrect;
        let r1 = m.p(380.0, 560.0);
        root_stream(&p, m, &[(470.0, 520.0), (440.0, 540.0), (380.0, 560.0)], ac, mag, silver);
        pole(&p, r1, m.r(7.0), if ac { mag } else { alpha(silver, 150) }, ac, ink.light);
        annotation(ui, Pos2::new(r1.x - m.r(12.0), r1.y + m.r(4.0)), Side::L, if ac { "с Windows · живой поток" } else { "с Windows · поток затух" }, m.r(11.5).max(9.5), m.r(6.0), ink.pale, ink);
        if hit(ui, r1, m.r(18.0), "root").clicked() {
            self.cfg.autocorrect = !ac;
            save = true;
        }

        let r2 = m.p(600.0, 560.0);
        root_stream(&p, m, &[(510.0, 515.0), (550.0, 540.0), (600.0, 560.0)], false, mag, silver);
        pole(&p, r2, m.r(6.0), alpha(silver, 150), false, ink.light);
        let state = self.vault.state_text();
        annotation(ui, Pos2::new(r2.x + m.r(12.0), r2.y + m.r(4.0)), Side::R, &format!("сейф · {state}"), m.r(11.5).max(9.5), m.r(6.0), ink.pale, ink);
        if hit(ui, r2, m.r(18.0), "vault-root").clicked() {
            go = Some(Tab::Vault);
        }
        let _ = s;

        if save {
            self.save();
        }
        go
    }
}

fn plate_box(p: &egui::Painter, r: Rect, ink: Ink, line: Color32, radius: f32) {
    p.rect(r, radius, ink.plate, Stroke::new(1.1, line));
}

fn text_field(ui: &mut egui::Ui, r: Rect, value: &mut String, hint: &str, ink: Ink, password: bool) -> egui::Response {
    let p = ui.painter().clone();
    p.line_segment([Pos2::new(r.left(), r.bottom()), Pos2::new(r.right(), r.bottom())], Stroke::new(1.0, alpha(PING, 170)));
    for i in 0..=8 {
        let x = r.left() + (r.width()) * i as f32 / 8.0;
        p.line_segment([Pos2::new(x, r.bottom() - 3.0), Pos2::new(x, r.bottom() + 3.0)], Stroke::new(0.6, ink.plate_line));
    }
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(Vec2::new(4.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    inner.add(
        egui::TextEdit::singleline(value)
            .password(password)
            .hint_text(egui::RichText::new(hint).color(alpha(ink.note, 170)))
            .frame(false)
            .text_color(ink.pale)
            .font(FontId::proportional(13.0))
            .desired_width(r.width() - 8.0),
    )
}

impl crate::gui::App {
    fn field_programs(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) -> Option<Tab> {
        let mut changed = false;
        let p = ui.painter().clone();
        let s = m.s;
        let exceptions = self.apps_pane == crate::gui::AppsPane::Exceptions;
        let mut entries: Vec<(String, Option<Lang>)> = if exceptions {
            self.cfg.exception_apps.iter().map(|k| (k.clone(), None)).collect()
        } else {
            self.cfg.apps.iter().map(|(k, l)| (k.clone(), Some(*l))).collect()
        };
        entries.sort_by(|a, b| crate::icons::basename(&a.0).to_lowercase().cmp(&crate::icons::basename(&b.0).to_lowercase()));
        let (hidden, shown): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(id, _)| crate::app_id::is_hidden_app(id));

        let panes = [(false, format!("вихри · {}", self.cfg.apps.len())), (true, format!("исключения · {}", self.cfg.exception_apps.len()))];
        let mut px = m.p(48.0, 98.0).x;
        for (i, (is_exc, lab)) in panes.iter().enumerate() {
            let g = ui.fonts(|f| f.layout_no_wrap(lab.clone(), FontId::proportional(m.r(12.0).max(10.5)), ink.pale));
            let r = Rect::from_min_size(Pos2::new(px, m.p(0.0, 98.0).y - m.r(10.0)), Vec2::new(g.size().x + 6.0, m.r(20.0)));
            let resp = ui.interact(r, ui.id().with(("field-pane", i)), Sense::click());
            let on = *is_exc == exceptions;
            let col = if on { PING } else if resp.hovered() { ink.pale } else { ink.note };
            label(ui, r.center(), Align2::CENTER_CENTER, lab, m.r(12.0).max(10.5), col, ink);
            if on {
                track(&p, &[Pos2::new(r.left() + 3.0, r.bottom()), Pos2::new(r.right() - 3.0, r.bottom())], PING, 1.2, false, s);
            }
            if resp.clicked() {
                self.apps_pane = if *is_exc { crate::gui::AppsPane::Exceptions } else { crate::gui::AppsPane::Programs };
            }
            px = r.right() + m.r(22.0);
        }

        let fr = Rect::from_min_max(m.p(330.0, 86.0), m.p(560.0, 110.0));
        let fresp = text_field(ui, fr, &mut self.app_draft, "новый вихрь: программа или путь", ink, false);
        let mut submit = fresp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        match self.app_suggest(ui, &fresp, PING, None) {
            crate::gui::SuggestPick::Submit(_) => submit = true,
            _ => {}
        }
        if !exceptions {
            let modes = [(crate::gui::AppMode::Ru, "RU"), (crate::gui::AppMode::En, "EN")];
            for (i, (mode, lab)) in modes.iter().enumerate() {
                let c = m.p(580.0 + i as f32 * 30.0, 98.0);
                let r = Rect::from_center_size(c, Vec2::new(m.r(26.0), m.r(20.0)));
                let resp = ui.interact(r, ui.id().with(("field-addmode", i)), Sense::click());
                let on = self.app_mode == *mode;
                label(ui, c, Align2::CENTER_CENTER, lab, m.r(12.0).max(10.5), if on { PING } else { ink.note }, ink);
                if resp.clicked() {
                    self.app_mode = *mode;
                }
            }
        }
        let ac = m.p(if exceptions { 580.0 } else { 660.0 }, 98.0);
        let ar = Rect::from_center_size(ac, Vec2::new(m.r(76.0), m.r(22.0)));
        let aresp = ui.interact(ar, ui.id().with("field-add"), Sense::click());
        bloom(&p, Pos2::new(ar.left() + m.r(6.0), ac.y), m.r(5.0), PING, false, ink.light);
        label(ui, Pos2::new(ar.left() + m.r(16.0), ac.y), Align2::LEFT_CENTER, "вписать", m.r(12.0).max(10.5), if aresp.hovered() { PING } else { ink.pale }, ink);
        if aresp.clicked() || submit {
            changed |= self.add_app_entry();
        }

        let list_x = 150.0;
        let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
        let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
        let top = 140.0;
        let bottom = 575.0;
        let n = shown.len();
        let step = if n > 1 { ((bottom - top) / (n as f32 - 1.0)).min(86.0) } else { 86.0 };
        let gx = m.p(list_x, 0.0).x;
        let clip = Rect::from_min_max(Pos2::new(m.origin.x, m.p(0.0, 124.0).y), Pos2::new(m.p(560.0, 0.0).x, m.p(0.0, 612.0).y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clip).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut drop = None;
        let mut set = None;
        egui::ScrollArea::vertical().id_salt("field-prog-list").auto_shrink([false, false]).show(&mut child, |ui| {
            let h = (top - 124.0 + step * (n.max(1) as f32 - 1.0) + (612.0 - bottom) + 40.0) * m.sy;
            let (area, _) = ui.allocate_exact_size(Vec2::new(clip.width(), h), Sense::hover());
            let p = ui.painter().clone();
            let mm = Map { origin: Pos2::new(m.origin.x, area.top()), sx: m.sx, sy: m.sy, s: m.s };
            if n == 0 {
                label(ui, mm.p(list_x + 40.0, 150.0), Align2::LEFT_CENTER, "пока нет вихрей", m.r(12.0), ink.note, ink);
            }
            for i in 0..n {
                let y = top - 124.0 + step * i as f32;
                let c = mm.p(list_x, y + 124.0 - 124.0 + 0.0);
                let c = Pos2::new(gx, c.y);
                let (id, lang) = &shown[i];
                let lay = if exceptions { "AUTO" } else { lang_name(*lang) };
                let lk = if lay == "Авто" { "AUTO" } else { lay };
                gyre(&p, c, m.r(30.0), lk, i == 0 && !exceptions, mag, silver, ink.light);
                pole(&p, c, m.r(4.5), if i == 0 && !exceptions { mag } else { silver }, i == 0 && !exceptions, ink.light);
                let tag = if exceptions {
                    format!("{}  ·  исключение", crate::icons::basename(id))
                } else {
                    format!("{}{}", if i == 0 { "сейчас · " } else { "" }, crate::icons::basename(id))
                };
                let tr = annotation(ui, Pos2::new(c.x + m.r(40.0), c.y), Side::R, &tag, m.r(12.5).max(10.5), m.r(8.0), ink.pale, ink);
                let resp = hit(ui, c, m.r(27.0), &format!("prog{i}"));
                hover_ring(ui, c, m.r(18.0), &resp);
                if resp.clicked() && !exceptions {
                    if let Some(l) = lang {
                        let nl = if *l == Lang::Ru { Lang::En } else { Lang::Ru };
                        set = Some((id.clone(), nl));
                    }
                }
                let _ = tr;
                let mut rx = tr.right() + m.r(6.0);
                if !exceptions {
                    for (j, (l, lab)) in [(Lang::Ru, "RU"), (Lang::En, "EN")].iter().enumerate() {
                        let lc = Pos2::new(rx + m.r(12.0) + j as f32 * m.r(26.0), c.y);
                        let lr = Rect::from_center_size(lc, Vec2::new(m.r(24.0), m.r(18.0)));
                        let lresp = ui.interact(lr, ui.id().with(("field-proglang", i, j)), Sense::click());
                        let on = *lang == Some(*l);
                        label(ui, lc, Align2::CENTER_CENTER, lab, m.r(11.0).max(9.5), if on { PING } else if lresp.hovered() { ink.pale } else { ink.note }, ink);
                        if lresp.clicked() && !on {
                            set = Some((id.clone(), *l));
                        }
                    }
                    rx += m.r(70.0);
                }
                let dc = Pos2::new(rx + m.r(30.0), c.y);
                let dr = Rect::from_center_size(dc, Vec2::new(m.r(60.0), m.r(18.0)));
                let dresp = ui.interact(dr, ui.id().with(("field-progdrop", i)), Sense::click());
                let dlab = if exceptions { "вернуть" } else { "вынести" };
                label(ui, dc, Align2::CENTER_CENTER, dlab, m.r(11.0).max(9.5), if dresp.hovered() { PING } else { ink.note }, ink);
                if dresp.clicked() {
                    drop = Some(id.clone());
                }
            }
        });
        if let Some(id) = drop {
            if exceptions {
                self.remember_deleted_exception(&id);
            } else {
                self.remember_deleted_program(&id);
            }
            self.remove_app_entry(&id);
            changed = true;
        }
        if let Some((id, lang)) = set {
            self.cfg.set_layout(&id, lang);
            changed = true;
            crate::controller::request_layout(&self.path, &id, lang);
        }

        let exc: Vec<String> = self.cfg.exception_apps.iter().cloned().collect();
        let ec = m.p(700.0, 215.0);
        for k in 0..3 {
            p.circle_stroke(ec, m.r(46.0 + k as f32 * 12.0), Stroke::new(0.8, alpha(silver, 120 - k as u8 * 25)));
        }
        pole(&p, ec, m.r(7.0), silver, false, ink.light);
        label(ui, Pos2::new(ec.x, ec.y - m.r(96.0)), Align2::CENTER_CENTER, &format!("исключения · {}", exc.len()), m.r(12.0).max(10.0), ink.pale, ink);
        for (i, id) in exc.iter().take(3).enumerate() {
            let yy = ec.y - m.r(20.0) + i as f32 * m.r(22.0);
            let xx = ec.x + m.r(86.0);
            label(ui, Pos2::new(xx, yy), Align2::LEFT_CENTER, crate::icons::basename(id), m.r(11.0).max(9.0), ink.pale, ink);
        }
        if exc.is_empty() {
            label(ui, Pos2::new(ec.x + m.r(86.0), ec.y), Align2::LEFT_CENTER, "пусто", m.r(10.5).max(9.0), ink.note, ink);
        }
        let lkr = ui.interact(Rect::from_center_size(ec, Vec2::splat(m.r(150.0))), ui.id().with("field-locker"), Sense::click());
        if lkr.clicked() {
            self.apps_pane = crate::gui::AppsPane::Exceptions;
        }

        let hc = m.p(730.0, 455.0);
        let open_id = ui.id().with("field-hidden-open");
        let mut open: bool = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(true);
        let cage = if ink.light { Color32::from_rgb(120, 90, 130) } else { Color32::from_rgb(170, 120, 160) };
        for k in 0..28 {
            let a0 = k as f32 / 28.0 * std::f32::consts::TAU;
            let a1 = a0 + 0.14;
            let rr = m.r(104.0);
            let pts: Vec<Pos2> = (0..=4).map(|j| {
                let a = a0 + (a1 - a0) * j as f32 / 4.0;
                Pos2::new(hc.x + rr * a.cos(), hc.y + rr * a.sin())
            }).collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.1, cage)));
        }
        gyre(&p, hc, m.r(70.0), "AUTO", false, mag, silver, ink.light);
        label(ui, Pos2::new(hc.x, hc.y + m.r(128.0)), Align2::CENTER_CENTER, &format!("системные и автоматические · {} скрыты", hidden.len()), m.r(11.5).max(9.5), ink.pale, ink);
        let tog = Rect::from_center_size(Pos2::new(hc.x, hc.y + m.r(148.0)), Vec2::new(m.r(150.0), m.r(20.0)));
        let tresp = ui.interact(tog, ui.id().with("field-hidden-toggle"), Sense::click());
        label(ui, tog.center(), Align2::CENTER_CENTER, if open { "закрыть клетку" } else { "открыть клетку" }, m.r(10.5).max(9.0), if tresp.hovered() { mag } else { ink.note }, ink);
        if tresp.clicked() {
            open = !open;
            ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
        }
        if open {
            let rows = hidden.len().min(4);
            for i in 0..rows {
                let (id, lang) = &hidden[i];
                let yy = hc.y + (i as f32 - (rows as f32 - 1.0) / 2.0) * m.r(24.0);
                let px = hc.x + m.r(112.0);
                let _ = id;
                pole(&p, Pos2::new(px, yy), m.r(4.0), silver, false, ink.light);
                let t = format!("{} · {}", crate::icons::basename(id), lang_name(*lang));
                label(ui, Pos2::new(px + m.r(10.0), yy), Align2::LEFT_CENTER, &t, m.r(10.0).max(8.5), ink.pale, ink);
                let resp = hit(ui, Pos2::new(px, yy), m.r(12.0), &format!("hid{i}"));
                if resp.clicked() {
                    if let Some(l) = lang {
                        let nl = if *l == Lang::Ru { Lang::En } else { Lang::Ru };
                        self.cfg.set_layout(id, nl);
                        changed = true;
                        crate::controller::request_layout(&self.path, id, nl);
                    }
                }
            }
        }
        if changed {
            self.save();
        }
        None
    }
}

fn link_label(ui: &mut egui::Ui, c: Pos2, text: &str, sz: f32, on: bool, ink: Ink, id: impl std::hash::Hash) -> bool {
    let g = ui.fonts(|f| f.layout_no_wrap(text.to_owned(), FontId::proportional(sz), ink.pale));
    let r = Rect::from_center_size(c, g.size() + Vec2::new(10.0, 8.0));
    let resp = ui.interact(r, ui.id().with(("field-link", id)), Sense::click());
    let col = if on { PING } else if resp.hovered() { ink.pale } else { ink.note };
    label(ui, c, Align2::CENTER_CENTER, text, sz, col, ink);
    if on {
        let yy = r.bottom() - 1.0;
        ui.painter().line_segment([Pos2::new(r.left() + 4.0, yy), Pos2::new(r.right() - 4.0, yy)], Stroke::new(1.1, PING));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn node(ui: &mut egui::Ui, c: Pos2, r: f32, on: bool, ink: Ink, id: impl std::hash::Hash) -> bool {
    let p = ui.painter().clone();
    let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
    let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
    for k in 0..3 {
        p.circle_stroke(c, r * (1.1 + k as f32 * 0.55), Stroke::new(0.7, alpha(if on { mag } else { silver }, 150 - k as u8 * 35)));
    }
    pole(&p, c, r * 0.55, if on { mag } else { silver }, on, ink.light);
    let resp = hit(ui, c, (r * 1.6).max(14.0), &format!("{:?}", ui.id().with(id)));
    hover_ring(ui, c, r, &resp);
    resp.clicked()
}

impl crate::gui::App {
    fn field_words(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        let p = ui.painter().clone();
        let s = m.s;
        let group_id = ui.id().with("field-word-group");
        let mut group: u8 = ui.ctx().data(|d| d.get_temp(group_id)).unwrap_or(0);
        let groups = ["свои", "пропуск", "без опечаток"];
        let hints = [
            "добавляются в словарь и могут исправляться",
            "эти слова Typed не исправляет",
            "раскладку правит, опечатки не трогает",
        ];
        let mut gx = m.p(48.0, 100.0).x;
        for (i, g) in groups.iter().enumerate() {
            let c = Pos2::new(gx, m.p(0.0, 100.0).y);
            let w = ui.fonts(|f| f.layout_no_wrap(g.to_string(), FontId::proportional(m.r(12.5).max(10.5)), ink.pale)).size().x;
            if link_label(ui, Pos2::new(c.x + w / 2.0, c.y), g, m.r(12.5).max(10.5), group == i as u8, ink, ("wg", i)) {
                group = i as u8;
                ui.ctx().data_mut(|d| d.insert_temp(group_id, group));
            }
            gx += w + m.r(26.0);
        }
        let fr = Rect::from_min_max(m.p(380.0, 88.0), m.p(640.0, 112.0));
        let fresp = text_field(ui, fr, &mut self.word_draft, "новое слово · добавить узел", ink, false);
        let submit = fresp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ac = Pos2::new(fr.right() + m.r(40.0), fr.center().y);
        if link_label(ui, ac, "вписать", m.r(12.5).max(10.5), false, ink, "wadd") || submit {
            let w = self.word_draft.trim().to_string();
            if !w.is_empty() {
                match group {
                    0 => {
                        let _ = self.add_custom_word();
                    }
                    1 => {
                        self.cfg.add_never_correct(&w);
                        self.word_draft.clear();
                    }
                    _ => {
                        self.cfg.add_never_typo(&w);
                        self.word_draft.clear();
                    }
                }
                self.save();
            }
        }
        let list: Vec<String> = match group {
            0 => self.cfg.custom_words.clone(),
            1 => self.cfg.never_correct.clone(),
            _ => self.cfg.never_typo_fix.clone(),
        };
        label(ui, m.p(48.0, 128.0), Align2::LEFT_CENTER, &format!("{} · {} отметок", hints[group as usize], list.len()), m.r(11.0).max(9.5), ink.note, ink);
        let clip = Rect::from_min_max(m.p(30.0, 142.0), m.p(940.0, 625.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clip).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut drop = None;
        egui::ScrollArea::vertical().id_salt("field-words").auto_shrink([false, false]).show(&mut child, |ui| {
            let per_col = 6usize;
            let cols = 3usize;
            let rows_total = (list.len() + cols - 1) / cols;
            let step = 70.0f32;
            let h = (rows_total.max(1) as f32 * step + 40.0) * m.sy;
            ui.allocate_exact_size(Vec2::new(clip.width(), h), Sense::hover());
            let p2 = ui.painter().clone();
            let mm = Map { origin: Pos2::new(m.origin.x, clip.top()), sx: m.sx, sy: m.sy, s: m.s };
            if list.is_empty() {
                word_motif(&p2, mm.p(200.0, 60.0), group, s);
                annotation(ui, mm.p(250.0, 60.0), Side::R, "пока пусто · добавьте узел выше", m.r(12.0).max(10.0), m.r(10.0), ink.note, ink);
                return;
            }
            let col_x = [190.0f32, 490.0, 790.0];
            for (i, w) in list.iter().enumerate() {
                let cx = col_x[i % cols];
                let cy = 50.0 + step * (i / cols) as f32;
                let c = mm.p(cx, cy);
                word_motif(&p2, c, group, s);
                let tr = annotation(ui, Pos2::new(c.x, c.y - m.r(10.0)), Side::T, w, m.r(13.0).max(11.0), 0.0, ink.pale, ink);
                let _ = tr;
                let dc = Pos2::new(c.x + m.r(64.0), c.y + m.r(24.0));
                if dc.x < clip.right() - m.r(10.0) && link_label(ui, dc, "вынести", m.r(10.5).max(9.0), false, ink, ("wdrop", i)) {
                    drop = Some(w.clone());
                }
            }
        });
        if let Some(w) = drop {
            let slot = match group {
                0 => &mut self.cfg.custom_words,
                1 => &mut self.cfg.never_correct,
                _ => &mut self.cfg.never_typo_fix,
            };
            slot.retain(|x| x != &w);
            self.save();
        }
        let _ = p;
    }
}

fn echogram_box(p: &egui::Painter, r: Rect, ink: Ink, s: f32) {
    let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
    let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
    let c = r.center();
    for k in 0..9 {
        p.circle_stroke(c, (14.0 + k as f32 * 12.0) * s, Stroke::new(0.7, alpha(silver, 130 - k as u8 * 10)));
    }
    gyre(p, c, 40.0 * s, "RU", true, mag, silver, ink.light);
    pole(p, c, 6.0 * s, mag, true, ink.light);
    for (i, (dx, dy, lay)) in [(0.62f32, -0.55f32, "EN"), (-0.6, 0.5, "AUTO"), (0.55, 0.62, "RU")].iter().enumerate() {
        let q = Pos2::new(c.x + dx * r.width() * 0.42, c.y + dy * r.height() * 0.4);
        gyre(p, q, 16.0 * s, lay, i == 0, mag, silver, ink.light);
    }
}

impl crate::gui::App {
    fn field_settings(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        use crate::gui::HotkeySlot;
        let p = ui.painter().clone();
        let s = m.s;
        let mut save = false;
        let sz = m.r(13.0).max(11.0);
        let small = m.r(11.0).max(9.5);

        let vpts = map_pts(m, path_wob(70.0, 120.0, 70.0, 600.0, 81, 10.0, 30));
        track(&p, &vpts, mix(PING, Color32::from_rgb(78, 122, 116), 0.35), 1.2, true, s);

        let rows = [(150.0, "исправлять раскладку", 0u8), (215.0, "исправлять опечатки", 1u8), (280.0, "светлая тема", 2u8)];
        for (y, lab, which) in rows {
            let c = m.p(70.0, y);
            let on = match which {
                0 => self.cfg.autocorrect,
                1 => self.cfg.fix_typos,
                _ => self.cfg.light_theme,
            };
            if node(ui, c, m.r(13.0), on, ink, ("set-node", which)) {
                match which {
                    0 => self.cfg.autocorrect = !on,
                    1 => self.cfg.fix_typos = !on,
                    _ => self.cfg.light_theme = !on,
                }
                save = true;
            }
            let state = if on { "поле включено" } else { "поле погашено" };
            annotation(ui, Pos2::new(c.x + m.r(26.0), c.y), Side::R, &format!("{lab} · {state}"), sz, m.r(10.0), ink.pale, ink);
        }

        let conf_y = 370.0;
        let blooms = [(120.0, 10.0, "осторожно", Boldness::Cautious), (190.0, 16.0, "обычно", Boldness::Typical), (280.0, 22.0, "смело", Boldness::Bold)];
        label(ui, m.p(70.0, 330.0), Align2::LEFT_CENTER, "уверенность исправления", sz, ink.pale, ink);
        for (i, (x, r, lab, b)) in blooms.iter().enumerate() {
            let c = m.p(*x, conf_y);
            let on = self.cfg.boldness == *b;
            let col = if on { PING } else { mix(Color32::from_rgb(176, 190, 152), PING, 0.4) };
            let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
            let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
            let dcol = if on { mag } else { alpha(silver, 170) };
            for k in 0..=i {
                p.circle_stroke(c, m.r(8.0 + k as f32 * 6.0), Stroke::new(if on { 1.5 } else { 0.8 }, dcol));
            }
            pole(&p, c, m.r(4.0), dcol, on, ink.light);
            label(ui, Pos2::new(c.x, c.y + m.r(27.0)), Align2::CENTER_CENTER, lab, small, if on { ink.pale } else { ink.note }, ink);
            let resp = hit(ui, c, m.r(*r).max(14.0) * 1.3, &format!("sconf{i}"));
            if resp.clicked() {
                self.cfg.boldness = *b;
                save = true;
            }
        }
        label(ui, m.p(70.0, 425.0), Align2::LEFT_CENTER, self.cfg.boldness.hint(), small, ink.note, ink);

        let undo_c = m.p(130.0, 480.0);
        let undo = self.cfg.undo_on_backspace;
        if node(ui, undo_c, m.r(11.0), undo, ink, "undo-bs") {
            self.cfg.undo_on_backspace = !undo;
            save = true;
        }
        annotation(ui, Pos2::new(undo_c.x + m.r(24.0), undo_c.y), Side::R, "Backspace сразу после исправления\nотменяет его", small, m.r(10.0), ink.pale, ink);

        if link_label(ui, m.p(150.0, 570.0), "показать мастер первого запуска", small, false, ink, "wiz") {
            self.welcome_dont_show = self.cfg.hide_welcome;
            self.welcome_open = true;
            self.v5.wizard_step = 0;
        }

        let kx = 520.0;
        let kpts = map_pts(m, path_wob(kx, 120.0, kx, 420.0, 91, 8.0, 24));
        track(&p, &kpts, mix(PING, Color32::from_rgb(78, 122, 116), 0.35), 1.1, true, s);
        label(ui, m.p(kx + 30.0, 118.0), Align2::LEFT_CENTER, "клавиши · линии поля", sz, ink.pale, ink);
        let slots = [
            (165.0, "конвертация (последнее слово)", HotkeySlot::Convert),
            (230.0, "отмена исправления", HotkeySlot::Undo),
            (295.0, "сейф у курсора", HotkeySlot::Summon),
            (360.0, "пауза исправления", HotkeySlot::Pause),
        ];
        for (i, (y, lab, slot)) in slots.iter().enumerate() {
            let c = m.p(kx, *y);
            let capturing = self.capturing_hotkey == Some(*slot);
            contact(&p, c, m.r(11.0), Kind::Auto, capturing, ink.light);
            let text = match slot {
                HotkeySlot::Convert => self.cfg.hotkey.to_string(),
                HotkeySlot::Summon => super::summon_label().to_string(),
                HotkeySlot::Undo => self.cfg.undo_key.to_string(),
                HotkeySlot::Pause => self.cfg.pause_hotkey.map(|h| h.to_string()).unwrap_or_else(|| "не задана".into()),
            };
            let shown = if capturing { "нажмите сочетание…".to_string() } else { text };
            let tr = annotation(ui, Pos2::new(c.x + m.r(22.0), c.y), Side::R, &format!("{lab}\n{shown}"), small, m.r(10.0), if capturing { PING } else { ink.pale }, ink);
            let resp = ui.interact(tr.expand(4.0).union(Rect::from_center_size(c, Vec2::splat(m.r(30.0)))), ui.id().with(("field-hk", i)), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.capturing_hotkey = if capturing { None } else { Some(*slot) };
            }
            if capturing {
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
                    save = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    if *slot == HotkeySlot::Pause {
                        self.cfg.pause_hotkey = None;
                        save = true;
                    }
                    self.capturing_hotkey = None;
                }
            }
        }

        let eb = Rect::from_min_max(m.p(760.0, 140.0), m.p(930.0, 400.0));
        echogram_box(&p, eb, ink, s);
        label(ui, Pos2::new(eb.center().x, eb.top() - m.r(12.0)), Align2::CENTER_CENTER, "поле сеанса", small, ink.note, ink);
        let n_corr = self.v5.corrections.iter().filter(|c| !c.undone).count();
        let stats = [
            (n_corr, "исправлений за сеанс"),
            (self.cfg.apps.len(), "программ с раскладкой"),
            (self.cfg.exception_apps.len(), "исключений"),
        ];
        for (i, (n, l)) in stats.iter().enumerate() {
            let y = 445.0 + i as f32 * 40.0;
            let c = m.p(775.0, y);
            contact(&p, c, m.r(9.0), if i == 2 { Kind::Auto } else { Kind::En }, false, ink.light);
            label(ui, Pos2::new(c.x + m.r(18.0), c.y), Align2::LEFT_CENTER, &format!("{n}  {l}"), small, ink.pale, ink);
        }
        label(ui, m.p(760.0, 580.0), Align2::LEFT_CENTER, &format!("Typed {}", env!("CARGO_PKG_VERSION")), small, ink.note, ink);

        #[cfg(windows)]
        {
            let r = Rect::from_min_max(m.p(500.0, 440.0), m.p(740.0, 520.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
            self.admin_section(&mut child, None);
        }

        if save {
            self.save();
        }
    }
}

fn polygon(p: &egui::Painter, pts: &[Pos2], fill: Color32, stroke: Stroke) {
    p.add(egui::Shape::Path(egui::epaint::PathShape { points: pts.to_vec(), closed: true, fill, stroke: stroke.into() }));
}

fn trench(p: &egui::Painter, m: &Map, x: f32, y: f32, w: f32, h: f32, ink: Ink) {
    let mut rng = Rng::new((x + 9.0) as u64);
    let mut pts = Vec::new();
    for i in 0..18 {
        let t = i as f32 / 17.0;
        let px = x - w / 2.0 + t * w + rng.range(-6.0, 6.0);
        let mut py = y - h / 2.0 + (0.08 + 0.2 * (t * 3.1).sin()) * h;
        if i == 0 || i == 17 {
            py = y - h / 2.0 + 8.0;
        }
        pts.push(Pos2::new(px, py));
    }
    for i in 0..18 {
        let t = 1.0 - i as f32 / 17.0;
        let px = x - w / 2.0 + t * w + rng.range(-6.0, 6.0);
        let mut py = y + h / 2.0 - (0.08 + 0.18 * (t * 2.4).sin()) * h;
        if i == 0 || i == 17 {
            py = y + h / 2.0 - 6.0;
        }
        pts.push(Pos2::new(px, py));
    }
    let outer: Vec<Pos2> = pts.iter().map(|q| m.p(q.x, q.y)).collect();
    let inner: Vec<Pos2> = pts.iter().map(|q| m.p((q.x - x) * 0.78 + x, (q.y - y) * 0.72 + y)).collect();
    let (fill_o, fill_i) = if ink.light {
        (Color32::from_rgba_unmultiplied(120, 128, 150, 150), Color32::from_rgba_unmultiplied(70, 78, 104, 170))
    } else {
        (Color32::from_rgb(26, 22, 44), Color32::from_rgb(13, 12, 22))
    };
    polygon(p, &outer, fill_o, Stroke::new(1.0, Color32::from_rgba_unmultiplied(80, 96, 140, 170)));
    polygon(p, &inner, fill_i, Stroke::new(0.8, Color32::from_rgba_unmultiplied(70, 80, 120, 120)));
    for k in 0..5 {
        let yy = y - h * 0.18 + k as f32 * 10.0;
        p.line_segment([m.p(x - w * 0.28, yy), m.p(x + w * 0.22, yy + (k as f32).sin() * 2.0)], Stroke::new(0.6, Color32::from_rgba_unmultiplied(90, 110, 160, 150)));
    }
}

fn transponder(p: &egui::Painter, c: Pos2, s: f32, seed: u64) {
    let mut rng = Rng::new(seed);
    for k in 1..4 {
        let rr = (10 + k * 9) as f32 * s;
        el(p, c, rr, rr * 0.7, None, Some((alpha(mix(PING, Color32::from_rgb(176, 190, 152), 0.2 + k as f32 * 0.1), 200), 0.8)));
    }
    el(p, c, 5.0 * s, 4.0 * s, Some(PING), None);
    for i in 0..5 {
        let a = rng.range(-0.9, 0.9) + i as f32;
        let l = rng.range(8.0, 16.0) * s;
        p.line_segment([c, Pos2::new(c.x + l * a.cos(), c.y + l * a.sin() * 0.7)], Stroke::new(0.6, mix(PING, ECHO, 0.4)));
    }
}

#[derive(Clone)]
enum VEntry {
    Login(usize),
    Card(usize),
}

impl crate::gui::App {
    fn field_vault(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        use crate::vault_ui::Edit;
        if !matches!(self.vault.edit, Edit::None) {
            let plate = Rect::from_min_max(m.p(120.0, 90.0), m.p(840.0, 625.0));
            plate_box(ui.painter(), plate, ink, ink.plate_line, m.r(8.0));
            let inner = plate.shrink(m.r(20.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
            egui::ScrollArea::vertical().id_salt("field-vedit").auto_shrink([false, false]).show(&mut child, |ui| {
                self.vault_v5(ui, super::theme::Palette::new(ink.light), &crate::gui::Focus { app: None, layout: None, title: None, domain: None });
            });
            return;
        }
        self.vault.adopt_session();
        if !self.vault.is_unlocked() {
            self.field_pin(ui, m, ink);
            return;
        }
        self.field_vault_open(ui, m, ink);
    }

    fn field_pin(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        let p = ui.painter().clone();
        let s = m.s;
        let exists = self.vault.path.exists();
        let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
        let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
        if !exists {
            label(ui, m.p(480.0, 160.0), Align2::CENTER_CENTER, "сейф ещё не создан · задайте мастер-пароль", m.r(14.0).max(12.0), ink.pale, ink);
            label(ui, m.p(480.0, 184.0), Align2::CENTER_CENTER, "мастер-пароль нельзя восстановить · сначала запишите ключ восстановления", m.r(11.0).max(9.5), ink.note, ink);
            let f1 = Rect::from_min_max(m.p(280.0, 230.0), m.p(680.0, 256.0));
            text_field(ui, f1, &mut self.vault.pw1, "новый пароль (8+)", ink, true);
            let f2 = Rect::from_min_max(m.p(280.0, 290.0), m.p(680.0, 316.0));
            text_field(ui, f2, &mut self.vault.pw2, "повтор", ink, true);
            bloom(&p, m.p(660.0, 420.0), m.r(12.0), PING, true, ink.light);
            if link_label(ui, m.p(710.0, 420.0), "создать · новое поле", m.r(13.0).max(11.0), false, ink, "vcreate")
                || ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                self.submit_vault_lock_form();
            }
            if !self.vault.msg.is_empty() {
                label(ui, m.p(480.0, 360.0), Align2::CENTER_CENTER, &self.vault.msg.clone(), m.r(12.0), Color32::from_rgb(230, 120, 90), ink);
            }
            return;
        }
        let use_pin = self.vault.pin_ready() && !self.v5.master_unlock;
        label(ui, m.p(480.0, 104.0), Align2::CENTER_CENTER, "сейф заперт · PIN как четыре эха на одном пеленге", m.r(11.0).max(9.5), mix(ink.note, silver, 0.2), ink);
        let hub = m.p(400.0, 330.0);
        for k in 0..7 {
            p.circle_stroke(hub, m.r(22.0 + k as f32 * 24.0), Stroke::new(0.7, alpha(silver, 110 - k as u8 * 10)));
        }
        gyre(&p, hub, m.r(40.0), "RU", true, mag, silver, ink.light);
        pole(&p, hub, m.r(6.0), silver, false, ink.light);
        let dir = Vec2::new(0.7071, -0.7071);
        p.line_segment([hub, hub + dir * m.r(250.0)], Stroke::new(0.8, alpha(silver, 150)));
        let len = if use_pin { self.vault.pin_draft.chars().count() } else { self.vault.pw1.chars().count() };
        let cols = [RU, EN, PING, mix(RU, EN, 0.5)];
        let kinds = [Kind::Ru, Kind::En, Kind::Auto, Kind::Auto];
        for i in 0..4 {
            let d = 70.0 + i as f32 * 58.0;
            let c = hub + dir * m.r(d);
            let on = i < len || (!use_pin && len > 4 && i == 3);
            let er = m.r(if on { 9.0 } else { 7.0 });
            let ecol = if on { mag } else { alpha(silver, 190) };
            p.circle_filled(c, er * 1.8, alpha(ecol, 36));
            p.circle_stroke(c, er, Stroke::new(1.3, ecol));
            p.circle_filled(c, er * 0.38, ecol);
            if on {
                p.circle_stroke(c, m.r(16.0), Stroke::new(0.9, alpha(mag, 170)));
            }
            label(ui, c + Vec2::new(m.r(20.0), m.r(14.0)), Align2::LEFT_CENTER, &format!("эхо {}", i + 1), m.r(11.0).max(9.5), ink.note, ink);
        }
        let _ = (cols, kinds);
        let fr = Rect::from_min_max(m.p(330.0, 470.0), m.p(630.0, 496.0));
        let hint = if use_pin { "PIN · последовательность эхо" } else { "мастер-пароль" };
        let fresp = if use_pin {
            text_field(ui, fr, &mut self.vault.pin_draft, hint, ink, true)
        } else {
            text_field(ui, fr, &mut self.vault.pw1, hint, ink, true)
        };
        if self.v5.search_focus {
            fresp.request_focus();
            self.v5.search_focus = false;
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mouth = m.p(760.0, 400.0);
        pole(&p, mouth, m.r(9.0), mag, false, ink.light);
        let open = link_label(ui, m.p(760.0, 430.0), "открыть · ответный пинг", m.r(12.5).max(10.5), false, ink, "vopen");
        if open || enter {
            if use_pin {
                let pin = self.vault.pin_draft.clone();
                let _ = self.vault.unlock_pin(&pin);
                self.vault.pin_draft.clear();
            } else {
                self.submit_vault_lock_form();
            }
        }
        let wd = m.p(400.0, 575.0);
        pole(&p, wd, m.r(6.0), silver, false, ink.light);
        if link_label(ui, m.p(470.0, 575.0), "отмена · отвести присутствие", m.r(12.5).max(10.5), false, ink, "vcancel") {
            self.vault.pin_draft.clear();
            self.vault.pw1.clear();
        }
        let rec = m.p(230.0, 150.0);
        pole(&p, rec, m.r(6.0), silver, false, ink.light);
        if link_label(ui, m.p(300.0, 150.0), "ключ восстановления", m.r(11.0).max(9.5), false, ink, "vrec") {
            self.v5.vault_pane = super::VaultPane::RecoverUnlock;
        }
        if self.vault.pin_ready() {
            let (txt, to_master) = if use_pin { ("мастер-пароль", true) } else { ("PIN", false) };
            if link_label(ui, m.p(480.0, 405.0), txt, m.r(11.5).max(9.5), false, ink, "vswitch") {
                self.v5.master_unlock = to_master;
                self.v5.search_focus = true;
            }
        }
        if !self.vault.msg.is_empty() {
            label(ui, m.p(480.0, 510.0), Align2::CENTER_CENTER, &self.vault.msg.clone(), m.r(12.0), Color32::from_rgb(230, 120, 90), ink);
        }
        label(ui, m.p(480.0, 575.0), Align2::CENTER_CENTER, "последовательность эхо = ключ  ·  нет ряда клеток, нет кнопок", m.r(11.0).max(9.5), mix(ink.note, PING, 0.2), ink);
    }

    fn field_vault_open(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        use crate::vault_ui::Edit;
        let p = ui.painter().clone();
        let s = m.s;
        let mut entries: Vec<(VEntry, String, String)> = Vec::new();
        if let Some(v) = self.vault.unlocked_vault() {
            for (i, l) in v.data.logins.iter().enumerate() {
                entries.push((VEntry::Login(i), l.label.clone(), l.username.clone()));
            }
            for (i, c) in v.data.cards.iter().enumerate() {
                entries.push((VEntry::Card(i), c.label.clone(), "карта".into()));
            }
        }
        let sel_id = ui.id().with("field-vault-sel");
        let mut sel: usize = ui.ctx().data(|d| d.get_temp(sel_id)).unwrap_or(0);
        if sel >= entries.len() {
            sel = 0;
        }
        let mag = if ink.light { Color32::from_rgb(214, 20, 110) } else { MAGENTA };
        let silver = if ink.light { Color32::from_rgb(70, 84, 116) } else { SILVER };
        let cc = m.p(250.0, 290.0);
        for k in 0..6 {
            p.circle_stroke(cc, m.r(50.0 + k as f32 * 22.0), Stroke::new(0.8, alpha(silver, 140 - k as u8 * 15)));
        }
        gyre(&p, cc, m.r(46.0), "RU", true, mag, silver, ink.light);
        pole(&p, cc, m.r(7.0), silver, false, ink.light);
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            let q = Pos2::new(cc.x + m.r(150.0) * a.cos(), cc.y + m.r(130.0) * a.sin());
            p.circle_stroke(q, m.r(16.0 + (k % 3) as f32 * 5.0), Stroke::new(0.9, alpha(mag, 150)));
        }
        if let Some((e, lab, user)) = entries.get(sel) {
            let details_x = m.p(530.0, 0.0).x;
            let mut y = 200.0;
            label(ui, Pos2::new(details_x, m.p(0.0, y).y), Align2::LEFT_CENTER, lab, m.r(15.0).max(12.0), ink.pale, ink);
            let reveal = self.vault.reveal == Some(sel);
            let mut lines: Vec<String> = Vec::new();
            if let Some(v) = self.vault.unlocked_vault() {
                match e {
                    VEntry::Login(i) => {
                        let l = &v.data.logins[*i];
                        lines.push(format!("логин  ·  {}", l.username));
                        lines.push(format!("пароль  ·  {}", if reveal { l.password.clone() } else { "••••••••".to_string() }));
                        if !l.domain.is_empty() {
                            lines.push(format!("адрес  ·  {}", l.domain));
                        }
                    }
                    VEntry::Card(i) => {
                        let c = &v.data.cards[*i];
                        lines.push(format!("номер  ·  {}", if reveal { c.number.clone() } else { "•••• •••• •••• ••••".to_string() }));
                        lines.push(format!("владелец  ·  {}", c.holder));
                    }
                }
            }
            let _ = user;
            for ln in &lines {
                y += 22.0;
                label(ui, Pos2::new(details_x, m.p(0.0, y).y), Align2::LEFT_CENTER, ln, m.r(12.0).max(10.0), ink.note, ink);
            }
            annotation(ui, Pos2::new(cc.x, cc.y - m.r(40.0)), Side::T, "сейф открыт\nзапереть = закрыть каньон", m.r(12.0).max(10.0), m.r(12.0), ink.pale, ink);
            let actions_y = 450.0;
            let b1 = m.p(160.0, actions_y);
            bloom(&p, b1, m.r(9.0), PING, false, ink.light);
            let ctx = ui.ctx().clone();
            if link_label(ui, m.p(250.0, actions_y), "вписать в предыдущее окно", m.r(11.5).max(9.5), false, ink, "vfill") {
                if let Some(v) = self.vault.unlocked_vault() {
                    let text = match e {
                        VEntry::Login(i) => {
                            let l = &v.data.logins[*i];
                            format!("{}\t{}", l.username, l.password)
                        }
                        VEntry::Card(i) => v.data.cards[*i].number.clone(),
                    };
                    let _ = self.vault.fill(&ctx, Zeroizing::new(text), false);
                }
            }
            if link_label(ui, m.p(300.0, actions_y + 40.0), if reveal { "скрыть" } else { "показать" }, m.r(11.5).max(9.5), false, ink, "vshow") {
                self.vault.reveal = if reveal { None } else { Some(sel) };
            }
            if link_label(ui, m.p(380.0, actions_y), "изменить", m.r(11.5).max(9.5), false, ink, "vedit") {
                if let Some(v) = self.vault.unlocked_vault() {
                    self.vault.edit = match e {
                        VEntry::Login(i) => Edit::Login(Some(*i), v.data.logins[*i].clone()),
                        VEntry::Card(i) => Edit::Card(Some(*i), v.data.cards[*i].clone()),
                    };
                }
            }
            let dc = m.p(440.0, actions_y);
            p.circle_filled(dc, m.r(8.0), DANGER);
            if link_label(ui, m.p(475.0, actions_y), "удалить", m.r(11.5).max(9.5), false, ink, "vdel") {
                self.vault.confirm_delete = Some(match e {
                    VEntry::Login(i) => (true, *i),
                    VEntry::Card(i) => (false, *i),
                });
            }
        } else {
            annotation(ui, Pos2::new(cc.x, cc.y), Side::T, "сейф открыт · записей нет", m.r(12.0).max(10.0), m.r(12.0), ink.pale, ink);
            contact(&p, cc, m.r(22.0), Kind::Auto, false, ink.light);
        }
        if let Some((is_login, i)) = self.vault.confirm_delete {
            let c = m.p(300.0, 560.0);
            label(ui, c, Align2::CENTER_CENTER, "удалить запись?", m.r(12.0), ink.pale, ink);
            if link_label(ui, Pos2::new(c.x + m.r(90.0), c.y), "нет", m.r(12.0), false, ink, "vno") {
                self.vault.confirm_delete = None;
            }
            if link_label(ui, Pos2::new(c.x + m.r(140.0), c.y), "да", m.r(12.0), false, ink, "vyes") {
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
        }
        let spots = [(720.0, 200.0), (850.0, 230.0), (760.0, 320.0), (890.0, 350.0), (700.0, 380.0), (830.0, 400.0)];
        let mut shown = 0;
        for (i, (e, lab, _)) in entries.iter().enumerate() {
            if i == sel {
                continue;
            }
            if shown >= spots.len() {
                break;
            }
            let (vx, vy) = spots[shown];
            shown += 1;
            let c = m.p(vx, vy);
            let k = if shown % 2 == 0 { Kind::En } else { Kind::Ru };
            let pts = map_pts(m, path_wob(500.0, 330.0, vx, vy, vx as u64, 12.0, 10));
            track(&p, &pts, mix(Color32::from_rgb(78, 122, 116), PING, 0.35), 0.9, false, s);
            contact(&p, c, m.r(16.0), k, false, ink.light);
            label(ui, Pos2::new(c.x, c.y + m.r(28.0)), Align2::CENTER_CENTER, lab, m.r(10.5).max(9.0), ink.note, ink);
            let resp = hit(ui, c, m.r(22.0), &format!("ventry{i}"));
            if resp.clicked() {
                sel = i;
                ui.ctx().data_mut(|d| d.insert_temp(sel_id, sel));
                self.vault.reveal = None;
            }
            let _ = e;
        }
        if link_label(ui, m.p(560.0, 110.0), "+ запись", m.r(12.0).max(10.0), false, ink, "vadd") {
            self.vault.edit = Edit::Login(None, layout_keeper_core::vault::Login::default());
        }
        if link_label(ui, m.p(640.0, 110.0), "запереть", m.r(12.0).max(10.0), false, ink, "vlock") {
            self.vault.lock();
        }
        let slots = super::copies::inspect(&self.cfg);
        let backups = [(700.0, 480.0), (800.0, 480.0), (900.0, 480.0)];
        for (i, (bx, by)) in backups.iter().enumerate() {
            let c = m.p(*bx, *by);
            let ok = slots.get(i).map(|sl| matches!(sl.freshness, super::copies::Freshness::Current)).unwrap_or(false);
            el(&p, c, m.r(12.0), m.r(10.0), Some(Color32::from_rgba_unmultiplied(50, 46, 44, 220)), Some((mix(PING, Color32::from_rgb(176, 190, 152), 0.35), 1.0)));
            el(&p, c, m.r(3.0), m.r(3.0), Some(if ok { PING } else { Color32::from_rgb(200, 120, 60) }), None);
        }
        let stale = super::copies::copies_stale(&slots);
        let bt = if stale { "копии в 3 местах  ·  устарели" } else { "копии в 3 местах  ·  актуальны" };
        annotation(ui, m.p(800.0, 510.0), Side::B, &format!("{bt}\nключ восстановления"), m.r(11.5).max(9.5), m.r(12.0), ink.pale, ink);
        if link_label(ui, m.p(660.0, 600.0), "копии…", m.r(11.0).max(9.5), false, ink, "vcopies") {
            self.v5.vault_pane = super::VaultPane::Copies;
        }
        if link_label(ui, m.p(740.0, 600.0), "ключ…", m.r(11.0).max(9.5), false, ink, "vrecovery") {
            self.v5.ensure_recovery_secret();
            self.v5.vault_pane = super::VaultPane::Recovery;
        }
        if link_label(ui, m.p(810.0, 600.0), "импорт…", m.r(11.0).max(9.5), false, ink, "vimport") {
            self.v5.vault_pane = super::VaultPane::Import;
        }
    }
}
