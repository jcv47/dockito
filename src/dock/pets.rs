//! Mascotas que pasean por el borde del dock. Son dibujos de 16 puntos en ventanas pequeñas
//! que dejan pasar los clics: nunca estorban. Con una app maximizada, un juego o el dock
//! escondido se van, y entonces no gastan nada.

use super::{settings::*, top::Pane, *};
use crate::config::PETS;

pub const NAMES: [[&str; 2]; PETS.len()] = [["Gato", "Cat"], ["Perro", "Dog"], ["Conejo", "Bunny"], ["Pato", "Duck"], ["Dinosaurio", "Dinosaur"], ["Fantasma", "Ghost"],
    ["Búho con gafas", "Owl with glasses"], ["Pingüino", "Penguin"], ["Capibara", "Capybara"], ["Rana", "Frog"], ["Zorro", "Fox"], ["Panda", "Panda"]];
/// Alto y ancho de la ventana, en puntos del dibujo: sobra arriba para saltar y para el corazón.
const ROOM: (i32, i32) = (18, 26);
const HEART: [&str; 5] = [".p.p.", "ppppp", "ppppp", ".ppp.", "..p.."];
const ZED: [&str; 4] = ["wwww", "..w.", ".w..", "wwww"];

/// Los dibujos, de `pets.txt`: el cuerpo y tres posiciones de las patas.
struct Art {
    colors: Vec<(u8, u32)>,
    parts: [Vec<&'static [u8]>; 4],
}

fn art(id: &str) -> Art {
    let mut a = Art { colors: vec![], parts: Default::default() };
    let mut part = None;
    for l in include_str!("pets.txt").lines() {
        if l.contains('=') {
            let mut words = l.split(' ');
            part = (words.next() == Some(id)).then_some(0);
            if part.is_some() {
                a.colors = words.filter_map(|w| Some((w.as_bytes()[0], u32::from_str_radix(w.get(2..)?, 16).ok()?))).collect();
            }
        } else if l == "--" {
            part = part.map(|p| p + 1);
        } else if let Some(p) = part {
            a.parts[p].push(l.as_bytes());
        }
    }
    a
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood {
    Walk,
    Sit,
    Sleep,
}

struct Pet {
    id: String,
    art: Art,
    pane: Pane,
    /// Dónde va, en píxeles desde el inicio del camino, y hacia dónde.
    x: f32,
    right: bool,
    mood: Mood,
    until: Instant,
    /// Desde cuándo está contenta: la acariciaron con el mouse.
    glad: Option<Instant>,
    steps: u32,
}

#[derive(Default)]
pub struct Pets {
    list: Vec<Pet>,
    size: f32,
    seed: u32,
    /// Cada cuánto se mueven ahora mismo.
    pace: u32,
}

impl Pets {
    /// Un número de 0 a 1.
    fn dice(&mut self) -> f32 {
        let s = &mut self.seed;
        (*s ^= *s << 13, *s ^= *s >> 17, *s ^= *s << 5);
        (*s >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Qué hace después, y por cuántos segundos.
    fn next(&mut self, now: Mood) -> (Mood, f32) {
        let (a, b) = (self.dice(), self.dice());
        match now {
            Mood::Walk if a < 0.6 => (Mood::Sit, 3.0 + 6.0 * b),
            Mood::Sit if a < 0.3 => (Mood::Sleep, 15.0 + 30.0 * b),
            _ => (Mood::Walk, 4.0 + 10.0 * b),
        }
    }
}

const PULSE: usize = 2;

impl App {
    pub fn pets_welcome(&self) -> bool {
        let big = unsafe { IsZoomed(GetForegroundWindow()) }.as_bool();
        !self.cfg.pets.is_empty() && !self.fullscreen && self.game.is_none() && self.hide == 0.0 && !self.hidden_goal() && !big
    }

    /// Cada segundo: salen o se van.
    pub fn tick_pets(&mut self) {
        if !self.pets_welcome() {
            if !self.pets.list.is_empty() {
                self.pets = Pets::default();
                let _ = unsafe { KillTimer(Some(self.hwnd), PULSE) };
            }
            return;
        }
        let size = (self.cfg.pet_size * self.dpi).round().max(1.0);
        if self.pets.size != size {
            self.pets = Pets { size, seed: std::process::id().wrapping_mul(0x9e3779b9) | 1, ..Default::default() };
        }
        let want = &self.cfg.pets;
        self.pets.list.retain(|p| want.contains(&p.id));
        let long = self.path().2;
        for id in want.clone() {
            if self.pets.list.iter().any(|p| p.id == id) {
                continue;
            }
            let Some(pane) = Pane::new(w!("DockitoMascota"), ROOM.0 as f32 * size, ROOM.1 as f32 * size) else { return };
            unsafe {
                // Los clics llegan a lo que hay debajo, y los iconos agrandados le quedan encima.
                SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, GetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize);
                let _ = SetWindowPos(pane.hwnd, Some(self.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            let (x, right) = (self.pets.dice() * long, self.pets.dice() < 0.5);
            self.pets.list.push(Pet { art: art(&id), id, pane, x, right, mood: Mood::Walk, until: Instant::now() + Duration::from_secs(5), glad: None, steps: 0 });
        }
        if self.pets.pace == 0 {
            self.step_pets();
        }
    }

    /// Por dónde caminan: el borde de arriba del dock, o abajo si está a un lado.
    fn path(&self) -> (f32, f32, f32) {
        let scr = Self::screen();
        let wide = ROOM.0 as f32 * self.pets.size;
        if self.cfg.edge != Edge::Bottom {
            return (scr.left as f32, scr.bottom as f32, (scr.right - scr.left) as f32 - wide);
        }
        let (start, len, _) = self.place();
        let bar = self.map(start, len, self.margin(), self.thick());
        let round = self.cfg.radius * self.dpi * 0.5;
        (self.pos.x as f32 + bar.x + round, self.pos.y as f32 + bar.y, (len - 2.0 * round - wide).max(0.0))
    }

    pub fn step_pets(&mut self) {
        let (now, size) = (Instant::now(), self.pets.size);
        let (left, floor, long) = self.path();
        let mut m = POINT::default();
        let _ = unsafe { GetCursorPos(&mut m) };
        let mut list = std::mem::take(&mut self.pets.list);
        for p in &mut list {
            let (w, h) = (p.pane.size.cx as f32, p.pane.size.cy as f32);
            let touched = (left + p.x..left + p.x + w).contains(&(m.x as f32)) && (floor - 14.0 * size..floor).contains(&(m.y as f32));
            if touched && p.glad.is_none_or(|g| g.elapsed().as_secs_f32() > 2.5) {
                (p.glad, p.mood, p.until) = (Some(now), Mood::Sit, now + Duration::from_secs(3));
            }
            if now >= p.until {
                let (mood, secs) = self.pets.next(p.mood);
                if mood == Mood::Walk {
                    p.right = self.pets.dice() < 0.5;
                }
                (p.mood, p.until) = (mood, now + Duration::from_secs_f32(secs));
            }
            if p.mood == Mood::Walk {
                p.steps += 1;
                p.x += if p.right { size } else { -size };
                if p.x <= 0.0 || p.x >= long {
                    p.right = p.x <= 0.0;
                }
            }
            p.x = p.x.clamp(0.0, long);
            let glad = p.glad.map(|g| g.elapsed().as_secs_f32()).filter(|t| *t < 1.6);
            let at = POINT { x: (left + p.x) as i32, y: (floor - h) as i32 + size as i32 };
            let (art, mood, right, steps) = (&p.art, p.mood, p.right, p.steps);
            p.pane.paint(&self.cfg, 1.0, &mut self.gadgets.texts, 0, at, i32::MAX, |ui| ui.pet(art, mood, right, steps, glad, size));
        }
        // Quietas casi no gastan: se les mira de vez en cuando.
        let awake = list.iter().any(|p| p.mood == Mood::Walk || p.glad.is_some_and(|g| g.elapsed().as_secs_f32() < 1.7));
        self.pets.list = list;
        let pace = if awake { 90 } else { 400 };
        if self.pets.pace != pace && !self.pets.list.is_empty() {
            self.pets.pace = pace;
            unsafe { SetTimer(Some(self.hwnd), PULSE, pace, None) };
        }
    }
}

impl Ui<'_> {
    fn pet(&mut self, a: &Art, mood: Mood, right: bool, steps: u32, glad: Option<f32>, s: f32) {
        // Sentada o dormida, las patas quedan debajo.
        let legs: &[&[u8]] = match mood { Mood::Walk => &a.parts[[1, 2, 1, 3][steps as usize / 2 % 4]], _ => &[] };
        let rows: Vec<&[u8]> = a.parts[0].iter().chain(legs).copied().collect();
        let jump = glad.map_or(0, |t| ((t * 9.0).sin().abs() * 3.0 * (1.0 - t / 1.6)).round() as i32);
        let top = ROOM.1 - 1 - rows.len() as i32 - jump;
        let at = |x: i32, y: i32| -> u8 {
            let x = if right { x } else { 15 - x };
            if (0..16).contains(&x) { rows.get(y as usize).map_or(b'.', |r| r[x as usize]) } else { b'.' }
        };
        for y in -1..=rows.len() as i32 {
            for x in -1..17 {
                let dot = |ui: &mut Self, rgb, alpha| ui.fill((x + 1) as f32 * s, (top + y) as f32 * s, s, s, 0.0, rgb, alpha);
                match if y < 0 { b'.' } else { at(x, y) } {
                    // Un borde oscuro: se ve sobre cualquier fondo.
                    b'.' => if [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|(i, j)| y + j >= 0 && at(x + i, y + j) != b'.') { dot(self, 0, 0.45) },
                    c => {
                        // Al dormir baja los párpados.
                        let c = if matches!(c, b'k' | b'w') && mood == Mood::Sleep { b'b' } else { c };
                        dot(self, a.colors.iter().find(|k| k.0 == c).map_or(0, |k| k.1), 1.0);
                    }
                }
            }
        }
        let over: Option<(&[&str], u32, f32)> = match (glad, mood) {
            (Some(t), _) => Some((&HEART, 0xff375f, t * 4.0)),
            (_, Mood::Sleep) => Some((&ZED, 0xffffff, 0.0)),
            _ => None,
        };
        if let Some((shape, rgb, up)) = over {
            let (x0, y0) = (if right { 11 } else { 2 }, (top as f32 - 5.0 - up).max(0.0).round() as i32);
            for (y, row) in shape.iter().enumerate() {
                for (x, _) in row.bytes().enumerate().filter(|(_, c)| *c != b'.') {
                    self.fill((x0 + x as i32) as f32 * s, (y0 + y as i32) as f32 * s, s, s, 0.0, rgb, 1.0);
                }
            }
        }
    }

    pub fn pets(&mut self) {
        let en = lang::en() as usize;
        self.title(tr("Mascotas", "Pets"));
        // De a dos por fila: así caben todas sin pasar página.
        self.card(PETS.len().div_ceil(2));
        let (top, half) = (self.y, (W - SIDE - 48.0) / 2.0);
        for (i, (id, name)) in PETS.iter().zip(NAMES).enumerate() {
            let (left, cy) = (SIDE + (i % 2) as f32 * half, top + ((i / 2) as f32 + 0.5) * ROW);
            let a = art(id);
            for (y, row) in a.parts[0].iter().chain(&a.parts[1]).enumerate() {
                for (x, c) in row.iter().enumerate().filter(|(_, c)| **c != b'.') {
                    let rgb = a.colors.iter().find(|k| k.0 == *c).map_or(0, |k| k.1);
                    self.fill(left + 38.0 + x as f32 * 2.0, cy - 14.0 + y as f32 * 2.0, 2.0, 2.0, 0.0, rgb, 1.0);
                }
            }
            self.text(name[en], left + 84.0, cy, 0.0, 14.0, 400, self.fg);
            let on = self.cfg.pets.iter().any(|p| p == id);
            let mut new = self.cfg.pets.clone();
            if on { new.retain(|p| p != id) } else { new.push(id.to_string()) }
            self.zone(left + half - 26.0, cy - ROW / 2.0, 50.0, ROW, Do::Pick("mascotas", new.join(",")));
            self.toggle(left + half - 22.0, cy, on);
        }
        self.y = top + PETS.len().div_ceil(2) as f32 * ROW + 16.0;
        self.card(1);
        self.segments(tr("Tamaño", "Size"), "mascotas_tamano", &[(tr("Pequeña", "Small"), "1.5"), (tr("Mediana", "Medium"), "2"), (tr("Grande", "Large"), "3")]);
        self.text(tr("Pasea el mouse por encima para acariciarlas. Los clics las atraviesan, y se van si", "Hover to pet them. Clicks go through them, and they leave when"), SIDE + 24.0, self.y + 18.0, 0.0, 12.0, 400, self.dim());
        self.text(tr("maximizas una app o abres un juego.", "you maximize an app or start a game."), SIDE + 24.0, self.y + 35.0, 0.0, 12.0, 400, self.dim());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pet_is_drawn() {
        for id in PETS {
            let a = art(id);
            assert!(a.parts.iter().all(|p| !p.is_empty()), "{id}");
            for c in a.parts.iter().flatten().inspect(|r| assert_eq!(r.len(), 16, "{id}")).flat_map(|r| r.iter()).filter(|c| **c != b'.') {
                assert!(a.colors.iter().any(|k| k.0 == *c), "{id}: {}", *c as char);
            }
        }
    }

    #[test]
    fn they_never_get_stuck() {
        let mut p = Pets { seed: 7, ..Default::default() };
        let (mut now, mut seen) = (Mood::Walk, [0; 3]);
        for _ in 0..500 {
            let (next, secs) = p.next(now);
            assert!((3.0..=45.0).contains(&secs));
            now = next;
            seen[now as usize] += 1;
        }
        assert!(seen.iter().all(|n| *n > 30), "{seen:?}");
    }
}
