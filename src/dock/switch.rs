//! Cambio de app con Alt + Tab, como el de macOS: una fila con un icono por
//! app, y al soltar Alt se pasa a la elegida.

use super::{settings::*, top::Pane, *};

const PAD: f32 = 18.0;
/// Aire entre un icono y el borde de su celda.
const EDGE: f32 = 12.0;
const NAME: f32 = 26.0;
/// Alrededor, para la sombra.
const AIR: f32 = 26.0;

/// Atajos fijos y los que solo existen con el panel abierto.
pub const NEXT: usize = 2;
const PREV: usize = 3;
const SAME: usize = 4;
const HELD: [(usize, VIRTUAL_KEY); 3] = [(5, VK_ESCAPE), (6, VK_LEFT), (7, VK_RIGHT)];

pub struct Switch {
    pub pane: Pane,
    glass: Option<Glass>,
    texts: Texts,
    apps: Vec<(String, Option<Rc<Img>>, HWND)>,
    sel: usize,
    /// Por dónde va el recuadro que marca la elegida.
    at: f32,
    icon: f32,
    /// 0 invisible, 1 del todo a la vista.
    shown: f32,
    born: Instant,
    leaving: bool,
    cursor: POINT,
}

impl App {
    /// Con algo a pantalla completa, Alt + Tab vuelve a ser el de Windows: el
    /// panel no puede dibujarse encima de un juego.
    pub fn hotkeys(&self) {
        let on = self.cfg.switch && !self.fullscreen;
        unsafe {
            let hwnd = Some(self.hwnd);
            for id in [NEXT, PREV, SAME] {
                let _ = UnregisterHotKey(hwnd, id as i32);
            }
            if on {
                let _ = RegisterHotKey(hwnd, NEXT as i32, MOD_ALT, VK_TAB.0 as u32);
                let _ = RegisterHotKey(hwnd, PREV as i32, MOD_ALT | MOD_SHIFT, VK_TAB.0 as u32);
                // La tecla que está encima de Tab, sea cual sea el idioma del teclado.
                let _ = RegisterHotKey(hwnd, SAME as i32, MOD_ALT, MapVirtualKeyW(0x29, MAPVK_VSC_TO_VK));
            }
        }
    }

    pub fn hotkey(&mut self, id: usize) {
        // Sin otra tecla de por medio, soltar Alt abriría el menú de la app de delante.
        shell::keys(&[VIRTUAL_KEY(0xe8)]);
        match id {
            NEXT | 7 => self.switch_apps(1),
            PREV | 6 => self.switch_apps(-1),
            SAME => {
                let fg = unsafe { GetForegroundWindow() };
                if let Some(&[_, .., last]) = self.items.iter().map(|i| i.wins.as_slice()).find(|w| w.contains(&fg)) {
                    self.focus(last);
                }
            }
            _ => self.leave_switch(false),
        }
    }

    fn switch_apps(&mut self, step: isize) {
        if let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) {
            s.sel = (s.sel as isize + step).rem_euclid(s.apps.len() as isize) as usize;
            s.pane.dirty = true;
            return;
        }
        self.refresh();
        // La lista del dock tiene su propio orden; aquí manda la última que se usó.
        let recent = shell::windows();
        let place = |i: &Item| recent.iter().position(|w| i.wins.contains(w)).unwrap_or(usize::MAX);
        let mut order: Vec<usize> = (0..self.items.len()).filter(|&i| !self.items[i].wins.is_empty()).collect();
        order.sort_by_key(|&i| place(&self.items[i]));
        if order.is_empty() {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        let here = self.items[order[0]].wins.contains(&fg);
        let n = order.len();
        // Desde el escritorio, la primera ya es otra app.
        let sel = if here || step < 0 { step.rem_euclid(n as isize) as usize } else { 0 };
        let apps: Vec<_> = order.into_iter().map(|i| (self.name_of(i), self.icon_of(i), self.items[i].wins[0])).collect();
        let (scr, dpi) = (Self::screen(), self.dpi);
        let wide = (scr.right - scr.left) as f32 / dpi * 0.92 - 2.0 * PAD;
        // Los iconos son los del dock, ya cargados: más grandes se verían borrosos.
        let icon = (self.icon_px as f32 / dpi).clamp(56.0, 96.0).min(wide / n as f32 - 2.0 * EDGE).max(16.0);
        let cell = icon + 2.0 * EDGE;
        let size = (n as f32 * cell + 2.0 * (PAD + AIR), cell + NAME + 2.0 * (PAD + AIR));
        let Some(pane) = Pane::new(w!("DockitoCambiar"), size.0 * dpi, size.1 * dpi) else { return };
        let mut cursor = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut cursor);
            for (id, key) in HELD {
                let _ = RegisterHotKey(Some(self.hwnd), id as i32, MOD_ALT, key.0 as u32);
            }
        }
        let glass = if self.cfg.blur { Glass::new().ok() } else { None };
        self.switch = Some(Switch { pane, glass, texts: Texts::new(), apps, sel, at: sel as f32, icon, shown: 0.0, born: Instant::now(), leaving: false, cursor });
    }

    fn leave_switch(&mut self, go: bool) {
        let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) else { return };
        s.leaving = true;
        let h = s.apps[s.sel].2;
        for (id, _) in HELD {
            let _ = unsafe { UnregisterHotKey(Some(self.hwnd), id as i32) };
        }
        if go {
            self.focus(h);
        }
    }

    pub fn step_switch(&mut self, dt: f32) -> bool {
        if self.switch.as_ref().is_some_and(|s| !s.leaving) && unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 {
            self.leave_switch(true);
        }
        let Some(s) = &mut self.switch else { return false };
        // Un toque rápido cambia de app sin que el panel llegue a verse.
        if !s.leaving && s.born.elapsed() < Duration::from_millis(110) {
            return true;
        }
        let before = (s.shown, s.at);
        s.shown = (s.shown + if s.leaving { -dt / 0.16 } else { dt / 0.09 }).clamp(0.0, 1.0);
        let far = s.sel as f32 - s.at;
        // Al dar la vuelta de la última a la primera cruzaría todo el panel: ahí salta.
        s.at = if far.abs() < 0.004 || far.abs() > 2.5 { s.sel as f32 } else { s.at + far * (1.0 - (-dt * 26.0).exp()) };
        s.pane.dirty |= before != (s.shown, s.at);
        if s.leaving && s.shown == 0.0 {
            self.switch = None;
        }
        self.switch.is_some()
    }

    pub fn draw_switch(&mut self) {
        let Some(mut s) = self.switch.take_if(|s| s.pane.dirty && s.shown > 0.0) else { return };
        let (scr, dpi, bg) = (Self::screen(), self.dpi, self.background());
        let size = s.pane.size;
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: (scr.top + scr.bottom - size.cy) / 2 };
        let alpha = if s.glass.is_some() { self.cfg.opacity.min(0.75) } else { 0.94 };
        let look = Look { bg, alpha, shown: s.shown, at: s.at, sel: s.sel, icon: s.icon, w: size.cx as f32 / dpi, h: size.cy as f32 / dpi };
        s.pane.paint(self, &mut s.texts, ink(bg), at, size.cy, |ui| ui.switcher(&s.apps, &look));
        if s.leaving {
            s.glass = None; // El vidrio no sabe desvanecerse.
        } else if let Some(g) = &s.glass {
            let r = Rect { x: at.x as f32 + AIR * dpi, y: at.y as f32 + AIR * dpi, w: size.cx as f32 - 2.0 * AIR * dpi, h: size.cy as f32 - 2.0 * AIR * dpi };
            g.place(s.pane.hwnd, r, 24.0 * dpi);
        }
        self.switch = Some(s);
    }

    pub fn switch_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) else { return };
        s.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        // Que el panel aparezca debajo del mouse no cuenta como moverlo.
        let moved = p != std::mem::replace(&mut s.cursor, p);
        if let Some((_, Do::Hit(i))) = s.pane.hit().filter(|_| moved || msg == WM_LBUTTONUP) {
            s.pane.dirty |= s.sel != i;
            s.sel = i;
            if msg == WM_LBUTTONUP {
                self.leave_switch(true);
            }
        }
    }
}

struct Look {
    bg: u32,
    alpha: f32,
    shown: f32,
    at: f32,
    sel: usize,
    icon: f32,
    w: f32,
    h: f32,
}

impl Ui<'_> {
    fn switcher(&mut self, apps: &[(String, Option<Rc<Img>>, HWND)], l: &Look) {
        let (x, y, w, h) = (AIR, AIR, l.w - 2.0 * AIR, l.h - 2.0 * AIR);
        self.a = l.shown;
        for i in 0..11 {
            let e = 2.0 * i as f32 + 1.0;
            self.fill(x - e, y - e + 5.0, w + 2.0 * e, h + 2.0 * e - 5.0, 24.0 + e, 0x000000, 0.022);
        }
        self.fill(x, y, w, h, 24.0, l.bg, l.alpha);
        self.ring(x, y, w, h, 24.0, self.fg, 0.16, 1.0);
        let cell = l.icon + 2.0 * EDGE;
        let (left, top) = (x + PAD, y + PAD);
        // Sin redondear a píxeles: al deslizarse daría saltos.
        let s = self.s;
        let r = Rect { x: (left + l.at * cell) * s, y: top * s, w: cell * s, h: cell * s };
        self.c.rrect(r, 16.0 * s, self.fg, 0.16 * self.a, 0.0);
        for (i, (name, icon, _)) in apps.iter().enumerate() {
            let cx = left + i as f32 * cell;
            self.zone(cx, top, cell, cell, Do::Hit(i));
            let r = self.px(cx + EDGE, top + EDGE, l.icon, l.icon);
            match icon {
                Some(img) => self.c.image(img, r, self.a),
                None => self.c.rrect(r, l.icon * 0.22 * s, self.fg, 0.3 * self.a, 0.0),
            }
            if i == l.sel {
                // El nombre puede ser más ancho que su celda, pero no salirse del panel.
                let half = (self.mask(name, 14.0, 500).w as f32 / s / 2.0).min(w / 2.0 - 12.0);
                let mid = (cx + cell / 2.0).clamp(x + 12.0 + half, x + w - 12.0 - half);
                self.fit(name, mid, top + cell + NAME / 2.0 + 4.0, 0.5, 14.0, 500, self.fg, w - 24.0);
            }
        }
    }
}
