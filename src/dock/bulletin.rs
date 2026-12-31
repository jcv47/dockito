//! El boletín: después de actualizarse, una tarjeta en la esquina cuenta lo nuevo.
//! Sale una vez por versión, no quita el foco y nunca aparece sobre un juego.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use super::control::ZED;
use crate::config::newer;

const W: f32 = 430.0;
const HEAD: f32 = 66.0;
const ROW: f32 = 76.0;
const FOOT: f32 = 54.0;
/// Las que caben sin que deje de ser un mini boletín.
const MOST: usize = 6;

/// Si es algo que no estaba, o algo que ya estaba y cambió.
#[derive(PartialEq)]
enum Sort {
    New,
    Better,
}
use Sort::*;

struct Item {
    sort: Sort,
    glyph: &'static str,
    rgb: u32,
    title: [&'static str; 2],
    /// Qué hace, en una o dos líneas, como se lo contarías a alguien.
    text: [&'static str; 2],
    /// La pestaña de ajustes donde se prueba.
    tab: usize,
    /// Cómo se llama en inglés en el manual: el clic abre su video.
    clip: &'static str,
}

/// En vez de una pestaña de ajustes, abre la transformación.
const CHANGE: usize = 999;

/// Lo nuevo de cada versión, primero la última. Publicar una versión sin sus novedades no pasa las pruebas.
/// Las viejas se quitan cuando ya no caben: solo se muestran las `MOST` primeras.
const NEWS: [(&str, &[Item]); 5] = [
    ("0.52.0", &[
        Item { sort: New, glyph: "\u{e7fc}", rgb: 0x30b158, title: ["Memoria para tus juegos", "Memory for your games"], text: ["Mira qué app gasta la RAM y déjala libre sola al abrir un juego.", "See which app uses your RAM and free it when a game opens."], tab: super::control::TUNE, clip: "Memory for your games" },
        Item { sort: New, glyph: "\u{e782}", rgb: 0x0a84ff, title: ["Windows base", "Plain Windows"], text: ["Quita el estilo Mac y quédate con lo útil: sonido, memoria y limpieza.", "Drop the Mac look and keep what helps: sound, memory and cleanup."], tab: 0, clip: "Plain Windows" },
    ]),
    ("0.51.0", &[
        Item { sort: Better, glyph: "\u{e76e}", rgb: 0xffa94d, title: ["Seis mascotas nuevas", "Six new pets"], text: ["Búho con gafas, pingüino, capibara, rana, zorro y panda, para tu dock.", "An owl with glasses, a penguin, a capybara, a frog, a fox and a panda."], tab: PETS, clip: "Pets" },
    ]),
    ("0.50.0", &[
        Item { sort: New, glyph: "\u{e790}", rgb: 0xbf5af2, title: ["Prueba la transformación", "Try the transformation"], text: ["Elige un estilo y todo tu PC cambia en un minuto, con marcha atrás.", "Choose a style and your whole PC changes in a minute. You can go back."], tab: CHANGE, clip: "One-minute transformation" },
        Item { sort: New, glyph: "\u{e70e}", rgb: 0x0a84ff, title: ["Barra que se esconde", "Bar that hides"], text: ["La barra de arriba se va sola y sale con el mouse. El notch se queda.", "The top bar leaves by itself and comes back with the mouse. The notch stays."], tab: ITEMS, clip: "Bar that hides" },
    ]),
    ("0.49.3", &[
        Item { sort: New, glyph: "\u{ed15}", rgb: 0x34c759, title: ["Comunidad", "Community"], text: ["¿Algo falla o tienes una idea? Escríbelo y ayuda a mejorar Dockito.", "Something wrong, or an idea? Write it down and help improve Dockito."], tab: COMMUNITY, clip: "Report a bug or share an idea" },
    ]),
    ("0.48.0", &[
        Item { sort: New, glyph: "\u{e950}", rgb: 0x5e5ce6, title: ["Dockito-Z: tu PC por dentro", "Dockito-Z: inside your PC"], text: ["Qué procesador, memoria, gráfica y discos tienes, y a qué velocidad van ahora.", "Which processor, memory, graphics and disks you have, and how fast they run now."], tab: ZED, clip: "Dockito-Z" },
        Item { sort: Better, glyph: "\u{e789}", rgb: 0x0a84ff, title: ["Novedades con video", "News with video"], text: ["Toca una novedad y un video corto te muestra cómo se usa.", "Click a piece of news and a short video shows you how it works."], tab: UPDATES, clip: "Get the latest version" },
        Item { sort: Better, glyph: "\u{e8bd}", rgb: 0xff9f0a, title: ["Mensajes de cristal", "Glass messages"], text: ["Las preguntas y los avisos de Dockito ya no salen con la ventana de Windows.", "Dockito's questions and warnings no longer use the Windows box."], tab: GLASS, clip: "Dockito messages" },
    ]),
];

/// Lo que no ha visto quien venía de la versión `seen`. Si ya lo vio todo, lo último.
fn since(seen: &str) -> Vec<&'static Item> {
    let fresh = NEWS.iter().enumerate().filter(|(i, n)| *i == 0 || newer(n.0, seen));
    fresh.flat_map(|(_, n)| n.1).take(MOST).collect()
}

/// Desde dónde contar en una configuración que aún no lo dice: `before` es la versión
/// que estaba instalada, si se sabe.
pub fn from(before: &str) -> &str {
    if before.is_empty() || !newer(update::VERSION, before) { NEWS[1].0 } else { before }
}

pub struct Bulletin {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    list: Vec<&'static Item>,
    shown: f32,
    /// Se tocó una: el video tarda un momento en salir.
    opening: bool,
}

impl App {
    /// Cada segundo: sale si hay algo por contar, y se aparta si estorba.
    pub fn tick_bulletin(&mut self) {
        if self.fullscreen || self.game.is_some() || self.panel.is_some() || self.cal.is_some() || self.spot.is_some() || self.change.is_some() {
            self.bulletin = None;
        } else if self.bulletin.is_none() && self.flights.is_empty() && newer(update::VERSION, &self.cfg.news) {
            self.open_bulletin();
        }
    }

    pub fn open_bulletin(&mut self) {
        let (scr, d) = (Self::screen(), self.dpi);
        let list = since(&self.cfg.news);
        let h = HEAD + list.len() as f32 * ROW + FOOT;
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        let dock = self.thick() + self.margin();
        let (x, y) = match self.cfg.edge { Edge::Right => (dock, 0.0), Edge::Bottom => (0.0, dock), _ => (0.0, 0.0) };
        let far = |edge: i32, used: f32, all: i32| edge - (used + (16.0 - AIR) * d) as i32 - all;
        let at = POINT { x: far(scr.right, x, size.cx), y: far(scr.bottom, y, size.cy) };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoNovedades"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers) = (true, true);
        pane.alpha = 0.0;
        self.bulletin = Some(Bulletin { pane, liquid, texts: Texts::new(), at, list, shown: 0.0, opening: false });
    }

    pub fn step_bulletin(&mut self, dt: f32) -> bool {
        let Some(b) = self.bulletin.as_mut().filter(|b| b.shown < 1.0) else { return false };
        b.shown = (b.shown + dt / 0.25).min(1.0);
        b.pane.alpha = b.shown;
        if !b.pane.dirty {
            b.pane.show(b.at, b.pane.size.cy);
        }
        true
    }

    pub fn draw_bulletin(&mut self) {
        let Some(mut b) = self.bulletin.take_if(|b| b.pane.dirty) else { return };
        let d = self.dpi;
        let h = HEAD + b.list.len() as f32 * ROW + FOOT;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (h * d).round() };
        let l = self.crystal();
        // ponytail: la foto de atrás es la del momento en que sale; más opaca, no se nota si cambia.
        let lens = Lens { opacity: l.opacity.max(0.8), ..l };
        let (blur, at, list, opening, liquid) = (self.cfg.glass[0] * d, b.at, &b.list, b.opening, &mut b.liquid);
        b.pane.paint(&self.cfg, d, &mut b.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            ui.bulletin(list, h, opening);
        });
        self.bulletin = Some(b);
    }

    pub fn bulletin_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(b) = &mut self.bulletin else { return };
        b.pane.dirty = true;
        b.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg == WM_MOUSELEAVE {
            b.opening = false;
        }
        if msg != WM_LBUTTONUP {
            return;
        }
        match b.pane.hit() {
            // Sigue ahí: se pueden probar las demás.
            Some((_, Do::Tab(tab))) => self.open_settings(Some(tab)),
            Some((_, act @ Do::Watch(..))) => {
                b.opening = true;
                // Que el video quede por delante.
                let _ = unsafe { SetWindowPos(b.pane.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                self.run(act);
            }
            Some((_, act)) => {
                self.bulletin = None;
                self.cfg.news = update::VERSION.into();
                self.save_config();
                if let Do::Change(_) = act {
                    self.run(act);
                }
            }
            None => {}
        }
    }
}

impl Ui<'_> {
    fn bulletin(&mut self, list: &[&Item], h: f32, opening: bool) {
        let en = lang::en() as usize;
        let (x, y) = (AIR, AIR);
        self.text(tr("Novedades de Dockito", "What's New in Dockito"), x + 22.0, y + 26.0, 0.0, 18.0, 600, self.fg);
        self.text(&say!("Ya tienes la versión {}", "You now have version {}", update::VERSION), x + 22.0, y + 47.0, 0.0, 12.0, 400, self.dim());
        let hot = self.zone(x + W - 42.0, y + 14.0, 26.0, 26.0, Do::Close);
        self.fill(x + W - 42.0, y + 14.0, 26.0, 26.0, 13.0, self.fg, if hot { 0.22 } else { 0.1 });
        self.text("\u{e8bb}", x + W - 29.0, y + 27.0, 0.5, 9.0, 400, self.fg);
        for (i, n) in list.iter().enumerate() {
            let top = y + HEAD + i as f32 * ROW;
            let cy = top + ROW / 2.0;
            let clip = guide::clip(n.clip);
            if let Some(act) = &clip && self.zone(x + 10.0, top, W - 20.0, ROW, act.clone()) {
                self.fill(x + 10.0, top, W - 20.0, ROW, 12.0, self.fg, 0.1);
            }
            self.fill(x + 22.0, cy - 19.0, 38.0, 38.0, 10.0, n.rgb, 1.0);
            self.text(n.glyph, x + 41.0, cy, 0.5, 17.0, 400, 0xffffff);
            if clip.is_some() {
                self.fill(x + 48.0, cy + 7.0, 18.0, 18.0, 9.0, 0xffffff, 1.0);
                self.text("\u{e768}", x + 57.5, cy + 16.0, 0.5, 8.0, 400, 0x1c1c1e);
            }
            let (tx, room) = (x + 78.0, W - 78.0 - 100.0);
            let (tag, rgb) = if n.sort == New { (tr("NUEVO", "NEW"), 0x30b158) } else { (tr("MEJORADO", "IMPROVED"), 0x0a84ff) };
            self.text(tag, tx, top + 13.0, 0.0, 9.5, 600, rgb);
            self.fit(n.title[en], tx, top + 28.0, 0.0, 14.0, 600, self.fg, room);
            let (most, me) = (room * self.s, std::cell::RefCell::new(&mut *self));
            let lines = toast::wrap(n.text[en], most, 2, |t| me.borrow_mut().mask(t, 12.0, 400).w as f32);
            for (i, l) in lines.iter().enumerate() {
                self.fit(l, tx, top + 46.0 + i as f32 * 15.0, 0.0, 12.0, 400, self.dim(), room);
            }
            // Encima de la fila: la última zona es la que recibe el clic.
            let hot = self.zone(x + W - 92.0, cy - 14.0, 72.0, 28.0, if n.tab == CHANGE { Do::Change(change::Go::Open) } else { Do::Tab(n.tab) });
            self.fill(x + W - 92.0, cy - 14.0, 72.0, 28.0, 14.0, self.fg, if hot { 0.24 } else { 0.12 });
            self.text(tr("Probar", "Try It"), x + W - 56.0, cy, 0.5, 12.5, 400, self.fg);
        }
        let cy = y + h - FOOT / 2.0;
        self.text(if opening { tr("Abriendo el video…", "Opening the video…") } else { tr("Toca una para ver su video.", "Click one to watch its video.") }, x + 22.0, cy, 0.0, 12.0, 400, self.dim());
        let hot = self.zone(x + W - 132.0, cy - 15.0, 112.0, 30.0, Do::Close);
        self.fill(x + W - 132.0, cy - 15.0, 112.0, 30.0, 15.0, accent(), if hot { 0.85 } else { 1.0 });
        // Lo que propone algo se puede dejar para después: el botón queda en Apariencia.
        self.text(if list.iter().any(|n| n.tab == CHANGE) { tr("Ahora no", "Not Now") } else { tr("Entendido", "Got It") }, x + W - 76.0, cy, 0.5, 13.0, 600, 0xffffff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_has_its_news() {
        assert_eq!(NEWS[0].0, update::VERSION, "faltan las novedades de esta versión en bulletin.rs");
        assert!(NEWS.windows(2).all(|n| newer(n[0].0, n[1].0)));
        assert_eq!(since(NEWS[1].0).len(), NEWS[0].1.len());
        assert_eq!(since(update::VERSION).len(), NEWS[0].1.len());
        assert_eq!(since("0.1.0").len(), NEWS.iter().map(|n| n.1.len()).sum::<usize>().min(MOST));
        let all: Vec<_> = NEWS.iter().flat_map(|n| n.1).collect();
        assert!(all.iter().all(|n| guide::clip(n.clip).is_some()), "una novedad sin su video en el manual");
        assert!(all.len() < MOST + NEWS.last().unwrap().1.len(), "la versión más vieja ya no se muestra: quítala");
        assert_eq!((from(""), from("0.15.0"), from(update::VERSION)), (NEWS[1].0, "0.15.0", NEWS[1].0));
    }
}
