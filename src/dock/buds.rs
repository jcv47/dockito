//! Al conectar unos audífonos Bluetooth, una tarjeta con su nombre y su batería, como en el iPhone.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::pods::{self, Buds, Part, Radar};

const W: f32 = 300.0;
const H: f32 = 196.0;

pub struct Card {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    buds: Buds,
    /// Solo con unos AirPods.
    _radar: Option<Radar>,
    until: Instant,
    shown: f32,
}

impl App {
    /// Empieza o deja de escuchar, según los ajustes.
    pub fn keep_buds(&mut self) {
        if self.cfg.buds != self.ears.is_some() {
            self.ears = if self.cfg.buds { pods::Listener::new(self.hwnd, WM_PODS) } else { None };
            self.buds = None;
        }
    }

    pub fn buds_news(&mut self, what: usize, more: isize) {
        match what {
            pods::CHANGED => pods::look(self.hwnd, WM_PODS),
            pods::HEARD => if let Some(c) = &mut self.buds {
                let parts = pods::parts(more as u32);
                c.pane.dirty |= c.buds.parts != parts;
                c.buds.parts = parts;
            },
            _ => self.meet_buds(),
        }
    }

    fn meet_buds(&mut self) {
        let Some(buds) = pods::found() else {
            self.buds = None;
            return;
        };
        if let Some(c) = self.buds.as_mut().filter(|c| c.buds.name == buds.name) {
            // Ya estaba: llegó su batería.
            c.buds.charge = buds.charge;
            c.pane.dirty = true;
            return;
        }
        // Al contestar una llamada Windows cambia de salida y vuelve: no son otros.
        let again = self.met.as_ref().is_some_and(|m| m.0 == buds.name && m.1.elapsed() < Duration::from_secs(30));
        self.met = Some((buds.name.clone(), Instant::now()));
        if again || !self.cfg.buds || self.fullscreen || self.game.is_some() {
            return;
        }
        let (scr, d) = (Self::screen(), self.dpi);
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
        // Encima de la píldora del volumen, que sale en el mismo lugar.
        let below = if self.cfg.edge == Edge::Bottom { self.thick() + self.margin() } else { 0.0 };
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: scr.bottom - (below + (88.0 - AIR) * d) as i32 - size.cy };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoAudifonos"), size.cx as f32, size.cy as f32) else { return };
        pane.alpha = 0.0;
        let name = buds.name.to_lowercase();
        let radar = if name.contains("airpods") || name.contains("beats") { Radar::new(self.hwnd, WM_PODS) } else { None };
        self.buds = Some(Card { pane, liquid, texts: Texts::new(), at, buds, _radar: radar, until: Instant::now() + Duration::from_secs(7), shown: 0.0 });
    }

    pub fn step_buds(&mut self, dt: f32) -> bool {
        let Some(c) = &mut self.buds else { return false };
        // Al irse baja, y Windows avisa de que el mouse "se movió" sobre ella: ya no cuenta.
        if Instant::now() < c.until && c.pane.hit().is_some() {
            c.until = c.until.max(Instant::now() + Duration::from_secs(2));
        }
        let go = Instant::now() >= c.until;
        let was = c.shown;
        c.shown = (was + if go { -dt / 0.25 } else { dt / 0.4 }).clamp(0.0, 1.0);
        if go && c.shown == 0.0 {
            self.buds = None;
            return false;
        }
        if was != c.shown {
            c.pane.alpha = c.shown;
            if !c.pane.dirty {
                c.pane.show(c.place(self.dpi), c.pane.size.cy);
            }
        }
        go || c.shown < 1.0
    }

    pub fn draw_buds(&mut self) {
        let Some(mut c) = self.buds.take_if(|c| c.pane.dirty) else { return };
        let d = self.dpi;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let lens = Lens { radius: 34.0 * d, ..self.crystal() };
        let (blur, at, place, buds, liquid) = (self.cfg.glass[0] * d, c.at, c.place(d), &c.buds, &mut c.liquid);
        c.pane.paint(&self.cfg, d, &mut c.texts, ink(self.background()), place, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            ui.buds(buds);
        });
        self.buds = Some(c);
    }

    pub fn buds_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(c) = &mut self.buds else { return };
        c.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg == WM_LBUTTONUP {
            // Un toque la recoge.
            c.until = Instant::now();
        }
    }
}

impl Card {
    /// Entra subiendo desde el dock.
    fn place(&self, d: f32) -> POINT {
        let left = (1.0 - self.shown).powi(3);
        POINT { x: self.at.x, y: self.at.y + (left * 48.0 * d) as i32 }
    }
}

impl Ui<'_> {
    fn buds(&mut self, b: &Buds) {
        let mid = AIR + W / 2.0;
        self.zone(AIR, AIR, W, H, Do::Close);
        self.fit(&b.name, mid, AIR + 32.0, 0.5, 18.0, 600, self.fg, W - 48.0);
        self.text(tr("Conectados", "Connected"), mid, AIR + 54.0, 0.5, 12.5, 400, self.dim());
        let shape = if b.speaker { "\u{e7f5}" } else { "\u{e7f6}" };
        self.text(shape, mid, AIR + 102.0, 0.5, 52.0, 400, self.fg);
        let cy = AIR + H - 34.0;
        if b.parts.iter().any(Option::is_some) {
            let names = [tr("Izquierdo", "Left"), tr("Derecho", "Right"), tr("Estuche", "Case")];
            let all: Vec<(&str, Part)> = names.into_iter().zip(b.parts).filter(|p| p.1.is_some()).collect();
            for (i, (name, part)) in all.iter().enumerate() {
                self.cell(mid + (i as f32 - (all.len() - 1) as f32 / 2.0) * 88.0, cy, name, *part);
            }
        } else if b.charge.is_some() {
            self.cell(mid, cy, tr("Batería", "Battery"), b.charge.map(|n| (n, false)));
        }
    }

    /// Una pila con su carga y de qué es.
    fn cell(&mut self, x: f32, cy: f32, name: &str, part: Part) {
        let Some((n, charging)) = part else { return };
        let much = if charging { format!("\u{26a1}\u{fe0e} {n} %") } else { format!("{n} %") };
        self.text(&much, x, cy - 9.0, 0.5, 13.0, 600, self.fg);
        self.text(name, x, cy + 8.0, 0.5, 11.0, 400, self.dim());
        self.fill(x - 30.0, cy + 19.0, 60.0, 5.0, 2.5, self.fg, 0.2);
        if n > 0 {
            self.fill(x - 30.0, cy + 19.0, (60.0 * n as f32 / 100.0).max(5.0), 5.0, 2.5, if n <= 20 && !charging { 0xff453a } else { 0x30d158 }, 1.0);
        }
    }
}
