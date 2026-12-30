//! El volumen al pulsar sus teclas: una píldora de cristal en vez del cuadro de Windows.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::quick::{Cmd, Quick};

const W: f32 = 268.0;
const H: f32 = 52.0;
/// Lo que cambia cada pulsación, como en Windows.
const STEP: f32 = 0.02;

pub struct Volume {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    quick: Quick,
    /// Lo pulsado antes de saber cuánto volumen había.
    owed: Vec<i32>,
    until: Instant,
}

impl App {
    /// `by`: 1 sube, -1 baja, 0 silencia.
    pub fn volume_key(&mut self, by: i32) {
        if self.volume.is_none() {
            let (scr, d) = (Self::screen(), self.dpi);
            let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
            let below = if self.cfg.edge == Edge::Bottom { self.thick() + self.margin() } else { 0.0 };
            let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: scr.bottom - (below + 24.0 * d) as i32 - size.cy + (AIR * d) as i32 };
            let liquid = self.behind(at, size);
            let Some(pane) = Pane::new(w!("DockitoVolumen"), size.cx as f32, size.cy as f32) else { return };
            // Los clics llegan a lo que hay debajo.
            unsafe { SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, GetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize) };
            self.volume = Some(Volume { quick: Quick::new(pane.hwnd, WM_QUICK, None, false), pane, liquid, texts: Texts::new(), at, owed: vec![], until: Instant::now() });
        }
        let Some(v) = &mut self.volume else { return };
        v.owed.push(by);
        v.until = Instant::now() + Duration::from_millis(1600);
        self.volume_news();
    }

    /// Ya se sabe el volumen, o cambió: se aplica lo pulsado.
    pub fn volume_news(&mut self) {
        let Some(v) = &mut self.volume else { return };
        v.pane.dirty = true;
        if v.quick.state().volume.is_none() {
            return;
        }
        for by in std::mem::take(&mut v.owed) {
            let Some((now, quiet)) = v.quick.state().volume else { return };
            v.quick.send(match by {
                0 => Cmd::Mute(!quiet),
                _ => Cmd::Volume((now + by as f32 * STEP).clamp(0.0, 1.0)),
            });
        }
    }

    pub fn step_volume(&mut self, dt: f32) -> bool {
        let Some(v) = &mut self.volume else { return false };
        let go = Instant::now() >= v.until;
        v.pane.alpha = (v.pane.alpha + if go { -dt / 0.25 } else { dt / 0.08 }).clamp(0.0, 1.0);
        if go && v.pane.alpha == 0.0 {
            self.volume = None;
            return false;
        }
        if go && !v.pane.dirty {
            v.pane.show(v.at, v.pane.size.cy);
        }
        // Quieta, espera al siguiente segundo sin gastar.
        go
    }

    pub fn draw_volume(&mut self) {
        let Some(mut v) = self.volume.take_if(|v| v.pane.dirty) else { return };
        let d = self.dpi;
        v.pane.alpha = 1.0;
        let state = v.quick.state().volume;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let lens = Lens { radius: H * d / 2.0, ..self.crystal() };
        let (blur, at, liquid) = (self.cfg.glass[0] * d, v.at, &mut v.liquid);
        // Hasta saberlo, nada: dura un instante.
        if let Some((much, quiet)) = state {
            v.pane.paint(&self.cfg, d, &mut v.texts, ink(self.background()), at, i32::MAX, |ui| {
                liquid.draw(&mut ui.c, at, vec![card], blur, lens);
                let cy = AIR + H / 2.0;
                let glyph = match much { _ if quiet => "\u{e74f}", v if v < 0.01 => "\u{e992}", v if v < 0.34 => "\u{e993}", v if v < 0.67 => "\u{e994}", _ => "\u{e995}" };
                ui.text(glyph, AIR + 28.0, cy, 0.5, 18.0, 400, ui.fg);
                let (x, w) = (AIR + 50.0, W - 104.0);
                ui.fill(x, cy - 3.0, w, 6.0, 3.0, ui.fg, 0.2);
                if !quiet && much > 0.0 {
                    ui.fill(x, cy - 3.0, (w * much).max(6.0), 6.0, 3.0, ui.fg, 0.95);
                }
                ui.text(&format!("{:.0}", much * 100.0), AIR + W - 28.0, cy, 0.5, 13.0, 600, ui.fg);
            });
        } else {
            v.pane.dirty = false;
        }
        self.volume = Some(v);
    }
}
