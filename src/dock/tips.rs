//! Esquinas activas y gestos de tres dedos: a cada uno se le elige qué hace.
//! Cada esquina es una ventana de dos píxeles: sin nadie encima no gasta nada.

use super::{settings::*, *};
use crate::{config::MOVES, touch};

/// Lo que hay que quedarse en la esquina: pasar de largo no cuenta.
const WAIT: u32 = 130;

/// En el orden de `config::MOVES`.
fn title(i: usize) -> &'static str {
    [
        tr("Nada", "Nothing"), tr("Mostrar el escritorio", "Show the desktop"), tr("Ver todas las ventanas", "See every window"), tr("Menú Inicio", "Start menu"),
        tr("Buscar", "Search"), tr("Notificaciones", "Notifications"), tr("Calendario", "Calendar"), tr("Capturar la pantalla", "Capture the screen"),
        tr("Escritorio siguiente", "Next desktop"), tr("Escritorio anterior", "Previous desktop"), tr("Pausar la música", "Pause the music"),
        tr("Canción siguiente", "Next song"), tr("Canción anterior", "Previous song"), tr("Bloquear el PC", "Lock the PC"),
    ][i]
}

fn index(key: &str) -> usize {
    MOVES.iter().position(|m| *m == key).unwrap_or(0)
}

impl App {
    /// Al día con los ajustes: las ventanas de las esquinas que hacen algo, encima de todo.
    pub fn keep_tips(&mut self) {
        let (scr, side) = (Self::screen(), (2.0 * self.dpi) as i32);
        for i in 0..4 {
            if self.cfg.corners[i] == "no" {
                if let Some(h) = self.tips[i].take() {
                    let _ = unsafe { DestroyWindow(h) };
                }
                continue;
            }
            if self.tips[i].is_none() {
                self.tips[i] = create_window(w!("DockitoPunta"), WS_EX_LAYERED).ok();
            }
            let (Some(h), Some((dc, bmp, px))) = (self.tips[i], shell::dib(side, side)) else { continue };
            // Casi transparente: con cero, el mouse la atravesaría.
            unsafe { std::slice::from_raw_parts_mut(px, (side * side) as usize) }.fill(0x01000000);
            let at = POINT { x: if i % 2 == 0 { scr.left } else { scr.right - side }, y: if i < 2 { scr.top } else { scr.bottom - side } };
            update_layered(h, at, SIZE { cx: side, cy: side }, dc, 1.0);
            unsafe {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bmp.into());
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = ShowWindow(h, if self.fullscreen { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
        if self.cfg.swipes.iter().any(|s| s != "no") != self.touch.is_some() {
            self.touch = if self.touch.is_none() { touch::Listener::new(self.hwnd, WM_SWIPE) } else { None };
        }
    }

    pub fn tip_event(&mut self, h: HWND, msg: u32) {
        let Some(i) = self.tips.iter().position(|t| *t == Some(h)) else { return };
        match msg {
            WM_MOUSEMOVE if self.tipped != Some(i) => {
                self.tipped = Some(i);
                unsafe { SetTimer(Some(h), 1, WAIT, None) };
            }
            WM_MOUSELEAVE => {
                let _ = unsafe { KillTimer(Some(h), 1) };
                // Si lo que se abrió la tapó, el mouse sigue ahí: al cerrarlo no debe repetirse.
                self.tipped = self.tipped.filter(|_| on(h));
            }
            WM_TIMER => {
                let _ = unsafe { KillTimer(Some(h), 1) };
                // Con un botón apretado se está arrastrando algo.
                if on(h) && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0 && !self.fullscreen {
                    self.make_move(self.cfg.corners[i].clone());
                }
            }
            // Debajo de la de abajo a la derecha está el botón de escritorio.
            WM_LBUTTONUP if i == 3 && self.corner.is_some() => self.handle(Ev::Corner(msg)),
            _ => {}
        }
    }

    /// La esquina vuelve a servir cuando el mouse se va de verdad.
    pub fn tick_tips(&mut self) {
        self.tipped = self.tipped.filter(|i| self.tips[*i].is_some_and(on));
    }

    pub fn swiped(&mut self, i: usize) {
        if let Some(what) = self.cfg.swipes.get(i).filter(|_| !self.fullscreen && self.game.is_none()).cloned() {
            self.make_move(what);
        }
    }

    fn make_move(&mut self, what: String) {
        match &*what {
            "no" => {}
            "escritorio" => self.handle(Ev::Corner(WM_LBUTTONUP)),
            "ventanas" if self.cfg.mission => self.toggle_mission(),
            "ventanas" => shell::keys(&[VK_LWIN, VK_TAB]),
            "inicio" => self.toggle_start(false),
            "lupa" => self.toggle_search(),
            "escritorio_siguiente" => shell::keys(&[VK_LWIN, VK_CONTROL, VK_RIGHT]),
            "escritorio_anterior" => shell::keys(&[VK_LWIN, VK_CONTROL, VK_LEFT]),
            other => self.run_order(&format!("orden:{other}")),
        }
    }

    /// El menú para elegir qué hace la esquina `i`, o el gesto `i - 4`.
    pub fn choose_move(&mut self, i: usize) {
        let now = index(if i < 4 { &self.cfg.corners[i] } else { &self.cfg.swipes[i - 4] });
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        for n in 0..MOVES.len() {
            m.add(root, title(n), n == now, Act::Move(i, n));
            if n == 0 {
                m.sep(root);
            }
        }
        self.choose(m, root, self.hwnd, None);
    }

    /// Las que vienen con Windows y se leen bien en un menú, si están.
    pub fn choose_font(&mut self) {
        const FONTS: [&str; 14] = ["Aptos", "Arial", "Bahnschrift", "Calibri", "Candara", "Century Gothic", "Comic Sans MS", "Corbel", "Ebrima", "Franklin Gothic Medium", "Segoe UI Variable Text", "Tahoma", "Trebuchet MS", "Verdana"];
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        m.add(root, tr("La de Windows", "Default"), self.cfg.font == "windows", Act::Set("letra_windows", "windows".into()));
        m.sep(root);
        for f in FONTS.iter().filter(|f| shell::has_font(f)) {
            m.add(root, f, self.cfg.font == *f, Act::Set("letra_windows", f.to_string()));
        }
        self.choose(m, root, self.hwnd, None);
    }

    pub fn set_move(&mut self, i: usize, n: usize) {
        let spot = if i < 4 { &mut self.cfg.corners[i] } else { &mut self.cfg.swipes[i - 4] };
        *spot = MOVES[n].into();
        self.save_config();
        self.keep_tips();
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }
}

fn on(h: HWND) -> bool {
    let (mut p, mut r) = (POINT::default(), RECT::default());
    unsafe { GetCursorPos(&mut p).is_ok() && GetWindowRect(h, &mut r).is_ok() && PtInRect(&r, p).as_bool() }
}

impl Ui<'_> {
    /// Un botón con lo que hace, que abre el menú para cambiarlo.
    fn mover(&mut self, i: usize, x: f32, cy: f32, w: f32) {
        let n = index(if i < 4 { &self.cfg.corners[i] } else { &self.cfg.swipes[i - 4] });
        let hot = self.zone(x, cy - 14.0, w, 28.0, Do::Corner(i));
        self.fill(x, cy - 14.0, w, 28.0, 14.0, if n > 0 { accent() } else { self.fg }, if n > 0 { 0.9 } else if hot { 0.2 } else { 0.1 });
        let ink = if n > 0 { 0xffffff } else { self.fg };
        self.fit(title(n), x + (w - 14.0) / 2.0, cy, 0.5, 12.0, 400, ink, w - 34.0);
        self.text("\u{e70d}", x + w - 15.0, cy, 0.5, 8.0, 400, ink);
    }

    pub fn corners(&mut self) {
        self.title(tr("Comportamiento", "Behavior"));
        self.halves([tr("General", "General"), tr("Esquinas", "Corners")], true);
        self.sheet(176.0);
        let (y, w) = (self.y, 164.0);
        self.text(tr("Al llevar el mouse a una esquina", "When the mouse reaches a corner"), SIDE + 40.0, y + 20.0, 0.0, 14.0, 400, self.fg);
        // La pantalla, con sus cuatro esquinas.
        let (sx, sy, sw, sh) = (SIDE + 24.0 + 34.0 + w, y + 50.0, W - SIDE - 48.0 - 2.0 * (w + 34.0), 96.0);
        self.fill(sx, sy, sw, sh, 9.0, self.fg, 0.1);
        self.ring(sx, sy, sw, sh, 9.0, self.fg, 0.3, 1.5);
        self.fill(sx + sw * 0.28, sy + sh - 14.0, sw * 0.44, 7.0, 3.0, self.fg, 0.4);
        for i in 0..4 {
            let (right, low) = (i % 2 == 1, i > 1);
            let (cx, cy) = (if right { sx + sw - 9.0 } else { sx + 9.0 }, if low { sy + sh - 9.0 } else { sy + 9.0 });
            let set = self.cfg.corners[i] != "no";
            self.fill(cx - 4.0, cy - 4.0, 8.0, 8.0, 4.0, if set { accent() } else { self.fg }, if set { 1.0 } else { 0.35 });
            self.mover(i, if right { sx + sw + 18.0 } else { SIDE + 40.0 }, if low { sy + sh - 14.0 } else { sy + 14.0 }, w);
        }
        self.y += 188.0;
        self.sheet(5.0 * 40.0 + 66.0);
        let names = [tr("Tres dedos hacia arriba", "Three fingers up"), tr("Tres dedos hacia abajo", "Three fingers down"), tr("Tres dedos a la izquierda", "Three fingers left"), tr("Tres dedos a la derecha", "Three fingers right"), tr("Un toque con tres dedos", "A tap with three fingers")];
        for (i, t) in names.into_iter().enumerate() {
            let cy = self.y + 22.0 + i as f32 * 40.0;
            self.text(t, SIDE + 40.0, cy, 0.0, 14.0, 400, self.fg);
            self.mover(4 + i, W - 40.0 - 210.0, cy, 210.0);
        }
        let cy = self.y + 5.0 * 40.0 + 33.0;
        if touch::there() {
            self.text(tr("Windows también usa los tres dedos.", "Windows uses three fingers too."), SIDE + 40.0, cy - 8.0, 0.0, 12.5, 400, self.dim());
            self.text(tr("Ponle ahí “Nada” para que no hagan dos cosas a la vez.", "Set them to “Nothing” there so they do not do two things."), SIDE + 40.0, cy + 9.0, 0.0, 11.5, 400, self.dim());
            self.button(tr("Abrir", "Open"), W - 40.0 - 90.0, cy, 90.0, self.fg, Do::Open("ms-settings:devices-touchpad"));
        } else {
            self.text(tr("Este PC no tiene un panel táctil de precisión: aquí no harán nada.", "This PC has no precision touchpad: here they will not do anything."), SIDE + 40.0, cy, 0.0, 12.0, 400, self.dim());
        }
        self.y += 5.0 * 40.0 + 78.0;
        self.card(1);
        self.flag(tr("Todas las ventanas a la vez", "All windows at once"), tr("Con Windows + Tab, una esquina o un gesto.", "With Windows + Tab, a corner or a gesture."), "ventanas");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_has_a_name() {
        (0..MOVES.len()).for_each(|i| assert!(!title(i).is_empty()));
        assert_eq!((index("lupa"), index("otra cosa")), (4, 0));
    }
}
