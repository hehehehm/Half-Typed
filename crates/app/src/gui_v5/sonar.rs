use super::theme::Palette;
use layout_keeper_core::Boldness;
use layout_keeper_core::Lang;
use zeroize::Zeroizing;
use crate::gui::Tab;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::Arc;

pub const PING: Color32 = Color32::from_rgb(236, 196, 72);
pub const ECHO: Color32 = Color32::from_rgb(245, 236, 200);
pub const RU: Color32 = Color32::from_rgb(196, 72, 86);
pub const EN: Color32 = Color32::from_rgb(72, 124, 196);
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
    let key = egui::Id::new(("sonar-bg", dark));
    let cached: Option<egui::TextureHandle> = ui.ctx().data(|d| d.get_temp(key));
    let tex = match cached {
        Some(t) => t,
        None => {
            let bytes: &[u8] = if dark { include_bytes!("../../../../assets/bg-sonar-dark.jpg") } else { include_bytes!("../../../../assets/bg-sonar-light.jpg") };
            let img = image::load_from_memory(bytes).expect("sonar background").to_rgb8();
            let ci = egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw());
            let t = ui.ctx().load_texture(if dark { "sonar-dark" } else { "sonar-light" }, ci, egui::TextureOptions::LINEAR);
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
    let abyss = Color32::from_rgb(14, 15, 22);
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new((wd + 1.2) * s, mix(col, abyss, 0.25))));
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(wd * s, col)));
    if !ticks || pts.len() < 3 {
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
    let col = kind_col(k);
    let base = if light { Color32::from_rgb(232, 232, 220) } else { Color32::from_rgb(14, 15, 22) };
    for i in (1..=3).rev() {
        let kk = i as f32;
        let rr = r * (0.55 + kk * 0.55);
        let wd = if i > 1 { 0.7 } else { 1.1 };
        el(p, c, rr, rr * 0.62, None, Some((mix(col, base, 0.25 + kk * 0.08), wd)));
    }
    el(p, c, r * 0.7, r * 0.48, Some(mix(col, base, if active { 0.12 } else { 0.35 })), None);
    el(p, c, r * 0.28, r * 0.2, Some(mix(col, ECHO, if active { 0.35 } else { 0.1 })), None);
    if k == Kind::Auto {
        el(p, Pos2::new(c.x - r * 0.07, c.y - r * 0.15), r * 0.09, r * 0.13, Some(RU), None);
        el(p, Pos2::new(c.x + r * 0.07, c.y + r * 0.15), r * 0.09, r * 0.13, Some(EN), None);
    }
    if active {
        el(p, Pos2::new(c.x, c.y - r * 0.75), r * 1.15, r * 0.6, None, Some((mix(PING, col, 0.4), 1.15)));
        p.circle_filled(c, 2.2, PING);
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
    let resp = ui.interact(rect, ui.id().with(("sonar", id)), Sense::click());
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
        let resp = ui.interact(rect, ui.id().with(("sonar-nav", i)), Sense::click());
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
    pub(super) fn sonar_shell(&mut self, ctx: &egui::Context, focus: &crate::gui::Focus, pal: Palette) -> Option<Tab> {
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
                    if let Some(t) = self.sonar_home(ui, &m, focus, ink) {
                        go = Some(t);
                    }
                } else if custom && self.tab == Tab::Words {
                    self.sonar_words(ui, &m, ink);
                } else if custom && self.tab == Tab::Settings {
                    self.sonar_settings(ui, &m, ink);
                } else if custom && self.tab == Tab::Vault {
                    self.sonar_vault(ui, &m, ink);
                } else if custom && self.tab == Tab::Apps {
                    if let Some(t) = self.sonar_programs(ui, &m, ink) {
                        go = Some(t);
                    }
                } else {
                    let top = m.r(84.0);
                    let content = Rect::from_min_max(Pos2::new(full.left(), full.top() + top), full.max);
                    let plate = content.shrink2(Vec2::new(m.r(40.0), m.r(8.0))).with_max_y(full.bottom() - m.r(16.0));
                    let inner = plate.shrink(m.r(18.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
                    egui::ScrollArea::vertical().id_salt(format!("sonar-scroll-{:?}-{:?}", self.tab as u8, self.v5.vault_pane as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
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
                    Tab::Home => "эхолокация присутствия  ·  канал открыт",
                    Tab::Apps => "программы как контакты на галсе",
                    Tab::Words => "словарь  ·  свои отметки на дне",
                    Tab::Settings => "настройки  ·  приборы эхолота",
                    Tab::Vault => "сейф как каньон  ·  запись — сильный контакт",
                    Tab::Donate => "о программе",
                };
                head(ui, &m, 48.0, 40.0, Some(sub), ink);
                if let Some(t) = nav(ui, &m, self.tab, ink) {
                    go = Some(t);
                }
            });
        go
    }

    fn sonar_home(&mut self, ui: &mut egui::Ui, m: &Map, focus: &crate::gui::Focus, ink: Ink) -> Option<Tab> {
        let mut save = false;
        let mut go = None;
        let p = ui.painter().clone();
        let s = m.s;
        let gal = map_pts(m, path_wob(40.0, 280.0, 520.0, 250.0, 21, 18.0, 24));
        track(&p, &gal, PING, 2.0, true, s);

        let paused = self.cfg.paused;
        let status_at = m.p(200.0, 310.0);
        let status = if paused { "Typed на паузе  ·  канал закрыт, эха нет" } else { "Typed включён  ·  канал открыт, эхо свежее" };
        let scol = if paused { ink.note } else { ink.pale };
        let sr = annotation(ui, status_at, Side::B, status, m.r(13.0).max(11.0), m.r(10.0), scol, ink);
        let sresp = ui.interact(sr.expand(6.0), ui.id().with("sonar-status"), Sense::click());
        if sresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if sresp.clicked() {
            self.cfg.paused = !paused;
            save = true;
        }

        let app = focus.app.clone();
        let mut lang = focus.layout;
        if let Some(a) = app.as_deref() {
            if let Some(l) = self.cfg.layout_for(a) {
                lang = Some(l);
            }
        }
        let remembered = app.as_deref().and_then(|a| self.cfg.layout_for(a)).is_some();
        let name = app.as_deref().map(crate::icons::basename).unwrap_or("нет активной программы").to_owned();
        let cc = m.p(400.0, 250.0);
        let cr = m.r(28.0);
        contact(&p, cc, cr, kind_of(lang), true, ink.light);
        let l1 = if remembered { format!("{name} · раскладка запомнена") } else { format!("{name} · раскладка не запомнена") };
        let glow_ink = Ink { pale: Color32::from_rgb(14, 18, 20), note: Color32::from_rgb(24, 30, 32), halo: Color32::from_rgba_unmultiplied(236, 240, 226, 170), ..ink };
        annotation(ui, Pos2::new(cc.x, cc.y - cr * 1.1), Side::T, &l1, m.r(12.5).max(10.5), m.r(12.0), glow_ink.pale, glow_ink);
        let halves = [(Lang::Ru, "RU", -1.0), (Lang::En, "EN", 1.0)];
        for (i, (l, lab, dir)) in halves.iter().enumerate() {
            let hc = Pos2::new(cc.x + dir * cr * 1.1, cc.y + cr * 2.35);
            let on = lang == Some(*l);
            let rect = Rect::from_center_size(hc, Vec2::new(m.r(34.0), m.r(22.0)));
            let resp = ui.interact(rect, ui.id().with(("sonar-lang", i)), Sense::click());
            let col = if on { PING } else if resp.hovered() { ink.pale } else { ink.note };
            label(ui, hc, Align2::CENTER_CENTER, lab, m.r(14.0).max(11.0), col, ink);
            if on {
                el(ui.painter(), hc, m.r(19.0), m.r(11.0), None, Some((PING, 1.1)));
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
        label(ui, Pos2::new(cc.x, cc.y + cr * 1.2), Align2::CENTER_CENTER, "сейчас", m.r(10.0).max(8.5), mix(PING, ECHO, 0.3), ink);
        let _ = lang_name(lang);

        let others: Vec<(String, Option<Lang>)> = {
            let cur = app.as_deref().map(layout_keeper_core::config::exe_name).map(|s| s.to_lowercase());
            let mut v: Vec<(String, Option<Lang>)> = self
                .cfg
                .apps
                .iter()
                .filter(|(k, _)| !crate::app_id::is_hidden_app(k))
                .filter(|(k, _)| cur.as_deref() != Some(layout_keeper_core::config::exe_name(k).to_lowercase().as_str()))
                .map(|(k, l)| (k.clone(), Some(*l)))
                .collect();
            v.sort_by(|a, b| crate::icons::basename(&a.0).to_lowercase().cmp(&crate::icons::basename(&b.0).to_lowercase()));
            v.truncate(2);
            v
        };
        let spots = [(620.0, 210.0), (780.0, 280.0)];
        for (i, (id, l)) in others.iter().enumerate() {
            let c = m.p(spots[i].0, spots[i].1);
            let r = m.r(16.0);
            contact(&p, c, r, kind_of(*l), false, ink.light);
            let t = format!("{}  ·  {}", crate::icons::basename(id), lang_name(*l));
            label(ui, Pos2::new(c.x, c.y + r * 1.6), Align2::CENTER_CENTER, &t, m.r(10.5).max(9.0), ink.note, ink);
            let resp = hit(ui, c, r * 1.4, &format!("other{i}"));
            hover_ring(ui, c, r, &resp);
            if resp.clicked() {
                go = Some(Tab::Apps);
            }
        }

        let typo = m.p(280.0, 420.0);
        let fix = self.cfg.fix_typos;
        let dim = |k: Kind| if fix { k } else { Kind::Auto };
        contact(&p, Pos2::new(typo.x - m.r(10.0), typo.y), m.r(9.0), if fix { Kind::Ru } else { dim(Kind::Ru) }, fix, ink.light);
        contact(&p, Pos2::new(typo.x + m.r(12.0), typo.y + m.r(3.0)), m.r(8.0), if fix { Kind::Ru } else { Kind::Auto }, fix, ink.light);
        let tt = if fix { "опечатки · двойное эхо = вкл" } else { "опечатки · двойное эхо погашено" };
        annotation(ui, Pos2::new(typo.x - m.r(24.0), typo.y), Side::L, if fix { "опечатки ·\nдвойное эхо = вкл" } else { "опечатки ·\nдвойное эхо погашено" }, m.r(12.0).max(10.0), m.r(8.0), if fix { ink.pale } else { ink.note }, ink);
        let _ = tt;
        let tresp = hit(ui, typo, m.r(26.0), "typo");
        hover_ring(ui, typo, m.r(18.0), &tresp);
        if tresp.clicked() {
            self.cfg.fix_typos = !fix;
            save = true;
        }

        let memp = m.p(460.0, 420.0);
        let mem = self.cfg.auto_learn;
        let mcol = if mem { mix(PING, Color32::from_rgb(176, 190, 152), 0.3) } else { Color32::from_rgba_unmultiplied(140, 146, 150, 150) };
        let mpts = map_pts(m, path_wob(440.0, 420.0, 520.0, 420.0, 33, 6.0, 8));
        track(&p, &mpts, mcol, 1.4, true, s);
        let mt = if mem { "память раскладки · записанный галс = вкл" } else { "память раскладки · галс стёрт" };
        annotation(ui, Pos2::new(m.p(480.0, 420.0).x, memp.y + m.r(16.0)), Side::B, mt, m.r(12.0).max(10.0), m.r(10.0), ink.pale, ink);
        let mresp = ui.interact(Rect::from_center_size(memp, Vec2::new(m.r(90.0), m.r(30.0))), ui.id().with("sonar-mem"), Sense::click());
        if mresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if mresp.clicked() {
            self.cfg.auto_learn = !mem;
            save = true;
        }

        let conf = [(640.0, 10.0, "осторожно", Boldness::Cautious), (710.0, 16.0, "обычно", Boldness::Typical), (800.0, 22.0, "смело", Boldness::Bold)];
        for (i, (cx, r, lab, b)) in conf.iter().enumerate() {
            let c = m.p(*cx, 420.0);
            let on = self.cfg.boldness == *b;
            let col = if on { PING } else { mix(Color32::from_rgb(176, 190, 152), PING, 0.4) };
            bloom(&p, c, m.r(*r), col, on, ink.light);
            let lc = if on { ink.pale } else { ink.note };
            label(ui, Pos2::new(c.x, c.y + m.r(*r) + m.r(16.0)), Align2::CENTER_CENTER, lab, m.r(10.0).max(8.5), lc, ink);
            let resp = hit(ui, c, m.r(*r).max(14.0) * 1.3, &format!("conf{i}"));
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
        annotation(ui, Pos2::new(m.p(640.0, 420.0).x, m.p(640.0, 420.0).y - m.r(16.0)), Side::T, &format!("уверенность · {bname}\nсредний уровень источника"), m.r(12.0).max(10.0), m.r(8.0), ink.pale, ink);

        let ac = self.cfg.autocorrect;
        let wpts = map_pts(m, path_wob(840.0, 210.0, 930.0, 210.0, 44, 4.0, 8));
        let wcol = if ac { PING } else { Color32::from_rgba_unmultiplied(140, 146, 150, 150) };
        track(&p, &wpts, wcol, 1.6, true, s);
        let wc = m.p(880.0, 210.0);
        bloom(&p, wc, m.r(12.0), if ac { PING } else { Color32::from_rgb(120, 124, 130) }, ac, ink.light);
        let wt = if ac { "исправлять раскладку · непрерывный пинг" } else { "исправлять раскладку · пинг заглушен" };
        annotation(ui, m.p(885.0, 196.0), Side::T, wt, m.r(11.5).max(9.5), m.r(8.0), ink.pale, ink);
        let wresp = ui.interact(Rect::from_center_size(wc, Vec2::new(m.r(100.0), m.r(30.0))), ui.id().with("sonar-auto"), Sense::click());
        if wresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if wresp.clicked() {
            self.cfg.autocorrect = !ac;
            save = true;
        }

        let sc = m.p(880.0, 520.0);
        shadow(&p, sc, m.r(22.0), m.r(16.0), ink.light);
        let state = self.vault.state_text();
        annotation(ui, Pos2::new(sc.x - m.r(40.0), sc.y), Side::L, &format!("сейф · {state}"), m.r(12.0).max(10.0), m.r(8.0), ink.pale, ink);
        let sresp2 = hit(ui, sc, m.r(26.0), "vault-shadow");
        if sresp2.clicked() {
            go = Some(Tab::Vault);
        }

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
    fn sonar_programs(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) -> Option<Tab> {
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

        let panes = [(false, format!("контакты · {}", self.cfg.apps.len())), (true, format!("тени · исключения · {}", self.cfg.exception_apps.len()))];
        let mut px = m.p(48.0, 98.0).x;
        for (i, (is_exc, lab)) in panes.iter().enumerate() {
            let g = ui.fonts(|f| f.layout_no_wrap(lab.clone(), FontId::proportional(m.r(12.0).max(10.5)), ink.pale));
            let r = Rect::from_min_size(Pos2::new(px, m.p(0.0, 98.0).y - m.r(10.0)), Vec2::new(g.size().x + 6.0, m.r(20.0)));
            let resp = ui.interact(r, ui.id().with(("sonar-pane", i)), Sense::click());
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
        let fresp = text_field(ui, fr, &mut self.app_draft, "новый контакт: программа или путь", ink, false);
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
                let resp = ui.interact(r, ui.id().with(("sonar-addmode", i)), Sense::click());
                let on = self.app_mode == *mode;
                label(ui, c, Align2::CENTER_CENTER, lab, m.r(12.0).max(10.5), if on { PING } else { ink.note }, ink);
                if resp.clicked() {
                    self.app_mode = *mode;
                }
            }
        }
        let ac = m.p(if exceptions { 580.0 } else { 660.0 }, 98.0);
        let ar = Rect::from_center_size(ac, Vec2::new(m.r(76.0), m.r(22.0)));
        let aresp = ui.interact(ar, ui.id().with("sonar-add"), Sense::click());
        bloom(&p, Pos2::new(ar.left() + m.r(6.0), ac.y), m.r(5.0), PING, false, ink.light);
        label(ui, Pos2::new(ar.left() + m.r(16.0), ac.y), Align2::LEFT_CENTER, "вписать", m.r(12.0).max(10.5), if aresp.hovered() { PING } else { ink.pale }, ink);
        if aresp.clicked() || submit {
            changed |= self.add_app_entry();
        }

        let list_x = 170.0;
        let top = 140.0;
        let bottom = 575.0;
        let n = shown.len();
        let step = if n > 1 { ((bottom - top) / (n as f32 - 1.0)).min(86.0) } else { 86.0 };
        let gx = m.p(list_x, 0.0).x;
        let clip = Rect::from_min_max(Pos2::new(m.origin.x, m.p(0.0, 124.0).y), Pos2::new(m.p(470.0, 0.0).x, m.p(0.0, 612.0).y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clip).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut drop = None;
        let mut set = None;
        egui::ScrollArea::vertical().id_salt("sonar-prog-list").auto_shrink([false, false]).show(&mut child, |ui| {
            let h = (top - 124.0 + step * (n.max(1) as f32 - 1.0) + (612.0 - bottom) + 40.0) * m.sy;
            let (area, _) = ui.allocate_exact_size(Vec2::new(clip.width(), h), Sense::hover());
            let p = ui.painter().clone();
            let mm = Map { origin: Pos2::new(m.origin.x, area.top()), sx: m.sx, sy: m.sy, s: m.s };
            if n == 0 {
                label(ui, mm.p(list_x + 40.0, 150.0), Align2::LEFT_CENTER, "пока нет контактов", m.r(12.0), ink.note, ink);
            }
            for i in 0..n {
                let y = top - 124.0 + step * i as f32;
                let c = mm.p(list_x, y + 124.0 - 124.0 + 0.0);
                let c = Pos2::new(gx, c.y);
                if i > 0 {
                    let prev = Pos2::new(gx, c.y - step * m.sy);
                    let pts = path_wob(list_x, 0.0, list_x, 1.0, 60 + i as u64, 8.0, 10);
                    let pts: Vec<Pos2> = pts
                        .iter()
                        .map(|q| Pos2::new(gx + (q.x - list_x) * m.sx, prev.y + m.r(24.0) + (q.y) * (c.y - prev.y - m.r(48.0))))
                        .collect();
                    track(&p, &pts, mix(PING, Color32::from_rgb(78, 122, 116), 0.4), 1.1, true, s);
                }
                let (id, lang) = &shown[i];
                let r = m.r(if i == 0 { 22.0 } else { 18.0 });
                contact(&p, c, r, kind_of(*lang), i == 0, ink.light);
                let tag = if exceptions {
                    format!("{}  ·  всё отключено", crate::icons::basename(id))
                } else {
                    format!("{}  ·  {}", crate::icons::basename(id), lang_name(*lang))
                };
                let tr = annotation(ui, Pos2::new(c.x + r * 1.3, c.y), Side::R, &tag, m.r(12.5).max(10.5), m.r(10.0), ink.pale, ink);
                let resp = hit(ui, c, r * 1.5, &format!("prog{i}"));
                hover_ring(ui, c, r, &resp);
                if resp.clicked() && !exceptions {
                    if let Some(l) = lang {
                        let nl = if *l == Lang::Ru { Lang::En } else { Lang::Ru };
                        set = Some((id.clone(), nl));
                    }
                }
                let mut rx = tr.right() + m.r(18.0);
                if !exceptions {
                    for (j, (l, lab)) in [(Lang::Ru, "RU"), (Lang::En, "EN")].iter().enumerate() {
                        let lc = Pos2::new(rx + m.r(12.0) + j as f32 * m.r(28.0), c.y + m.r(20.0));
                        let lr = Rect::from_center_size(lc, Vec2::new(m.r(24.0), m.r(18.0)));
                        let lresp = ui.interact(lr, ui.id().with(("sonar-proglang", i, j)), Sense::click());
                        let on = *lang == Some(*l);
                        label(ui, lc, Align2::CENTER_CENTER, lab, m.r(11.0).max(9.5), if on { PING } else if lresp.hovered() { ink.pale } else { ink.note }, ink);
                        if lresp.clicked() && !on {
                            set = Some((id.clone(), *l));
                        }
                    }
                    rx += m.r(70.0);
                }
                let dc = Pos2::new(rx + m.r(30.0), c.y + m.r(20.0));
                let dr = Rect::from_center_size(dc, Vec2::new(m.r(60.0), m.r(18.0)));
                let dresp = ui.interact(dr, ui.id().with(("sonar-progdrop", i)), Sense::click());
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

        let lk = Rect::from_min_max(m.p(500.0, 150.0), m.p(740.0, 330.0));
        plate_box(&p, lk, ink, mix(Color32::from_rgb(176, 190, 152), PING, 0.2), m.r(7.0));
        for i in 0..8 {
            let yy = lk.top() + lk.height() * (0.12 + i as f32 * 0.1);
            p.line_segment([Pos2::new(lk.left() + lk.width() * 0.08, yy), Pos2::new(lk.right() - lk.width() * 0.08, yy)], Stroke::new(0.55, alpha(ink.plate_line, 70)));
        }
        label(ui, Pos2::new(lk.left() + m.r(16.0), lk.top() + m.r(18.0)), Align2::LEFT_CENTER, "исключения · калибровочный ящик", m.r(11.5).max(9.5), ink.pale, ink);
        let exc: Vec<String> = self.cfg.exception_apps.iter().cloned().collect();
        for i in 0..4 {
            let yy = lk.top() + lk.height() * (0.34 + i as f32 * 0.17);
            let cx = lk.left() + lk.width() * 0.14;
            if let Some(id) = exc.get(i) {
                contact(&p, Pos2::new(cx, yy), m.r(8.0), Kind::Auto, false, ink.light);
                label(ui, Pos2::new(cx + m.r(18.0), yy), Align2::LEFT_CENTER, crate::icons::basename(id), m.r(11.0).max(9.0), ink.pale, ink);
            }
        }
        if exc.is_empty() {
            label(ui, Pos2::new(lk.left() + lk.width() * 0.1, lk.top() + lk.height() * 0.5), Align2::LEFT_CENTER, "пусто · вынести = убрать контакт", m.r(10.5).max(9.0), ink.note, ink);
        }
        let lkr = ui.interact(lk, ui.id().with("sonar-locker"), Sense::click());
        if lkr.clicked() {
            self.apps_pane = crate::gui::AppsPane::Exceptions;
        }

        let sb = Rect::from_min_max(m.p(500.0, 360.0), m.p(920.0, 600.0));
        plate_box(&p, sb, ink, mix(Color32::from_rgb(78, 122, 116), EN, 0.25), m.r(6.0));
        let mut rng = Rng::new((sb.left() + sb.top()) as u64 + 7);
        for i in 0..18 {
            let yy = sb.top() + sb.height() * (0.1 + i as f32 * 0.8 / 17.0);
            let amp = if i % 4 == 0 { 5.0 } else { 3.0 };
            let pts: Vec<Pos2> = (0..16)
                .map(|k| {
                    let xx = sb.left() + sb.width() * (0.06 + k as f32 * 0.88 / 15.0);
                    Pos2::new(xx, yy + ((k as f32 * 0.7 + i as f32).sin() * amp + rng.range(-0.6, 0.6)) * s)
                })
                .collect();
            let col = mix(Color32::from_rgb(56, 60, 92), Color32::from_rgb(176, 190, 152), i as f32 / 17.0);
            let (col, wd) = if i % 5 == 0 { (mix(PING, Color32::from_rgb(176, 190, 152), 0.35), 1.15) } else { (col, 0.65) };
            p.add(egui::Shape::line(pts, Stroke::new(wd, alpha(col, if ink.light { 150 } else { 200 }))));
        }
        let open_id = ui.id().with("sonar-hidden-open");
        let mut open: bool = ui.ctx().data(|d| d.get_temp(open_id)).unwrap_or(true);
        label(ui, Pos2::new(sb.left() + m.r(16.0), sb.top() + m.r(16.0)), Align2::LEFT_CENTER, &format!("системные и автоматические · {} скрыты", hidden.len()), m.r(11.5).max(9.5), ink.pale, ink);
        let tog = Rect::from_min_size(Pos2::new(sb.right() - m.r(120.0), sb.top() + m.r(6.0)), Vec2::new(m.r(110.0), m.r(20.0)));
        let tresp = ui.interact(tog, ui.id().with("sonar-hidden-toggle"), Sense::click());
        label(ui, tog.center(), Align2::CENTER_CENTER, if open { "закрыть разрез" } else { "снять горизонт" }, m.r(10.5).max(9.0), if tresp.hovered() { PING } else { ink.note }, ink);
        if tresp.clicked() {
            open = !open;
            ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
        }
        if open {
            let rows = hidden.len().min(4);
            for i in 0..rows {
                let (id, lang) = &hidden[i];
                let yy = sb.top() + sb.height() * (0.26 + i as f32 * 0.18);
                let cx = sb.left() + sb.width() * 0.2;
                contact(&p, Pos2::new(cx, yy), m.r(9.0), kind_of(*lang), i == 0, ink.light);
                let t = format!("{}  ·  {}", crate::icons::basename(id), lang_name(*lang));
                label(ui, Pos2::new(cx + m.r(22.0), yy), Align2::LEFT_CENTER, &t, m.r(11.0).max(9.0), ink.pale, ink);
                let resp = hit(ui, Pos2::new(cx, yy), m.r(16.0), &format!("hid{i}"));
                if resp.clicked() {
                    if let Some(l) = lang {
                        let nl = if *l == Lang::Ru { Lang::En } else { Lang::Ru };
                        self.cfg.set_layout(id, nl);
                        changed = true;
                        crate::controller::request_layout(&self.path, id, nl);
                    }
                }
            }
            if hidden.len() > 4 {
                label(ui, Pos2::new(sb.right() - m.r(16.0), sb.bottom() - m.r(14.0)), Align2::RIGHT_CENTER, &format!("ещё {} в глубине", hidden.len() - 4), m.r(10.0).max(9.0), ink.note, ink);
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
    let resp = ui.interact(r, ui.id().with(("sonar-link", id)), Sense::click());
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
    if on {
        bloom(&p, c, r, PING, true, ink.light);
    } else {
        shadow(&p, c, r * 1.1, r * 0.8, ink.light);
    }
    let resp = hit(ui, c, (r * 1.6).max(14.0), &format!("{:?}", ui.id().with(id)));
    hover_ring(ui, c, r, &resp);
    resp.clicked()
}

impl crate::gui::App {
    fn sonar_words(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        let p = ui.painter().clone();
        let s = m.s;
        let group_id = ui.id().with("sonar-word-group");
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
        let fresp = text_field(ui, fr, &mut self.word_draft, "новое слово на галс", ink, false);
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
        egui::ScrollArea::vertical().id_salt("sonar-words").auto_shrink([false, false]).show(&mut child, |ui| {
            let per_col = 6usize;
            let cols = 3usize;
            let rows_total = (list.len() + cols - 1) / cols;
            let step = 70.0f32;
            let h = (rows_total.max(1) as f32 * step + 40.0) * m.sy;
            ui.allocate_exact_size(Vec2::new(clip.width(), h), Sense::hover());
            let p2 = ui.painter().clone();
            let mm = Map { origin: Pos2::new(m.origin.x, clip.top()), sx: m.sx, sy: m.sy, s: m.s };
            if list.is_empty() {
                contact(&p2, mm.p(200.0, 60.0), m.r(14.0), Kind::Auto, false, ink.light);
                annotation(ui, mm.p(226.0, 60.0), Side::R, "пока пусто · впишите слово выше", m.r(12.0).max(10.0), m.r(10.0), ink.note, ink);
                return;
            }
            let col_x = [200.0f32, 500.0, 800.0];
            for ci in 0..cols {
                let count = list.len().saturating_sub(ci * per_col).min(per_col);
                if count == 0 {
                    continue;
                }
                let x = col_x[ci] - 60.0;
                let y0 = 50.0;
                let y1 = 50.0 + step * (count as f32 - 1.0);
                let pts = map_pts(&mm, path_wob(x, y0 - 30.0, x, y1 + 30.0, 70 + ci as u64, 10.0, 16));
                track(&p2, &pts, mix(PING, Color32::from_rgb(78, 122, 116), 0.35), 1.2, true, s);
            }
            let _ = per_col;
            for (i, w) in list.iter().enumerate() {
                let ci = i / per_col;
                if ci >= cols {
                }
                let col = (i % cols) as f32;
                let row = (i / cols) as f32;
                let _ = row;
                let cx = col_x[i % cols] - 60.0;
                let cy = 50.0 + step * (i / cols) as f32;
                let c = mm.p(cx, cy);
                let r = m.r(14.0);
                let k = match i % 3 {
                    0 => Kind::Ru,
                    1 => Kind::En,
                    _ => Kind::Auto,
                };
                contact(&p2, c, r, k, false, ink.light);
                let tr = annotation(ui, Pos2::new(c.x + r * 1.4, c.y), Side::R, w, m.r(13.0).max(11.0), m.r(10.0), ink.pale, ink);
                let dc = Pos2::new(tr.right() + m.r(34.0), c.y + m.r(18.0));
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
    plate_box(p, r, ink, mix(Color32::from_rgb(78, 122, 116), PING, 0.25), 5.0 * s);
    let mut rng = Rng::new((r.left() * 3.0 + r.top()) as u64 + 3);
    let cols = ((r.width() / (3.2 * s)) as usize).max(4);
    for i in 0..cols {
        let xx = r.left() + 4.0 * s + i as f32 * (r.width() - 8.0 * s) / (cols as f32 - 1.0).max(1.0);
        let strength = 0.2 + 0.8 * (i as f32 * 0.33 + 1.2).sin().abs() * rng.range(0.6, 1.0);
        let y1 = r.top() + r.height() * 0.08;
        let y2 = r.top() + r.height() * (0.2 + strength * 0.7);
        let col = mix(Color32::from_rgb(56, 60, 92), mix(PING, EN, (i % 7) as f32 / 7.0), 0.3 + 0.5 * strength);
        p.line_segment([Pos2::new(xx, y1), Pos2::new(xx, y2)], Stroke::new(if strength > 0.75 { 1.15 } else { 0.7 }, alpha(col, if ink.light { 170 } else { 210 })));
    }
}

impl crate::gui::App {
    fn sonar_settings(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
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
            let state = if on { "эхо = вкл" } else { "тишина" };
            annotation(ui, Pos2::new(c.x + m.r(26.0), c.y), Side::R, &format!("{lab} · {state}"), sz, m.r(10.0), ink.pale, ink);
        }

        let conf_y = 370.0;
        let blooms = [(120.0, 10.0, "осторожно", Boldness::Cautious), (190.0, 16.0, "обычно", Boldness::Typical), (280.0, 22.0, "смело", Boldness::Bold)];
        label(ui, m.p(70.0, 330.0), Align2::LEFT_CENTER, "уверенность исправления", sz, ink.pale, ink);
        for (i, (x, r, lab, b)) in blooms.iter().enumerate() {
            let c = m.p(*x, conf_y);
            let on = self.cfg.boldness == *b;
            let col = if on { PING } else { mix(Color32::from_rgb(176, 190, 152), PING, 0.4) };
            bloom(&p, c, m.r(*r), col, on, ink.light);
            label(ui, Pos2::new(c.x, c.y + m.r(*r) + m.r(16.0)), Align2::CENTER_CENTER, lab, small, if on { ink.pale } else { ink.note }, ink);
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
        label(ui, m.p(kx + 30.0, 118.0), Align2::LEFT_CENTER, "клавиши · ответные пинги", sz, ink.pale, ink);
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
            let resp = ui.interact(tr.expand(4.0).union(Rect::from_center_size(c, Vec2::splat(m.r(30.0)))), ui.id().with(("sonar-hk", i)), Sense::click());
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
        label(ui, Pos2::new(eb.center().x, eb.top() - m.r(12.0)), Align2::CENTER_CENTER, "эхограмма сеанса", small, ink.note, ink);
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
    fn sonar_vault(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        use crate::vault_ui::Edit;
        if !matches!(self.vault.edit, Edit::None) {
            let plate = Rect::from_min_max(m.p(120.0, 90.0), m.p(840.0, 625.0));
            plate_box(ui.painter(), plate, ink, ink.plate_line, m.r(8.0));
            let inner = plate.shrink(m.r(20.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
            egui::ScrollArea::vertical().id_salt("sonar-vedit").auto_shrink([false, false]).show(&mut child, |ui| {
                self.vault_v5(ui, super::theme::Palette::new(ink.light), &crate::gui::Focus { app: None, layout: None, title: None, domain: None });
            });
            return;
        }
        self.vault.adopt_session();
        if !self.vault.is_unlocked() {
            self.sonar_pin(ui, m, ink);
            return;
        }
        self.sonar_vault_open(ui, m, ink);
    }

    fn sonar_pin(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
        let p = ui.painter().clone();
        let s = m.s;
        let exists = self.vault.path.exists();
        let r = Rect::from_min_max(m.p(60.0, 110.0), m.p(900.0, 540.0));
        plate_box(&p, r, ink, mix(Color32::from_rgb(176, 190, 152), PING, 0.3), m.r(8.0));
        if !exists {
            label(ui, m.p(480.0, 160.0), Align2::CENTER_CENTER, "сейф ещё не создан · задайте мастер-пароль", m.r(14.0).max(12.0), ink.pale, ink);
            label(ui, m.p(480.0, 184.0), Align2::CENTER_CENTER, "мастер-пароль нельзя восстановить · сначала запишите ключ восстановления", m.r(11.0).max(9.5), ink.note, ink);
            let f1 = Rect::from_min_max(m.p(280.0, 230.0), m.p(680.0, 256.0));
            text_field(ui, f1, &mut self.vault.pw1, "новый пароль (8+)", ink, true);
            let f2 = Rect::from_min_max(m.p(280.0, 290.0), m.p(680.0, 316.0));
            text_field(ui, f2, &mut self.vault.pw2, "повтор", ink, true);
            bloom(&p, m.p(660.0, 420.0), m.r(12.0), PING, true, ink.light);
            if link_label(ui, m.p(710.0, 420.0), "создать · принять контакт", m.r(13.0).max(11.0), false, ink, "vcreate")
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
        label(ui, m.p(480.0, 140.0), Align2::CENTER_CENTER, "дистанция · время пробега", m.r(11.0).max(9.5), mix(ink.note, PING, 0.2), ink);
        let axis_y = 290.0;
        p.line_segment([m.p(150.0, axis_y), m.p(810.0, axis_y)], Stroke::new(1.2, mix(Color32::from_rgb(176, 190, 152), PING, 0.25)));
        for k in 0..9 {
            let xx = 150.0 + k as f32 * (660.0 / 8.0);
            p.line_segment([m.p(xx, axis_y - 5.0), m.p(xx, axis_y + 5.0)], Stroke::new(0.6, alpha(ink.plate_line, 150)));
        }
        let len = if use_pin { self.vault.pin_draft.chars().count() } else { self.vault.pw1.chars().count() };
        let cols = [RU, EN, PING, mix(RU, EN, 0.5)];
        let kinds = [Kind::Ru, Kind::En, Kind::Auto, Kind::Auto];
        for i in 0..4 {
            let sx = 230.0 + i as f32 * 166.0;
            let c = m.p(sx, axis_y);
            let on = i < len || (!use_pin && len > 4 && i == 3);
            if on {
                bloom(&p, c, m.r(16.0), cols[i], false, ink.light);
                contact(&p, c, m.r(11.0), kinds[i], true, ink.light);
            } else {
                el(&p, c, m.r(10.0), m.r(8.0), None, Some((alpha(ink.note, 160), 0.8)));
            }
            label(ui, m.p(sx, axis_y - 40.0), Align2::CENTER_CENTER, &format!("эхо {}", i + 1), m.r(11.0).max(9.5), ink.note, ink);
            p.line_segment([m.p(sx, axis_y - 32.0), m.p(sx, axis_y - 20.0)], Stroke::new(0.7, ink.note));
        }
        let fr = Rect::from_min_max(m.p(330.0, 350.0), m.p(630.0, 376.0));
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
        let mouth = m.p(760.0, 470.0);
        bloom(&p, mouth, m.r(12.0), PING, true, ink.light);
        let open = link_label(ui, m.p(640.0, 470.0), "открыть · принять контакт", m.r(13.0).max(11.0), false, ink, "vopen");
        if open || enter {
            if use_pin {
                let pin = self.vault.pin_draft.clone();
                let _ = self.vault.unlock_pin(&pin);
                self.vault.pin_draft.clear();
            } else {
                self.submit_vault_lock_form();
            }
        }
        let wd = m.p(200.0, 470.0);
        shadow(&p, wd, m.r(16.0), m.r(12.0), ink.light);
        if link_label(ui, m.p(290.0, 470.0), "отмена · погасить", m.r(13.0).max(11.0), false, ink, "vcancel") {
            self.vault.pin_draft.clear();
            self.vault.pw1.clear();
        }
        let rec = m.p(780.0, 160.0);
        transponder(&p, rec, s, 90);
        if link_label(ui, m.p(780.0, 205.0), "ключ восстановления", m.r(11.0).max(9.5), false, ink, "vrec") {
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

    fn sonar_vault_open(&mut self, ui: &mut egui::Ui, m: &Map, ink: Ink) {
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
        let sel_id = ui.id().with("sonar-vault-sel");
        let mut sel: usize = ui.ctx().data(|d| d.get_temp(sel_id)).unwrap_or(0);
        if sel >= entries.len() {
            sel = 0;
        }
        trench(&p, m, 280.0, 320.0, 420.0, 260.0, ink);
        let cc = m.p(220.0, 290.0);
        if let Some((e, lab, user)) = entries.get(sel) {
            contact(&p, cc, m.r(22.0), Kind::Ru, true, ink.light);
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
