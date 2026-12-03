use super::theme::Palette;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use layout_keeper_core::Boldness;
use std::sync::Arc;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u64 << 31) as f32)
    }
}

fn height_field(cols: usize, rows: usize, seed: u64) -> Vec<f32> {
    let mut rng = Lcg(seed);
    let gx = cols / 4 + 2;
    let gy = rows / 4 + 2;
    let grid: Vec<f32> = (0..gx * gy).map(|_| rng.next()).collect();
    let mut hills = Vec::new();
    for _ in 0..9 {
        let nx = 0.05 + rng.next() * 0.9;
        let ny = 0.05 + rng.next() * 0.9;
        let sg = 0.07 + rng.next() * 0.1;
        let mut amp = 0.35 + rng.next() * 0.55;
        if rng.next() < 0.3 {
            amp = -amp * 0.5;
        }
        hills.push((nx, ny, sg, amp));
    }
    let mut z = vec![0.0f32; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            let fx = x as f32 / 4.0;
            let fy = y as f32 / 4.0;
            let ix = fx.floor() as usize;
            let iy = fy.floor() as usize;
            let tx = fx - ix as f32;
            let ty = fy - iy as f32;
            let sx = tx * tx * (3.0 - 2.0 * tx);
            let sy = ty * ty * (3.0 - 2.0 * ty);
            let g = |a: usize, b: usize| grid[(b.min(gy - 1)) * gx + a.min(gx - 1)];
            let top = g(ix, iy) * (1.0 - sx) + g(ix + 1, iy) * sx;
            let bot = g(ix, iy + 1) * (1.0 - sx) + g(ix + 1, iy + 1) * sx;
            let mut v = (top * (1.0 - sy) + bot * sy) * 0.5;
            let ux = x as f32 / (cols - 1) as f32;
            let uy = y as f32 / (rows - 1) as f32;
            for (nx, ny, sg, amp) in &hills {
                let d = (ux - nx) * (ux - nx) + (uy - ny) * (uy - ny);
                v += amp * (-d / (2.0 * sg * sg)).exp();
            }
            z[y * cols + x] = v;
        }
    }
    let lo = z.iter().cloned().fold(f32::MAX, f32::min);
    let hi = z.iter().cloned().fold(f32::MIN, f32::max);
    let span = (hi - lo).max(1e-6);
    for v in z.iter_mut() {
        *v = (*v - lo) / span;
    }
    z
}

fn chladni(x: f32, y: f32, n: f32, m: f32) -> f32 {
    let pi = std::f32::consts::PI;
    (n * pi * x).cos() * (m * pi * y).cos() - (m * pi * x).cos() * (n * pi * y).cos()
}

fn build_backdrop(rect: Rect, light: bool) -> Vec<Shape> {
    let w = rect.width().max(32.0);
    let h = rect.height().max(32.0);
    let mut out = Vec::new();
    let s = 46.0f32;
    let lat = if light {
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(72, 84, 170, 48))
    } else {
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(96, 112, 200, 26))
    };
    let rh = s * 0.866;
    let rows = (h / rh) as i32 + 2;
    for r in 0..rows {
        let y = r as f32 * rh;
        out.push(Shape::line_segment([Pos2::new(0.0, y), Pos2::new(w, y)], lat));
    }
    let span = (w + h) / s + 2.0;
    for k in -(span as i32)..(span as i32) {
        let x0 = k as f32 * s;
        out.push(Shape::line_segment([Pos2::new(x0, 0.0), Pos2::new(x0 + h / 1.732, h)], lat));
        out.push(Shape::line_segment([Pos2::new(x0, 0.0), Pos2::new(x0 - h / 1.732, h)], lat));
    }
    let mut rng = Lcg(31);
    let tries = ((w * h) / 90.0) as usize;
    for _ in 0..tries {
        let ux = rng.next();
        let uy = rng.next();
        let f = chladni(ux * 1.3, uy * 1.3 * h / w.max(1.0), 3.0, 5.0);
        if f.abs() < 0.05 {
            let a = (40.0 + rng.next() * 60.0) as u8;
            let c = if light {
                if rng.next() < 0.75 { Color32::from_rgba_unmultiplied(120, 146, 30, a + 50) } else { Color32::from_rgba_unmultiplied(28, 140, 112, a + 50) }
            } else if rng.next() < 0.75 {
                Color32::from_rgba_unmultiplied(196, 228, 92, a)
            } else {
                Color32::from_rgba_unmultiplied(124, 224, 195, a)
            };
            out.push(Shape::circle_filled(Pos2::new(ux * w, uy * h), 0.6 + rng.next() * 0.7, c));
        }
    }
    out
}

pub fn hex_points(c: Pos2, r: f32, rot: f32) -> Vec<Pos2> {
    (0..6)
        .map(|k| {
            let a = rot + std::f32::consts::PI / 3.0 * k as f32;
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

pub fn hex(p: &egui::Painter, c: Pos2, r: f32, fill: Color32, stroke: Stroke) {
    p.add(Shape::convex_polygon(hex_points(c, r, std::f32::consts::PI / 6.0), fill, stroke));
}

pub fn backdrop(ui: &Ui, pal: Palette, rect: Rect) {
    let light = !pal.dark;
    let key = egui::Id::new(("v17-backdrop", rect.width() as i32, rect.height() as i32, light));
    let cached: Option<Arc<Vec<Shape>>> = ui.ctx().data(|d| d.get_temp(key));
    let shapes = match cached {
        Some(s) => s,
        None => {
            let s = Arc::new(build_backdrop(Rect::from_min_size(Pos2::ZERO, rect.size()), light));
            ui.ctx().data_mut(|d| d.insert_temp(key, s.clone()));
            s
        }
    };
    let off = rect.min.to_vec2();
    let painter = ui.painter_at(rect);
    let mut v: Vec<Shape> = Vec::with_capacity(shapes.len());
    for s in shapes.iter() {
        let mut s = s.clone();
        s.translate(off);
        v.push(s);
    }
    painter.extend(v);
}

pub fn field_rings(ui: &Ui, center: Pos2, col: Color32, label: &str, pal: Palette) {
    let p = ui.painter();
    let r0 = 84.0f32;
    let key = egui::Id::new(("v18-plate", col.r(), col.g(), col.b()));
    let cached: Option<Arc<Vec<Shape>>> = ui.ctx().data(|d| d.get_temp(key));
    let shapes = match cached {
        Some(s) => s,
        None => {
            let mut v = Vec::new();
            let mut rng = Lcg(7);
            for _ in 0..5200 {
                let x = rng.next() * 2.0 - 1.0;
                let y = rng.next() * 2.0 - 1.0;
                if x.abs() * 0.866 + y.abs() * 0.5 > 0.86 || y.abs() > 0.86 {
                    continue;
                }
                let f = chladni((x + 1.0) / 2.0, (y + 1.0) / 2.0, 2.0, 5.0);
                if f.abs() < 0.07 {
                    let a = (120.0 + rng.next() * 120.0) as u8;
                    v.push(Shape::circle_filled(Pos2::new(x * r0, y * r0), 0.8 + rng.next() * 0.6, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)));
                }
            }
            let s = Arc::new(v);
            ui.ctx().data_mut(|d| d.insert_temp(key, s.clone()));
            s
        }
    };
    hex(p, center, r0 + 6.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 14), Stroke::new(1.4, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 170)));
    for (k, f) in [0.72f32, 0.48].iter().enumerate() {
        hex(p, center, r0 * f, Color32::TRANSPARENT, Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 70 - k as u8 * 20)));
    }
    let off = center.to_vec2();
    let mut v = Vec::with_capacity(shapes.len());
    for s in shapes.iter() {
        let mut s = s.clone();
        s.translate(off);
        v.push(s);
    }
    p.extend(v);
    hex(p, center, 27.0, col, Stroke::new(1.2, lighten(col, 0.5)));
    p.text(center, egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(22.0), pal.on_acc);
}

pub fn lighten(c: Color32, t: f32) -> Color32 {
    let m = |a: u8| (a as f32 + (255.0 - a as f32) * t) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

pub fn status_dot(ui: &mut Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 5.5, col);
    ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.2, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110)));
}

pub fn caption(ui: &mut Ui, pal: Palette, text: &str) {
    ui.label(egui::RichText::new(text.to_uppercase()).size(10.5).color(pal.faint).strong());
}

pub fn confidence(ui: &mut Ui, pal: Palette, value: Boldness) -> Option<Boldness> {
    let opts = [(Boldness::Cautious, 11.0f32, "Осторожно"), (Boldness::Typical, 16.0, "Обычно"), (Boldness::Bold, 21.0, "Смело")];
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (i, (v, r, lab)) in opts.iter().enumerate() {
            let on = value == *v;
            let g = ui.fonts(|f| f.layout_no_wrap((*lab).to_owned(), egui::FontId::proportional(13.0), pal.ink));
            let w = g.size().x + 64.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), egui::Sense::click());
            let p = ui.painter();
            let fill = if on { pal.acc_soft } else if resp.hovered() { pal.inset } else { Color32::TRANSPARENT };
            p.rect(rect, 10.0, fill, Stroke::new(if on { 1.4 } else { 1.0 }, if on { pal.acc } else { pal.line2 }));
            let c = Pos2::new(rect.left() + 26.0, rect.center().y);
            for k in 0..=i {
                let rr = 6.0 + k as f32 * 5.0;
                hex(p, c, rr, Color32::TRANSPARENT, Stroke::new(1.0, if on { pal.acc } else { pal.faint }));
            }
            hex(p, c, *r * 0.32, if on { pal.acc } else { pal.faint }, Stroke::NONE);
            p.galley(Pos2::new(rect.left() + 48.0, rect.center().y - g.size().y / 2.0), g, if on { pal.ink } else { pal.mutd });
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() && !on {
                picked = Some(*v);
            }
        }
    });
    picked
}

pub fn pin_cells(ui: &mut Ui, pal: Palette, filled: usize, total: usize) {
    let w = total as f32 * 30.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover());
    let x0 = rect.center().x - w / 2.0 + 15.0;
    let p = ui.painter();
    for k in 0..total {
        let c = Pos2::new(x0 + k as f32 * 30.0, rect.center().y);
        if k < filled {
            hex(p, c, 10.0, pal.acc, Stroke::NONE);
        } else {
            hex(p, c, 10.0, Color32::TRANSPARENT, Stroke::new(1.2, pal.line2));
        }
    }
}

pub fn emblem(ui: &mut Ui, pal: Palette, open: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 88.0), egui::Sense::hover());
    let c = rect.center();
    let p = ui.painter();
    hex(p, c, 40.0, Color32::TRANSPARENT, Stroke::new(1.0, Color32::from_rgba_unmultiplied(pal.acc.r(), pal.acc.g(), pal.acc.b(), 70)));
    hex(p, c, 31.0, pal.acc_soft, Stroke::new(1.4, pal.acc));
    lock_icon(p, c, 24.0, pal.acc, open);
}

pub fn lock_icon(p: &egui::Painter, c: Pos2, sz: f32, col: Color32, open: bool) {
    let body = Rect::from_center_size(Pos2::new(c.x, c.y + sz * 0.18), Vec2::new(sz, sz * 0.66));
    p.rect_filled(body, sz * 0.14, col);
    let r = sz * 0.28;
    let top = body.top();
    let cx = if open { c.x + sz * 0.3 } else { c.x };
    let pts: Vec<Pos2> = (0..=12)
        .map(|k| {
            let a = std::f32::consts::PI + std::f32::consts::PI * k as f32 / 12.0;
            Pos2::new(cx + r * a.cos(), top - r * 0.2 + r * a.sin())
        })
        .collect();
    let mut all = vec![Pos2::new(cx - r, top)];
    all.extend(pts);
    all.push(Pos2::new(cx + r, top));
    p.add(Shape::line(all, Stroke::new(sz * 0.12, col)));
}
