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

fn build_backdrop(rect: Rect, light: bool) -> Vec<Shape> {
    let w = rect.width().max(32.0);
    let h = rect.height().max(32.0);
    let cols = ((w / 6.0) as usize).clamp(8, 400);
    let rows = ((h / 6.0) as usize).clamp(8, 400);
    let z = height_field(cols, rows, 16);
    let sx = w / (cols - 1) as f32;
    let sy = h / (rows - 1) as f32;
    let mut out = Vec::new();
    if light {
        out.push(Shape::rect_filled(rect, 0.0, Color32::from_rgb(238, 236, 229)));
    }
    let levels = 11;
    for li in 0..levels {
        let lv = 0.1 + 0.82 * li as f32 / (levels - 1) as f32;
        let a = (34.0 * (0.6 + 0.8 * li as f32 / levels as f32)).min(60.0) as u8;
        let stroke = if light {
            let a = (110.0 + 70.0 * li as f32 / levels as f32) as u8;
            Stroke::new(1.1, Color32::from_rgba_unmultiplied(58, 92, 104, a))
        } else {
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(70, 100, 108, a))
        };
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
                    Pos2::new(rect.left() + (x0 + (x1 - x0) * t) * sx, rect.top() + (y0 + (y1 - y0) * t) * sy)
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
    let mut rng = Lcg(23);
    let n = ((w * h) / 4200.0) as usize;
    let cols_dot_light = [
        Color32::from_rgb(184, 128, 8),
        Color32::from_rgb(184, 128, 8),
        Color32::from_rgb(36, 86, 170),
        Color32::from_rgb(176, 30, 96),
        Color32::from_rgb(92, 98, 112),
    ];
    let cols_dot = [
        Color32::from_rgb(236, 196, 72),
        Color32::from_rgb(236, 196, 72),
        Color32::from_rgb(92, 143, 214),
        Color32::from_rgb(210, 70, 126),
        Color32::from_rgb(166, 170, 184),
    ];
    for _ in 0..n {
        let p = Pos2::new(rect.left() + rng.next() * w, rect.top() + rng.next() * h);
        let c = if light { cols_dot_light[(rng.next() * 5.0) as usize % 5] } else { cols_dot[(rng.next() * 5.0) as usize % 5] };
        let r = 0.7 + rng.next() * 0.8;
        let a = (70.0 + rng.next() * 100.0) as u8;
        let a = if light { (a as f32 * 1.35).min(235.0) as u8 } else { a };
        out.push(Shape::circle_filled(p, r, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)));
        if rng.next() < 0.13 {
            out.push(Shape::circle_stroke(p, r * 4.2, Stroke::new(1.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 40))));
        }
    }
    out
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
    let ppp = ui.ctx().pixels_per_point();
    let mkey = egui::Id::new(("v17-backdrop-mesh", rect.width() as i32, rect.height() as i32, light, (ppp * 100.0) as i32));
    let cached_mesh: Option<Arc<egui::epaint::Mesh>> = ui.ctx().data(|d| d.get_temp(mkey));
    let mesh = match cached_mesh {
        Some(m) => m,
        None => {
            let clipped: Vec<egui::epaint::ClippedShape> = shapes
                .iter()
                .map(|s| egui::epaint::ClippedShape { clip_rect: Rect::EVERYTHING, shape: s.clone() })
                .collect();
            let mut merged = egui::epaint::Mesh::default();
            for prim in ui.ctx().tessellate(clipped, ppp) {
                if let egui::epaint::Primitive::Mesh(m) = prim.primitive {
                    merged.append(m);
                }
            }
            let m = Arc::new(merged);
            ui.ctx().data_mut(|d| d.insert_temp(mkey, m.clone()));
            m
        }
    };
    let mut mesh = (*mesh).clone();
    mesh.translate(rect.min.to_vec2());
    ui.painter_at(rect).add(Shape::Mesh(mesh));
}

pub fn field_rings(ui: &Ui, center: Pos2, col: Color32, label: &str, pal: Palette) {
    let p = ui.painter();
    let r0 = 40.0f32;
    let tilt = -0.42f32;
    let (ca, sa) = (tilt.cos(), tilt.sin());
    let shells = [0.55f32, 0.9, 1.3, 1.8, 2.4, 3.0];
    for (i, l) in shells.iter().enumerate() {
        let a = (215 - i as i32 * 24).max(40) as u8;
        let st = Stroke::new(if i < 3 { 1.2 } else { 0.9 }, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a));
        for side in [1.0f32, -1.0] {
            let pts: Vec<Pos2> = (0..=48)
                .map(|k| {
                    let th = 0.06 + (std::f32::consts::PI - 0.12) * k as f32 / 48.0;
                    let r = l * r0 * th.sin().powi(2);
                    let px = side * r * th.sin();
                    let py = r * th.cos();
                    Pos2::new(center.x + px * ca - py * sa, center.y + px * sa + py * ca)
                })
                .collect();
            p.add(Shape::line(pts, st));
        }
    }
    for (k, rr) in [0.62f32, 0.84, 1.1].iter().enumerate() {
        let a = (150 - k as i32 * 40) as u8;
        p.circle_stroke(center, r0 * rr, Stroke::new(1.2, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)));
    }
    p.circle_filled(center, 28.0, col);
    p.circle_stroke(center, 28.0, Stroke::new(1.2, lighten(col, 0.5)));
    let _ = pal;
    p.text(center, egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(24.0), Color32::from_rgb(255, 244, 248));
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
    let opts = [(Boldness::Cautious, "p", "Осторожно"), (Boldness::Typical, "mf", "Обычно"), (Boldness::Bold, "f", "Смело")];
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 92.0), egui::Sense::hover());
    let p = ui.painter().clone();
    let top = rect.top() + 14.0;
    let st = Stroke::new(1.0, pal.line2);
    for i in 0..5 {
        let y = top + i as f32 * 8.0;
        p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], st);
    }
    p.line_segment([Pos2::new(rect.left(), top), Pos2::new(rect.left(), top + 32.0)], Stroke::new(1.4, pal.line2));
    p.line_segment([Pos2::new(rect.right(), top), Pos2::new(rect.right(), top + 32.0)], Stroke::new(1.4, pal.line2));
    p.line_segment([Pos2::new(rect.right() - 4.0, top), Pos2::new(rect.right() - 4.0, top + 32.0)], Stroke::new(2.4, pal.line2));
    let mut x = rect.left() + 16.0;
    let mut picked = None;
    for (i, (v, mark, lab)) in opts.iter().enumerate() {
        let lg = ui.fonts(|f| f.layout_no_wrap((*lab).to_owned(), egui::FontId::proportional(13.0), pal.ink));
        let sw = (lg.size().x + 40.0).max(104.0);
        let seg = Rect::from_min_size(Pos2::new(x, top - 8.0), Vec2::new(sw, 76.0));
        let resp = ui.interact(seg, ui.id().with(("v17-conf", i)), egui::Sense::click());
        let on = value == *v;
        let box_r = Rect::from_min_max(Pos2::new(x, top - 8.0), Pos2::new(x + sw, top + 40.0));
        if on {
            p.rect(box_r, 8.0, pal.acc_soft, Stroke::new(1.4, pal.acc));
        } else if resp.hovered() {
            p.rect(box_r, 8.0, Color32::TRANSPARENT, Stroke::new(1.0, pal.line2));
        }
        let plate = Rect::from_min_max(Pos2::new(x + 4.0, top + 6.0), Pos2::new(x + sw - 4.0, top + 26.0));
        p.rect_filled(plate, 4.0, if pal.dark { Color32::from_rgb(25, 27, 39) } else { Color32::WHITE });
        let mcol = if on { pal.acc } else { pal.mutd };
        let mut job = egui::text::LayoutJob::default();
        job.append(mark, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(21.0), color: mcol, italics: true, ..Default::default() });
        let mg = ui.fonts(|f| f.layout_job(job));
        p.galley(Pos2::new(x + sw / 2.0, top + 16.0) - mg.size() / 2.0, mg, mcol);
        let lcol = if on { pal.ink } else { pal.mutd };
        p.text(Pos2::new(x + sw / 2.0, top + 56.0), egui::Align2::CENTER_CENTER, *lab, egui::FontId::proportional(13.0), lcol);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !on {
            picked = Some(*v);
        }
        x += sw + 10.0;
    }
    picked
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
