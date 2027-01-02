//! El cristal de los paneles: una foto de lo que hay detrás, que se desenfoca,
//! se tiñe y se dobla en los bordes. Se calcula una vez y se reutiliza en cada
//! cuadro; al cerrar el panel no queda nada en memoria.

use super::*;

/// Aire alrededor de un panel, para la sombra.
pub const AIR: f32 = 30.0;

pub struct Liquid {
    pub raw: Photo,
    soft: Photo,
    blur: f32,
    /// Hay letra detrás: lleva más desenfoque (ver `Photo::busy`).
    busy: bool,
    pub base: Vec<u32>,
    made: Option<(Vec<Rect>, Lens, (f32, f32), usize)>,
}

impl Liquid {
    pub fn new(raw: Photo) -> Self {
        Self { soft: raw.blurred(0.0), busy: raw.busy(), raw, blur: 0.0, base: vec![], made: None }
    }

    /// Rellena el lienzo con los cristales `cards`. `at`: dónde está en la pantalla.
    pub fn draw(&mut self, c: &mut Canvas, at: POINT, cards: Vec<Rect>, blur: f32, l: Lens) {
        let blur = if self.busy { blur.max(14.0) } else { blur };
        if blur != self.blur {
            (self.soft, self.blur, self.made) = (self.raw.blurred(blur), blur, None);
        }
        let made = Some((cards, l, (at.x as f32, at.y as f32), c.px.len()));
        if self.made != made {
            let Some((cards, _, at, _)) = &made else { return };
            for &r in cards {
                let real = Rect { x: r.x + at.0, y: r.y + at.1, ..r };
                c.glass(r, &self.soft, *at, &Lens { opacity: self.soft.enough(real, &l), ..l });
            }
            self.base.clear();
            self.base.extend_from_slice(c.px);
            self.made = made;
        } else {
            c.px.copy_from_slice(&self.base);
        }
    }
}

pub fn crystal(cfg: &Config, tint: u32, dpi: f32) -> Lens {
    let [_, opacity, bend, shine, line] = cfg.glass;
    Lens { tint, opacity, bend: bend * dpi, shine, radius: cfg.glass_radius * dpi, air: AIR * dpi, line: line * dpi }
}

/// Lo que un panel de ese tamaño va a tapar. Hay que pedirlo antes de mostrarlo.
pub fn behind(cfg: &Config, tint: u32, dpi: f32, s: RECT, at: POINT, size: SIZE) -> Liquid {
    let blur = cfg.glass[0] * dpi;
    // Cuanto más borroso, menos detalle hace falta guardar.
    let k = if blur < 3.0 { 1 } else if blur < 18.0 { 2 } else { 4 };
    // Fuera de la pantalla solo hay negro.
    let from = POINT { x: at.x.max(s.left), y: at.y.max(s.top) };
    let size = SIZE { cx: (at.x + size.cx).min(s.right) - from.x, cy: (at.y + size.cy).min(s.bottom) - from.y };
    let photo = (cfg.glass[1] < 1.0 && size.cx > 0 && size.cy > 0).then(|| shell::photo(from, size, k)).flatten();
    Liquid::new(photo.unwrap_or_else(|| Photo::plain(tint)))
}

impl App {
    pub fn crystal(&self) -> Lens {
        crystal(&self.cfg, self.background(), self.dpi)
    }

    pub fn behind(&self, at: POINT, size: SIZE) -> Liquid {
        behind(&self.cfg, self.background(), self.dpi, Self::monitor(at, size), at, size)
    }
}
