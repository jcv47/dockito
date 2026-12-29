//! Barra superior: menú Inicio y app activa a la izquierda, sistema a la
//! derecha, y en el centro un notch que crece para controlar la música.

use super::{settings::*, *};
use crate::media::{Cmd, Media, Song};

const BAR: f32 = 28.0;
/// Lienzo del notch: lo transparente deja pasar los clics.
const AREA: (f32, f32) = (420.0, 176.0);
const OPEN: (f32, f32) = (380.0, 152.0);
const BLACK: u32 = 0x000000;
const WHITE: u32 = 0xf5f5f7;
const GRAY: u32 = 0x98989f;

struct Pane {
    hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    size: SIZE,
    zones: Vec<(Rect, Do)>,
    mouse: (f32, f32),
    dirty: bool,
}

pub struct Top {
    /// La franja de lado a lado; sin ella solo queda el notch.
    bar: Option<Pane>,
    island: Pane,
    glass: Option<Glass>,
    media: Media,
    texts: Texts,
    hover: bool,
    open: f32,
    born: Instant,
    ticking: bool,
    said: String,
}

impl Pane {
    fn new(w: f32, h: f32) -> Option<Self> {
        let size = SIZE { cx: w as i32, cy: h as i32 };
        let hwnd = create_window(w!("DockitoBarra"), WS_EX_LAYERED).ok()?;
        let Some((dc, bmp, px)) = shell::dib(size.cx, size.cy) else {
            let _ = unsafe { DestroyWindow(hwnd) };
            return None;
        };
        Some(Self { hwnd, dc, bmp, px, size, zones: vec![], mouse: (-1.0, -1.0), dirty: true })
    }

    fn hit(&self) -> Option<(Rect, Do)> {
        self.zones.iter().rfind(|(r, _)| inside(r, self.mouse)).cloned()
    }

    fn paint(&mut self, app: &App, texts: &mut Texts, fg: u32, at: POINT, draw: impl FnOnce(&mut Ui)) {
        self.dirty = false;
        let (w, h) = (self.size.cx, self.size.cy);
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (w * h) as usize) };
        px.fill(0);
        let mut ui = Ui { c: Canvas { w, h, px }, s: app.dpi, texts, zones: vec![], mouse: self.mouse, cfg: &app.cfg, fg, card: 0, y: 0.0 };
        draw(&mut ui);
        self.zones = ui.zones;
        update_layered(self.hwnd, at, self.size, self.dc);
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            // Libera el espacio reservado, si lo había.
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            SHAppBarMessage(ABM_REMOVE, &mut d);
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

impl Ui<'_> {
    /// Texto recortado con puntos suspensivos si no cabe en `max`.
    fn fit(&mut self, t: &str, x: f32, cy: f32, size: f32, weight: i32, rgb: u32, max: f32) {
        let px = size * self.s;
        let w = shell::text(&[(t, px, weight)]).w as f32 / self.s;
        if w <= max {
            return self.text(t, x, cy, 0.0, size, weight, rgb);
        }
        let n = t.chars().count().min(120) as f32 * max / w;
        let cut: String = t.chars().take((n as usize).saturating_sub(2)).collect();
        self.text(&format!("{}…", cut.trim_end()), x, cy, 0.0, size, weight, rgb);
    }

    fn notch(&mut self, song: Option<&Song>, e: f32, secs: f32) {
        let (cw, ch) = (if song.is_some() { 236.0 } else { 150.0 }, BAR);
        let tall = if song.is_some() { OPEN.1 } else { 64.0 };
        // Se pasa un poco y vuelve, como en el iPhone.
        let k = e - 1.0;
        let spring = 1.0 + 2.2 * k * k * k + 1.2 * k * k;
        let (w, h) = (cw + (OPEN.0 - cw) * spring, ch + (tall - ch) * spring);
        let x = (AREA.0 - w) / 2.0;
        // Las esquinas de arriba quedan fuera del lienzo: nace del borde.
        let r = 10.0 + 18.0 * e.min(1.0);
        self.c.rrect(self.px(x, -r, w, h + r), r * self.s, BLACK, 1.0, 0.0);
        // Primero, así cualquier botón queda por encima.
        self.zone(x, 0.0, w, h, Do::Nothing);
        // Sin transparencia: sobre negro, desvanecer es oscurecer.
        let shade = |rgb: u32, a: f32| {
            let c = |s: u32| ((((rgb >> s) & 255) as f32 * a.clamp(0.0, 1.0)) as u32) << s;
            c(16) | c(8) | c(0)
        };
        let Some(song) = song else {
            if e > 0.5 {
                self.text("No hay nada reproduciéndose", AREA.0 / 2.0, 42.0, 0.5, 13.0, 400, shade(GRAY, e * 2.0 - 1.0));
            }
            return;
        };
        if e < 0.5 {
            let a = 1.0 - e * 2.0;
            if a == 1.0 {
                match &song.art {
                    Some((_, small)) => self.c.image(small, self.px(x + 9.0, 4.0, 20.0, 20.0)),
                    None => self.text("\u{e8d6}", x + 19.0, 14.0, 0.5, 13.0, 400, WHITE),
                }
            }
            for i in 0..4 {
                let wave = ((secs * (5.0 + i as f32 * 1.7) + i as f32 * 1.9).sin() * 0.5 + 0.5) * 11.0;
                let bh = if song.playing { 3.0 + wave } else { 3.0 };
                self.fill(x + w - 28.0 + i as f32 * 5.0, 14.0 - bh / 2.0, 3.0, bh, 1.5, shade(0x30d158, a), 1.0);
            }
            return;
        }
        let a = e * 2.0 - 1.0;
        let left = (AREA.0 - OPEN.0) / 2.0 + 20.0;
        let right = AREA.0 - left;
        if let Some((big, _)) = song.art.as_ref().filter(|_| a > 0.4) {
            self.c.image(big, self.px(left, 18.0, 60.0, 60.0));
        } else if song.art.is_none() {
            self.fill(left, 18.0, 60.0, 60.0, 10.0, shade(0x2c2c2f, a), 1.0);
            self.text("\u{e8d6}", left + 30.0, 48.0, 0.5, 24.0, 400, shade(GRAY, a));
        }
        self.fit(&song.title, left + 74.0, 38.0, 15.0, 600, shade(WHITE, a), right - left - 74.0);
        self.fit(&song.artist, left + 74.0, 58.0, 13.0, 400, shade(GRAY, a), right - left - 74.0);

        if song.length > 0.0 {
            let now = song.position();
            let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            let (bx, bw) = (left + 40.0, right - left - 80.0);
            self.text(&time(now), left, 96.0, 0.0, 11.0, 400, shade(GRAY, a));
            self.text(&time(song.length), right, 96.0, 1.0, 11.0, 400, shade(GRAY, a));
            let hot = self.zone(bx, 88.0, bw, 16.0, Do::Seek);
            let t = if hot { 6.0 } else { 4.0 };
            self.fill(bx, 96.0 - t / 2.0, bw, t, t / 2.0, shade(0x48484a, a), 1.0);
            self.fill(bx, 96.0 - t / 2.0, (bw * now / song.length).max(t), t, t / 2.0, shade(WHITE, a), 1.0);
        }
        let play = if song.playing { "\u{e769}" } else { "\u{e768}" };
        for (dx, glyph, size, cmd) in [(-64.0, "\u{e892}", 17.0, Cmd::Previous), (0.0, play, 22.0, Cmd::Toggle), (64.0, "\u{e893}", 17.0, Cmd::Next)] {
            let cx = AREA.0 / 2.0 + dx;
            if self.zone(cx - 20.0, 108.0, 40.0, 36.0, Do::Media(cmd)) {
                self.fill(cx - 18.0, 108.0, 36.0, 36.0, 18.0, shade(0x3a3a3c, a), 1.0);
            }
            self.text(glyph, cx, 126.0, 0.5, size, 400, shade(WHITE, a));
        }
    }

    fn strip(&mut self, w: f32, app: &str, battery: Option<(u8, bool)>, bg: u32) {
        let cy = BAR / 2.0;
        self.fill(0.0, 0.0, w, BAR, 0.0, bg, self.cfg.opacity);
        let hover = |ui: &mut Self, x: f32, w: f32, act| {
            if ui.zone(x, 0.0, w, BAR, act) {
                ui.fill(x, 3.0, w, BAR - 6.0, 6.0, ui.fg, 0.12);
            }
        };
        hover(self, 8.0, 34.0, Do::Keys(&[VK_LWIN]));
        for (dx, dy) in [(0.0, 0.0), (6.5, 0.0), (0.0, 6.5), (6.5, 6.5)] {
            self.fill(19.0 + dx, cy - 6.0 + dy, 5.5, 5.5, 1.0, self.fg, 1.0);
        }
        self.fit(app, 54.0, cy, 13.0, 600, self.fg, w / 2.0 - 190.0);

        let (day, hour) = { let c = shell::clock(); (c.1, c.0) };
        let clock = format!("{day}   {hour}");
        let cw = shell::text(&[(&clock, 13.0 * self.s, 400)]).w as f32 / self.s + 20.0;
        let mut x = w - 8.0 - cw;
        hover(self, x, cw, Do::Keys(&[VK_LWIN, VK_N]));
        self.text(&clock, x + cw / 2.0, cy, 0.5, 13.0, 400, self.fg);
        let bw = if battery.is_some() { 100.0 } else { 36.0 };
        x -= bw + 4.0;
        hover(self, x, bw, Do::Keys(&[VK_LWIN, VK_A]));
        self.text("\u{e9e9}", x + 18.0, cy, 0.5, 14.0, 400, self.fg);
        if let Some((level, plugged)) = battery {
            self.text(&format!("{level} %"), x + 64.0, cy, 1.0, 12.0, 400, self.fg);
            let bx = x + 69.0;
            self.ring(bx, cy - 5.5, 22.0, 11.0, 3.0, self.fg, 0.6, 1.0);
            self.fill(bx + 22.5, cy - 2.0, 1.5, 4.0, 0.5, self.fg, 0.6);
            let rgb = if plugged { 0x30d158 } else if level <= 20 { 0xff453a } else { self.fg };
            self.fill(bx + 2.0, cy - 3.5, 18.0 * level as f32 / 100.0, 7.0, 1.5, rgb, 1.0);
        }
    }
}

impl App {
    /// Crea, rehace o quita la barra según la configuración.
    pub fn apply_top(&mut self) {
        let (scr, s) = (Self::screen(), self.dpi);
        let made = Some((self.cfg.top.clone(), self.cfg.blur, s, scr));
        if self.top_made == made {
            // Pudo cambiar el color o la opacidad.
            return self.top.iter_mut().filter_map(|t| t.bar.as_mut()).for_each(|b| b.dirty = true);
        }
        self.top_made = made;
        self.top = None;
        if self.cfg.top == "no" {
            return;
        }
        let bar = if self.cfg.top == "completa" { Pane::new((scr.right - scr.left) as f32, BAR * s) } else { None };
        if let Some(b) = &bar {
            let rc = RECT { bottom: scr.top + b.size.cy, ..scr };
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: b.hwnd, uEdge: ABE_TOP, rc, ..Default::default() };
            unsafe {
                SHAppBarMessage(ABM_NEW, &mut d);
                SHAppBarMessage(ABM_SETPOS, &mut d);
            }
        }
        // Después de la franja: entre ventanas siempre visibles, la última queda encima.
        let Some(island) = Pane::new(AREA.0 * s, AREA.1 * s) else { return };
        let glass = if bar.is_some() && self.cfg.blur { Glass::new().ok() } else { None };
        // Múltiplo de 4: la versión pequeña es un cuarto.
        let media = Media::new(island.hwnd, WM_MEDIA, (24.0 * s).ceil() as u32 * 4);
        self.top = Some(Top { bar, island, glass, media, texts: Texts::new(), hover: false, open: 0.0, born: Instant::now(), ticking: false, said: String::new() });
        self.draw_top();
    }

    pub fn top_windows(&self) -> impl Iterator<Item = HWND> {
        let t = self.top.as_ref();
        [t.and_then(|t| t.glass.as_ref()).map(|g| g.hwnd), t.and_then(|t| t.bar.as_ref()).map(|b| b.hwnd), t.map(|t| t.island.hwnd)].into_iter().flatten()
    }

    fn active_name(&mut self) -> String {
        let i = self.items.iter().position(|i| i.wins.contains(&self.active));
        i.map_or("Escritorio".into(), |i| self.name_of(i))
    }

    /// Una vez por segundo y al cambiar de ventana: solo redibuja si algo cambió.
    pub fn check_top(&mut self) {
        let name = self.active_name();
        let Some(t) = &mut self.top else { return };
        let said = format!("{name}{:?}{:?}", shell::clock(), shell::battery());
        if let Some(b) = t.bar.as_mut().filter(|_| t.said != said) {
            b.dirty = true;
        }
        t.said = said;
        if t.hover && !shell::under_mouse(t.island.hwnd) {
            t.hover = false;
        }
    }

    pub fn step_top(&mut self, dt: f32) -> bool {
        let Some(t) = &mut self.top else { return false };
        let goal = if t.hover { 1.0 } else { 0.0 };
        let old = t.open;
        t.open = if t.open < goal { (t.open + dt / 0.28).min(goal) } else { (t.open - dt / 0.2).max(goal) };
        t.island.dirty |= t.open != old;
        t.open != old
    }

    pub fn draw_top(&mut self) {
        if !self.top.as_ref().is_some_and(|t| t.island.dirty || t.bar.as_ref().is_some_and(|b| b.dirty)) {
            return;
        }
        let name = self.active_name();
        let Some(mut t) = self.top.take() else { return };
        if !self.fullscreen {
            if t.texts.len() > 60 {
                t.texts.clear();
            }
            let (scr, bg) = (Self::screen(), self.background());
            if let Some(b) = t.bar.as_mut().filter(|b| b.dirty) {
                let w = b.size.cx as f32 / self.dpi;
                b.paint(self, &mut t.texts, ink(bg), POINT { x: scr.left, y: scr.top }, |ui| ui.strip(w, &name, shell::battery(), bg));
                if let Some(g) = &t.glass {
                    g.place(b.hwnd, Rect { x: scr.left as f32, y: scr.top as f32, w: b.size.cx as f32, h: b.size.cy as f32 }, 0.0);
                }
            }
            if t.island.dirty {
                let song = t.media.song();
                let playing = song.as_ref().is_some_and(|s| s.playing);
                if playing != t.ticking {
                    t.ticking = playing;
                    // El ecualizador y el avance van a 8 cuadros por segundo, no a los del monitor.
                    unsafe {
                        if playing { SetTimer(Some(t.island.hwnd), 1, 120, None); } else { let _ = KillTimer(Some(t.island.hwnd), 1); }
                    }
                }
                let at = POINT { x: (scr.left + scr.right - t.island.size.cx) / 2, y: scr.top };
                let (e, secs) = (t.open, t.born.elapsed().as_secs_f32());
                t.island.paint(self, &mut t.texts, WHITE, at, |ui| ui.notch(song.as_deref(), e, secs));
            }
        }
        self.top = Some(t);
    }

    pub fn top_event(&mut self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(t) = &mut self.top else { return };
        let island = h == t.island.hwnd;
        let Some(p) = (if island { Some(&mut t.island) } else { t.bar.as_mut().filter(|b| b.hwnd == h) }) else { return };
        p.dirty = true;
        match msg {
            WM_MOUSEMOVE => {
                p.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                t.hover |= island;
            }
            WM_MOUSELEAVE => {
                p.mouse = (-1.0, -1.0);
                t.hover &= !island;
            }
            WM_MOUSEWHEEL if island => shell::keys(&[if (wp.0 >> 16) as i16 > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN }]),
            WM_LBUTTONUP => match p.hit() {
                Some((_, Do::Media(cmd))) => t.media.send(cmd),
                Some((r, Do::Seek)) => t.media.send(Cmd::Seek(((p.mouse.0 - r.x) / r.w).clamp(0.0, 1.0))),
                Some((_, Do::Keys(k))) => shell::keys(k),
                _ => {}
            },
            _ => {} // WM_TIMER y WM_MEDIA: basta con redibujar.
        }
    }
}
