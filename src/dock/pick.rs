//! Una tarjeta de cristal con unas pocas opciones dibujadas: qué pantalla usar (Windows + P) y dónde poner la
//! ventana de delante (Windows + Z). Con el mouse, o con las flechas, Intro y Esc.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::tile::{self, COLS, PLACES};
use windows::Win32::{Devices::Display::*, Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute}};

const CELL: (f32, f32) = (104.0, 92.0);
const PAD: f32 = 14.0;
/// El dibujo de la pantalla en cada opción.
const MINI: (f32, f32) = (56.0, 36.0);

#[derive(Clone, Copy, PartialEq)]
pub enum What {
    /// Qué pantalla se usa.
    Screens,
    /// Dónde va esta ventana.
    Place(HWND),
}

pub struct Pick {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    size: (f32, f32),
    what: What,
    sel: usize,
    /// Lo que está puesto ahora, si se sabe.
    now: Option<usize>,
    /// Quién tenía el foco.
    before: HWND,
    shown: f32,
}

/// Lo que se le puede pedir a Windows, en el orden en que lo muestra él.
const SCREENS: [SET_DISPLAY_CONFIG_FLAGS; 4] = [SDC_TOPOLOGY_INTERNAL, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND, SDC_TOPOLOGY_EXTERNAL];

fn names(what: What) -> Vec<&'static str> {
    match what {
        What::Screens => vec![tr("Solo esta", "This one only"), tr("Duplicar", "Duplicate"), tr("Extender", "Extend"), tr("Solo la otra", "Other one only")],
        What::Place(_) => vec![
            tr("Izquierda", "Left"), tr("Derecha", "Right"), tr("Arriba", "Top"), tr("Abajo", "Bottom"), tr("Llenar", "Fill"), tr("Como estaba", "As it was"),
            tr("Arriba izq.", "Top left"), tr("Arriba der.", "Top right"), tr("Abajo izq.", "Bottom left"), tr("Abajo der.", "Bottom right"), tr("Dos a la vez", "Two at once"), tr("Cuatro a la vez", "Four at once"),
        ],
    }
}

pub fn places() -> Vec<&'static str> {
    names(What::Place(HWND::default()))
}

/// Cómo están las pantallas ahora, en el orden de `SCREENS`.
fn screens_now() -> Option<usize> {
    unsafe {
        let (mut np, mut nm) = (0, 0);
        GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut np, &mut nm).ok().ok()?;
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
        let mut now = DISPLAYCONFIG_TOPOLOGY_ID(0);
        QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), Some(&mut now)).ok().ok()?;
        [DISPLAYCONFIG_TOPOLOGY_INTERNAL, DISPLAYCONFIG_TOPOLOGY_CLONE, DISPLAYCONFIG_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTERNAL].iter().position(|t| *t == now)
    }
}

/// Las que se pueden acomodar en ese monitor, de la más reciente a la más vieja.
fn others(h: HWND) -> Vec<HWND> {
    let on = |h: HWND| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    shell::windows().into_iter().filter(|&w| w != h && !unsafe { IsIconic(w) }.as_bool() && resizes(w) && on(w) == on(h)).collect()
}

fn resizes(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 && IsWindowEnabled(h).as_bool() && !IsHungAppWindow(h).as_bool() }
}

fn bounds(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

/// La misma, con lo poco que algunas apps se corrigen solas: una terminal mide renglones enteros.
fn near(a: &RECT, b: &RECT) -> bool {
    [a.left - b.left, a.top - b.top, a.right - b.right, a.bottom - b.bottom].iter().all(|d| d.abs() <= 32)
}

/// La pone ahí, contando el borde que Windows no dibuja. Devuelve dónde quedó, si se dejó.
fn put(h: HWND, to: RECT) -> Option<RECT> {
    unsafe {
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let (all, mut seen) = (bounds(h), RECT::default());
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32).is_err() {
            seen = all;
        }
        let r = RECT { left: to.left - (seen.left - all.left), top: to.top - (seen.top - all.top), right: to.right + (all.right - seen.right), bottom: to.bottom + (all.bottom - seen.bottom) };
        SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).ok().map(|_| r)
    }
}

impl Pick {
    pub fn pane(&mut self) -> &mut Pane {
        &mut self.pane
    }
}

impl App {
    /// La abre; si ya estaba, pasa a la siguiente opción, como el de Windows.
    pub fn toggle_pick(&mut self, screens: bool) {
        if let Some(p) = self.pick.as_mut().filter(|p| screens == (p.what == What::Screens)) {
            p.sel = (p.sel + 1) % names(p.what).len();
            p.pane.dirty = true;
            return;
        }
        let before = unsafe { GetForegroundWindow() };
        let what = if screens { What::Screens } else { What::Place(before) };
        if !screens && !(resizes(before) && shell::windows().contains(&before)) {
            return self.pick_says(tr("Esa ventana no deja cambiar su tamaño", "That window cannot be resized"));
        }
        self.pick = None;
        self.close_panels();
        let n = names(what).len();
        let cols = n.min(COLS);
        let size = (cols as f32 * CELL.0 + 2.0 * PAD, n.div_ceil(cols) as f32 * CELL.1 + 2.0 * PAD);
        // Donde está la ventana, o en la pantalla principal.
        let (scr, d) = (if screens { Self::screen() } else { visit::area(unsafe { MonitorFromWindow(before, MONITOR_DEFAULTTONEAREST) }).rcMonitor }, self.dpi);
        let all = SIZE { cx: ((size.0 + 2.0 * AIR) * d) as i32, cy: ((size.1 + 2.0 * AIR) * d) as i32 };
        let at = POINT { x: (scr.left + scr.right - all.cx) / 2, y: (scr.top + scr.bottom - all.cy) / 2 };
        let liquid = self.behind(at, all);
        let Some(mut pane) = Pane::new(w!("DockitoElegir"), all.cx as f32, all.cy as f32) else { return };
        (pane.fades, pane.lingers, pane.alpha) = (true, true, 0.0);
        let hwnd = pane.hwnd;
        unsafe {
            // Con el foco llegan las teclas, y se cierra sola al hacer clic en otra parte.
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        let now = if screens { screens_now() } else { None };
        self.pick = Some(Pick { pane, liquid, texts: Texts::new(), at, size, what, sel: now.unwrap_or(0), now, before, shown: 0.0 });
        self.draw_pick();
        shell::focus(hwnd);
        let _ = unsafe { SetFocus(Some(hwnd)) };
    }

    pub fn step_pick(&mut self, dt: f32) -> bool {
        let Some(p) = self.pick.as_mut().filter(|p| p.shown < 1.0) else { return false };
        p.shown = (p.shown + dt / 0.14).min(1.0);
        p.pane.alpha = p.shown;
        if !p.pane.dirty {
            p.pane.show(p.at, p.pane.size.cy);
        }
        true
    }

    pub fn draw_pick(&mut self) {
        let Some(mut p) = self.pick.take_if(|p| p.pane.dirty) else { return };
        let d = self.dpi;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (p.size.0 * d).round(), h: (p.size.1 * d).round() };
        let (lens, blur, at, liquid) = (self.crystal(), self.cfg.glass[0] * d, p.at, &mut p.liquid);
        let (what, sel, now) = (p.what, p.sel, p.now);
        p.pane.paint(&self.cfg, d, &mut p.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            ui.choices(what, sel, now);
        });
        self.pick = Some(p);
    }

    pub fn pick_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(p) = &mut self.pick else { return };
        p.pane.dirty = true;
        let n = names(p.what).len();
        match msg {
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE && unsafe { GetForegroundWindow() } != p.pane.hwnd => self.pick = None,
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_ESCAPE => self.leave_pick(),
                VK_RETURN | VK_SPACE => {
                    let i = p.sel;
                    self.picked(i);
                }
                VK_RIGHT | VK_TAB => p.sel = (p.sel + 1) % n,
                VK_LEFT => p.sel = (p.sel + n - 1) % n,
                VK_UP | VK_DOWN if n > COLS => p.sel = (p.sel + COLS) % n,
                _ => {}
            },
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                p.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                if let Some((_, Do::Hit(i))) = p.pane.hit() {
                    p.sel = i;
                    if msg == WM_LBUTTONUP {
                        self.picked(i);
                    }
                }
            }
            WM_MOUSELEAVE => p.pane.mouse = (-1.0, -1.0),
            _ => {}
        }
    }

    /// Se cierra y le devuelve el turno a la ventana de antes.
    fn leave_pick(&mut self) {
        if let Some(p) = self.pick.take() {
            let _ = unsafe { SetForegroundWindow(p.before) };
        }
    }

    fn picked(&mut self, i: usize) {
        let Some(what) = self.pick.as_ref().map(|p| p.what) else { return };
        self.leave_pick();
        match what {
            What::Place(h) => self.place_window(h, i),
            What::Screens => {
                // Windows tarda un par de segundos en cambiar, y mientras tanto el dock no puede quedarse quieto.
                let me = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    if unsafe { SetDisplayConfig(None, None, SDC_APPLY | SCREENS[i]) } != 0 {
                        shell::toast(HWND(me as *mut _), WM_NEWS, tr("No hay otra pantalla", "There is no other display"), tr("Conéctala y prueba otra vez.", "Connect it and try again."));
                    }
                });
            }
        }
    }

    /// Pone esa ventana, y las que le siguen si la opción es para varias, en su parte de la pantalla.
    pub fn place_window(&mut self, h: HWND, i: usize) {
        let parts = PLACES[i];
        if parts.is_empty() {
            // Como estaba antes de acomodarla la primera vez.
            if let Some((was, zoomed, _)) = self.placed.remove(&(h.0 as isize)) {
                unsafe {
                    let _ = SetWindowPos(h, None, was.left, was.top, was.right - was.left, was.bottom - was.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    if zoomed {
                        let _ = ShowWindow(h, SW_MAXIMIZE);
                    }
                }
            }
            return;
        }
        let w = visit::area(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }).rcWork;
        let gap = (6.0 * self.dpi) as i32;
        let mut all = vec![h];
        if parts.len() > 1 {
            all.extend(others(h));
        }
        let mut stuck = false;
        for (&h, &p) in all.iter().zip(parts) {
            let (left, top, right, bottom) = tile::spot((w.left, w.top, w.right, w.bottom), p, gap);
            let zoomed = unsafe { IsZoomed(h) }.as_bool();
            if zoomed {
                // Lo que se guarda es donde estaría sin maximizar: a eso se vuelve antes de maximizarla otra vez.
                let _ = unsafe { ShowWindow(h, SW_RESTORE) };
            }
            let old = bounds(h);
            // Si la movió el usuario desde la última vez, lo de ahora es lo suyo.
            let (was, big) = self.placed.get(&(h.0 as isize)).filter(|o| near(&o.2, &old)).map_or((old, zoomed), |o| (o.0, o.1));
            match put(h, RECT { left, top, right, bottom }) {
                Some(now) => _ = self.placed.insert(h.0 as isize, (was, big, now)),
                None => stuck = true,
            }
        }
        self.placed.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as *mut _))) }.as_bool());
        if stuck {
            self.pick_says(tr("Esa app corre como administrador: Windows no deja moverla", "That app runs as administrator: Windows does not let it be moved"));
        }
    }

    fn pick_says(&mut self, t: &str) {
        if !self.isle_says("\u{e737}", 0xff9f0a, tr("No se pudo acomodar", "Could not be arranged"), t, false) {
            shell::toast(self.hwnd, WM_NEWS, tr("No se pudo acomodar", "Could not be arranged"), t);
        }
    }
}

impl Ui<'_> {
    fn choices(&mut self, what: What, sel: usize, now: Option<usize>) {
        let all = names(what);
        for (i, name) in all.iter().enumerate() {
            let (x, y) = (AIR + PAD + (i % COLS) as f32 * CELL.0, AIR + PAD + (i / COLS) as f32 * CELL.1);
            self.zone(x, y, CELL.0, CELL.1, Do::Hit(i));
            let on = i == sel;
            if on {
                self.fill(x + 3.0, y + 3.0, CELL.0 - 6.0, CELL.1 - 6.0, 16.0, accent(), 1.0);
            }
            let fg = if on { ink(accent()) } else { self.fg };
            let (mx, my) = (x + (CELL.0 - MINI.0) / 2.0, y + 16.0);
            match what {
                What::Screens => {
                    // Las dos pantallas: llenas las que se usan; iguales si muestran lo mismo.
                    let lit = [[true, false], [true, true], [true, true], [false, true]][i];
                    for (k, lit) in lit.into_iter().enumerate() {
                        let sx = mx + k as f32 * 30.0;
                        self.ring(sx, my + 6.0, 26.0, 19.0, 4.0, fg, 0.9, 1.5);
                        if lit {
                            self.fill(sx + 3.5, my + 9.5, 19.0, 12.0, 2.0, fg, 0.85);
                        }
                        self.fill(sx + 8.0, my + 28.0, 10.0, 2.0, 1.0, fg, 0.9);
                    }
                    if i == 2 {
                        self.text("\u{e76c}", mx + 28.0, my + 15.5, 0.5, 7.0, 700, fg);
                    }
                }
                What::Place(_) if PLACES[i].is_empty() => self.text("\u{e7a7}", mx + MINI.0 / 2.0, my + MINI.1 / 2.0, 0.5, 20.0, 400, fg),
                What::Place(_) => {
                    self.ring(mx, my, MINI.0, MINI.1, 6.0, fg, 0.55, 1.5);
                    for p in PLACES[i] {
                        let (w, h) = (MINI.0 - 6.0, MINI.1 - 6.0);
                        self.fill(mx + 3.0 + w * p.0 + 0.75, my + 3.0 + h * p.1 + 0.75, w * p.2 - 1.5, h * p.3 - 1.5, 3.0, fg, 0.85);
                    }
                }
            }
            self.fit(name, x + CELL.0 / 2.0, y + 69.0, 0.5, 12.0, if on { 600 } else { 400 }, fg, CELL.0 - 12.0);
            if now == Some(i) {
                self.fill(x + CELL.0 / 2.0 - 2.0, y + 80.0, 4.0, 4.0, 2.0, fg, 0.9);
            }
        }
    }
}
