//! Widgets sueltos en el escritorio: encima del fondo y de los iconos, debajo de todas las
//! ventanas. Se arrastran a cualquier parte. Los datos son los mismos de los widgets del dock.

use super::{liquid::{AIR, Liquid}, panel::COL, settings::*, top::Pane, *};
use crate::{config::BOARDS, cut, media::Song, query::days, widget::{self, Weather}};
use std::collections::VecDeque;

pub const NAMES: [([&str; 2], &str, [&str; 2]); BOARDS.len()] = [
    (["Reloj", "Clock"], "\u{e823}", ["La hora en grande y la fecha.", "The time, large, and the date."]),
    (["Reloj con profundidad", "Depth clock"], "\u{e81e}", ["Detrás de lo que hay en tu foto.", "Behind the subject of your photo."]),
    (["Música", "Music"], "\u{e8d6}", ["Lo que suena, con sus controles.", "What is playing, with its controls."]),
    (["Disco", "Record"], "\u{e958}", ["Un vinilo con la carátula, que gira.", "A spinning record with the cover."]),
    (["Clima", "Weather"], "\u{e706}", ["Hoy y los próximos días.", "Today and the next days."]),
    (["Sistema", "System"], "\u{e9d9}", ["Gráfica del procesador y la memoria.", "Processor and memory graph."]),
    (["Calendario", "Calendar"], "\u{e787}", ["El mes y los días con eventos.", "The month and the days with events."]),
    (["Tus apps", "Your apps"], "\u{e71d}", ["Las fijadas en el dock, a un clic.", "The ones pinned to the dock, one click away."]),
    (["Pilas", "Stacks"], "\u{e8f1}", ["Tu escritorio, agrupado. Los iconos vuelven al quitarlas.", "Your desktop, grouped. The icons return when you turn them off."]),
];

/// Medidas de cada uno, en el orden de `BOARDS`.
pub const SIZES: [(f32, f32); BOARDS.len()] = [(230.0, 112.0), (560.0, 280.0), (COL, 152.0), (208.0, 208.0), (COL, 250.0), (COL, 132.0), (COL, 318.0), (232.0, 128.0), (360.0, 216.0)];
/// Al soltarlos quedan alineados a esta cuadrícula.
const GRID: f32 = 8.0;
const PAST: usize = 60;
const PULSE: usize = 3;

struct Board {
    /// Cuál es, en el orden de `BOARDS`.
    kind: usize,
    pane: Pane,
    at: POINT,
    /// El cristal ya dibujado; vacío si hay que hacerlo otra vez.
    base: Vec<u32>,
    /// La foto que se ve a través del reloj de cristal.
    behind: Option<Photo>,
    /// Lo que muestra: si no cambia, no se dibuja.
    said: String,
    /// Dónde se agarró, y si ya se movió.
    grab: Option<(POINT, POINT, bool)>,
}

#[derive(Default)]
pub struct Desktop {
    list: Vec<Board>,
    /// El tamaño con el que están guardados los lugares.
    pub scale: Option<f32>,
    texts: Texts,
    /// Con qué se hicieron los cristales.
    look: String,
    /// Procesador y memoria de los últimos minutos.
    past: VecDeque<(f32, f32)>,
    /// Con su lugar entre los fijados.
    icons: Vec<(usize, Rc<Img>)>,
    angle: f32,
    turned: Option<Instant>,
    month: i64,
    /// Cuándo se volvió a leer el fondo, y cómo era: Windows avisa antes de terminar de cambiarlo.
    seen: Option<(Instant, Photo)>,
    pub cut: Option<Cut>,
    making: Option<std::thread::JoinHandle<Cut>>,
    /// Los toques mandan atrás, en vez de adelante.
    pub behind: bool,
}

/// Lo que está delante en el fondo de pantalla, en pequeño.
pub struct Cut {
    of: String,
    touches: Vec<cut::Touch>,
    photo: Photo,
    mask: Vec<u8>,
}

impl Desktop {
    /// Cada widget suelto y dónde está.
    pub fn places(&self) -> impl Iterator<Item = (HWND, Rect)> {
        self.list.iter().map(|b| (b.pane.hwnd, Rect { x: b.at.x as f32, y: b.at.y as f32, w: b.pane.size.cx as f32, h: b.pane.size.cy as f32 }))
    }
}

impl Cut {
    /// Cuánto tapa lo de delante un punto de la pantalla; `x`, `y` de 0 a 1.
    fn over(&self, x: f32, y: f32, color: u32) -> f32 {
        let (px, w, h) = self.photo.grid();
        cut::refine(px, &self.mask, (w, h), (x, y), color)
    }
}

/// La ventana que tiene los iconos del escritorio.
pub fn host() -> Option<HWND> {
    unsafe extern "system" fn look(h: HWND, out: LPARAM) -> BOOL {
        unsafe {
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                *(out.0 as *mut HWND) = h;
                return false.into();
            }
        }
        true.into()
    }
    let mut h = HWND::default();
    let _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut h as isize)) };
    (!h.is_invalid()).then_some(h)
}

/// Cuál foto es: la fecha sola no basta, que dos copiadas a la vez tienen la misma.
fn which() -> (String, Option<std::time::SystemTime>) {
    let path = crate::pc::current_wallpaper();
    let at = fs::metadata(&path).and_then(|m| m.modified()).ok();
    (path, at)
}

/// El fondo en pequeño, unos 240 puntos de ancho.
fn small(scr: RECT) -> Option<Photo> {
    shell::wallpaper(scr, ((scr.right - scr.left) / 240).max(1))
}

/// La hora sin "a. m.", como en el iPhone: con él no cabe.
fn digits(time: &str) -> String {
    let t: String = time.chars().filter(|c| c.is_ascii_digit() || ":.".contains(*c)).collect();
    t.trim_matches('.').into()
}

/// Cómo es, en promedio, la parte de arriba de la foto: ahí va la fecha.
fn top_shade(p: &Photo) -> u32 {
    let (px, w, h) = p.grid();
    let px = &px[..w * (h / 4).max(1).min(h)];
    [16, 8, 0].iter().fold(0, |out, s| out << 8 | (px.iter().map(|p| (p >> s & 255) as u64).sum::<u64>() / px.len().max(1) as u64) as u32)
}

/// Lo más cerca posible, pero siempre dentro de la pantalla.
fn hold((x, y): (f32, f32), (w, h): (f32, f32), room: (f32, f32)) -> (f32, f32) {
    (x.clamp(0.0, (room.0 - w).max(0.0)), y.clamp(0.0, (room.1 - h).max(0.0)))
}

/// Al soltarlo: alineado, y centrado del todo si quedó casi en el centro.
fn fit((x, y): (f32, f32), size: (f32, f32), room: (f32, f32)) -> (f32, f32) {
    let snap = |v: f32| (v / GRID).round() * GRID;
    let mid = (room.0 - size.0) / 2.0;
    hold((if (x - mid).abs() < 1.5 * GRID { mid } else { snap(x) }, snap(y)), size, room)
}

/// El mismo sitio con otro tamaño: crece hacia todos lados, sin moverse del centro. Los lugares se
/// guardan en puntos del widget, que miden `was` o `now`.
fn regrow((x, y): (f32, f32), (w, h): (f32, f32), was: f32, now: f32) -> (f32, f32) {
    let k = was / now;
    ((x + w / 2.0) * k - w / 2.0, (y + h / 2.0) * k - h / 2.0)
}

/// El primer hueco, desde arriba a la derecha: a la izquierda están los iconos.
fn spot((w, h): (f32, f32), room: (f32, f32), taken: &[Rect]) -> (f32, f32) {
    const AWAY: f32 = 16.0;
    let mut x = ((room.0 - w - AWAY) / GRID).floor() * GRID;
    while x >= 0.0 {
        let mut y = 48.0;
        // Abajo queda el dock.
        while y + h <= room.1 - 88.0 {
            if !taken.iter().any(|r| x < r.x + r.w + AWAY && r.x < x + w + AWAY && y < r.y + r.h + AWAY && r.y < y + h + AWAY) {
                return (x, y);
            }
            y += GRID;
        }
        x -= GRID;
    }
    (GRID, 48.0)
}

impl App {
    pub fn toggle_board(&mut self, kind: usize) {
        let id = BOARDS[kind];
        if self.on_desktop(id) {
            self.cfg.boards.retain(|b| b.0 != id);
        } else {
            let (d, scr) = (self.board_scale(), Self::screen());
            let room = ((scr.right - scr.left) as f32 / d, (scr.bottom - scr.top) as f32 / d);
            let taken: Vec<Rect> = self.cfg.boards.iter().filter_map(|b| {
                let (w, h) = SIZES[BOARDS.iter().position(|k| *k == b.0)?];
                let (x, y) = hold((b.1, b.2), (w, h), room);
                Some(Rect { x, y, w, h })
            }).collect();
            let (x, y) = if id == "profundidad" { fit(((room.0 - SIZES[kind].0) / 2.0, 72.0), SIZES[kind], room) } else { spot(SIZES[kind], room, &taken) };
            self.cfg.boards.push((id.into(), x, y));
        }
        self.save_config();
        self.tick_desktop();
    }

    pub fn on_desktop(&self, id: &str) -> bool {
        self.cfg.boards.iter().any(|b| b.0 == id)
    }

    /// Cuántos píxeles mide cada punto de un widget.
    fn board_scale(&self) -> f32 {
        self.dpi * self.cfg.board_size
    }

    /// Windows avisó de otro fondo, u otra forma de acomodarlo.
    pub fn new_wall(&mut self) {
        self.desktop.look.clear();
        (self.desktop.cut, self.desktop.making) = (None, None);
    }

    /// Cada segundo, y al cambiar de ventana.
    pub fn tick_desktop(&mut self) {
        self.tick_piles();
        let now = self.cfg.board_size;
        if let Some(was) = self.desktop.scale.replace(now).filter(|w| *w != now && !self.cfg.boards.is_empty()) {
            for (id, x, y) in &mut self.cfg.boards {
                if let Some(k) = BOARDS.iter().position(|b| b == id) {
                    (*x, *y) = regrow((*x, *y), SIZES[k], was, now);
                }
            }
            if self.sliding.is_none() {
                self.save_config();
            }
        }
        if self.cfg.boards.is_empty() || self.game.is_some() {
            if !self.desktop.list.is_empty() {
                self.desktop = Desktop { scale: Some(now), ..Default::default() };
                let _ = unsafe { KillTimer(Some(self.hwnd), PULSE) };
            }
            return;
        }
        let song = self.song_now();
        let tint = match &*self.cfg.board_tint {
            "fondo" => Some(self.wall_color()),
            "caratula" => song.as_ref().and_then(|s| Some(s.art.as_ref()?.tint)),
            _ => None,
        };
        let (d, scr) = (self.board_scale(), Self::screen());
        let pins: String = self.cfg.pins.iter().map(|p| &*p.path).collect();
        // Si al rato el fondo ya es otro, lo leído era el de antes o uno a medio cambiar.
        if self.desktop.seen.as_ref().is_some_and(|s| s.0.elapsed() > Duration::from_secs(3)) && let Some((_, old)) = self.desktop.seen.take() && small(scr).is_some_and(|p| p.grid() != old.grid()) {
            self.new_wall();
        }
        self.keep_cut();
        let cut = self.desktop.cut.as_ref().map(|c| (&c.of, &c.touches));
        let look = format!("{cut:?} {} {d} {tint:?} {:?} {} {} {scr:?} {:?} {pins}", self.moves(), self.cfg.glass, self.cfg.glass_radius, self.background(), which());
        if self.desktop.look != look {
            self.desktop.list.iter_mut().for_each(|b| b.base.clear());
            self.desktop.icons.clear();
            self.desktop.look = look;
            self.desktop.seen = small(scr).map(|p| (Instant::now(), p));
        }
        // Los que faltan, y los que sobran.
        let want: Vec<(usize, (f32, f32))> = self.cfg.boards.iter().filter_map(|(id, x, y)| Some((BOARDS.iter().position(|b| b == id)?, (*x, *y)))).collect();
        self.desktop.list.retain(|b| want.iter().any(|w| w.0 == b.kind) && b.pane.size.cx == ((SIZES[b.kind].0 + 2.0 * AIR) * d) as i32);
        for &(kind, at) in &want {
            let (w, h) = SIZES[kind];
            let room = ((scr.right - scr.left) as f32 / d, (scr.bottom - scr.top) as f32 / d);
            let (x, y) = hold(at, (w, h), room);
            let at = POINT { x: scr.left + ((x - AIR) * d) as i32, y: scr.top + ((y - AIR) * d) as i32 };
            match self.desktop.list.iter_mut().find(|b| b.kind == kind) {
                Some(b) if b.grab.is_some() || b.at == at => {}
                Some(b) => {
                    b.at = at;
                    b.base.clear();
                }
                None => {
                    let Some(pane) = Pane::new(w!("DockitoEscritorio"), (w + 2.0 * AIR) * d, (h + 2.0 * AIR) * d) else { continue };
                    let _ = unsafe { SetWindowPos(pane.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                    self.desktop.list.push(Board { kind, pane, at, base: vec![], said: String::new(), behind: None, grab: None });
                }
            }
        }
        if self.on_desktop("sistema") && self.gadgets.ticks % 2 == 0 {
            let now = (self.gadgets.cpu, self.gadgets.ram);
            let p = &mut self.desktop.past;
            p.push_back(now);
            if p.len() > PAST {
                p.pop_front();
            }
        }
        // Tapados del todo no hace falta mantenerlos al día; solo la hora, que al destaparla ya debe ser la de ahora.
        let covered = self.fullscreen || unsafe { IsZoomed(GetForegroundWindow()) }.as_bool();
        if !self.fullscreen {
            self.renew_boards(song.as_deref(), tint, covered);
        }
        self.sink_boards();
        let spin = !covered && self.on_desktop("disco") && song.is_some_and(|s| s.playing);
        if spin != self.desktop.turned.is_some() {
            self.desktop.turned = spin.then(Instant::now);
            unsafe { if spin { SetTimer(Some(self.hwnd), PULSE, 50, None); } else { _ = KillTimer(Some(self.hwnd), PULSE) } }
        }
    }

    /// Justo encima de los iconos: así también se ven con Win + D, y nunca tapan una ventana.
    fn sink_boards(&self) {
        let Some(host) = host() else { return };
        unsafe {
            let mut above = GetWindow(host, GW_HWNDPREV).ok();
            let mut there = 0;
            while let Some(h) = above.filter(|h| self.desktop.list.iter().any(|b| b.pane.hwnd == *h)) {
                there += 1;
                above = GetWindow(h, GW_HWNDPREV).ok();
            }
            if there == self.desktop.list.len() {
                return;
            }
            for b in &self.desktop.list {
                let up = GetWindow(host, GW_HWNDPREV).ok().filter(|h| GetWindowLongPtrW(*h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0);
                if up != Some(b.pane.hwnd) {
                    let _ = SetWindowPos(b.pane.hwnd, Some(up.unwrap_or(HWND_TOP)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    /// Hace los cristales que falten y marca los que cambiaron.
    fn renew_boards(&mut self, song: Option<&Song>, tint: Option<u32>, covered: bool) {
        let (d, scr) = (self.board_scale(), Self::screen());
        let moves = self.moves();
        if !covered && self.desktop.list.iter().any(|b| b.base.is_empty()) {
            // El fondo se lee una vez para todos y se suelta: solo queda cada cristal.
            let photo = shell::wallpaper(Self::screen(), 4).unwrap_or_else(|| Photo::plain(self.background()));
            let mut liquid = Liquid::new(photo);
            let l = liquid::crystal(&self.cfg, tint.unwrap_or(self.background()), d);
            let l = if tint.is_some() { Lens { opacity: l.opacity.max(0.6), ..l } } else { l };
            for b in self.desktop.list.iter_mut().filter(|b| b.base.is_empty()) {
                let (w, h) = SIZES[b.kind];
                let size = b.pane.size;
                if BOARDS[b.kind] == "profundidad" {
                    // Sin cristal: solo qué parte del reloj deja ver la foto.
                    b.base = vec![256; (size.cx * size.cy) as usize];
                    let real = shell::wallpaper(scr, 1);
                    if let (Some(c), Some((px, sw, sh))) = (self.desktop.cut.as_ref().filter(|_| !moves), real.as_ref().map(Photo::grid)) {
                        for (i, k) in b.base.iter_mut().enumerate() {
                            let (x, y) = (b.at.x - scr.left + i as i32 % size.cx, b.at.y - scr.top + i as i32 / size.cx);
                            if (0..sw as i32).contains(&x) && (0..sh as i32).contains(&y) {
                                let color = px[y as usize * sw + x as usize];
                                *k = ((1.0 - c.over((x as f32 + 0.5) / sw as f32, (y as f32 + 0.5) / sh as f32, color)) * 256.0) as u32;
                            }
                        }
                    }
                    b.behind = real.as_ref().map(|p| p.part((b.at.x - scr.left, b.at.y - scr.top), (size.cx, size.cy), 2).blurred(if moves { 16.0 } else { 3.0 } * d));
                    b.pane.dirty = true;
                    continue;
                }
                b.base = vec![0; (size.cx * size.cy) as usize];
                let mut c = Canvas { w: size.cx, h: size.cy, px: &mut b.base };
                let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (w * d).round(), h: (h * d).round() };
                // El disco va sin tarjeta: solo su sombra.
                let l = if BOARDS[b.kind] == "disco" { Lens { radius: card.w / 2.0, ..l } } else { l };
                liquid.draw(&mut c, b.at, vec![card], self.cfg.glass[0] * d, l);
                b.pane.dirty = true;
            }
        }
        if self.on_desktop("tus_apps") && self.desktop.icons.is_empty() {
            self.desktop.icons = self.cfg.pins.iter().enumerate().filter_map(|(i, p)| Some((i, Rc::new(shell::icon(&p.path, (44.0 * d) as i32, false)?)))).take(8).collect();
        }
        let today = shell::today();
        for b in self.desktop.list.iter_mut().filter(|b| !covered || ["reloj", "profundidad"].contains(&BOARDS[b.kind])) {
            let said = match BOARDS[b.kind] {
                "reloj" | "profundidad" => format!("{}{}", shell::minute(), self.cfg.clock_style),
                "musica" => song.map_or(String::new(), |s| format!("{}{}{}{}", s.title, s.artist, s.playing, s.position() as i32)),
                "disco" => song.map_or(String::new(), |s| format!("{}{}", s.title, s.art.is_some())),
                "clima" => format!("{:?}{}", self.gadgets.weather().map(|w| (w.now, w.code, w.day)), self.cfg.weather_unit),
                "calendario" => format!("{today:?}{}", self.desktop.month),
                "sistema" => format!("{}", self.gadgets.ticks / 2),
                "pilas" => self.desktop_piles.turn.to_string(),
                _ => String::new(),
            } + if lang::en() { "en" } else { "" };
            b.pane.dirty |= b.said != said;
            b.said = said;
        }
    }

    pub fn draw_boards(&mut self) {
        if !self.desktop.list.iter().any(|b| b.pane.dirty && !b.base.is_empty()) {
            return;
        }
        let song = self.song_now();
        let today = shell::today();
        let from = days(today.0, today.1 + self.desktop.month, 1) - 7;
        let events = self.book.between(from, from + 49);
        let busy: Vec<i64> = (from..from + 50).filter(|d| events.iter().any(|e| e.at.on(*d))).collect();
        let (d, weather) = (self.board_scale(), self.gadgets.weather());
        let mut desk = std::mem::take(&mut self.desktop);
        if desk.texts.len() > 300 {
            desk.texts.clear();
        }
        // Con un color propio, la letra se lee sobre él.
        let tint = match &*self.cfg.board_tint { "fondo" => self.wall_color(), "caratula" => song.as_ref().and_then(|s| Some(s.art.as_ref()?.tint)).unwrap_or(self.background()), _ => self.background() };
        let wall = self.wall_color();
        // Quien corrigió el recorte a mano ya decidió qué va delante.
        let trust = desk.cut.as_ref().is_some_and(|c| !c.touches.is_empty());
        // Blanco como en iOS, salvo que se quiera de color.
        let glass = if self.cfg.board_tint == "cristal" { 0xffffff } else { tint };
        let show = Show { song: song.as_deref(), weather: weather.as_ref(), past: &desk.past, icons: &desk.icons, angle: desk.angle, month: desk.month, busy: &busy, piles: &self.desktop_piles.all };
        for b in desk.list.iter_mut().filter(|b| b.pane.dirty && !b.base.is_empty()) {
            let (base, kind, behind) = (&b.base, b.kind, b.behind.as_ref());
            let deep = BOARDS[kind] == "profundidad";
            b.pane.paint(&self.cfg, d, &mut desk.texts, if deep { ink(behind.map_or(wall, top_shade)) } else { ink(tint) }, b.at, i32::MAX, |ui| {
                if deep {
                    ui.board(kind, &show);
                    let spans = ui.glass_clock(behind, glass);
                    // Si no se fuera a leer la hora, mejor delante.
                    if trust || ui.c.hidden(&spans, ((AIR + 44.0) * d) as i32, base) < 0.5 {
                        ui.c.fade(base);
                    }
                    // Por los huecos de los números el clic se iría al escritorio: también se agarra de ahí.
                    if let (Some(a), Some(z)) = (spans.first(), spans.last()) {
                        let (w, top, end) = (ui.c.w as usize, ((AIR + 44.0) * d) as usize, ((AIR + SIZES[kind].1) * d) as usize);
                        for row in ui.c.px.chunks_mut(w).take(end).skip(top) {
                            row[a.0.max(0) as usize..(z.1.max(0) as usize).min(w)].iter_mut().filter(|p| **p >> 24 == 0).for_each(|p| *p = 1 << 24);
                        }
                    }
                    return;
                }
                ui.c.px.copy_from_slice(base);
                ui.board(kind, &show);
            });
        }
        self.desktop = desk;
    }

    /// El disco da un paso: una vuelta cada seis segundos.
    pub fn spin_board(&mut self) {
        let k = &mut self.desktop;
        let Some(t) = k.turned.replace(Instant::now()) else { return };
        k.angle = (k.angle + t.elapsed().as_secs_f32().min(0.2) * std::f32::consts::TAU / 6.0) % std::f32::consts::TAU;
        k.list.iter_mut().filter(|b| BOARDS[b.kind] == "disco").for_each(|b| b.pane.dirty = true);
    }

    /// Si la foto que se ve se mueve: ahí el recorte no puede seguirla, y el reloj va delante.
    fn moves(&self) -> bool {
        !self.cfg.live.is_empty() && self.live.bad.is_empty() && !["nieve", "luces", "niebla"].contains(&crate::config::motion(&self.cfg.live).unwrap_or_default())
    }

    /// De qué foto es el recorte.
    fn cut_of(&self) -> String {
        if self.cfg.wall.is_empty() { crate::pc::current_wallpaper() } else { self.cfg.wall.clone() }
    }

    /// Recorta la foto cuando cambia, en otro hilo: tarda hasta un segundo.
    fn keep_cut(&mut self) {
        let k = &mut self.desktop;
        if k.making.as_ref().is_some_and(|t| t.is_finished()) {
            k.cut = k.making.take().and_then(|t| t.join().ok());
            self.settings.iter_mut().for_each(|s| s.dirty = true);
        }
        if !self.on_desktop("profundidad") || self.moves() {
            self.desktop.cut = None;
            return;
        }
        let (scr, name) = (Self::screen(), self.cut_of());
        let touches = if self.cfg.cut.1 == name { self.cfg.cut.0.clone() } else { vec![] };
        let of = format!("{scr:?} {:?}", which());
        // El recorte de otra foto estorba más que ninguno.
        self.desktop.cut.take_if(|c| c.of != of);
        if self.desktop.making.is_some() || self.desktop.cut.as_ref().is_some_and(|c| c.touches == touches) {
            return;
        }
        let Some(photo) = small(scr) else { return };
        let me = self.hwnd.0 as isize;
        self.desktop.making = Some(std::thread::spawn(move || {
            let (px, w, h) = photo.grid();
            let mask = cut::cut(px, w, h, &touches);
            // Que se vea ya, sin esperar al próximo segundo.
            let _ = unsafe { PostMessageW(Some(HWND(me as *mut _)), WM_TIMER, WPARAM(1), LPARAM(0)) };
            Cut { of, touches, photo, mask }
        }));
    }

    pub fn fix_cut(&mut self, act: Do) {
        let name = self.cut_of();
        if self.cfg.cut.1 != name {
            self.cfg.cut = (vec![], name);
        }
        match act {
            Do::Side(behind) => self.desktop.behind = behind,
            Do::Uncut => self.cfg.cut.0.clear(),
            _ => {
                let at = self.settings.as_ref().and_then(|s| {
                    let r = s.zones().iter().find(|z| matches!(z.1, Do::Touch))?.0;
                    Some(((s.mouse().0 - r.x) / r.w, (s.mouse().1 - r.y) / r.h))
                });
                if let Some((x, y)) = at.filter(|p| (0.0..1.0).contains(&p.0) && (0.0..1.0).contains(&p.1)) {
                    self.cfg.cut.0.push((x, y, !self.desktop.behind));
                }
            }
        }
        self.save_config();
        self.tick_desktop();
    }

    pub fn board_event(&mut self, h: HWND, msg: u32, lp: LPARAM) {
        let (d, scr) = (self.board_scale(), Self::screen());
        let Some(b) = self.desktop.list.iter_mut().find(|b| b.pane.hwnd == h) else { return };
        // Pasar por encima del reloj no lo cambia, y dibujarlo cuesta.
        b.pane.dirty |= BOARDS[b.kind] != "profundidad";
        let mut m = POINT::default();
        let _ = unsafe { GetCursorPos(&mut m) };
        b.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { (lp.0 as i16 as f32, (lp.0 >> 16) as i16 as f32) };
        match msg {
            WM_LBUTTONDOWN => {
                b.grab = Some((m, b.at, false));
                unsafe { SetCapture(h) };
            }
            WM_MOUSEMOVE => {
                if let Some((from, was, moved)) = &mut b.grab {
                    let first = !*moved;
                    *moved |= (m.x - from.x).abs() + (m.y - from.y).abs() > 5;
                    if *moved {
                        b.at = POINT { x: was.x + m.x - from.x, y: was.y + m.y - from.y };
                        // En el aire va entero: el recorte es de donde estaba. Después solo se corre la ventana.
                        b.pane.dirty = first;
                        if first && BOARDS[b.kind] == "profundidad" {
                            b.base.fill(256);
                        } else {
                            b.pane.show(b.at, i32::MAX);
                        }
                    }
                }
            }
            WM_CAPTURECHANGED => b.grab = None,
            WM_LBUTTONUP => {
                let Some((_, _, moved)) = b.grab.take() else { return };
                let (kind, at, act) = (b.kind, b.at, b.pane.hit().map(|z| z.1));
                let _ = unsafe { ReleaseCapture() };
                if moved {
                    let (x, y) = ((at.x - scr.left) as f32 / d + AIR, (at.y - scr.top) as f32 / d + AIR);
                    let (x, y) = fit((x, y), SIZES[kind], ((scr.right - scr.left) as f32 / d, (scr.bottom - scr.top) as f32 / d));
                    self.cfg.boards.iter_mut().filter(|c| c.0 == BOARDS[kind]).for_each(|c| (c.1, c.2) = (x, y));
                    // En su sitio nuevo el cristal deja ver otra parte del fondo.
                    self.desktop.list.iter_mut().filter(|b| b.kind == kind).for_each(|b| b.at = POINT { x: scr.left + ((x - AIR) * d) as i32, y: scr.top + ((y - AIR) * d) as i32 });
                    self.desktop.list.iter_mut().filter(|b| b.kind == kind).for_each(|b| b.base.clear());
                    self.save_config();
                    self.tick_desktop();
                } else if let Some(act) = act {
                    self.board_click(act);
                }
            }
            WM_RBUTTONUP => {
                self.open_settings(Some(GADGETS));
                self.settings.iter_mut().for_each(|s| s.page = Some(1));
            }
            _ => {}
        }
    }

    fn board_click(&mut self, act: Do) {
        match act {
            Do::Seek => {
                let b = self.desktop.list.iter().find_map(|b| Some((b.pane.hit().filter(|z| matches!(z.1, Do::Seek))?.0, b.pane.mouse.0)));
                if let (Some((r, x)), Some(m)) = (b, self.media()) {
                    m.send(crate::media::Cmd::Seek((x - r.x) / r.w));
                }
            }
            Do::Media(cmd) => self.media().iter().for_each(|m| m.send(cmd.clone())),
            Do::Month(0) => self.desktop.month = 0,
            Do::Month(n) => self.desktop.month += n,
            Do::Day(d) => self.toggle_calendar(Some(d)),
            Do::Tab(t) => self.open_settings(Some(t)),
            Do::Tasks => shell::open("taskmgr.exe", ""),
            Do::Pile(i) => {
                let at = self.desktop.list.iter().find(|b| BOARDS[b.kind] == "pilas").map(|b| super::piles::card(b.at, self.board_scale()));
                at.into_iter().for_each(|r| self.open_pile(i, r));
            }
            Do::Home(i) => {
                if let Some(p) = self.cfg.pins.get(i).map(|p| p.path.clone()) {
                    self.act(Act::Launch(p));
                }
            }
            _ => {}
        }
        self.tick_desktop();
    }
}

struct Show<'a> {
    song: Option<&'a Song>,
    weather: Option<&'a Weather>,
    past: &'a VecDeque<(f32, f32)>,
    icons: &'a [(usize, Rc<Img>)],
    angle: f32,
    month: i64,
    busy: &'a [i64],
    piles: &'a [super::piles::Pile],
}

impl Ui<'_> {
    fn board(&mut self, kind: usize, s: &Show) {
        let (w, h) = SIZES[kind];
        let r = Rect { x: AIR, y: AIR, w, h };
        let mid = r.x + w / 2.0;
        match BOARDS[kind] {
            "reloj" => {
                // Con "p. m." no cabe a 48: se achica lo justo para dejar aire a los lados.
                let time = shell::clock().0;
                let size = 48.0f32.min(48.0 * (w - 32.0) * self.s / self.mask(&time, 48.0, 300).w as f32);
                self.text(&time, mid, r.y + 46.0, 0.5, size, 300, self.fg);
                self.text(&shell::day(shell::today(), w!("dddd, d MMMM")), mid, r.y + 88.0, 0.5, 13.0, 400, self.fg);
            }
            "profundidad" => {
                self.text(&shell::day(shell::today(), w!("dddd, d MMMM")), mid, r.y + 24.0, 0.5, 26.0, 600, self.fg);
            }
            "musica" if s.song.is_some() => self.music(r, s.song),
            "musica" => {
                self.text("\u{e8d6}", mid, r.y + 58.0, 0.5, 30.0, 400, self.dim());
                self.text(tr("No suena nada", "Nothing playing"), mid, r.y + 100.0, 0.5, 13.0, 400, self.dim());
            }
            "disco" => self.record(r, s.song, s.angle),
            "clima" if self.cfg.weather_place.is_empty() => {
                self.sky(widget::sky(0).0, true, mid, r.y + 90.0, 72.0);
                self.text(tr("Elige tu ciudad", "Choose your city"), mid, r.y + 160.0, 0.5, 14.0, 600, self.fg);
                self.zone(r.x, r.y, r.w, r.h, Do::Tab(GADGETS));
            }
            "clima" => self.weather_card(r, s.weather),
            "calendario" => self.calendar(r, s.month, s.busy),
            "sistema" => self.graph(r, s.past),
            "pilas" => self.piles(r, s.piles),
            _ => {
                for (i, (pin, img)) in s.icons.iter().enumerate() {
                    let (x, y) = (r.x + 14.0 + (i % 4) as f32 * 52.0, r.y + 14.0 + (i / 4) as f32 * 54.0);
                    if self.zone(x, y, 48.0, 48.0, Do::Home(*pin)) {
                        self.fill(x, y, 48.0, 48.0, 12.0, self.fg, 0.15);
                    }
                    let q = self.px(x + 2.0, y + 2.0, 44.0, 44.0);
                    self.c.image(img, q, 1.0);
                }
            }
        }
    }

    /// La hora en números de cristal, que doblan la foto de atrás.
    fn glass_clock(&mut self, photo: Option<&Photo>, tint: u32) -> Vec<(i32, i32)> {
        let mid = ((AIR + SIZES[1].0 / 2.0) * self.s) as i32;
        let time = digits(&shell::clock().0);
        let plain = Photo::plain(tint);
        self.c.clock(&time, &self.cfg.clock_style, self.s, mid, AIR * self.s, photo.unwrap_or(&plain), tint, |c, size, weight| shell::text(&[(c, size, weight)]))
    }

    /// Un vinilo con la carátula en el centro.
    fn record(&mut self, r: Rect, song: Option<&Song>, angle: f32) {
        let q = self.px(r.x, r.y, r.w, r.h);
        let art = song.and_then(|s| s.art.as_ref()).map(|a| &a.big);
        let tint = song.and_then(|s| s.art.as_ref()).map_or(0x3a3a40, |a| a.tint);
        self.c.record(q, art, tint, angle);
        self.zone(r.x, r.y, r.w, r.h, Do::Media(crate::media::Cmd::Toggle));
    }

    fn graph(&mut self, r: Rect, past: &VecDeque<(f32, f32)>) {
        let (cpu, ram) = past.back().copied().unwrap_or_default();
        self.zone(r.x, r.y, r.w, r.h, Do::Tasks);
        for (i, (name, v, rgb)) in [("CPU", cpu, 0x32ade6), ("RAM", ram, 0x30b158)].into_iter().enumerate() {
            let x = r.x + 20.0 + i as f32 * 104.0;
            self.fill(x, r.y + 20.0, 8.0, 8.0, 4.0, rgb, 1.0);
            self.text(name, x + 14.0, r.y + 24.0, 0.0, 12.0, 400, self.dim());
            self.text(&format!("{:.0} %", v * 100.0), x + 44.0, r.y + 24.0, 0.0, 14.0, 600, self.fg);
        }
        let (bottom, tall, step) = (r.y + r.h - 16.0, 74.0, (r.w - 40.0) / PAST as f32);
        let first = PAST - past.len();
        for (i, (cpu, ram)) in past.iter().enumerate() {
            let x = r.x + 20.0 + (first + i) as f32 * step;
            let (c, m) = ((cpu * tall).max(2.0), (ram * tall).max(2.0));
            self.fill(x, bottom - c, step - 1.0, c, 1.5, 0x32ade6, 0.85);
            self.fill(x, bottom - m, step, 2.0, 1.0, 0x30b158, 1.0);
        }
    }

    /// La foto con lo de atrás oscurecido; cada toque corrige el recorte.
    pub fn depth(&mut self, photo: &Photo, cut: Option<&Cut>, behind: bool) {
        self.title(tr("Recorte de la foto", "Photo cutout"));
        let (x, w) = (SIDE + 24.0, W - SIDE - 48.0);
        let (_, pw, ph) = photo.grid();
        let tall = w * (ph as f32 / pw as f32).min(0.7);
        let r = self.px(x, 68.0, w, tall);
        self.c.photo(r, photo, 0.0);
        if let Some(c) = cut {
            let (_, cw, ch) = c.photo.grid();
            let (px, wide) = (&mut self.c.px, self.c.w);
            for y in r.y as i32..(r.y + r.h) as i32 {
                for x in r.x as i32..(r.x + r.w) as i32 {
                    let (u, v) = ((x as f32 - r.x) / r.w * cw as f32, (y as f32 - r.y) / r.h * ch as f32);
                    if c.mask.get(v as usize * cw + (u as usize).min(cw - 1)).is_some_and(|m| *m < 128) {
                        let p = &mut px[(y * wide + x) as usize];
                        *p = 0xff000000 | (*p >> 2 & 0x3f3f3f) + 0x300048;
                    }
                }
            }
        }
        self.zones.push((r, Do::Touch));
        for &(u, v, front) in &self.cfg.cut.0 {
            let (cx, cy) = (x + u * w, 68.0 + v * tall);
            self.fill(cx - 6.0, cy - 6.0, 12.0, 12.0, 6.0, 0xffffff, 1.0);
            self.fill(cx - 4.0, cy - 4.0, 8.0, 8.0, 4.0, if front { 0x30b158 } else { 0xff453a }, 1.0);
        }
        self.y = 68.0 + tall + 16.0;
        let cy = self.y + 14.0;
        self.fill(x, self.y, 220.0, 28.0, 14.0, self.fg, 0.1);
        for (i, t) in [tr("Va delante", "In front"), tr("Va detrás", "Behind")].into_iter().enumerate() {
            let (x, on) = (x + i as f32 * 110.0, behind == (i == 1));
            self.zone(x, self.y, 110.0, 28.0, Do::Side(i == 1));
            if on {
                self.fill(x + 2.0, self.y + 2.0, 106.0, 24.0, 12.0, if i == 0 { 0x30b158 } else { 0xff453a }, 1.0);
            }
            self.text(t, x + 55.0, cy, 0.5, 12.5, 400, if on { 0xffffff } else { self.fg });
        }
        self.button(tr("Automático", "Automatic"), W - 24.0 - 212.0, cy, 104.0, self.fg, Do::Uncut);
        self.button(tr("Listo", "Done"), W - 24.0 - 100.0, cy, 100.0, self.fg, Do::Guide(Some(1)));
        self.text(tr("Lo que está en color tapa el reloj. Si algo no quedó bien, elige si va delante o detrás y tócalo.", "What is in color covers the clock. If something is wrong, choose in front or behind and click it."), x, cy + 34.0, 0.0, 12.0, 400, self.dim());
        self.text(tr("Arrastra el reloj en el escritorio para que algo lo tape un poco. Si no se fuera a leer la hora, va delante.", "Drag the clock on the desktop so that something covers it. If you could not read the time, it goes in front."), x, cy + 52.0, 0.0, 12.0, 400, self.dim());
    }

    /// La página de ajustes.
    pub fn boards(&mut self) {
        const ROW: f32 = 38.0;
        self.title("Widgets");
        self.places(true);
        self.sheet(BOARDS.len() as f32 * ROW);
        for (i, id) in BOARDS.iter().enumerate() {
            let (name, glyph, hint) = NAMES[i];
            let (cy, en) = (self.y + ROW / 2.0, lang::en() as usize);
            let lit = self.cfg.boards.iter().any(|b| b.0 == *id);
            self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 8.0, if lit { accent() } else { self.fg }, if lit { 1.0 } else { 0.12 });
            self.text(glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, if lit { 0xffffff } else { self.fg });
            self.text(name[en], SIDE + 78.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(hint[en], SIDE + 78.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.zone(W - 86.0, self.y, 50.0, ROW, Do::Board(i));
            if lit && *id == "profundidad" {
                self.button(tr("Recorte…", "Cutout…"), W - 188.0, cy, 88.0, self.fg, Do::Guide(Some(2)));
            }
            self.toggle(W - 82.0, cy, lit);
            self.y += ROW;
        }
        self.y += 14.0;
        self.card(3);
        self.segments(tr("Reloj de cristal", "Glass clock"), "reloj_estilo", &[(tr("Relleno", "Filled"), "lleno"), (tr("Plantilla", "Stencil"), "plantilla"), (tr("Rieles", "Rails"), "rieles"), (tr("Alto", "Tall"), "alto")]);
        self.segments(tr("Color", "Color"), "escritorio_color", &[(tr("Cristal", "Glass"), "cristal"), (tr("Del fondo", "Wallpaper"), "fondo"), (tr("Carátula", "Cover"), "caratula")]);
        self.slider(tr("Tamaño", "Size"), "escritorio_tamano", (0.6, 1.4, 0.05), |v| format!("{:.0} %", v * 100.0));
        self.text(tr("Arrástralos a donde quieras. Quedan debajo de tus ventanas y se van en los juegos.", "Drag them anywhere. They stay below your windows and leave during games."), SIDE + 24.0, H - 24.0, 0.0, 11.5, 400, self.dim());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_stay_on_screen() {
        assert_eq!(fit((13.0, 1.0), (200.0, 100.0), (1920.0, 1080.0)), (16.0, 0.0));
        assert_eq!(fit((5000.0, -40.0), (200.0, 100.0), (1920.0, 1080.0)), (1720.0, 0.0));
        let mut taken = vec![];
        for (w, h) in SIZES {
            let (x, y) = spot((w, h), (1920.0, 1080.0), &taken);
            let r = Rect { x, y, w, h };
            assert!(!taken.iter().any(|t: &Rect| x < t.x + t.w && t.x < x + w && y < t.y + t.h && t.y < y + h), "{x} {y}");
            taken.push(r);
        }
        let hours = ["02:26 a. m.", "7:29 AM", "19:05", "9.45", "오후 2:26", "2:26 p.m."].map(digits);
        assert_eq!(hours, ["02:26", "7:29", "19:05", "9.45", "2:26", "2:26"]);
        // Al cambiar de tamaño, y de vuelta, el centro no se mueve.
        let (size, wide) = (SIZES[1], |k: f32| (1920.0 / k, 1080.0 / k));
        let home = fit((676.0, 72.0), size, wide(1.0));
        assert_eq!(home.0, 680.0);
        let mut at = home;
        for (was, now) in [(1.0, 1.05), (1.05, 1.4), (1.4, 0.6), (0.6, 1.0)] {
            at = regrow(at, size, was, now);
            assert!(((hold(at, size, wide(now)).0 + size.0 / 2.0) * now - 960.0).abs() < 0.1);
        }
        assert!((at.0 - home.0).abs() + (at.1 - home.1).abs() < 0.1);
        // Una pantalla más pequeña que el widget.
        assert_eq!(fit((50.0, 50.0), (900.0, 700.0), (800.0, 600.0)), (0.0, 0.0));
    }
}
