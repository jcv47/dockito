//! El organizador, como el Stage Manager de macOS: la app que se usa queda sola en el centro y las
//! demás esperan a un lado, en pequeño. Lo pequeño lo dibuja Windows con la imagen que ya tiene de
//! cada ventana, así que aquí no se copia ni se guarda ninguna.
//!
//! Las que esperan están minimizadas, no movidas: si Dockito falla, todo sigue en la barra y donde
//! estaba.

use super::{settings::*, top::Pane, *};
use windows::Win32::{Foundation::{COLORREF, HANDLE}, Graphics::Dwm::*, UI::Controls::MARGINS};

/// Lo que ocupa la columna, y lo que cabe en ella cada app.
const STRIP: f32 = 190.0;
const CARD: (f32, f32) = (146.0, 92.0);
const GAP: f32 = 30.0;
const SECS: f32 = 0.34;

struct Card {
    /// La que se ve, primero.
    wins: Vec<HWND>,
    name: String,
    icon: Option<Rc<Img>>,
    thumb: isize,
    /// Dónde estaba.
    full: Rect,
    from: Rect,
    at: Rect,
    born: Instant,
    t: f32,
    /// Va de vuelta al centro; y desde cuándo está ya la ventana de verdad.
    leaving: bool,
    back: Option<Instant>,
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = unsafe { DwmUnregisterThumbnail(self.thumb) };
    }
}

pub struct Stage {
    /// Donde Windows dibuja: toda la pantalla, pero los clics la atraviesan.
    stand: HWND,
    pane: Pane,
    /// Una raya en el borde, para sacar la columna cuando la tapa una ventana.
    edge: Pane,
    texts: Texts,
    cards: Vec<Card>,
    hide: f32,
    covered: bool,
    peek: bool,
    away: bool,
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.cards.clear();
        let _ = unsafe { DestroyWindow(self.stand) };
    }
}

pub fn rect(r: RECT) -> Rect {
    Rect { x: r.left as f32, y: r.top as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 }
}

/// Sin esto, Windows toma por un juego a pantalla completa lo que la ocupa entera, y el dock se aparta.
pub fn polite(h: HWND) {
    let _ = unsafe { SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(std::ptr::without_provenance_mut(1)))) };
}

/// Donde Windows dibuja las miniaturas: ocupa `scr`, no se ve y los clics la atraviesan.
pub fn stand(scr: RECT) -> Option<HWND> {
    let stand = create_window(w!("DockitoGlass"), WS_EX_LAYERED | WS_EX_TRANSPARENT).ok()?;
    unsafe {
        // Toda de vidrio: lo que no tiene miniatura no se ve.
        let _ = DwmExtendFrameIntoClientArea(stand, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
        let _ = SetLayeredWindowAttributes(stand, COLORREF(0), 255, LWA_ALPHA);
        polite(stand);
        let _ = SetWindowPos(stand, None, scr.left, scr.top, scr.right - scr.left, scr.bottom - scr.top, SWP_NOACTIVATE | SWP_NOZORDER);
    }
    Some(stand)
}

/// Entre dos sitios, frenando al llegar.
pub fn between(a: Rect, b: Rect, t: f32) -> Rect {
    let k = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    Rect { x: mix(a.x, b.x), y: mix(a.y, b.y), w: mix(a.w, b.w), h: mix(a.h, b.h) }
}

/// El sitio de cada una en la columna: centradas, sin deformarse.
fn spots(sizes: &[(f32, f32)], area: Rect, d: f32) -> Vec<Rect> {
    let step = (CARD.1 + GAP) * d;
    let top = area.y + (area.h - sizes.len() as f32 * step + GAP * d) / 2.0;
    sizes.iter().enumerate().map(|(i, &(w, h))| {
        let k = (CARD.0 * d / w.max(1.0)).min(CARD.1 * d / h.max(1.0));
        let (w, h) = (w * k, h * k);
        Rect { x: area.x + (area.w - w) / 2.0, y: top + i as f32 * step + (CARD.1 * d - h) / 2.0, w, h }
    }).collect()
}

/// Los ajustes de Dockito van por encima de todo esto: ni apartan ni se apartan.
fn own(h: HWND) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p == std::process::id()
}

fn iconic(h: HWND) -> bool {
    unsafe { IsIconic(h) }.as_bool()
}

fn restore(h: HWND) {
    motion::transitions(h, false);
    let _ = unsafe { ShowWindowAsync(h, SW_RESTORE) };
}

impl App {
    fn strip(&self) -> Rect {
        let (scr, w) = (rect(Self::screen()), STRIP * self.dpi);
        // Del otro lado, si a la izquierda está el dock.
        let x = if self.cfg.edge == Edge::Left { scr.x + scr.w - w } else { scr.x };
        Rect { x, w, ..scr }
    }

    fn stage_open(&mut self) -> Option<()> {
        if self.stage.is_none() {
            let (scr, s, d) = (Self::screen(), self.strip(), self.dpi);
            let stand = stand(scr)?;
            let panes = (Pane::new(w!("DockitoEscena"), s.w, s.h), Pane::new(w!("DockitoEscena"), d.max(1.0), s.h));
            let (Some(pane), Some(mut edge)) = panes else {
                let _ = unsafe { DestroyWindow(stand) };
                return None;
            };
            let mut texts = Texts::new();
            let x = if s.x as i32 == scr.left { scr.left } else { scr.right - edge.size.cx };
            // Lo justo para que reciba el mouse.
            edge.paint(&self.cfg, d, &mut texts, 0, POINT { x, y: scr.top }, i32::MAX, |ui| ui.c.px.fill(0x01000000));
            let _ = unsafe { ShowWindow(edge.hwnd, SW_HIDE) };
            self.stage = Some(Stage { stand, pane, edge, texts, cards: vec![], hide: 0.0, covered: false, peek: false, away: true });
        }
        Some(())
    }

    /// Cambió la ventana de delante, o alguna se abrió o cerró.
    pub fn stage_sync(&mut self) {
        if !self.cfg.stage || self.change.is_some() {
            return self.stage_end();
        }
        let scr = Self::screen();
        let front = unsafe { GetForegroundWindow() };
        let quiet = self.fullscreen || self.game.is_some() || shell::covers(front, scr);
        if let Some(s) = &mut self.stage {
            let hidden = quiet || s.cards.is_empty();
            // Volver a mostrarla le toca a `stage_place`.
            if hidden && !std::mem::replace(&mut s.away, true) {
                for h in [s.stand, s.pane.hwnd, s.edge.hwnd] {
                    let _ = unsafe { ShowWindow(h, SW_HIDE) };
                }
            }
            s.pane.dirty = true;
        }
        if quiet || self.stage_open().is_none() {
            return;
        }
        if self.stage.as_ref().is_some_and(|s| s.away) {
            self.stage_place();
        }
        let strip = self.strip();
        let Some(s) = &mut self.stage else { return };
        // Las que se abrieron por otro lado, o ya se cerraron. Minimizar tarda un momento.
        s.cards.retain_mut(|c| {
            c.wins.retain(|&w| unsafe { IsWindow(Some(w)) }.as_bool() && (c.leaving || iconic(w) || c.born.elapsed() < Duration::from_secs(1)));
            !c.wins.is_empty()
        });
        let main = unsafe { GetAncestor(front, GA_ROOTOWNER) };
        let shown = motion::bounds(main);
        s.covered = shown.map(rect).is_some_and(|r| self.items.iter().any(|i| i.wins.contains(&main)) && r.x < strip.x + strip.w && r.x + r.w > strip.x);
        if s.cards.iter().any(|c| c.leaving) || shown.is_none() || own(main) {
            return;
        }
        if let Some(item) = self.items.iter().position(|i| i.wins.contains(&main)) && unsafe { MonitorFromWindow(main, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) } {
            self.stow(&self.items[item].wins.clone(), 0);
        }
    }

    /// Aparta a la columna todo lo que esté a la vista, menos `but`.
    fn stow(&mut self, but: &[HWND], place: usize) {
        let here = unsafe { MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut new = vec![];
        for (i, item) in self.items.iter().enumerate() {
            let waits = |h: &HWND| {
                let ex = WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(*h, GWL_EXSTYLE) } as u32);
                // Lo que siempre va encima, como un video flotante, no estorba.
                !but.contains(h) && !own(*h) && !ex.contains(WS_EX_TOPMOST) && motion::bounds(*h).is_some() && unsafe { MonitorFromWindow(*h, MONITOR_DEFAULTTONEAREST) } == here
            };
            let wins: Vec<HWND> = item.wins.iter().copied().filter(waits).collect();
            // Las que ya van de camino siguen a la vista un instante.
            if wins.is_empty() || self.stage.iter().flat_map(|s| &s.cards).any(|c| c.wins.contains(&wins[0])) {
                continue;
            }
            new.push((i, wins));
        }
        for (i, wins) in new {
            let (name, icon) = (self.name_of(i), self.icon_of(i));
            let Some(s) = &mut self.stage else { return };
            let full = motion::bounds(wins[0]).map(rect).unwrap_or_default();
            let thumb = unsafe { DwmRegisterThumbnail(s.stand, wins[0]) }.unwrap_or(0);
            let c = Card { wins, name, icon, thumb, full, from: full, at: full, born: Instant::now(), t: 0.0, leaving: false, back: None };
            s.cards.insert(place.min(s.cards.len()), c);
        }
        self.stage_place();
        let _ = unsafe { DwmFlush() };
        let Some(s) = &self.stage else { return };
        for &w in s.cards.iter().filter(|c| c.t == 0.0 && !c.leaving).flat_map(|c| &c.wins) {
            motion::transitions(w, false);
            let _ = unsafe { ShowWindowAsync(w, SW_SHOWMINNOACTIVE) };
        }
    }

    /// Si esa ventana espera en la columna, vuelve al centro y la de ahora toma su sitio.
    pub fn stage_bring(&mut self, h: HWND) -> bool {
        let Some(s) = self.stage.as_mut().filter(|s| !s.away) else { return false };
        let Some(i) = s.cards.iter().position(|c| !c.leaving && c.wins.contains(&h)) else { return false };
        let c = &mut s.cards[i];
        // La que se pidió queda delante.
        c.wins.sort_by_key(|w| *w != h);
        (c.from, c.t, c.leaving) = (c.at, 0.0, true);
        s.peek = false;
        let but = c.wins.clone();
        self.stow(&but, i);
        true
    }

    /// Dónde estaba la que espera en la columna.
    pub fn stage_spot(&self, h: HWND) -> Option<Rect> {
        let c = self.stage.iter().flat_map(|s| &s.cards).find(|c| c.wins.contains(&h))?;
        if c.wins[0] == h {
            return Some(c.full);
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe { GetWindowPlacement(h, &mut p) }.ok()?;
        Some(rect(p.rcNormalPosition))
    }

    /// Con todas las ventanas a la vista, la columna sobra.
    pub fn stage_aside(&self, aside: bool) {
        for s in self.stage.iter().filter(|s| !s.away) {
            for h in [s.stand, s.pane.hwnd] {
                let _ = unsafe { ShowWindow(h, if aside { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
            }
        }
    }

    pub fn stage_holds(&self, h: HWND) -> bool {
        self.stage.iter().flat_map(|s| &s.cards).any(|c| c.wins.contains(&h))
    }

    /// Todo vuelve a donde estaba.
    pub fn stage_end(&mut self) {
        let Some(s) = self.stage.take() else { return };
        let front = unsafe { GetForegroundWindow() };
        s.cards.iter().rev().flat_map(|c| c.wins.iter().rev()).filter(|w| iconic(**w)).for_each(|&w| restore(w));
        if !s.cards.is_empty() && !iconic(front) {
            shell::focus(front);
        }
    }

    /// Pone cada miniatura donde va en este cuadro.
    fn stage_place(&mut self) {
        let (strip, scr, d) = (self.strip(), Self::screen(), self.dpi);
        let left = strip.x as i32 == scr.left;
        let under = self.glass.as_ref().map_or(self.hwnd, |g| g.hwnd);
        let Some(s) = &mut self.stage else { return };
        if s.cards.is_empty() {
            return;
        }
        if std::mem::replace(&mut s.away, false) {
            unsafe {
                let _ = SetWindowPos(s.stand, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        let most = ((strip.h / d - 160.0) / (CARD.1 + GAP)).max(1.0) as usize;
        let staying: Vec<usize> = (0..s.cards.len()).filter(|&i| !s.cards[i].leaving).collect();
        let sizes: Vec<_> = staying.iter().take(most).map(|&i| (s.cards[i].full.w, s.cards[i].full.h)).collect();
        let out = s.hide * strip.w * if left { -1.0 } else { 1.0 };
        let spots = spots(&sizes, Rect { x: strip.x + out, ..strip }, d);
        for (i, c) in s.cards.iter_mut().enumerate() {
            let slot = staying.iter().position(|&k| k == i).and_then(|k| spots.get(k)).copied();
            let goal = if c.leaving { Some(c.full) } else { slot };
            c.at = goal.map_or(c.at, |g| between(c.from, g, c.t));
            let r = RECT { left: c.at.x as i32 - scr.left, top: c.at.y as i32 - scr.top, right: (c.at.x + c.at.w) as i32 - scr.left, bottom: (c.at.y + c.at.h) as i32 - scr.top };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: r,
                opacity: 255,
                // ponytail: las que no caben no se ven; siguen en el dock.
                fVisible: goal.is_some().into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            let _ = unsafe { DwmUpdateThumbnailProperties(c.thumb, &props) };
        }
        s.pane.dirty = true;
    }

    pub fn step_stage(&mut self, dt: f32) -> bool {
        let calm = !self.calmed;
        let Some(s) = self.stage.as_mut().filter(|s| !s.away) else { return false };
        let goal = if s.covered && !s.peek { 1.0 } else { 0.0f32 };
        let before = s.hide;
        s.hide = if goal > s.hide { (s.hide + dt / 0.2).min(1.0) } else { (s.hide - dt / 0.2).max(goal) };
        let mut moved = before != s.hide;
        let mut back = vec![];
        let had = s.cards.len();
        for c in &mut s.cards {
            if c.t < 1.0 {
                c.t = (c.t + dt / SECS).min(1.0);
                moved = true;
            } else if c.leaving && c.back.is_none() {
                c.back = Some(Instant::now());
                back = c.wins.clone();
            }
        }
        // La miniatura tapa hasta que la ventana de verdad se pinta debajo.
        s.cards.retain(|c| !c.back.is_some_and(|b| b.elapsed() > Duration::from_millis(220)));
        let gone = had != s.cards.len();
        // Al irse una, las demás se acomodan desde donde están.
        if gone {
            s.cards.iter_mut().filter(|c| !c.leaving).for_each(|c| (c.from, c.t) = (c.at, 0.0));
        }
        if let Some(&first) = back.first() {
            back.iter().rev().for_each(|&w| restore(w));
            shell::focus(first);
            if calm {
                back.iter().for_each(|&w| motion::transitions(w, true));
            }
        }
        let busy = moved || gone || s.cards.iter().any(|c| c.leaving);
        if moved || gone {
            self.stage_place();
        }
        if gone {
            self.stage_sync();
        }
        busy
    }

    pub fn draw_stage(&mut self) {
        if self.mission.is_some() {
            return;
        }
        let (strip, d, fg) = (self.strip(), self.dpi, ink(self.background()));
        let bg = self.background();
        let under = self.stage.as_ref().map(|s| s.stand);
        let Some(s) = self.stage.as_mut().filter(|s| !s.away && s.pane.dirty) else { return };
        let _ = unsafe { ShowWindow(s.edge.hwnd, if s.covered { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        let cards = &s.cards;
        s.pane.paint(&self.cfg, d, &mut s.texts, fg, POINT { x: strip.x as i32, y: strip.y as i32 }, i32::MAX, |ui| {
            for (i, c) in cards.iter().enumerate().filter(|(_, c)| !c.leaving) {
                let r = Rect { x: (c.at.x - strip.x) / d, y: (c.at.y - strip.y) / d, w: c.at.w / d, h: c.at.h / d };
                // De camino es más grande que la columna.
                ui.a = ((c.t - 0.6) / 0.4).clamp(0.0, 1.0);
                if ui.a == 0.0 {
                    continue;
                }
                let hot = ui.zone(r.x, r.y, r.w, r.h + 22.0, Do::Hit(i));
                // Casi nada, pero así el clic no la atraviesa.
                ui.fill(r.x, r.y, r.w, r.h + 22.0, 0.0, 0x000000, 0.005);
                ui.ring(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 3.0, if hot { accent() } else { 0xffffff }, if hot { 1.0 } else { 0.25 }, if hot { 2.0 } else { 1.0 });
                if let Some(icon) = &c.icon {
                    let at = ui.px(r.x - 8.0, r.y + r.h - 20.0, 30.0, 30.0);
                    ui.c.image(icon, at, ui.a);
                }
                if hot {
                    let w = (ui.mask(&c.name, 12.0, 600).w as f32 / d).min(120.0) + 16.0;
                    let x = (r.x + r.w / 2.0 + 10.0 - w / 2.0).clamp(26.0, STRIP - w);
                    ui.fill(x, r.y + r.h + 3.0, w, 20.0, 10.0, bg, 0.85);
                    ui.fit(&c.name, x + w / 2.0, r.y + r.h + 13.0, 0.5, 12.0, 600, ui.fg, 120.0);
                }
            }
        });
        // Encima de las miniaturas.
        if let Some(stand) = under {
            let _ = unsafe { SetWindowPos(stand, Some(s.pane.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }

    pub fn stage_event(&mut self, h: HWND, msg: u32, lp: LPARAM) {
        let Some(s) = &mut self.stage else { return };
        if h == s.edge.hwnd {
            s.peek |= msg == WM_MOUSEMOVE;
            return;
        }
        s.pane.dirty = true;
        s.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg == WM_MOUSELEAVE {
            s.peek = false;
        }
        if msg == WM_LBUTTONUP && let Some((_, Do::Hit(i))) = s.pane.hit() && let Some(&w) = s.cards.get(i).and_then(|c| c.wins.first()) {
            self.stage_bring(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column() {
        let area = Rect { x: 100.0, y: 0.0, w: STRIP, h: 1000.0 };
        let s = spots(&[(1600.0, 800.0), (400.0, 800.0)], area, 1.0);
        // Con su forma, dentro de la columna y sin pisarse.
        assert!((s[0].w / s[0].h - 2.0).abs() < 0.01 && (s[1].w / s[1].h - 0.5).abs() < 0.01);
        assert!(s.iter().all(|r| r.x >= area.x && r.x + r.w <= area.x + area.w && r.w <= CARD.0 + 0.1 && r.h <= CARD.1 + 0.1));
        assert!(s[0].y + s[0].h < s[1].y);
        let (a, b) = (s[0], s[1]);
        assert!(between(a, b, 0.0).x == a.x && between(a, b, 1.0).h == b.h && between(a, b, 7.0).y == b.y);
        assert!(spots(&[], area, 1.0).is_empty());
    }
}
