use super::theme::Palette;
use crate::gui::Tab;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use std::sync::Arc;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u64 << 31) as f32)
    }
}

fn noise(cols: usize, rows: usize, seed: u64) -> Vec<f32> {
    let mut rng = Lcg(seed);
    let gx = cols / 5 + 2;
    let gy = rows / 5 + 2;
    let grid: Vec<f32> = (0..gx * gy).map(|_| rng.next()).collect();
    let mut z = vec![0.0f32; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            let fx = x as f32 / 5.0;
            let fy = y as f32 / 5.0;
            let ix = fx.floor() as usize;
            let iy = fy.floor() as usize;
            let tx = fx - ix as f32;
            let ty = fy - iy as f32;
            let sx = tx * tx * (3.0 - 2.0 * tx);
            let sy = ty * ty * (3.0 - 2.0 * ty);
            let g = |a: usize, b: usize| grid[(b.min(gy - 1)) * gx + a.min(gx - 1)];
            let top = g(ix, iy) * (1.0 - sx) + g(ix + 1, iy) * sx;
            let bot = g(ix, iy + 1) * (1.0 - sx) + g(ix + 1, iy + 1) * sx;
            z[y * cols + x] = top * (1.0 - sy) + bot * sy;
        }
    }
    z
}

fn contours(rect: Rect, light: bool, ink: Color32, levels: usize, out: &mut Vec<Shape>) {
    let w = rect.width().max(32.0);
    let h = rect.height().max(32.0);
    let cols = ((w / 5.0) as usize).clamp(8, 400);
    let rows = ((h / 5.0) as usize).clamp(8, 400);
    let mut z = noise(cols, rows, 41);
    for y in 0..rows {
        for x in 0..cols {
            let ux = x as f32 / cols as f32;
            let uy = y as f32 / rows as f32;
            let d1 = ((ux - 0.36) * 1.3).powi(2) + (uy - 0.34).powi(2);
            let d2 = ((ux - 0.78) * 1.3).powi(2) + (uy - 0.7).powi(2);
            z[y * cols + x] = z[y * cols + x] * 0.45 + (-d1 * 5.0).exp() * 0.7 + (-d2 * 7.0).exp() * 0.45;
        }
    }
    let lo = z.iter().cloned().fold(f32::MAX, f32::min);
    let hi = z.iter().cloned().fold(f32::MIN, f32::max);
    let span = (hi - lo).max(1e-6);
    for v in z.iter_mut() {
        *v = (*v - lo) / span;
    }
    let sx = w / (cols - 1) as f32;
    let sy = h / (rows - 1) as f32;
    for li in 0..levels {
        let lv = 0.08 + 0.86 * li as f32 / (levels - 1) as f32;
        let a = if light { 70 + (li % 3) as u8 * 18 } else { 34 + (li % 3) as u8 * 14 };
        let stroke = Stroke::new(if li % 4 == 0 { 1.2 } else { 0.8 }, Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), a));
        for y in 0..rows - 1 {
            for x in 0..cols - 1 {
                let v00 = z[y * cols + x];
                let v10 = z[y * cols + x + 1];
                let v11 = z[(y + 1) * cols + x + 1];
                let v01 = z[(y + 1) * cols + x];
                let idx = (v00 >= lv) as u8 | (((v10 >= lv) as u8) << 1) | (((v11 >= lv) as u8) << 2) | (((v01 >= lv) as u8) << 3);
                if idx == 0 || idx == 15 {
                    continue;
                }
                let ip = |x0: f32, y0: f32, a0: f32, x1: f32, y1: f32, a1: f32| {
                    let d = a1 - a0;
                    let t = if d.abs() < 1e-9 { 0.5 } else { ((lv - a0) / d).clamp(0.0, 1.0) };
                    Pos2::new((x0 + (x1 - x0) * t) * sx, (y0 + (y1 - y0) * t) * sy)
                };
                let (fx, fy) = (x as f32, y as f32);
                let tp = ip(fx, fy, v00, fx + 1.0, fy, v10);
                let rt = ip(fx + 1.0, fy, v10, fx + 1.0, fy + 1.0, v11);
                let bt = ip(fx, fy + 1.0, v01, fx + 1.0, fy + 1.0, v11);
                let lf = ip(fx, fy, v00, fx, fy + 1.0, v01);
                let segs: &[(Pos2, Pos2)] = match idx {
                    1 | 14 => &[(lf, tp)],
                    2 | 13 => &[(tp, rt)],
                    3 | 12 => &[(lf, rt)],
                    4 | 11 => &[(rt, bt)],
                    5 => &[(lf, tp), (rt, bt)],
                    6 | 9 => &[(tp, bt)],
                    7 | 8 => &[(lf, bt)],
                    10 => &[(tp, rt), (lf, bt)],
                    _ => &[],
                };
                for (p, q) in segs {
                    out.push(Shape::line_segment([*p, *q], stroke));
                }
            }
        }
    }
}

fn glow(c: Pos2, r: f32, col: Color32, out: &mut Vec<Shape>) {
    for k in 0..6 {
        let f = 1.0 - k as f32 / 6.0;
        let a = (10.0 + 26.0 * (1.0 - f)) as u8;
        out.push(Shape::circle_filled(c, r * (0.3 + f * 1.4), Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)));
    }
    out.push(Shape::circle_filled(c, r * 0.28, col));
}

fn staff(cx: f32, cy: f32, w: f32, gap: f32, col: Color32, out: &mut Vec<Shape>) {
    for k in 0..5 {
        let y = cy + (k as f32 - 2.0) * gap;
        out.push(Shape::line_segment([Pos2::new(cx - w / 2.0, y), Pos2::new(cx + w / 2.0, y)], Stroke::new(1.0, col)));
    }
    for x in [cx - w / 2.0, cx + w / 2.0] {
        out.push(Shape::line_segment([Pos2::new(x, cy - 2.0 * gap), Pos2::new(x, cy + 2.0 * gap)], Stroke::new(1.2, col)));
    }
}

fn note(p: Pos2, col: Color32, stem_up: bool, out: &mut Vec<Shape>) {
    out.push(Shape::circle_filled(p, 3.6, col));
    let dy = if stem_up { -26.0 } else { 26.0 };
    let sx = if stem_up { p.x + 3.4 } else { p.x - 3.4 };
    out.push(Shape::line_segment([Pos2::new(sx, p.y), Pos2::new(sx, p.y + dy)], Stroke::new(1.0, col)));
}

pub fn scene(rect: Rect, light: bool) -> Vec<Shape> {
    let mut out = Vec::new();
    let w = rect.width();
    let h = rect.height();
    let base = if light { Color32::from_rgb(236, 232, 220) } else { Color32::from_rgb(11, 12, 10) };
    out.push(Shape::rect_filled(rect, 0.0, base));
    let gold = if light { Color32::from_rgb(150, 112, 24) } else { Color32::from_rgb(206, 170, 84) };
    let rose = if light { Color32::from_rgb(176, 70, 110) } else { Color32::from_rgb(214, 112, 150) };
    let faint = if light { 120 } else { 46 };
    let mut rng = Lcg(5);
    let rows = (h / 96.0) as i32 + 1;
    for r in 0..rows {
        let cy = 40.0 + r as f32 * 96.0;
        let a = if r == 3 { 200 } else { faint };
        let col = Color32::from_rgba_unmultiplied(gold.r(), gold.g(), gold.b(), a);
        staff(w * 0.5, cy, w * 0.92, 7.0, col, &mut out);
        let n = 9 + (rng.next() * 5.0) as usize;
        for k in 0..n {
            let x = w * 0.06 + (k as f32 + rng.next() * 0.6) * (w * 0.88 / n as f32);
            let step = (rng.next() * 9.0) as i32 - 4;
            let y = cy + step as f32 * 3.5;
            let c = if rng.next() < 0.18 { rose } else { gold };
            let alpha = if r == 3 { 230 } else { faint + 30 };
            note(Pos2::new(x, y), Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha), k % 2 == 0, &mut out);
        }
    }
    let bar = Color32::from_rgba_unmultiplied(rose.r(), rose.g(), rose.b(), if light { 150 } else { 120 });
    let cy = 40.0 + 3.0 * 96.0;
    let mut x = w * 0.08;
    while x < w * 0.9 {
        let len = 30.0 + rng.next() * 70.0;
        let y = cy - 30.0 - rng.next() * 10.0;
        out.push(Shape::line_segment([Pos2::new(x, y), Pos2::new(x + len, y)], Stroke::new(1.6, bar)));
        out.push(Shape::line_segment([Pos2::new(x, y), Pos2::new(x, y + 6.0)], Stroke::new(1.2, bar)));
        out.push(Shape::line_segment([Pos2::new(x + len, y), Pos2::new(x + len, y + 6.0)], Stroke::new(1.2, bar)));
        x += len + 14.0 + rng.next() * 30.0;
    }
    out
}

pub fn paint_scene(ui: &egui::Ui, pal: Palette, rect: Rect) {
    let light = !pal.dark;
    let ppp = ui.ctx().pixels_per_point();
    let key = egui::Id::new(("alien-scene", rect.width() as i32, rect.height() as i32, light, (ppp * 100.0) as i32));
    let cached: Option<Arc<egui::epaint::Mesh>> = ui.ctx().data(|d| d.get_temp(key));
    let mesh = match cached {
        Some(m) => m,
        None => {
            let shapes = scene(Rect::from_min_size(Pos2::ZERO, rect.size()), light);
            let clipped: Vec<egui::epaint::ClippedShape> = shapes
                .into_iter()
                .map(|s| egui::epaint::ClippedShape { clip_rect: Rect::EVERYTHING, shape: s })
                .collect();
            let mut merged = egui::epaint::Mesh::default();
            for prim in ui.ctx().tessellate(clipped, ppp) {
                if let egui::epaint::Primitive::Mesh(m) = prim.primitive {
                    merged.append(m);
                }
            }
            let m = Arc::new(merged);
            ui.ctx().data_mut(|d| d.insert_temp(key, m.clone()));
            m
        }
    };
    let mut mesh = (*mesh).clone();
    mesh.translate(rect.min.to_vec2());
    ui.painter_at(rect).add(Shape::Mesh(mesh));
}

pub fn nav(ui: &mut egui::Ui, pal: Palette, full: Rect, tab: Tab) -> Option<Tab> {
    let items = [
        (Tab::Home, "главная", 0.10f32, 0.94f32),
        (Tab::Apps, "программы", 0.30, 0.90),
        (Tab::Words, "словарь", 0.50, 0.95),
        (Tab::Settings, "настройки", 0.70, 0.90),
        (Tab::Vault, "сейф", 0.90, 0.94),
    ];
    let mut go = None;
    ui.allocate_rect(full, egui::Sense::hover());
    let pts: Vec<Pos2> = items
        .iter()
        .map(|(_, _, x, y)| Pos2::new(full.left() + full.width() * x, full.top() + full.height() * y))
        .collect();
    let link = Color32::from_rgba_unmultiplied(pal.acc.r(), pal.acc.g(), pal.acc.b(), 70);
    for i in 0..pts.len() - 1 {
        ui.painter().line_segment([pts[i], pts[i + 1]], Stroke::new(1.0, link));
    }
    for (i, (t, label, _, _)) in items.iter().enumerate() {
        let p = pts[i];
        let hit = Rect::from_center_size(p + Vec2::new(0.0, -8.0), Vec2::new(90.0, 40.0));
        let resp = ui.interact(hit, ui.id().with(("alien-nav", i)), egui::Sense::click());
        let on = tab == *t;
        let col = if on || resp.hovered() { pal.ink } else { pal.mutd };
        ui.painter().circle_stroke(p, if on { 7.0 } else { 5.0 }, Stroke::new(1.4, col));
        if on {
            ui.painter().circle_filled(p, 3.0, col);
        }
        ui.painter().text(p + Vec2::new(0.0, -14.0), egui::Align2::CENTER_BOTTOM, *label, egui::FontId::proportional(13.5), col);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            go = Some(*t);
        }
    }
    go
}
