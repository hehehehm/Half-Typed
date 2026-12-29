use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    List,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Next,
    Prev,
    Choose,
    Cancel,
    Pick(usize),
    AltPick(usize),
    Click(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub kind: Kind,
    pub items: Vec<String>,
    pub original: usize,
    pub active: usize,
    pub since: Instant,
}

impl Offer {
    pub fn new(kind: Kind, items: Vec<String>, original: usize) -> Self {
        Offer { kind, items, original, active: 0, since: Instant::now() }
    }

    pub fn expired(&self) -> bool {
        let secs = match self.kind {
            Kind::List => 8,
            Kind::Bar => 4,
        };
        self.since.elapsed().as_secs() >= secs
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub bg: u32,
    pub line: u32,
    pub ink: u32,
    pub mute: u32,
    pub faint: u32,
    pub acc: u32,
    pub sel: u32,
    pub radius: f32,
}

static ACTIVE_LOOK: std::sync::RwLock<Option<Look>> = std::sync::RwLock::new(None);

pub fn set_look(look: Look) {
    if let Ok(mut g) = ACTIVE_LOOK.write() {
        *g = Some(look);
    }
}

pub fn look() -> Look {
    if let Ok(g) = ACTIVE_LOOK.read() {
        if let Some(lk) = *g {
            return lk;
        }
    }
    Look { bg: 0x111213, line: 0x3A3C3E, ink: 0xFFFFFF, mute: 0x8A8C8F, faint: 0x6A6C6F, acc: 0xFFD500, sel: 0x18191B, radius: 0.0 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Sans,
    Bold,
    Mono,
}

fn font(face: Face) -> &'static FontRef<'static> {
    static S: OnceLock<FontRef<'static>> = OnceLock::new();
    static B: OnceLock<FontRef<'static>> = OnceLock::new();
    static M: OnceLock<FontRef<'static>> = OnceLock::new();
    match face {
        Face::Sans => S.get_or_init(|| FontRef::try_from_slice(include_bytes!("../../../assets/plex-sans.ttf")).expect("font")),
        Face::Bold => B.get_or_init(|| FontRef::try_from_slice(include_bytes!("../../../assets/plex-sans-bold.ttf")).expect("font")),
        Face::Mono => M.get_or_init(|| FontRef::try_from_slice(include_bytes!("../../../assets/plex-mono.ttf")).expect("font")),
    }
}

pub fn measure(text: &str, face: Face, px: f32) -> f32 {
    let f = font(face).as_scaled(PxScale::from(px));
    let mut w = 0.0;
    let mut prev = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            w += f.kern(p, id);
        }
        w += f.h_advance(id);
        prev = Some(id);
    }
    w
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let x = ((a >> s) & 255) as f32;
        let y = ((b >> s) & 255) as f32;
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

impl Canvas {
    pub fn new(w: usize, h: usize, fill: u32) -> Self {
        Canvas { w, h, px: vec![fill; w * h] }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        let x0 = x.round().max(0.0) as usize;
        let y0 = y.round().max(0.0) as usize;
        let x1 = ((x + w).round().max(0.0) as usize).min(self.w);
        let y1 = ((y + h).round().max(0.0) as usize).min(self.h);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.px[yy * self.w + xx] = c;
            }
        }
    }

    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: u32) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y, t, h, c);
        self.rect(x + w - t, y, t, h, c);
    }

    pub fn text(&mut self, x: f32, base: f32, s: &str, face: Face, px: f32, c: u32) -> f32 {
        let f = font(face);
        let sf = f.as_scaled(PxScale::from(px));
        let mut pen = x;
        let mut prev = None;
        for ch in s.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                pen += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(pen, base));
            if let Some(o) = f.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    let xx = b.min.x as i32 + gx as i32;
                    let yy = b.min.y as i32 + gy as i32;
                    if xx >= 0 && yy >= 0 && (xx as usize) < self.w && (yy as usize) < self.h {
                        let i = yy as usize * self.w + xx as usize;
                        self.px[i] = mix(self.px[i], c, cov);
                    }
                });
            }
            pen += sf.h_advance(id);
            prev = Some(id);
        }
        pen - x
    }

    pub fn round(&mut self, r: f32, outside: u32) {
        if r <= 0.0 {
            return;
        }
        let (w, h) = (self.w as f32, self.h as f32);
        for yy in 0..self.h {
            for xx in 0..self.w {
                let (px, py) = (xx as f32 + 0.5, yy as f32 + 0.5);
                let cx = if px < r { r } else if px > w - r { w - r } else { continue };
                let cy = if py < r { r } else if py > h - r { h - r } else { continue };
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                if d > r {
                    self.px[yy * self.w + xx] = outside;
                }
            }
        }
    }
}

pub const FOOT: &str = "Tab — следующий   Enter — выбрать   Esc — оставить";
pub const KEEP: &str = "(оставить как есть)";

pub fn render(o: &Offer, lk: &Look, s: f32) -> Canvas {
    render_with_hits(o, lk, s).0
}

pub fn render_with_hits(o: &Offer, lk: &Look, s: f32) -> (Canvas, Vec<[i32; 4]>) {
    match o.kind {
        Kind::List => render_list(o, lk, s),
        Kind::Bar => render_bar(o, lk, s),
    }
}

fn render_list(o: &Offer, lk: &Look, s: f32) -> (Canvas, Vec<[i32; 4]>) {
    let fs = 15.0 * s;
    let row = 32.0 * s;
    let left = 40.0 * s;
    let pad = 14.0 * s;
    let foot_h = 30.0 * s;
    let mut w: f32 = measure(FOOT, Face::Sans, 11.5 * s) + 2.0 * pad;
    for (i, it) in o.items.iter().enumerate() {
        let mut t = measure(it, Face::Bold, fs);
        if i == o.original {
            t += 8.0 * s + measure(KEEP, Face::Sans, 13.0 * s);
        }
        w = w.max(left + t + pad);
    }
    let w = w.ceil() as usize;
    let h = (row * o.items.len() as f32 + foot_h + 8.0 * s).ceil() as usize;
    let mut c = Canvas::new(w, h, lk.bg);
    let mut hits = Vec::with_capacity(o.items.len());
    let mut y = 4.0 * s;
    for (i, it) in o.items.iter().enumerate() {
        let on = i == o.active;
        if on {
            c.rect(1.0, y, w as f32 - 2.0, row, lk.sel);
            c.rect(1.0, y, (2.0 * s).max(2.0), row, lk.acc);
        }
        let base = y + row / 2.0 + fs * 0.36;
        c.text(16.0 * s, base, &(i + 1).to_string(), Face::Mono, 13.0 * s, lk.faint);
        let (face, col) = if on { (Face::Bold, lk.acc) } else { (Face::Sans, lk.ink) };
        let tw = c.text(left, base, it, face, fs, col);
        if i == o.original {
            c.text(left + tw + 8.0 * s, base, KEEP, Face::Sans, 13.0 * s, lk.mute);
        }
        hits.push([0, y.floor() as i32, w as i32, (y + row).ceil() as i32]);
        y += row;
    }
    y += 4.0 * s;
    c.rect(1.0, y, w as f32 - 2.0, 1.0, lk.line);
    c.text(pad, y + foot_h / 2.0 + 4.0 * s, FOOT, Face::Sans, 11.5 * s, lk.mute);
    c.frame(0.0, 0.0, w as f32, h as f32, 1.0, lk.line);
    (c, hits)
}

fn render_bar(o: &Offer, lk: &Look, s: f32) -> (Canvas, Vec<[i32; 4]>) {
    let fs = 14.0 * s;
    let h = 32.0 * s;
    let pad = 14.0 * s;
    let gap = 12.0 * s;
    let hint = format!("Alt+1…{}", o.items.len());
    let mut w = pad;
    for (i, it) in o.items.iter().enumerate() {
        w += measure(it, if i == o.active { Face::Bold } else { Face::Sans }, fs);
        if i + 1 < o.items.len() {
            w += 2.0 * gap + 1.0;
        }
    }
    w += 22.0 * s + measure(&hint, Face::Mono, 12.0 * s) + pad;
    let (wi, hi) = (w.ceil() as usize, h.ceil() as usize);
    let mut c = Canvas::new(wi, hi, lk.bg);
    let mut hits = Vec::with_capacity(o.items.len());
    let base = h / 2.0 + fs * 0.36;
    let mut x = pad;
    for (i, it) in o.items.iter().enumerate() {
        let on = i == o.active;
        let (face, col) = if on { (Face::Bold, lk.acc) } else if i == o.original { (Face::Sans, lk.mute) } else { (Face::Sans, lk.ink) };
        let x0 = if i == 0 { 0 } else { (x - gap).floor() as i32 };
        let tw = c.text(x, base, it, face, fs, col);
        if on {
            c.rect(x, base + 4.0 * s, tw, (1.5 * s).max(1.0), lk.acc);
        }
        let x1 = (x + tw + gap).ceil() as i32;
        hits.push([x0, 0, x1, hi as i32]);
        x += tw;
        if i + 1 < o.items.len() {
            c.rect(x + gap, 9.0 * s, 1.0, h - 18.0 * s, lk.line);
            x += 2.0 * gap + 1.0;
        }
    }
    let hw = measure(&hint, Face::Mono, 12.0 * s);
    c.text(w - pad - hw, base, &hint, Face::Mono, 12.0 * s, lk.faint);
    c.frame(0.0, 0.0, wi as f32, hi as f32, 1.0, lk.line);
    (c, hits)
}

pub fn write_png(c: &Canvas, path: &std::path::Path) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), c.w as u32, c.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = c.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    wr.write_image_data(&data).map_err(|e| e.to_string())
}

pub fn demo(dir: &std::path::Path, tag: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let lk = look();
    let s = 1.0;
    let ranked = layout_keeper_core::candidates::pick(&layout_keeper_core::candidates::rank("ghbdtn", Some("привет")), 3);
    let items: Vec<String> = ranked.into_iter().map(|c| c.text).collect();
    for kind in [Kind::List, Kind::Bar] {
        let o = Offer::new(kind, items.clone(), items.len() - 1);
        let pop = render(&o, &lk, s);
        let (bw, bh) = (760usize, 360usize);
        let mut bgc = Canvas::new(bw, bh, 0xE9E9EC);
        bgc.rect(40.0, 40.0, 680.0, 280.0, 0xFFFFFF);
        bgc.frame(40.0, 40.0, 680.0, 280.0, 1.0, 0xD0D0D6);
        bgc.rect(40.0, 40.0, 680.0, 34.0, 0xF4F4F6);
        bgc.text(56.0, 62.0, "Сообщение", Face::Bold, 13.0, 0x333338);
        let typed = if kind == Kind::Bar { "Пишу Маше: привет " } else { "Пишу Маше: ghbdtn " };
        let tw = bgc.text(64.0, 116.0, typed, Face::Sans, 17.0, 0x202024);
        bgc.rect(64.0 + tw, 98.0, 1.5, 24.0, 0x202024);
        let (ox, oy) = (64.0 + measure("Пишу Маше: ", Face::Sans, 17.0) - 6.0, 128.0);
        for yy in 0..pop.h {
            for xx in 0..pop.w {
                let (tx, ty) = (ox as usize + xx, oy as usize + yy);
                if tx < bw && ty < bh {
                    bgc.px[ty * bw + tx] = pop.px[yy * pop.w + xx];
                }
            }
        }
        let name = match kind {
            Kind::List => format!("A-list-{tag}.png"),
            Kind::Bar => format!("B-bar-{tag}.png"),
        };
        write_png(&bgc, &dir.join(&name))?;
        write_png(&pop, &dir.join(format!("raw-{name}")))?;
    }
    Ok(())
}

#[cfg(windows)]
pub mod win {
    use super::{look, render_with_hits, Canvas, Offer};
    use std::ptr;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, EndPaint, InvalidateRect, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, PAINTSTRUCT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, LoadCursorW, PeekMessageW, PostThreadMessageW, RegisterClassW,
        SetLayeredWindowAttributes, SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, IDC_HAND, LWA_ALPHA, MA_NOACTIVATE,
        PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    struct Shared {
        canvas: Option<(Canvas, i32, i32)>,
        hits: Vec<[i32; 4]>,
        running: bool,
    }

    static SHARED: Mutex<Shared> = Mutex::new(Shared { canvas: None, hits: Vec::new(), running: false });
    static VER: AtomicU64 = AtomicU64::new(0);
    static CLICK_TID: AtomicU32 = AtomicU32::new(0);
    static CLICK_MSG: AtomicU32 = AtomicU32::new(0);
    static CLICK_QUEUE: Mutex<std::collections::VecDeque<usize>> = Mutex::new(std::collections::VecDeque::new());

    pub fn set_click_target(tid: u32, msg: u32) {
        CLICK_TID.store(tid, Ordering::SeqCst);
        CLICK_MSG.store(msg, Ordering::SeqCst);
    }

    pub fn take_pick() -> Option<usize> {
        CLICK_QUEUE.lock().ok().and_then(|mut q| q.pop_front())
    }

    pub fn contains_screen_point(sx: i32, sy: i32) -> bool {
        let Ok(g) = SHARED.lock() else { return false };
        let Some((c, x, y)) = g.canvas.as_ref() else { return false };
        sx >= *x && sx < *x + c.w as i32 && sy >= *y && sy < *y + c.h as i32
    }

    pub struct Spot {
        pub left: i32,
        pub top: i32,
        pub bottom: i32,
        pub work: [i32; 4],
        pub scale: f32,
    }

    pub fn show(o: &Offer, at: &Spot) {
        let (c, hits) = render_with_hits(o, &look(), at.scale);
        let (w, h) = (c.w as i32, c.h as i32);
        let gap = (4.0 * at.scale) as i32;
        let mut x = at.left - (6.0 * at.scale) as i32;
        let mut y = at.bottom + gap;
        if y + h > at.work[3] {
            y = at.top - gap - h;
        }
        x = x.min(at.work[2] - w).max(at.work[0]);
        y = y.max(at.work[1]);
        let spawn = {
            let Ok(mut g) = SHARED.lock() else { return };
            g.canvas = Some((c, x, y));
            g.hits = hits;
            VER.fetch_add(1, Ordering::SeqCst);
            !std::mem::replace(&mut g.running, true)
        };
        if spawn {
            let _ = std::thread::Builder::new().name("typed-picker".into()).spawn(run);
        }
    }

    pub fn hide() {
        if let Ok(mut g) = SHARED.lock() {
            g.hits.clear();
            if g.canvas.take().is_some() {
                VER.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    fn run() {
        let class: Vec<u16> = "TypedPicker\0".encode_utf16().collect();
        unsafe {
            let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_HAND),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
                class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                ptr::null_mut(),
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            if hwnd.is_null() {
                if let Ok(mut g) = SHARED.lock() {
                    g.running = false;
                }
                return;
            }
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            let mut seen = u64::MAX;
            let mut idle = 0u32;
            let mut msg = std::mem::zeroed();
            loop {
                while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let v = VER.load(Ordering::SeqCst);
                let mut visible = true;
                if v != seen {
                    seen = v;
                    let place = SHARED.lock().ok().and_then(|g| g.canvas.as_ref().map(|(c, x, y)| (*x, *y, c.w as i32, c.h as i32)));
                    match place {
                        Some((x, y, w, h)) => {
                            SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                        None => {
                            ShowWindow(hwnd, SW_HIDE);
                            visible = false;
                        }
                    }
                } else if SHARED.lock().map(|g| g.canvas.is_none()).unwrap_or(true) {
                    visible = false;
                }
                idle = if visible { 0 } else { idle + 1 };
                if idle > 3000 {
                    let mut g = match SHARED.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    if g.canvas.is_none() {
                        g.running = false;
                        drop(g);
                        break;
                    }
                    idle = 0;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            DestroyWindow(hwnd);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_LBUTTONDOWN => {
                let x = (l & 0xFFFF) as i16 as i32;
                let y = ((l >> 16) & 0xFFFF) as i16 as i32;
                let hit = SHARED.lock().ok().and_then(|g| {
                    g.hits.iter().position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
                });
                if let Some(idx) = hit {
                    let tid = CLICK_TID.load(Ordering::SeqCst);
                    let m = CLICK_MSG.load(Ordering::SeqCst);
                    if tid != 0 && m != 0 {
                        if let Ok(mut q) = CLICK_QUEUE.lock() {
                            if q.len() >= 8 {
                                q.pop_front();
                            }
                            q.push_back(idx);
                        }
                        PostThreadMessageW(tid, m, 0, 0);
                    }
                }
                0
            }
            WM_PAINT => {
                let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
                let hdc = BeginPaint(hwnd, &mut ps);
                if let Ok(g) = SHARED.lock() {
                    if let Some((c, _, _)) = g.canvas.as_ref() {
                        let mut bmi: BITMAPINFO = std::mem::zeroed();
                        bmi.bmiHeader = BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: c.w as i32,
                            biHeight: -(c.h as i32),
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB,
                            biSizeImage: 0,
                            biXPelsPerMeter: 0,
                            biYPelsPerMeter: 0,
                            biClrUsed: 0,
                            biClrImportant: 0,
                        };
                        SetDIBitsToDevice(hdc, 0, 0, c.w as u32, c.h as u32, 0, 0, 0, c.h as u32, c.px.as_ptr() as *const _, &bmi, DIB_RGB_COLORS);
                    }
                }
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_bar_render() {
        let items = vec!["привет".to_string(), "приветы".to_string(), "ghbdtn".to_string()];
        let l = render(&Offer::new(Kind::List, items.clone(), 2), &look(), 1.0);
        assert!(l.w > 200 && l.h > 100);
        let b = render(&Offer::new(Kind::Bar, items, 2), &look(), 1.0);
        assert!(b.w > 150 && b.h >= 32);
        assert!(b.px.iter().any(|p| *p == look().acc));
    }
}
