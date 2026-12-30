//! Las ventanas de una app, en pequeño, al dejar el mouse sobre su icono: se elige a cuál entrar
//! o cuál cerrar. Las miniaturas son de Windows, están vivas y no se copian (como en `stage`).

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use windows::Win32::{Foundation::COLORREF, Graphics::Dwm::*, UI::Controls::MARGINS};

/// Una miniatura a tamaño completo, y lo que la rodea.
const THUMB: (f32, f32) = (212.0, 132.0);
const HEAD: f32 = 30.0;
const EDGE: f32 = 8.0;
const PAD: f32 = 8.0;
/// Entre el icono y el panel: por ahí pasa el mouse para llegar.
const GAP: f32 = 10.0;
const WAIT: Duration = Duration::from_millis(400);
const GRACE: Duration = Duration::from_millis(300);
/// Windows pinta las miniaturas con esquinas rectas, sin dejar recortarlas: el borde las sigue.
const ROUND: f32 = 1.5;

pub struct Glance {
    pub pane: Pane,
    /// Donde Windows dibuja las miniaturas: encima del panel, y los clics la atraviesan.
    stand: HWND,
    thumbs: Vec<(HWND, isize)>,
    /// Cuántas tenía la app: puede haber más de las que caben.
    all: usize,
    path: String,
    icon: Option<Rc<Img>>,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    card: Rect,
    /// Cada casilla y su miniatura, en medidas del panel.
    cells: Vec<(Rect, Rect)>,
    shown: f32,
    leaving: bool,
    away: Option<Instant>,
}

impl Drop for Glance {
    fn drop(&mut self) {
        for t in &self.thumbs {
            let _ = unsafe { DwmUnregisterThumbnail(t.1) };
        }
        let _ = unsafe { DestroyWindow(self.stand) };
    }
}

/// Cuántas columnas y filas, y a qué tamaño, para que quepan `n`.
fn grid(n: usize, (wide, high): (f32, f32), column: bool) -> (usize, usize, f32) {
    let mut last = (1, 1, 1.0);
    for k in [1.0, 0.8, 0.62, 0.48] {
        let most = |all: f32, one: f32| ((all / one) as usize).max(1);
        let (c, r) = (most(wide, THUMB.0 * k + 2.0 * EDGE), most(high, THUMB.1 * k + HEAD + EDGE));
        last = if column { (n.div_ceil(r).min(c), n.min(r), k) } else { (n.min(c), n.div_ceil(c).min(r), k) };
        if last.0 * last.1 >= n {
            break;
        }
    }
    last
}

impl App {
    /// La app bajo el mouse, si tiene varias ventanas que mostrar.
    fn glanced(&self) -> Option<usize> {
        let still = self.cfg.glance && self.hover && !self.dragging && self.hide == 0.0 && !self.fullscreen;
        self.hit().filter(|&i| still && self.items[i].kind == Kind::App && self.items[i].wins.len() > 1)
    }

    /// Mientras se ven, ese icono no necesita su nombre ni el dock se esconde.
    pub fn glancing(&self) -> bool {
        self.glance.as_ref().is_some_and(|g| !g.leaving)
    }

    fn open_glance(&mut self, i: usize) {
        let (scr, d, side) = (Self::screen(), self.dpi, self.vertical());
        // Un orden fijo: si fuera el de uso, cambiarían de sitio entre una vez y otra.
        let mut wins = self.items[i].wins.clone();
        wins.sort_by_key(|h| h.0 as isize);
        let slot = self.slot(wins[0]);
        let (sw, sh) = ((scr.right - scr.left) as f32 / d, (scr.bottom - scr.top) as f32 / d);
        let (cols, rows, k) = grid(wins.len(), if side { (sw * 0.6, sh - 60.0) } else { (sw - 60.0, sh * 0.6) }, side);
        // ponytail: con decenas de ventanas, las que no caben se alcanzan con clics en el icono.
        wins.truncate(cols * rows);
        let (tw, th) = (THUMB.0 * k, THUMB.1 * k);
        let (cw, ch) = (tw + 2.0 * EDGE, th + HEAD + EDGE);
        let (w, h) = (cols as f32 * cw + 2.0 * PAD, rows as f32 * ch + 2.0 * PAD);
        // La sombra no puede quedar sobre los iconos: les quitaría el mouse.
        let (mut l, mut r, mut b) = (AIR, AIR, AIR);
        match self.cfg.edge { Edge::Bottom => b = GAP - 2.0, Edge::Left => l = GAP - 2.0, Edge::Right => r = GAP - 2.0 }
        let size = SIZE { cx: ((w + l + r) * d) as i32, cy: ((h + AIR + b) * d) as i32 };
        let center = |a: i32, b: i32, len: f32, lo: i32, hi: i32| ((a + b) as f32 / 2.0 - len * d / 2.0).min(hi as f32 - (len + 8.0) * d).max(lo as f32 + 8.0 * d);
        let reach = self.margin() + self.pad + self.icon * self.cfg.zoom + GAP * d;
        let (x, y) = match self.cfg.edge {
            Edge::Bottom => (center(slot.left, slot.right, w, scr.left, scr.right), (self.pos.y + self.size.cy) as f32 - reach - h * d),
            Edge::Left => (self.pos.x as f32 + reach, center(slot.top, slot.bottom, h, scr.top, scr.bottom)),
            Edge::Right => ((self.pos.x + self.size.cx) as f32 - reach - w * d, center(slot.top, slot.bottom, h, scr.top, scr.bottom)),
        };
        let at = POINT { x: (x - l * d) as i32, y: (y - AIR * d) as i32 };
        // Lo de antes ya no puede salir en la foto de lo de atrás.
        if self.glance.take().is_some() {
            let _ = unsafe { DwmFlush() };
        }
        let liquid = self.behind(at, size);
        let icon = self.icon_of(i);
        let Ok(stand) = create_window(w!("DockitoGlass"), WS_EX_LAYERED | WS_EX_TRANSPARENT) else { return };
        let Some(mut pane) = Pane::new(w!("DockitoVistas"), size.cx as f32, size.cy as f32) else {
            let _ = unsafe { DestroyWindow(stand) };
            return;
        };
        (pane.fades, pane.alpha) = (true, 0.0);
        let mut g = Glance { pane, stand, thumbs: vec![], all: self.items[i].wins.len(), path: self.items[i].path.clone(), icon, liquid, texts: Texts::new(), at, card: Rect { x: l, y: AIR, w, h }, cells: vec![], shown: 0.0, leaving: false, away: None };
        unsafe {
            let _ = DwmExtendFrameIntoClientArea(stand, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
            let _ = SetLayeredWindowAttributes(stand, COLORREF(0), 255, LWA_ALPHA);
            for (n, &h) in wins.iter().enumerate() {
                let cell = Rect { x: l + PAD + (n % cols) as f32 * cw, y: AIR + PAD + (n / cols) as f32 * ch, w: cw, h: ch };
                let t = DwmRegisterThumbnail(stand, h).unwrap_or(0);
                let from = DwmQueryThumbnailSourceSize(t).unwrap_or_default();
                let (fw, fh) = (from.cx as f32, from.cy as f32);
                let k = if fw * fh > 0.0 { (tw / fw).min(th / fh).min(1.0 / d) } else { 0.0 };
                let (vw, vh) = (fw * k, fh * k);
                let view = Rect { x: cell.x + (cw - vw) / 2.0, y: cell.y + HEAD + (th - vh) / 2.0, w: vw, h: vh };
                let r = RECT { left: (view.x * d).round() as i32, top: (view.y * d).round() as i32, right: ((view.x + vw) * d).round() as i32, bottom: ((view.y + vh) * d).round() as i32 };
                let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_SOURCECLIENTAREAONLY | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, fVisible: true.into(), ..Default::default() };
                let _ = DwmUpdateThumbnailProperties(t, &props);
                g.thumbs.push((h, t));
                g.cells.push((cell, view));
            }
        }
        self.glance = Some(g);
    }

    pub fn step_glance(&mut self, dt: f32) -> bool {
        let over = self.glanced().map(|i| (i, self.items[i].path.clone()));
        let path = over.as_ref().map(|o| o.1.clone()).unwrap_or_default();
        if self.dwell.0 != path {
            self.dwell = (path, Some(Instant::now()));
        }
        let open = self.glancing();
        let mut busy = false;
        // Con uno a la vista, pasar al de al lado no hace esperar tanto.
        if let (Some((i, path)), Some(since)) = (&over, self.dwell.1) && !self.glance.as_ref().is_some_and(|g| !g.leaving && g.path == *path) {
            if since.elapsed() >= if open { WAIT / 4 } else { WAIT } {
                self.open_glance(*i);
            }
            busy = true;
        }
        // Se abrió o se cerró una mientras se miraban.
        if let Some(g) = self.glance.as_ref().filter(|g| !g.leaving) {
            match self.items.iter().position(|i| i.path == g.path && !i.wins.is_empty()) {
                Some(i) if self.items[i].wins.len() != g.all => {
                    let mouse = g.pane.mouse;
                    self.open_glance(i);
                    if let Some(g) = &mut self.glance {
                        (g.shown, g.pane.mouse) = (0.6, mouse);
                    }
                }
                Some(_) => {}
                None => self.hide_glance(),
            }
        }
        let full = self.fullscreen;
        let Some(g) = &mut self.glance else { return busy };
        let inside = g.pane.mouse.0 >= 0.0 || over.is_some_and(|o| o.1 == g.path);
        if inside && !full {
            g.away = None;
        } else if g.away.get_or_insert_with(Instant::now).elapsed() > GRACE {
            g.leaving = true;
        }
        let was = g.shown;
        g.shown = if g.leaving { g.shown - dt / 0.12 } else { g.shown + dt / 0.16 }.clamp(0.0, 1.0);
        if g.leaving && g.shown == 0.0 {
            self.glance = None;
            return true;
        }
        if g.shown != was {
            g.show(self.dpi);
        }
        busy || g.shown < 1.0 || g.away.is_some()
    }

    pub fn hide_glance(&mut self) {
        // Hasta que el mouse salga del icono y vuelva.
        self.dwell.1 = None;
        if let Some(g) = &mut self.glance {
            g.leaving = true;
        }
    }

    /// Windows no siempre avisa de que el mouse se fue; y los títulos cambian.
    pub fn tick_glance(&mut self) {
        if let Some(g) = &mut self.glance {
            if !shell::under_mouse(g.pane.hwnd) {
                g.pane.mouse = (-1.0, -1.0);
            }
            g.pane.dirty = true;
        }
    }

    pub fn draw_glance(&mut self) {
        let Some(mut g) = self.glance.take_if(|g| g.pane.dirty) else { return };
        let (d, l) = (self.dpi, self.crystal());
        // ponytail: la foto de atrás es la del momento en que sale, como en el boletín.
        let lens = Lens { opacity: l.opacity.max(0.6), ..l };
        let blur = self.cfg.glass[0] * d;
        let Glance { pane, thumbs, icon, liquid, texts, at, card, cells, shown, .. } = &mut g;
        let c = Rect { x: (card.x * d).round(), y: (card.y * d).round(), w: (card.w * d).round(), h: (card.h * d).round() };
        let (front, edge, bg) = (self.active, self.cfg.edge, ink(self.background()));
        let at = POINT { y: at.y + rise(*shown, d), ..*at };
        pane.paint(&self.cfg, d, texts, bg, at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![c], blur, lens);
            // Del lado del dock no cabe la sombra entera: que se apague, sin un corte.
            let (w, h) = (ui.c.w, ui.c.h);
            for y in 0..h {
                for x in 0..w {
                    let out = [c.x - x as f32, x as f32 + 1.0 - c.x - c.w, y as f32 + 1.0 - c.y - c.h].into_iter().fold(0.0, f32::max);
                    let room = match edge { Edge::Bottom => h as f32 - c.y - c.h, Edge::Left => c.x, Edge::Right => w as f32 - c.x - c.w };
                    let near = match edge { Edge::Bottom => h - 1 - y, Edge::Left => x, Edge::Right => w - 1 - x } as f32;
                    if out > 0.0 && near < room {
                        let p = &mut ui.c.px[(y * w + x) as usize];
                        *p = u32::from_ne_bytes(p.to_ne_bytes().map(|v| (v as f32 * near / room) as u8));
                    }
                }
            }
            for (i, ((h, _), (cell, view))) in thumbs.iter().zip(cells.iter()).enumerate() {
                let hot = ui.zone(cell.x, cell.y, cell.w, cell.h, Do::Hit(i));
                if hot {
                    ui.fill(cell.x, cell.y, cell.w, cell.h, 14.0, ui.fg, 0.14);
                }
                let cy = cell.y + HEAD / 2.0 + 1.0;
                if let Some(img) = icon {
                    let r = ui.px(cell.x + EDGE, cy - 8.0, 16.0, 16.0);
                    ui.c.image(img, r, 1.0);
                }
                let name = shell::title(*h);
                ui.fit(&name, cell.x + EDGE + 23.0, cy, 0.0, 12.0, if *h == front { 600 } else { 400 }, ui.fg, cell.w - 2.0 * EDGE - 23.0 - if hot { 26.0 } else { 0.0 });
                if hot {
                    let x = cell.x + cell.w - EDGE - 20.0;
                    let on = ui.zone(x, cy - 10.0, 20.0, 20.0, Do::Dismiss(i as u32));
                    ui.fill(x, cy - 10.0, 20.0, 20.0, 10.0, if on { 0xff453a } else { ui.fg }, if on { 1.0 } else { 0.16 });
                    ui.text("\u{e8bb}", x + 10.0, cy, 0.5, 8.0, 400, if on { 0xffffff } else { ui.fg });
                }
                if view.w > 0.0 {
                    let on = hot || *h == front;
                    ui.ring(view.x - 1.5, view.y - 1.5, view.w + 3.0, view.h + 3.0, ROUND + 1.5, if on { accent() } else { ui.fg }, if on { 1.0 } else { 0.18 }, if on { 2.0 } else { 1.0 });
                } else if let Some(img) = icon {
                    // Windows no tiene imagen de esa ventana.
                    let r = ui.px(cell.x + cell.w / 2.0 - 24.0, cell.y + HEAD + (cell.h - HEAD - EDGE) / 2.0 - 24.0, 48.0, 48.0);
                    ui.c.image(img, r, 0.9);
                }
            }
        });
        g.show(d);
        self.glance = Some(g);
    }

    pub fn glance_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(g) = self.glance.as_mut().filter(|g| !g.leaving) else { return };
        g.pane.dirty = true;
        g.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg != WM_LBUTTONUP {
            return;
        }
        match g.pane.hit() {
            Some((_, Do::Dismiss(i))) => {
                let h = g.thumbs[i as usize].0;
                let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            Some((_, Do::Hit(i))) => {
                let h = g.thumbs[i].0;
                self.hide_glance();
                self.act(Act::Focus(h));
            }
            _ => {}
        }
    }
}

/// Sube un poco al aparecer.
fn rise(shown: f32, d: f32) -> i32 {
    ((1.0 - shown).powi(2) * 10.0 * d) as i32
}

impl Glance {
    /// Panel y miniaturas, juntos, como van en este cuadro.
    fn show(&mut self, d: f32) {
        let at = POINT { y: self.at.y + rise(self.shown, d), ..self.at };
        self.pane.alpha = self.shown;
        self.pane.show(at, self.pane.size.cy);
        for t in &self.thumbs {
            let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: (self.shown * 255.0) as u8, ..Default::default() };
            let _ = unsafe { DwmUpdateThumbnailProperties(t.1, &props) };
        }
        let _ = unsafe { SetWindowPos(self.stand, Some(HWND_TOPMOST), at.x, at.y, self.pane.size.cx, self.pane.size.cy, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits() {
        assert_eq!(grid(3, (1860.0, 650.0), false), (3, 1, 1.0));
        assert_eq!(grid(3, (1150.0, 1020.0), true), (1, 3, 1.0));
        for n in 2..40 {
            for column in [false, true] {
                let (wide, high) = (1300.0, 460.0);
                let (c, r, k) = grid(n, (wide, high), column);
                assert!(c as f32 * (THUMB.0 * k + 2.0 * EDGE) <= wide && r as f32 * (THUMB.1 * k + HEAD + EDGE) <= high);
                assert!(c * r >= n.min(24), "{n} {column}: {c} {r}");
            }
        }
    }
}
