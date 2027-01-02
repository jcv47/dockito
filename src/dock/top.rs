//! Barra superior: menú Inicio y app activa a la izquierda, sistema a la
//! derecha, y en el centro un notch que crece para controlar la música.
//! Con «Isla», el notch flota como una píldora: sus medidas están en `crate::isle`.

use crate::quick::{Cmd as Loud, Quick};
use super::{settings::*, *};
use crate::{isle, lyrics};
use crate::media::{Cmd, Media, Song};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};

pub const BAR: f32 = 28.0;
/// Lienzo del notch: lo transparente deja pasar los clics.
const AREA: (f32, f32) = (460.0, tray::TALL + 18.0);
const OPEN: (f32, f32) = (400.0, 204.0);
/// Alto del lienzo mientras está recogido: animar algo tan pequeño no cuesta nada.
const REST: f32 = BAR + 1.0;
const BLACK: u32 = 0x000000;
const WHITE: u32 = 0xf5f5f7;
const GRAY: u32 = 0x98989f;
/// Lo que se toca de la isla (`Do::Isle`): el punto de la cámara y el micrófono, y en una llamada, silenciarse e ir a ella.
const POP: u8 = 0;
const DOT: u8 = 1;
const MUTE: u8 = 2;
const GO: u8 = 3;
/// Alto de lo que salta con dos renglones, como un aviso.
const NOTE: f32 = 62.0;
/// La fila de la llamada, con el notch abierto.
const CALL: f32 = 52.0;
const GREEN: u32 = 0x30d158;
const RED: u32 = 0xff453a;

/// Lo que salta en el notch un momento, como el cargador que se conecta. En la isla, con un saltito.
/// Con `text`, es un aviso: más alto, con dos renglones.
pub struct Pop {
    glyph: &'static str,
    rgb: u32,
    title: String,
    /// Lo corto a la derecha, como el porcentaje.
    side: String,
    text: String,
    icon: Option<Arc<Img>>,
    /// Es un aviso de Windows: dura lo que él, y el clic lo abre.
    toast: bool,
    from: Instant,
    until: Instant,
}

impl Pop {
    pub fn new(glyph: &'static str, rgb: u32, title: &str, side: String, secs: f32) -> Self {
        let from = Instant::now();
        Pop { glyph, rgb, title: title.into(), side, text: String::new(), icon: None, toast: false, from, until: from + Duration::from_secs_f32(secs) }
    }

    /// Un aviso: qué es y lo que dice.
    pub fn note(glyph: &'static str, rgb: u32, title: &str, text: &str, icon: Option<Arc<Img>>, toast: bool) -> Self {
        // El de Windows se va cuando él lo quite, y si algo falla, al minuto; los demás, a los seis segundos.
        Pop { text: text.into(), icon, toast, ..Self::new(glyph, rgb, title, String::new(), if toast { 60.0 } else { 6.0 }) }
    }

    /// Cuánto se estira desde el ancho `w` de siempre.
    fn wide(&self, w: f32) -> f32 {
        if self.text.is_empty() { (w + 40.0).max(240.0) } else { 340.0 }
    }

    /// El saltito del principio, hacia abajo y de vuelta.
    fn hop(&self) -> f32 {
        let k = self.from.elapsed().as_secs_f32() / 0.3;
        if k < 1.0 { 4.0 * (k * std::f32::consts::PI).sin() } else { 0.0 }
    }
}

/// Una llamada: la app tiene el micrófono abierto. Nada de meterse en ella: se calla el micrófono de Windows,
/// y colgar se hace en su ventana.
pub struct Call {
    pub app: &'static str,
    /// Cómo la anota Windows, para encontrar su ventana.
    key: String,
    pub since: Instant,
    mic: Option<shell::Mic>,
    /// Cuánto suena el micrófono, de 0 a 1, y si está callado.
    pub level: f32,
    pub quiet: bool,
    /// El micrófono que se calló desde aquí: al acabar la llamada vuelve, o quedaría callado para todo Windows.
    hushed: Option<shell::Mic>,
}

pub struct Pane {
    pub hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    pub size: SIZE,
    zones: Vec<(Rect, Do)>,
    pub mouse: (f32, f32),
    pub dirty: bool,
    /// Para aparecer y desaparecer sin volver a dibujar.
    pub alpha: f32,
    /// Los cambios bajo el mouse se funden en vez de saltar. Quien lo pide llama a `ease`.
    pub fades: bool,
    /// Las filas a la vista, si no son todas: se va por arriba.
    rows: Option<i32>,
    /// Al cerrarse se desvanece.
    pub lingers: bool,
    fade: Fade,
    last: std::cell::Cell<(POINT, i32)>,
}

/// Funde lo que se veía con lo recién dibujado cuando el mouse entra, sale o pulsa algo.
/// Fuera de esos instantes no guarda nada.
#[derive(Default)]
pub struct Fade {
    old: Vec<u32>,
    new: Vec<u32>,
    from: Option<Instant>,
    hot: Option<[i32; 2]>,
    down: bool,
}

const MELT: f32 = 0.12;

impl Fade {
    /// Antes de volver a dibujar: `hot` es lo que está bajo el mouse.
    pub fn before(&mut self, px: &[u32], hot: Option<Rect>) -> bool {
        let hot = hot.map(|r| [r.x as i32, r.y as i32]);
        let down = hot.is_some() && unsafe { GetKeyState(VK_LBUTTON.0 as i32) } < 0;
        // Arrastrando algo, el rastro estorbaría.
        if down != self.down || (!down && hot != self.hot) {
            self.old = px.to_vec();
            self.from = Some(Instant::now());
        }
        (self.hot, self.down) = (hot, down);
        down
    }

    /// Lo recién dibujado es a donde hay que llegar.
    pub fn after(&mut self, px: &mut [u32]) {
        if self.from.is_some() {
            self.new = px.to_vec();
            self.step(px);
        }
    }

    /// Un cuadro más. Devuelve si cambió algo.
    pub fn step(&mut self, px: &mut [u32]) -> bool {
        let Some(from) = self.from else { return false };
        let t = from.elapsed().as_secs_f32() / MELT;
        // La ventana cambió de tamaño: no hay de dónde venir.
        if t >= 1.0 || self.old.len() != self.new.len() || self.new.len() != px.len() {
            if self.new.len() == px.len() {
                px.copy_from_slice(&self.new);
            }
            (self.from, self.old, self.new) = (None, vec![], vec![]);
            return true;
        }
        crate::draw::melt(px, &self.old, &self.new, t * (2.0 - t));
        true
    }
}

/// Cuántos paneles se están desvaneciendo, y el aviso para que se vayan ya.
static GHOSTS: AtomicUsize = AtomicUsize::new(0);
static HASTE: AtomicUsize = AtomicUsize::new(0);

/// Que no quede nada a medio irse: se va a fotografiar la pantalla.
pub fn vanish() {
    HASTE.fetch_add(1, Relaxed);
    let from = Instant::now();
    while GHOSTS.load(Relaxed) > 0 && from.elapsed() < Duration::from_millis(60) {
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// El panel ya se cerró y soltó el foco; una copia que no recibe clics se desvanece en su sitio.
/// En su propio hilo, para que abrir lo elegido no la deje a medias.
fn linger(dc: HDC, bmp: HBITMAP, (at, rows): (POINT, i32), wide: i32, alpha: f32) {
    let (dc, bmp, haste) = (dc.0 as isize, bmp.0 as isize, HASTE.load(Relaxed));
    let (tell, shown) = std::sync::mpsc::channel();
    GHOSTS.fetch_add(1, Relaxed);
    std::thread::spawn(move || {
        let (dc, bmp) = (HDC(dc as *mut _), HBITMAP(bmp as *mut _));
        if let Ok(h) = create_window(w!("DockitoFantasma"), WS_EX_LAYERED | WS_EX_TRANSPARENT) {
            let (from, size) = (Instant::now(), SIZE { cx: wide, cy: rows });
            update_layered(h, at, size, dc, alpha);
            let _ = unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
            let _ = tell.send(());
            while HASTE.load(Relaxed) == haste {
                let t = from.elapsed().as_secs_f32() / MELT;
                if t >= 1.0 {
                    break;
                }
                update_layered(h, at, size, dc, alpha * (1.0 - t * t));
                if unsafe { DwmFlush() }.is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
            let _ = unsafe { DestroyWindow(h) };
        }
        unsafe {
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
        }
        GHOSTS.fetch_sub(1, Relaxed);
    });
    // Hasta que la copia tape el sitio, para que no parpadee.
    let _ = shown.recv_timeout(Duration::from_millis(30));
}

/// El reloj del ecualizador en la ventana del notch. El 1 es el del cursor de las notas.
const BEAT: usize = 2;
/// Apartado, cada cuánto mira si el mouse ya se fue.
const ASIDE: usize = 3;

impl Top {
    fn beat(&mut self, on: bool) {
        if on != self.beating {
            self.beating = on;
            unsafe { if on { SetTimer(Some(self.island.hwnd), BEAT, 30, None); } else { _ = KillTimer(Some(self.island.hwnd), BEAT) } }
        }
    }
}

pub struct Top {
    /// La franja de lado a lado; sin ella solo queda el notch.
    bar: Option<Pane>,
    island: Pane,
    glass: Option<Glass>,
    media: Media,
    texts: Texts,
    /// El volumen, solo mientras el notch está abierto.
    quick: Option<Quick>,
    /// Dónde está la barrita que se arrastra.
    drag: Option<Rect>,
    /// La app cuyo volumen se arrastra; `None`, el general.
    held: Option<String>,
    /// El reloj del ecualizador, con el notch cerrado.
    beating: bool,
    pub hover: bool,
    /// Se le dio clic a un aviso: no se abre hasta que el mouse salga y vuelva.
    hold: bool,
    /// La barra que se esconde sola: 0 a la vista, 1 escondida, y desde cuándo nadie la usa.
    low: f32,
    left: Instant,
    /// Escondida, desde cuándo está el mouse en el borde.
    near: Option<Instant>,
    /// El notch que se quita de encima de una ventana: 0 en su sitio, 1 apartado, cuándo se vio ahí el mouse, y desde cuándo toca el borde.
    aside: f32,
    away: Option<Instant>,
    edge: Option<Instant>,
    /// 0 recogido, 1 abierto; lo mueve un resorte.
    open: f32,
    speed: f32,
    /// Cuánto se mueve el ecualizador: baja a 0 en pausa.
    level: f32,
    /// Ancho recogido, que depende del título. En la isla lo mueve un resorte: crece y se encoge con rebote.
    width: f32,
    width_speed: f32,
    /// Alto abierto, que depende de la pestaña.
    tall: f32,
    /// La canción a la vista y, mientras se funden, la anterior.
    shown: Option<Arc<Song>>,
    old: Option<Arc<Song>>,
    /// 0 al cambiar de canción, 1 cuando la nueva ya se ve entera.
    fresh: f32,
    /// Las letras pedidas: de qué canción (artista y título) y lo que llegó, que queda en nada si no hay.
    words: Option<(String, Arc<Mutex<Option<lyrics::Verses>>>)>,
    /// El verso a la vista y desde cuándo, para que entre fundiéndose.
    verse: Option<(String, Instant)>,
    /// En la isla, 0 junta y 1 partida en dos burbujas: la música y lo otro.
    apart: f32,
    /// Quién usa ahora la cámara y quién el micrófono.
    eyes: [Vec<String>; 2],
    /// Lo que salta, y cuánto se ve: 0 nada, 1 afuera; lo mueve un resorte.
    pop: Option<Pop>,
    pops: f32,
    pop_speed: f32,
    /// La batería la última vez que se miró, para saber cuándo se conecta el cargador.
    power: Option<(u8, bool)>,
    born: Instant,
    drawn: Instant,
    said: String,
    net: (&'static str, bool),
    /// Cuándo se volverá a mirar la red.
    net_at: Instant,
}

/// Estado visible del notch en un cuadro.
struct Look {
    open: f32,
    width: f32,
    level: f32,
    fresh: f32,
    secs: f64,
    volume: Option<(f32, bool)>,
    tall: f32,
    apart: f32,
    eyes: [Vec<String>; 2],
    pops: f32,
    /// El verso que suena, y cuánto se ve mientras entra.
    verse: Option<(String, f32)>,
    /// Cuánto late con la música, y de qué color.
    beat: (f32, u32),
}

/// El dibujo del altavoz para ese volumen.
pub fn loud(v: f32, quiet: bool) -> &'static str {
    match v {
        _ if quiet => "\u{e74f}",
        v if v < 0.01 => "\u{e992}",
        v if v < 0.34 => "\u{e993}",
        v if v < 0.67 => "\u{e994}",
        _ => "\u{e995}",
    }
}

impl Pane {
    pub fn new(class: PCWSTR, w: f32, h: f32) -> Option<Self> {
        let size = SIZE { cx: w as i32, cy: h as i32 };
        let hwnd = create_window(class, WS_EX_LAYERED).ok()?;
        let Some((dc, bmp, px)) = shell::dib(size.cx, size.cy) else {
            let _ = unsafe { DestroyWindow(hwnd) };
            return None;
        };
        Some(Self { hwnd, dc, bmp, px, size, zones: vec![], mouse: (-1.0, -1.0), dirty: true, alpha: 1.0, fades: false, rows: None, lingers: false, fade: Fade::default(), last: Default::default() })
    }

    pub fn zones(&self) -> &[(Rect, Do)] {
        &self.zones
    }

    pub fn hit(&self) -> Option<(Rect, Do)> {
        self.zones.iter().rfind(|(r, _)| inside(r, self.mouse)).cloned()
    }

    pub fn paint(&mut self, cfg: &Config, dpi: f32, texts: &mut Texts, fg: u32, at: POINT, rows: i32, draw: impl FnOnce(&mut Ui)) {
        self.dirty = false;
        // Solo las primeras filas, si con eso basta: la ventana se ajusta a ellas.
        let (w, h) = (self.size.cx, rows.min(self.size.cy));
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (w * h) as usize) };
        let hot = if self.fades { self.hit().filter(|(_, d)| !matches!(d, Do::Nothing | Do::Seek | Do::Slide(..))).map(|(r, _)| r) } else { None };
        let down = self.fades && self.fade.before(px, hot);
        px.fill(0);
        let mut ui = Ui { c: Canvas { w, h, px }, s: dpi, texts, zones: vec![], mouse: self.mouse, cfg, fg, card: 0, veil: 0.0, y: 0.0, a: 1.0, press: hot.filter(|_| down), deep: None };
        draw(&mut ui);
        self.zones = ui.zones;
        self.fade.after(px);
        self.show(at, rows);
    }

    /// Avanza el fundido, sin volver a dibujar. Devuelve si hay que seguir.
    pub fn ease(&mut self) -> bool {
        if self.fade.from.is_none() {
            return false;
        }
        let (at, rows) = self.last.get();
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (self.size.cx * rows.min(self.size.cy)) as usize) };
        self.fade.step(px);
        self.show(at, rows);
        true
    }

    /// Si los clics son de lo que hay debajo.
    fn click_through(&self, on: bool) {
        unsafe {
            let old = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let new = if on { old | WS_EX_TRANSPARENT.0 as isize } else { old & !(WS_EX_TRANSPARENT.0 as isize) };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new);
        }
    }

    pub fn show(&self, at: POINT, rows: i32) {
        self.last.set((at, rows));
        let seen = self.rows.unwrap_or(rows).min(self.size.cy);
        update_part(self.hwnd, at, SIZE { cx: self.size.cx, cy: seen }, self.dc, self.rows.map_or(0, |r| self.size.cy - r), self.alpha);
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            // Libera el espacio reservado, si lo había.
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
            SHAppBarMessage(ABM_REMOVE, &mut d);
            let (at, rows) = self.last.get();
            if self.lingers && self.alpha > 0.3 && rows > 0 {
                linger(self.dc, self.bmp, (at, rows.min(self.size.cy)), self.size.cx, self.alpha);
                let _ = DestroyWindow(self.hwnd);
                return;
            }
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

impl Ui<'_> {
    /// Texto recortado con puntos suspensivos si no cabe en `max`.
    pub fn fit(&mut self, t: &str, x: f32, cy: f32, align: f32, size: f32, weight: i32, rgb: u32, max: f32) {
        let w = self.mask(t, size, weight).w as f32 / self.s;
        if w <= max {
            return self.text(t, x, cy, align, size, weight, rgb);
        }
        let n = t.chars().count().min(120) as f32 * max / w;
        let cut: String = t.chars().take((n as usize).saturating_sub(2)).collect();
        self.text(&format!("{}…", cut.trim_end()), x, cy, align, size, weight, rgb);
    }

    /// Rectángulo sin redondear a píxeles: lo que se mueve despacio daría saltos.
    pub fn exact(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x: x * self.s, y: y * self.s, w: w * self.s, h: h * self.s }
    }

    fn notch(&mut self, song: Option<&Song>, old: Option<&Song>, t: &Look, tray: &tray::Tray, pop: Option<&Pop>) {
        let e = t.open;
        let mix = |a: f32, b: f32| a + (b - a) * e;
        // Lo que salta estira lo recogido, y lo de siempre se va mientras tanto.
        let k = if pop.is_some() { t.pops.max(0.0) } else { 0.0 };
        let cw = t.width + (pop.map_or(t.width, |p| p.wide(t.width)) - t.width) * k;
        // Un aviso además crece hacia abajo, y se redondea más.
        let note = pop.filter(|p| !p.text.is_empty()).map_or(0.0, |_| k);
        let round = e.max(0.4 * note.min(1.0));
        let (w, h) = (mix(cw, OPEN.0), mix(BAR + (NOTE - BAR) * note, t.tall));
        // Lo recogido se va al principio del movimiento y lo abierto llega al final.
        let (small, large) = ((1.0 - e * 3.0).clamp(0.0, 1.0) * (1.0 - k * 2.0).clamp(0.0, 1.0), ((e - 0.45) / 0.55).clamp(0.0, 1.0));
        let isle = self.cfg.isle;
        // Una canción en pausa no se ve en la isla en reposo: aparece a medida que la píldora crece.
        let show = if isle { ((t.width - isle::IDLE) / (150.0 - isle::IDLE)).clamp(0.0, 1.0) } else { 1.0 };
        // En la isla la canción se queda en la píldora y lo otro va en su burbuja, sin turnarse.
        let peek = tray::peek(tray, song.is_some() && !isle, tray.since.map_or(0.0, |s| s.elapsed().as_secs_f64()));
        let two = peek.as_ref().filter(|_| isle && song.is_some() && small > 0.0);
        // Lo corto, como el tiempo que le queda al temporizador, va junto al icono.
        let label = two.and_then(|p| [&p.text, &p.side].into_iter().find(|s| !s.is_empty() && s.chars().count() <= 7).cloned());
        let extra = label.as_ref().map_or(0.0, |l| self.mask(l, 11.0, 600).w as f32 / self.s + 6.0);
        let (shift, bubble) = isle::split(w, if isle { t.apart * small } else { 0.0 }, BAR, extra);
        let mid = AREA.0 / 2.0 - shift;
        let x = mid - w / 2.0;
        // En una llamada, lo que la lleva se ilumina mientras se habla.
        let glow = tray.call.as_ref().filter(|c| !c.quiet).map_or(0.0, |c| c.level) * small;
        // Sin llamada, late con la música, del color de la carátula.
        let (glow, lit) = if tray.call.is_some() { (glow, GREEN) } else { (t.beat.0 * small, t.beat.1) };
        let (shape, edge) = if isle {
            let mut s = isle::shape(x, w, h.min(AREA.1 - 1.0), round, BAR);
            s.y += pop.map_or(0.0, Pop::hop);
            // Un fondo que no se ve, hasta el borde: el mouse arriba del todo sigue llegando a la isla. Con burbuja llega
            // hasta donde ella estaba: al abrirse se encoge, y sin esto el mouse quedaría fuera y la isla se cerraría.
            let (far, tall) = if two.is_some() {
                let (shift, b) = isle::split(t.width, t.apart, BAR, extra);
                (AREA.0 / 2.0 - shift + b.x + b.w, BAR)
            } else {
                (0.0, s.y + 1.0)
            };
            let under = self.exact(s.x, 0.0, far.max(s.x + s.w) - s.x, tall);
            self.c.rrect(under, 0.0, BLACK, isle::HIT, 0.0);
            if bubble.h > 0.0 {
                let b = self.exact(mid + bubble.x, bubble.y, bubble.w, bubble.h);
                self.halo(b, bubble.r, glow, lit);
                self.c.rrect(b, bubble.r * self.s, BLACK, 1.0, 0.0);
                self.zone(mid + bubble.x, 0.0, bubble.w, BAR, Do::Nothing);
            }
            let r = self.exact(s.x, s.y, s.w, s.h);
            self.halo(r, s.r, if bubble.h > 0.0 { 0.0 } else { glow }, lit);
            self.c.rrect(r, s.r * self.s, BLACK, 1.0, 0.0);
            (r, (s.x + s.w).max(if bubble.h > 0.0 { mid + bubble.x + bubble.w } else { 0.0 }))
        } else {
            let r = self.exact(x, 0.0, w, h);
            let radius = 11.0 + 19.0 * round;
            self.halo(self.exact(x, -8.0, w, h + 8.0), radius, glow, lit);
            self.c.notch(r, radius * self.s, (6.0 + 6.0 * round) * self.s, BLACK);
            (r, x + w)
        };
        self.eyes(edge, &t.eyes);
        // Primero, así cualquier botón queda por encima.
        self.zone(x, 0.0, w, h, Do::Nothing);
        if let Some(p) = pop {
            let a = ((k - 0.5) / 0.5).clamp(0.0, 1.0) * (1.0 - e * 3.0).clamp(0.0, 1.0);
            self.pop(p, x, w, if isle { p.hop() } else { 0.0 }, a);
            // Encima no la abre: un clic abre el aviso, o la deja abrirse.
            if k > 0.5 && e == 0.0 {
                self.zone(x, 0.0, w, BAR + (NOTE - BAR) * note, Do::Isle(POP));
            }
        }
        if let (Some(p), true) = (two, bubble.h > 0.0) {
            // La burbuja: su icono y, si cabe, lo corto. Crece junto con lo que lleva.
            let (k, cx) = (bubble.h / (BAR - 2.0 * isle::GAP), mid + bubble.x + bubble.h / 2.0);
            self.a = small * k * k;
            self.text(p.glyph, cx, BAR / 2.0, 0.5, 11.0, 400, p.rgb);
            // Lo corto, solo cuando ya cabe: a medio crecer se saldría.
            if let Some(l) = label.as_ref().filter(|_| k > 0.95) {
                self.text(l, cx + bubble.h / 2.0 + 1.0, BAR / 2.0, 0.0, 11.0, 600, WHITE);
            }
            if let Some(v) = p.part.filter(|v| *v < 1.0) {
                let r = self.exact(mid + bubble.x + 7.0, BAR - isle::GAP - 4.0, ((bubble.w - 14.0) * v).max(2.0), 2.0);
                self.c.rrect(r, r.h, p.rgb, self.a, 0.0);
            }
        }
        let ready = e > 0.8;
        // Lo que aún no cabe, que no asome por fuera mientras se abre.
        let crop = |ui: &mut Self| {
            let r = ui.exact(x - 12.0, 0.0, w + 24.0, h);
            ui.c.crop(r);
        };
        // La canción anterior se funde con la nueva.
        let both = || old.map(|s| (s, 1.0 - t.fresh)).into_iter().chain(song.map(|s| (s, t.fresh)));
        // La luz se suma a lo que haya: solo sobre el negro, antes de cualquier icono.
        for (art, k) in both().filter_map(|(s, k)| Some((s.art.as_ref()?, k))).filter(|_| tray.page == tray::MUSIC) {
            self.c.glow(&art.blur, shape, 0.55 * large * k);
        }
        if large > 0.0 {
            self.a = large;
            self.tray_tabs(mid, h - tray::TABS / 2.0 - 4.0, tray, ready);
        }
        if let Some(p) = peek.as_ref().filter(|_| two.is_none()).and_then(|p| p.part.filter(|v| small > 0.0 && *v < 1.0).map(|v| (v, p.rgb))) {
            // Un hilo de luz abajo, con lo que lleva. En la isla, dentro de la píldora.
            let low = if isle { BAR - isle::GAP - 4.0 } else { BAR - 3.5 };
            let r = self.exact(x + 14.0, low, ((w - 28.0) * p.0).max(2.0), 2.0);
            self.c.rrect(r, r.h, p.1, small, 0.0);
        }
        if tray.page != tray::MUSIC {
            if large > 0.0 {
                self.a = large;
                self.tray_page(x + 24.0, x + w - 24.0, tray, ready);
                crop(self);
            }
            // Recogido se ve lo de siempre; abierto, la pestaña.
            if small == 0.0 {
                return;
            }
        }
        if let (Some(p), true) = (&peek, song.is_none() && small > 0.0) {
            self.a = small;
            if p.job {
                self.text(p.glyph, x + 20.0, BAR / 2.0, 0.5, 12.0, 400, p.rgb);
                let side = self.mask(&p.side, 12.0, 600).w as f32 / self.s;
                self.text(&p.side, x + w - 14.0, BAR / 2.0, 1.0, 12.0, 600, WHITE);
                self.fit(&p.text, x + 34.0, BAR / 2.0, 0.0, 12.0, 400, WHITE, w - 56.0 - side);
            } else {
                self.text(p.glyph, mid - 26.0, BAR / 2.0, 0.5, 12.0, 400, p.rgb);
                self.text(&p.text, mid + 8.0, BAR / 2.0, 0.5, 12.5, 600, WHITE);
            }
        }
        let large = if tray.page == tray::MUSIC { large } else { 0.0 };
        let Some(song) = song else {
            if large == 0.0 {
                return;
            }
            self.a = large;
            self.text(tr("No hay nada reproduciéndose", "Nothing is playing"), mid, 42.0, 0.5, 13.0, 400, GRAY);
            self.call_row(x + 24.0, x + w - 24.0, h - tray::TABS - CALL / 2.0 + 2.0, tray, e > 0.8);
            return self.loudness(x + 24.0, x + w - 24.0, 72.0, t.volume, e > 0.8);
        };
        let tint = song.art.as_ref().map_or(WHITE, |a| a.tint);
        // La carátula y el ecualizador son los mismos en los dos estados: viajan.
        // En la píldora, la carátula es algo más chica para no tocar sus bordes.
        let (a0, a1, a2) = if isle { (8.0, 5.0, 18.0) } else { (10.0, 4.0, 20.0) };
        // Mientras algo salta, se van con lo demás.
        let here = (1.0 - k * 2.0).max(e).clamp(0.0, 1.0) * mix(show, 1.0);
        let (ax, ay, an) = (x + mix(a0, 24.0), mix(a1, 22.0), mix(a2, 68.0));
        let r = self.exact(ax, ay, an, an);
        for (i, (s, _)) in both().enumerate() {
            // La nueva aparece encima de la anterior, que no se transparenta.
            let k = here * if i == 0 && old.is_some() { 1.0 } else { t.fresh };
            match &s.art {
                Some(a) => self.c.image(if an < 40.0 { &a.small } else { &a.big }, r, k),
                None => {
                    self.a = k;
                    self.c.rrect(r, an * 0.18 * self.s, 0x2c2c2f, k, 0.0);
                    self.text("\u{e8d6}", ax + an / 2.0, ay + an / 2.0, 0.5, if e < 0.5 { 11.0 } else { 26.0 }, 400, GRAY);
                }
            }
        }
        let k = mix(1.0, 1.45);
        let (bx, by) = (x + w - mix(12.0, 24.0) - 21.0 * k, mix(BAR / 2.0, 40.0));
        for i in 0..5 {
            // Dos ondas que no encajan entre sí: nunca se nota que se repite.
            let n = i as f64;
            let wave = 0.6 * (t.secs * (5.2 + n * 0.83) + n * 2.1).sin() + 0.4 * (t.secs * (8.9 - n * 1.13) + n * 4.7).sin();
            let tall = [0.65, 0.9, 1.0, 0.85, 0.6][i];
            let bh = (3.0 + (2.0 + 9.0 * tall * (0.5 + 0.5 * wave as f32)) * t.level) * k;
            let r = self.exact(bx + i as f32 * 4.5 * k, by - bh / 2.0, 3.0 * k, bh);
            self.c.rrect(r, r.w, tint, here * (0.55 + 0.45 * t.level), 0.0);
        }

        if small * show > 0.0 {
            let said = peek.as_ref().filter(|_| !isle).map(|p| if p.side.is_empty() { p.text.clone() } else { format!("{}  {}", p.side, p.text) });
            match (&said, &t.verse) {
                // Con letra, el verso que suena en vez del título; cada uno entra fundiéndose.
                (None, Some((v, fade))) => {
                    self.a = small * show * fade;
                    self.fit(v, mid + 1.0, BAR / 2.0, 0.5, 12.0, 600, WHITE, t.width - 78.0);
                }
                _ => for (s, k) in both() {
                    self.a = small * k * show;
                    self.fit(said.as_deref().unwrap_or(&s.title), mid + 1.0, BAR / 2.0, 0.5, 12.0, 600, WHITE, t.width - 78.0);
                },
            }
        }
        if large == 0.0 {
            return;
        }
        let (left, right) = (x + 24.0, x + w - 24.0);
        // Sube los últimos píxeles mientras aparece.
        let dy = (1.0 - large) * 8.0;
        let max = OPEN.0 - 48.0 - 82.0 - 46.0;
        for (s, k) in both() {
            self.a = large * k;
            self.fit(&s.title, left + 82.0, 45.0 + dy, 0.0, 16.0, 600, WHITE, max);
            self.fit(&s.artist, left + 82.0, 67.0 + dy, 0.0, 13.0, 400, 0xc8c8ce, max);
        }

        self.a = large;
        let mut cy = 134.0;
        if song.length > 0.0 {
            let now = song.position();
            let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            let hot = ready && self.zone(left, 97.0, right - left, 20.0, Do::Seek);
            let (t, y) = (if hot { 7.0 } else { 5.0 }, 107.0 + dy);
            let done = ((right - left) * now / song.length).max(t);
            let (all, part) = (self.exact(left, y - t / 2.0, right - left, t), self.exact(left, y - t / 2.0, done, t));
            self.c.rrect(all, all.h, 0xffffff, 0.22 * large, 0.0);
            self.c.rrect(part, part.h, 0xffffff, 0.95 * large, 0.0);
            self.text(&time(now), left, 122.0 + dy, 0.0, 11.0, 400, 0xc8c8ce);
            self.text(&format!("-{}", time(song.length - now)), right, 122.0 + dy, 1.0, 11.0, 400, 0xc8c8ce);
            cy = 142.0;
        }
        cy += dy;
        self.controls(mid, cy, song.playing, ready);
        self.loudness(left, right, 180.0 + dy, t.volume, ready);
        self.call_row(left, right, h - tray::TABS - CALL / 2.0 + 2.0, tray, ready);
        crop(self);
    }

    /// El punto de la cámara (verde) o del micrófono (naranja), a la derecha de `edge`. Con el mouse encima, quién los usa.
    fn eyes(&mut self, edge: f32, eyes: &[Vec<String>; 2]) {
        let Some(rgb) = [isle::CAMERA, isle::MIC].into_iter().zip(eyes).find(|e| !e.1.is_empty()).map(|e| e.0) else { return };
        let (cx, a) = (edge + 9.0, std::mem::replace(&mut self.a, 1.0));
        // Un fondo que no se ve: así el mouse lo alcanza sin atinarle a 6 píxeles.
        let r = self.exact(cx - 8.0, 0.0, 16.0, BAR);
        self.c.rrect(r, 0.0, BLACK, isle::HIT, 0.0);
        let hot = self.zone(cx - 8.0, 0.0, 16.0, BAR, Do::Isle(DOT));
        let r = self.exact(cx - 3.0, BAR / 2.0 - 3.0, 6.0, 6.0);
        self.c.rrect(r, r.h, rgb, 1.0, 0.0);
        if hot {
            let said: Vec<(String, u32)> = [(tr("Cámara", "Camera"), isle::CAMERA), (tr("Micrófono", "Microphone"), isle::MIC)].into_iter().zip(eyes).filter(|e| !e.1.is_empty()).map(|((k, c), n)| (format!("{k}: {}", n.join(", ")), c)).collect();
            let most = AREA.0 - 8.0;
            let lw = said.iter().map(|l| self.mask(&l.0, 11.5, 400).w as f32 / self.s + 34.0).fold(0.0, f32::max).min(most);
            let (lx, ly, lh) = ((cx - lw / 2.0).clamp(4.0, AREA.0 - 4.0 - lw), BAR + 4.0, 10.0 + 18.0 * said.len() as f32);
            let r = self.exact(lx, ly, lw, lh);
            self.c.rrect(r, 11.0 * self.s, BLACK, 0.94, 0.0);
            for (i, (l, c)) in said.iter().enumerate() {
                let cy = ly + 14.0 + 18.0 * i as f32;
                let d = self.exact(lx + 12.0, cy - 3.0, 6.0, 6.0);
                self.c.rrect(d, d.h, *c, 1.0, 0.0);
                self.fit(l, lx + 24.0, cy, 0.0, 11.5, 400, WHITE, lw - 34.0);
            }
        }
        self.a = a;
    }

    /// Lo de dentro de lo que salta: su dibujo, qué es y, a la derecha, lo corto.
    fn pop(&mut self, p: &Pop, x: f32, w: f32, hop: f32, a: f32) {
        if a == 0.0 {
            return;
        }
        let was = std::mem::replace(&mut self.a, a);
        if !p.text.is_empty() {
            let cy = NOTE / 2.0 + hop;
            match &p.icon {
                Some(icon) => {
                    let r = self.exact(x + 12.0, cy - 18.0, 36.0, 36.0);
                    self.c.image(icon, r, a);
                }
                None => {
                    self.fill(x + 12.0, cy - 18.0, 36.0, 36.0, 18.0, p.rgb, 1.0);
                    self.text(p.glyph, x + 30.0, cy, 0.5, 15.0, 400, WHITE);
                }
            }
            self.fit(&p.title, x + 58.0, cy - 9.0, 0.0, 13.0, 600, WHITE, w - 76.0);
            self.fit(&p.text, x + 58.0, cy + 9.0, 0.0, 12.0, 400, 0xc8c8ce, w - 76.0);
            self.a = was;
            return;
        }
        let cy = BAR / 2.0 + hop;
        self.text(p.glyph, x + 22.0, cy, 0.5, 13.0, 400, p.rgb);
        let side = self.mask(&p.side, 12.5, 600).w as f32 / self.s;
        self.fit(&p.title, x + 38.0, cy, 0.0, 12.5, 600, WHITE, w - 60.0 - side);
        self.text(&p.side, x + w - 16.0, cy, 1.0, 12.5, 600, p.rgb);
        self.a = was;
    }

    /// Un borde verde que se enciende con la voz, detrás de la forma `r`.
    fn halo(&mut self, r: Rect, radius: f32, glow: f32, rgb: u32) {
        if glow > 0.02 {
            let g = 2.5 * self.s;
            self.c.rrect(Rect { x: r.x - g, y: r.y - g, w: r.w + 2.0 * g, h: r.h + 2.0 * g }, radius * self.s + g, rgb, 0.9 * glow, 0.0);
        }
    }

    /// Con el notch abierto en una llamada: quién, cuánto lleva, y silenciarse o ir a ella. Colgar no: eso es de la app.
    fn call_row(&mut self, left: f32, right: f32, cy: f32, tray: &tray::Tray, ready: bool) {
        let Some(c) = &tray.call else { return };
        let lit = if c.quiet { 0.0 } else { c.level };
        self.fill(left, cy - 16.0, 32.0, 32.0, 16.0, if c.quiet { RED } else { GREEN }, 0.35 + 0.65 * lit);
        self.text("\u{e717}", left + 16.0, cy, 0.5, 14.0, 400, WHITE);
        self.text(c.app, left + 44.0, cy - 8.0, 0.0, 13.0, 600, WHITE);
        let (said, rgb) = if c.quiet { (tr("Micrófono callado", "Microphone muted").to_string(), RED) } else { (tray::minutes(c.since.elapsed()), 0xc8c8ce) };
        self.text(&said, left + 44.0, cy + 9.0, 0.0, 11.5, 400, rgb);
        for (cx, act, glyph, on) in [(right - 62.0, MUTE, "\u{e720}", c.quiet), (right - 18.0, GO, "\u{e8a7}", false)] {
            let hot = ready && self.zone(cx - 19.0, cy - 19.0, 38.0, 38.0, Do::Isle(act));
            self.fill(cx - 17.0, cy - 17.0, 34.0, 34.0, 17.0, if on { RED } else { 0xffffff }, if on { 1.0 } else if hot { 0.26 } else { 0.14 });
            self.text(glyph, cx, cy, 0.5, 14.0, 400, WHITE);
        }
    }

    /// La barrita del volumen del notch; el altavoz silencia.
    pub fn loudness(&mut self, left: f32, right: f32, cy: f32, volume: Option<(f32, bool)>, ready: bool) {
        let Some((v, quiet)) = volume else { return };
        let v = if quiet { 0.0 } else { v };
        let (x, w) = (left + 30.0, right - left - 64.0);
        if ready {
            self.zone(left - 6.0, cy - 13.0, 30.0, 26.0, Do::Flip("pc_silencio"));
        }
        let hot = ready && self.zone(x, cy - 12.0, w, 24.0, Do::Slide("pc_volumen", 0.0, 1.0, 0.01));
        self.text(loud(v, quiet), left + 8.0, cy, 0.5, 14.0, 400, 0xc8c8ce);
        let t = if hot { 7.0 } else { 5.0 };
        let (all, part) = (self.exact(x, cy - t / 2.0, w, t), self.exact(x, cy - t / 2.0, (w * v).max(t), t));
        let a = self.a;
        self.c.rrect(all, all.h, 0xffffff, 0.22 * a, 0.0);
        if v > 0.0 {
            self.c.rrect(part, part.h, 0xffffff, 0.95 * a, 0.0);
        }
        self.text(&format!("{:.0}", v * 100.0), right, cy, 1.0, 11.0, 400, 0xc8c8ce);
    }

    /// Anterior, pausa y siguiente.
    pub fn controls(&mut self, mid: f32, cy: f32, playing: bool, ready: bool) {
        let (rgb, a) = (self.fg, self.a);
        for (dx, cmd) in [(-66.0, Cmd::Previous), (0.0, Cmd::Toggle), (66.0, Cmd::Next)] {
            let cx = mid + dx;
            if ready && self.zone(cx - 22.0, cy - 20.0, 44.0, 40.0, Do::Media(cmd)) {
                self.fill(cx - 19.0, cy - 19.0, 38.0, 38.0, 19.0, rgb, 0.16);
            }
            let round = 1.4 * self.s;
            match cmd {
                Cmd::Toggle if playing => {
                    self.fill(cx - 8.0, cy - 10.0, 6.0, 20.0, 1.8, rgb, 1.0);
                    self.fill(cx + 2.0, cy - 10.0, 6.0, 20.0, 1.8, rgb, 1.0);
                }
                Cmd::Toggle => {
                    let r = self.exact(cx - 7.5, cy - 11.0, 19.0, 22.0);
                    self.c.triangle(r, false, round, rgb, a);
                }
                _ => {
                    let back = cmd == Cmd::Previous;
                    for x in [cx - 12.5, cx - 0.5] {
                        let r = self.exact(x, cy - 7.5, 13.0, 15.0);
                        self.c.triangle(r, back, round, rgb, a);
                    }
                }
            }
        }
    }

    fn strip(&mut self, w: f32, app: &str, battery: Option<(u8, bool)>, net: (&str, bool), bg: u32) {
        let cy = BAR / 2.0;
        self.fill(0.0, 0.0, w, BAR, 0.0, bg, self.cfg.bar(bg));
        let hover = |ui: &mut Self, x: f32, w: f32, act| {
            if ui.zone(x, 0.0, w, BAR, act) {
                ui.fill(x, 3.0, w, BAR - 6.0, 6.0, ui.fg, 0.12);
            }
        };
        hover(self, 8.0, 34.0, Do::Start);
        let look = self.cfg.start_look();
        for (dx, dy) in [(0.0, 0.0), (6.5, 0.0), (0.0, 6.5), (6.5, 6.5)] {
            let k = look.tune[4];
            self.fill(25.0 + (dx - 6.0) * k, cy + (dy - 6.0) * k, 5.5 * k, 5.5 * k, 1.0, look.color.map_or(self.fg, |c| look.tinted(c)), look.tune[3]);
        }
        self.fit(app, 54.0, cy, 0.0, 13.0, 600, self.fg, w / 2.0 - 220.0);

        let (day, hour) = { let c = shell::clock(); (c.1, c.0) };
        let clock = format!("{day}   {hour}");
        let cw = self.mask(&clock, 13.0, 400).w as f32 / self.s + 20.0;
        let mut x = w - 8.0 - cw;
        hover(self, x, cw, Do::Notices);
        self.text(&clock, x + cw / 2.0, cy, 0.5, 13.0, 400, self.fg);
        let bw = if battery.is_some() { 100.0 } else { 36.0 };
        x -= bw + 4.0;
        hover(self, x, bw, Do::Quick);
        self.text("\u{e9e9}", x + 18.0, cy, 0.5, 14.0, 400, self.fg);
        if let Some((level, plugged)) = battery {
            self.text(&say!("{level} %", "{level}%"), x + 64.0, cy, 1.0, 12.0, 400, self.fg);
            let bx = x + 69.0;
            self.ring(bx, cy - 5.5, 22.0, 11.0, 3.0, self.fg, 0.6, 1.0);
            self.fill(bx + 22.5, cy - 2.0, 1.5, 4.0, 0.5, self.fg, 0.6);
            let rgb = if plugged { 0x30d158 } else if level <= 20 { 0xff453a } else { self.fg };
            self.fill(bx + 2.0, cy - 3.5, 18.0 * level as f32 / 100.0, 7.0, 1.5, rgb, 1.0);
        }
        x -= 40.0;
        hover(self, x, 36.0, Do::Network);
        // Sin conexión queda apagado, como en el Mac.
        self.text(net.0, x + 18.0, cy, 0.5, 14.0, 400, if net.1 { self.fg } else { self.dim() });
        x -= 40.0;
        hover(self, x, 36.0, Do::Sound);
        self.text("\u{e767}", x + 18.0, cy, 0.5, 14.0, 400, self.fg);
        x -= 40.0;
        hover(self, x, 36.0, Do::Search);
        self.text("\u{e721}", x + 18.0, cy, 0.5, 13.5, 400, self.fg);
        x -= 40.0;
        hover(self, x, 36.0, Do::Tab(BACK));
        self.text("\u{e9d9}", x + 18.0, cy, 0.5, 14.0, 400, self.fg);
        if self.cfg.clock_icons && self.cfg.hide_taskbar {
            x -= 40.0;
            hover(self, x, 36.0, Do::Near);
            self.text("\u{e70d}", x + 18.0, cy, 0.5, 11.0, 400, self.fg);
        }
        x -= 40.0;
        hover(self, x, 36.0, Do::Settings);
        self.text("\u{e713}", x + 18.0, cy, 0.5, 14.0, 400, self.fg);
        x -= 40.0;
        hover(self, x, 36.0, Do::Modes);
        // En Normal, la luna; en los demás, el suyo y de su color.
        let (glyph, rgb) = super::modes::look(self.cfg);
        self.text(if rgb.is_some() { glyph } else { "\u{e708}" }, x + 18.0, cy, 0.5, 14.0, 400, rgb.unwrap_or(self.fg));
    }
}

impl App {
    /// Crea, rehace o quita la barra según la configuración.
    pub fn apply_top(&mut self) {
        let (scr, s) = (Self::screen(), self.dpi);
        let mode = if self.game.is_some() { "no".into() } else { self.cfg.top.clone() };
        let made = Some((mode.clone(), self.cfg.blur, self.cfg.top_hide, s, scr));
        if self.top_made == made {
            // Pudo cambiar el color, la opacidad o la forma del notch.
            return self.touch_top();
        }
        self.top_made = made;
        self.tray.edit = None;
        desk::hold();
        self.top = None;
        if mode == "no" {
            return;
        }
        let mut bar = if mode == "completa" { Pane::new(w!("DockitoBarra"), (scr.right - scr.left) as f32, BAR * s) } else { None };
        // Después de la franja: entre ventanas siempre visibles, la última queda encima.
        let Some(mut island) = Pane::new(w!("DockitoBarra"), AREA.0 * s, AREA.1 * s) else { return };
        bar.iter_mut().chain([&mut island]).for_each(|p| p.fades = true);
        // Con la barra a la vista, o con el notch solo, las ventanas empiezan debajo. Escondida no se guarda sitio: quedaría
        // una franja vacía de lado a lado. Ahí el notch flota sobre la ventana y se aparta con el mouse (ver `dodge`).
        if !self.cfg.top_hide {
            let rc = RECT { bottom: scr.top + (BAR * s) as i32, ..scr };
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar.as_ref().unwrap_or(&island).hwnd, uEdge: ABE_TOP, rc, ..Default::default() };
            unsafe {
                SHAppBarMessage(ABM_NEW, &mut d);
                SHAppBarMessage(ABM_SETPOS, &mut d);
            }
        }
        let glass = if bar.is_some() && self.cfg.blur { Glass::new().ok() } else { None };
        // Múltiplo de 4: la versión pequeña es un cuarto.
        let media = Media::new(island.hwnd, WM_MEDIA, (24.0 * s).ceil() as u32 * 4);
        self.top = Some(Top { bar, island, glass, media, texts: Texts::new(), quick: None, drag: None, held: None, beating: false, hover: false, hold: false, low: 0.0, left: Instant::now(), near: None, aside: 0.0, away: None, edge: None, open: 0.0, speed: 0.0, level: 0.0, width: 150.0, width_speed: 0.0, tall: 0.0, shown: None, old: None, fresh: 1.0, words: None, verse: None, apart: 0.0, eyes: Default::default(), pop: None, pops: 0.0, pop_speed: 0.0, power: shell::battery(), born: Instant::now(), drawn: Instant::now(), said: String::new(), net: ("\u{e701}", false), net_at: Instant::now() });
        if let Some(t) = &self.top {
            unsafe { DragAcceptFiles(t.island.hwnd, true) };
        }
        self.draw_top();
    }

    pub fn media(&self) -> Option<&Media> {
        self.top.as_ref().map(|t| &t.media).or(self.gadgets.media.as_ref())
    }

    /// Dónde cae el icono que abre esa tarjeta, en píxeles desde la izquierda.
    pub fn top_icon(&self, part: Part) -> Option<f32> {
        let zones = self.top.as_ref()?.bar.as_ref()?.zones();
        zones.iter().find(|z| matches!((&z.1, part), (Do::Sound, Part::Sound) | (Do::Network, Part::Wifi))).map(|(r, _)| r.x + r.w / 2.0)
    }

    pub fn top_windows(&self) -> impl Iterator<Item = HWND> {
        let t = self.top.as_ref();
        [t.and_then(|t| t.glass.as_ref()).map(|g| g.hwnd), t.and_then(|t| t.bar.as_ref()).map(|b| b.hwnd), t.map(|t| t.island.hwnd)].into_iter().flatten()
    }

    fn active_name(&mut self) -> String {
        let i = self.items.iter().position(|i| i.wins.contains(&self.active));
        i.map_or(tr("Escritorio", "Desktop").into(), |i| self.name_of(i))
    }

    /// Una vez por segundo y al cambiar de ventana: solo redibuja si algo cambió.
    pub fn check_top(&mut self) {
        let name = self.active_name();
        let Some(t) = &mut self.top else { return };
        if t.bar.is_some() && t.net_at <= Instant::now() {
            t.net = shell::network();
            t.net_at = Instant::now() + Duration::from_secs(4);
        }
        let said = format!("{name}{:?}{:?}{:?}", shell::clock(), shell::battery(), t.net);
        if let Some(b) = t.bar.as_mut().filter(|_| t.said != said) {
            b.dirty = true;
        }
        t.said = said;
        // Mientras vuelve de apartarse, los clics aún la atraviesan: no cuenta como que el mouse se fue.
        if t.hover && t.away.is_none() && t.drag.is_none() && !self.tray.pinned() && !shell::under_mouse(t.island.hwnd) {
            t.hover = false;
        }
    }

    /// Una vez por segundo: quién usa la cámara y el micrófono. Apagado, ni se mira.
    /// También, si el micrófono lo tiene una app de llamadas.
    pub fn isle_tick(&mut self) {
        if self.fullscreen {
            // No se mira nada. La llamada se guarda: quitarla devolvería el micrófono que se calló.
            if let Some(t) = &mut self.top {
                t.power = None;
            }
            return;
        }
        let live = self.top.is_some();
        let (eyes, calls) = (self.cfg.isle_eyes && live, self.cfg.isle_calls && live);
        let mic = if eyes || calls { shell::in_use("microphone") } else { vec![] };
        let cam = if eyes { shell::in_use("webcam") } else { vec![] };
        let names = |all: &[(String, i64)]| {
            let mut n: Vec<String> = all.iter().map(|(k, _)| isle::app_name(k)).collect();
            n.sort();
            n.dedup();
            n
        };
        let seen = if eyes { [names(&cam), names(&mic)] } else { Default::default() };
        let found = mic.iter().filter(|_| calls).find_map(|(k, from)| Some((isle::caller(k)?, k, *from)));
        let was = self.tray.call.as_ref().map(|c| c.key.clone());
        match found {
            None => {
                if let Some(m) = self.tray.call.take().filter(|_| calls).and_then(|c| c.hushed) {
                    m.mute(false);
                }
            }
            Some((_, key, _)) if was.as_ref() == Some(key) => {}
            Some((app, key, from)) => {
                // Pudo empezar antes de abrir Dockito: cuenta desde que Windows la vio abrir el micrófono.
                let ago = Duration::from_secs(isle::secs(from, shell::now()));
                let since = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
                self.tray.call = Some(Call { app, key: key.clone(), since, mic: None, level: 0.0, quiet: false, hushed: self.tray.call.take().and_then(|c| c.hushed) });
            }
        }
        if let Some(c) = &mut self.tray.call {
            // Cada vez el de ahora: a mitad de la llamada se pueden conectar unos audífonos.
            c.mic = shell::Mic::new();
            c.quiet = c.mic.as_ref().is_some_and(shell::Mic::muted);
        }
        // Se conectó el cargador.
        let power = if self.cfg.isle_charge { shell::battery() } else { None };
        if let (Some((level, true)), Some((_, false))) = (power, self.top.as_ref().and_then(|t| t.power)) {
            self.isle_pop(Pop::new("\u{e945}", GREEN, tr("Cargando", "Charging"), say!("{level} %", "{level}%"), 2.5));
        }
        let Some(t) = &mut self.top else { return };
        t.power = power;
        // Con la llamada, el tiempo cambia cada segundo.
        if seen != t.eyes || self.tray.call.is_some() || was.is_some() {
            (t.eyes, t.island.dirty) = (seen, true);
        }
    }

    /// Que salte algo en el notch. No, si está abierto: se vería encima de lo que se está usando.
    pub fn isle_pop(&mut self, mut p: Pop) -> bool {
        if self.top_open() || self.fullscreen {
            return false;
        }
        let Some(t) = &mut self.top else { return false };
        // El mismo aviso otra vez, ahora con su icono: sin volver a saltar.
        if let Some(old) = t.pop.as_ref().filter(|o| o.title == p.title && o.until > Instant::now()) {
            p.from = old.from;
        }
        (t.pop, t.island.dirty) = (Some(p), true);
        true
    }

    /// Con la isla, un aviso propio salta en ella, con el sonido de los avisos si `chime`. Si no, lo dice Windows.
    pub fn isle_says(&mut self, glyph: &'static str, rgb: u32, title: &str, text: &str, chime: bool) -> bool {
        if !(self.cfg.isle && self.cfg.isle_pops) || !self.isle_pop(Pop::note(glyph, rgb, title, text, None, false)) {
            return false;
        }
        if chime && !self.calm() {
            shell::chime();
        }
        true
    }

    /// Windows quitó su aviso: el de la isla se va con él.
    pub fn isle_unpop(&mut self) {
        if let Some(p) = self.top.as_mut().and_then(|t| t.pop.as_mut()).filter(|p| p.toast) {
            p.until = Instant::now();
        }
    }

    /// Un clic en lo propio de la isla.
    fn isle_click(&mut self, k: u8) {
        if k == POP {
            if self.top.as_ref().and_then(|t| t.pop.as_ref()).is_some_and(|p| p.toast) {
                self.toast_open();
            } else if self.top.as_ref().and_then(|t| t.pop.as_ref()).is_some_and(|p| p.title == tr("Tu semana en Dockito", "Your week in Dockito")) {
                self.open_week();
            }
            if let Some(t) = self.top.as_mut() {
                t.hold = true;
                if let Some(p) = &mut t.pop {
                    p.until = Instant::now();
                }
            }
            return self.touch_top();
        }
        let Some(c) = &mut self.tray.call else { return };
        match k {
            MUTE => {
                if let Some(m) = &c.mic {
                    m.mute(!m.muted());
                    c.quiet = m.muted();
                    c.hushed = c.quiet.then(|| m.clone());
                }
            }
            GO => {
                if let Some(h) = shell::windows().into_iter().find(|h| shell::exe_of(*h).is_some_and(|e| isle::owns(&c.key, &e))) {
                    shell::focus(h);
                }
            }
            _ => {}
        }
        self.touch_top();
    }

    /// Los fundidos de todo lo que esté a la vista.
    pub fn step_fades(&mut self) -> bool {
        let mut panes: Vec<&mut Pane> = vec![];
        panes.extend(self.top.iter_mut().flat_map(|t| t.bar.iter_mut().chain([&mut t.island])));
        panes.extend(self.panel.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.cal.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.spot.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.bulletin.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.glance.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.change.iter_mut().map(|c| &mut c.card));
        panes.extend(self.pick.iter_mut().map(|p| p.pane()));
        panes.extend(self.usb.iter_mut().map(|p| &mut p.pane));
        panes.extend(self.emojis.iter_mut().map(|p| &mut p.pane));
        let busy = panes.into_iter().fold(false, |b, p| p.ease() | b);
        busy | self.settings.as_mut().is_some_and(|s| s.ease())
    }

    pub fn top_open(&self) -> bool {
        self.top.as_ref().is_some_and(|t| t.hover || t.open > 0.0)
    }

    /// Lo deja a la vista aunque se hubiera apartado, para abrirlo desde el teclado.
    pub fn raise_notch(&mut self) -> Option<HWND> {
        let t = self.top.as_mut()?;
        (t.away, t.aside, t.island.alpha) = (None, 0.0, 1.0);
        t.island.click_through(false);
        let _ = unsafe { KillTimer(Some(t.island.hwnd), ASIDE) };
        Some(t.island.hwnd)
    }

    /// Recoge el notch de golpe.
    pub fn fold_top(&mut self) {
        if let Some(t) = &mut self.top {
            (t.hover, t.open, t.speed, t.island.dirty) = (false, 0.0, 0.0, true);
            // Sin fundido: medio notch viejo saldría en la foto.
            (t.island.mouse, t.island.fades, t.island.fade.from) = ((-1.0, -1.0), false, None);
        }
        self.draw_top();
        if let Some(t) = &mut self.top {
            t.island.fades = true;
        }
    }

    /// La barra que se esconde: sale si el mouse se queda en el borde de arriba, y no se va mientras se use lo que abrió.
    fn step_strip(&mut self, dt: f32) -> bool {
        const STAY: f32 = 0.35;
        // Las ventanas llegan hasta arriba: quien lanza el mouse a una pestaña o a la equis alcanza a hacer clic antes.
        const DWELL: f32 = 0.35;
        // Escondida deja dos filas que no se ven, solo para enterarse del mouse.
        const EDGE: i32 = 2;
        let used = self.panel.is_some() || self.cal.is_some() || self.spot.is_some() || self.change.is_some();
        let (on, scr) = (self.cfg.top_hide, Self::screen());
        let Some(t) = self.top.as_mut().filter(|_| on) else { return false };
        let Some(b) = &mut t.bar else { return false };
        if self.fullscreen {
            // Al volver, Windows muestra también el vidrio: se acomoda de nuevo.
            b.rows = None;
            return false;
        }
        let h = b.hwnd;
        // Los clics del borde son de la ventana de abajo: ahí está su botón de cerrar.
        if t.low == 1.0 && t.near.is_none() && b.mouse.1 >= 0.0 {
            t.near = Some(Instant::now());
            b.click_through(true);
        }
        if let Some(since) = t.near {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let there = (scr.left..scr.right).contains(&p.x) && (scr.top..scr.top + EDGE).contains(&p.y);
            if there && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
                t.near = Some(Instant::now()); // Arrastrar una ventana arriba no la llama.
            } else if !there || since.elapsed().as_secs_f32() > DWELL {
                (t.near, b.mouse) = (None, (-1.0, -1.0));
                b.click_through(false);
                if there {
                    t.left = Instant::now();
                }
            }
        }
        let over = t.low < 1.0 && shell::under_mouse(h);
        // Con el mouse en el notch, o con algo abierto, se queda como esté.
        if over || t.low < 1.0 && (t.hover || used) {
            t.left = Instant::now();
        }
        let goal = if t.left.elapsed().as_secs_f32() > STAY { 1.0 } else { 0.0 };
        let was = t.low;
        t.low = if goal > t.low { (t.low + dt / 0.22).min(1.0) } else if goal < t.low { (t.low - dt / 0.18).max(0.0) } else { goal };
        if was != t.low || b.rows.is_none() {
            let all = b.size.cy;
            let seen = 1.0 - t.low * t.low * (3.0 - 2.0 * t.low);
            let rows = ((all as f32 * seen).round() as i32).max(EDGE);
            (b.rows, b.alpha) = (Some(rows), if t.low == 1.0 { 0.01 } else { 1.0 });
            b.show(POINT { x: scr.left, y: scr.top }, all);
            if let Some(g) = &t.glass {
                if t.low == 1.0 {
                    let _ = unsafe { ShowWindow(g.hwnd, SW_HIDE) };
                } else {
                    g.place(h, Rect { x: scr.left as f32, y: scr.top as f32, w: b.size.cx as f32, h: rows as f32 }, 0.0);
                }
            }
        }
        // Quieta con el mouse encima, lo que sigue es su aviso de que se fue.
        t.low != goal || t.near.is_some() || goal == 0.0 && !t.hover && !used && (!over || b.mouse.1 < 0.0)
    }

    /// Solo el notch se vuelve a dibujar: la barra de lado a lado no cambia.
    pub fn touch_island(&mut self) {
        if let Some(t) = &mut self.top {
            t.island.dirty = true;
        }
    }

    /// Todo se vuelve a dibujar en el próximo cuadro.
    pub fn touch_top(&mut self) {
        if let Some(t) = &mut self.top {
            t.island.dirty = true;
            t.bar.iter_mut().for_each(|b| b.dirty = true);
        }
    }

    /// Avanza las animaciones. Con música sonando va al ritmo del monitor.
    pub fn step_top(&mut self, dt: f32) -> bool {
        self.step_strip(dt) | self.step_aside(dt) | self.step_notch(dt)
    }

    /// Con la barra escondida el notch queda encima de las ventanas maximizadas, y con el notch solo alguna se sube a su
    /// franja: al tocarlo se aparta, y los clics son de ella.
    fn dodge(&mut self) -> bool {
        let floats = self.cfg.top_hide || self.cfg.top == "notch";
        let (scr, d, pinned) = (Self::screen(), self.dpi, self.tray.pinned());
        let Some(t) = self.top.as_mut().filter(|t| floats && !pinned && !t.hover && t.open == 0.0 && (t.bar.is_none() || t.low == 1.0)) else { return false };
        if t.away.is_some() {
            return true;
        }
        t.island.click_through(true);
        let mut p = POINT::default();
        let covered = unsafe {
            let _ = GetCursorPos(&mut p);
            // Ni arriba, donde está la orilla de la barra escondida, ni en las últimas filas: las ventanas maximizadas
            // meten ahí su marco, que no se ve (8 puntos).
            let h = GetAncestor(WindowFromPoint(POINT { x: p.x, y: scr.top + ((BAR - 11.0) * d) as i32 }), GA_ROOT);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            pid != 0 && pid != std::process::id() && !shell::class_is(h, w!("Progman")) && !shell::class_is(h, w!("WorkerW"))
        };
        if covered {
            (t.away, t.edge, t.island.mouse) = (Some(Instant::now()), None, (-1.0, -1.0));
            unsafe { SetTimer(Some(t.island.hwnd), ASIDE, 60, None) };
        } else {
            t.island.click_through(false);
        }
        covered
    }

    /// Vuelve cuando el mouse se va de esa zona, con la barra, o al dejarlo quieto en el borde si no hay barra.
    fn step_aside(&mut self, dt: f32) -> bool {
        let (scr, d, full) = (Self::screen(), self.dpi, self.fullscreen);
        let Some(t) = &mut self.top else { return false };
        let Some(seen) = t.away else { return false };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let (x, y) = ((p.x - (scr.left + scr.right) / 2).abs() as f32 / d, (p.y - scr.top) as f32 / d);
        // La mitad de lo que se ve, con su burbuja si la tiene.
        let half = t.width / 2.0 + 38.0 * t.apart;
        if x < half + 60.0 && (0.0..REST + 14.0).contains(&y) {
            t.away = Some(Instant::now());
        }
        if t.bar.is_some() || x > half || p.y - scr.top > 1 {
            t.edge = None;
        } else if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } != 0 {
            // Vino a hacer clic en la ventana: hasta que salga del borde, no.
            t.edge = Some(Instant::now() + Duration::from_secs(3600));
        } else if t.edge.get_or_insert_with(Instant::now).elapsed().as_secs_f32() > 0.5 {
            t.hover = true;
        }
        let back = full || t.hover || t.bar.is_some() && t.low < 1.0 || seen.elapsed().as_secs_f32() > 0.35;
        let (was, goal) = (t.aside, if back { 0.0 } else { 1.0 });
        t.aside = if back { (t.aside - dt / 0.12).max(0.0) } else { (t.aside + dt / 0.12).min(1.0) };
        t.island.alpha = 1.0 - t.aside;
        if t.aside != was && !full {
            let (at, rows) = t.island.last.get();
            t.island.show(at, rows);
        }
        if back && t.aside == 0.0 {
            t.away = None;
            t.island.click_through(false);
            let _ = unsafe { KillTimer(Some(t.island.hwnd), ASIDE) };
        }
        t.aside != goal
    }

    fn step_notch(&mut self, dt: f32) -> bool {
        let dpi = self.dpi;
        let Some(t) = self.top.as_mut() else { return false };
        if self.fullscreen {
            t.beat(false);
            return false;
        }
        let song = t.media.song();
        let playing = song.as_ref().is_some_and(|s| s.playing);
        // La carátula a veces llega después que el título: también cuenta.
        let face = |s: &Option<Arc<Song>>| s.as_ref().map(|s| (s.title.clone(), s.art.as_ref().map(|a| a.blur.px.clone())));
        if song.as_ref().map(Arc::as_ptr) != t.shown.as_ref().map(Arc::as_ptr) {
            let same = face(&song) == face(&t.shown);
            let last = std::mem::replace(&mut t.shown, song.clone());
            if !same {
                (t.old, t.fresh) = (last, 0.0);
            }
        }
        if t.fresh == 1.0 {
            t.old = None;
        }
        // Las letras se piden una vez por canción, y solo con título, artista y duración: sin ella no hay sincronía.
        let key = song.as_ref().filter(|s| self.cfg.isle_lyrics && s.length > 0.0 && !s.artist.is_empty()).map(|s| (format!("{}\n{}", s.artist, s.title), s.length));
        if key.as_ref().map(|k| &k.0) != t.words.as_ref().map(|w| &w.0) {
            t.words = key.map(|(k, length)| (k.clone(), words(k, length)));
        }
        let verse = song.as_ref().zip(t.words.as_ref()).and_then(|(s, w)| w.1.lock().ok()?.as_ref().and_then(|v| lyrics::at(v, s.position()).map(String::from)));
        if verse.as_ref() != t.verse.as_ref().map(|v| &v.0) {
            t.verse = verse.map(|v| (v, Instant::now()));
        }
        let wide = match &song {
            // La carátula, el ecualizador y, entre medias, lo que quepa del título, o del verso que suena.
            Some(s) => (shell_width(&mut t.texts, t.verse.as_ref().map_or(&s.title, |v| &v.0), dpi) + 82.0).clamp(150.0, if t.verse.is_some() { 340.0 } else { 300.0 }),
            None if self.tray.news.is_some() && self.tray.rec.is_none() => 200.0,
            None if !self.tray.jobs.is_empty() => 250.0,
            None => 150.0,
        };
        // La isla en reposo, sin nada que contar, es una píldora chica; lo que llegue la hace crecer.
        let isle = self.cfg.isle;
        let rest = isle && tray::peek(&self.tray, false, 0.0).is_none() && !playing && (song.is_none() || t.level == 0.0);
        let wide = if rest { isle::IDLE } else { wide };
        // En una llamada se abre donde está el botón de silenciar.
        if t.hover && t.quick.is_none() && t.open == 0.0 && self.tray.call.is_some() && !self.tray.pinned() {
            self.tray.page = tray::MUSIC;
        }
        // Sin música, lo primero que se ve al abrirlo es lo que está en curso.
        if t.hover && t.quick.is_none() && song.is_none() && !self.tray.jobs.is_empty() && t.open == 0.0 && !self.tray.pinned() {
            self.tray.page = tray::LIVE;
        } else if !t.hover && t.open == 0.0 && self.tray.page == tray::LIVE {
            self.tray.page = tray::MUSIC;
        }
        let goal = if t.hover || self.tray.pinned() { 1.0 } else { 0.0 };
        let calling = self.tray.call.is_some();
        let tall = match self.tray.page { tray::MUSIC => tray::TABS + if song.is_some() { OPEN.1 } else { 96.0 } + if calling { CALL } else { 0.0 }, _ => tray::deep(&self.tray) };
        if t.open == 0.0 {
            t.tall = tall;
        }
        if t.hover && t.quick.is_none() {
            let q = Quick::new(t.island.hwnd, WM_QUICK, None, false);
            q.send(Loud::Mix((44.0 * dpi) as i32));
            t.quick = Some(q);
        } else if !t.hover && t.open == 0.0 {
            t.quick = None;
            self.tray.voices = None;
        }
        // En la isla, con música y otra cosa a la vez, se parte en dos.
        let apart = if isle && song.is_some() && tray::peek(&self.tray, false, 0.0).is_some() { 1.0 } else { 0.0 };
        let moving = |v: f32, goal: f32| (v - goal).abs() > 0.001;
        // Mientras el mouse está encima, no se va, salvo que ya se le haya dado clic.
        if let Some(p) = t.pop.as_mut().filter(|p| p.until > Instant::now() && matches!(t.island.hit(), Some((_, Do::Isle(POP))))) {
            p.until = p.until.max(Instant::now() + Duration::from_millis(1500));
        }
        let popping = t.pop.as_ref().is_some_and(|p| p.until > Instant::now());
        let out = if popping { 1.0 } else { 0.0 };
        let busy = moving(t.pops, out) || t.pop_speed.abs() > 0.01 || moving(t.open, goal) || t.speed.abs() > 0.01 || moving(t.width / 300.0, wide / 300.0) || t.width_speed.abs() > 1.0 || moving(t.tall / 300.0, tall / 300.0) || t.fresh < 1.0 || (!playing && t.level > 0.0) || moving(t.apart, apart);
        if busy {
            // La isla se pasa un poco al abrirse y vuelve, como en el iPhone.
            (t.open, t.speed) = isle::spring(t.open, t.speed, goal, dt, if isle && goal == 1.0 { isle::BOUNCE } else { isle::NOTCH });
            (t.pops, t.pop_speed) = isle::spring(t.pops, t.pop_speed, out, dt, if isle && popping { isle::BOUNCE } else { isle::NOTCH });
            if isle {
                (t.width, t.width_speed) = isle::spring(t.width, t.width_speed, wide, dt, isle::BOUNCE);
            } else {
                t.width += (wide - t.width) * (1.0 - (-dt * 14.0).exp());
            }
            t.tall += (tall - t.tall) * (1.0 - (-dt * 18.0).exp());
            t.fresh = (t.fresh + dt / 0.35).min(1.0);
            t.apart += (apart - t.apart) * (1.0 - (-dt * 12.0).exp());
        } else {
            (t.open, t.speed, t.width, t.width_speed, t.tall, t.apart, t.pops, t.pop_speed) = (goal, 0.0, wide, 0.0, tall, apart, out, 0.0);
            if !popping {
                t.pop = None;
            }
        }
        t.level = if playing { (t.level + dt / 0.5).min(1.0) } else { (t.level - dt / 0.35).max(0.0) };
        // Abierto va al ritmo del monitor. Cerrado, el ecualizador mide 11 px: con 30 cuadros sobra,
        // y entre uno y otro el programa duerme.
        let wide = t.open > 0.0 || t.level < 1.0;
        // En una llamada se mira cuánto suena el micrófono, a 30 cuadros.
        if let Some(c) = &mut self.tray.call {
            let now = c.mic.as_ref().map_or(0.0, |m| (m.level() * 4.0).min(1.0));
            c.level = now.max(c.level - dt * 4.0);
        }
        t.beat(!busy && (playing && !wide || calling));
        // En un monitor de 144 Hz o más, tiene con uno de cada dos cuadros.
        if busy || playing && wide && t.drawn.elapsed() > Duration::from_millis(12) {
            t.island.dirty = true;
        }
        busy || playing && wide
    }

    pub fn draw_top(&mut self) {
        if !self.top.as_ref().is_some_and(|t| t.island.dirty || t.bar.as_ref().is_some_and(|b| b.dirty)) {
            return;
        }
        let name = if self.top.as_ref().is_some_and(|t| t.bar.as_ref().is_some_and(|b| b.dirty)) { self.active_name() } else { String::new() };
        let Some(mut t) = self.top.take() else { return };
        if !self.fullscreen {
            if t.texts.len() > 60 {
                t.texts.clear();
            }
            let (scr, bg, letters) = (Self::screen(), self.background(), self.letters());
            if let Some(b) = t.bar.as_mut().filter(|b| b.dirty) {
                let w = b.size.cx as f32 / self.dpi;
                b.paint(&self.cfg, self.dpi, &mut t.texts, letters, POINT { x: scr.left, y: scr.top }, b.size.cy, |ui| ui.strip(w, &name, shell::battery(), t.net, bg));
                // La que se esconde la acomoda `step_strip`.
                if let Some(g) = t.glass.as_ref().filter(|_| b.rows.is_none()) {
                    g.place(b.hwnd, Rect { x: scr.left as f32, y: scr.top as f32, w: b.size.cx as f32, h: b.size.cy as f32 }, 0.0);
                }
            }
            if t.island.dirty {
                t.drawn = Instant::now();
                if let (tray::MIX, Some(q)) = (self.tray.page, &t.quick) {
                    let s = q.state();
                    (self.tray.voices, self.tray.volume) = (s.voices.clone(), s.volume);
                    drop(s);
                    self.tray.fit();
                }
                let at = POINT { x: (scr.left + scr.right - t.island.size.cx) / 2, y: scr.top };
                let look = Look { open: t.open, width: t.width, level: t.level, fresh: t.fresh, secs: t.born.elapsed().as_secs_f64(), volume: t.quick.as_ref().and_then(|q| q.state().volume), tall: t.tall, apart: t.apart, eyes: t.eyes.clone(), pops: t.pops, beat: self.beat_look(), verse: t.verse.as_ref().map(|v| (v.0.clone(), (v.1.elapsed().as_secs_f32() / 0.25).min(1.0))) };
                // Con el mouse en el punto de la cámara, su nombre va debajo.
                let peep = matches!(t.island.hit(), Some((_, Do::Isle(DOT))));
                let rows = if t.open == 0.0 && !peep && t.pop.as_ref().is_none_or(|p| p.text.is_empty()) { REST } else { AREA.1 };
                t.island.paint(&self.cfg, self.dpi, &mut t.texts, WHITE, at, (rows * self.dpi) as i32, |ui| ui.notch(t.shown.as_deref(), t.old.as_deref(), &look, &self.tray, t.pop.as_ref()));
            }
        }
        self.top = Some(t);
    }

    pub fn top_event(&mut self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(t) = &mut self.top else { return };
        let island = h == t.island.hwnd;
        if msg == WM_TIMER && wp.0 == ASIDE || island && msg == WM_MOUSEMOVE && self.dodge() {
            return;
        }
        let Some(t) = &mut self.top else { return };
        let Some(p) = (if island { Some(&mut t.island) } else { t.bar.as_mut().filter(|b| b.hwnd == h) }) else { return };
        p.dirty = true;
        let from = p.rows.map_or(0, |r| p.size.cy - r) as f32;
        if msg == WM_LBUTTONUP {
            self.tray.press = None;
        }
        match msg {
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => return self.tray_quiet(),
            WM_TIMER if wp.0 == BEAT => {}
            WM_TIMER if self.tray.edit.is_some() => self.tray.caret = !self.tray.caret,
            WM_TIMER => _ = unsafe { KillTimer(Some(h), 1) },
            WM_KEYDOWN => return self.tray_key(h, VIRTUAL_KEY(wp.0 as u16)),
            // Sobre la barrita de una app, la rueda es su volumen.
            WM_MOUSEWHEEL if island && t.open > 0.5 && matches!(p.hit(), Some((_, Do::Voice(_)))) => {
                if let (Some((_, Do::Voice(i))), Some(q)) = (p.hit(), &t.quick) && let Some(v) = self.tray.voice(i) {
                    let now = if v.mute { 0.0 } else { v.level };
                    q.send(Loud::Voice(v.exe, (now + if (wp.0 >> 16) as i16 > 0 { 0.02 } else { -0.02 }).clamp(0.0, 1.0)));
                }
            }
            WM_MOUSEWHEEL if island && t.open > 0.5 && ![tray::MUSIC, tray::MIX].contains(&self.tray.page) || island && self.tray.page == tray::MIX && matches!(p.hit(), Some((_, Do::Hush(_)))) => self.tray.scroll((wp.0 >> 16) as i16 > 0),
            // En la bandeja, apretar y mover es arrastrar.
            WM_LBUTTONDOWN if island && self.tray.page == tray::SHELF => self.tray.press = Some(p.mouse),
            WM_MOUSEMOVE if island && self.tray.press.is_some_and(|a| (a.0 - ((lp.0 as i16) as f32)).abs() + (a.1 - ((lp.0 >> 16) as i16) as f32).abs() > 8.0) => {
                let from = match p.hit() { Some((_, Do::Hit(i))) => Some(Some(i)), Some((_, Do::All(_))) => Some(None), _ => None };
                p.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                self.tray.press = None;
                if let Some(i) = from {
                    self.tray_drag(h, i);
                }
            }
            WM_MOUSEMOVE => {
                p.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32 + from);
                // Lo propio de la isla, como el punto de la cámara, se mira sin abrirla.
                t.hover |= island && !t.hold && !matches!(p.hit(), Some((_, Do::Isle(_))));
                if let (true, Some(r), Some(q)) = (island, t.drag, &t.quick) {
                    let v = ((p.mouse.0 - r.x) / r.w).clamp(0.0, 1.0);
                    q.send(match &t.held { Some(exe) => Loud::Voice(exe.clone(), v), None => Loud::Volume(v) });
                }
            }
            WM_MOUSELEAVE => {
                p.mouse = (-1.0, -1.0);
                t.hover &= !island || t.drag.is_some();
                t.hold &= !island;
            }
            WM_LBUTTONDOWN if island => {
                if let (Some((r, act @ (Do::Slide(..) | Do::Voice(_)))), Some(q)) = (p.hit(), &t.quick) {
                    t.held = if let Do::Voice(i) = act { self.tray.voice(i).map(|v| v.exe) } else { None };
                    t.drag = Some(r);
                    unsafe { SetCapture(p.hwnd) };
                    let v = ((p.mouse.0 - r.x) / r.w).clamp(0.0, 1.0);
                    q.send(match &t.held { Some(exe) => Loud::Voice(exe.clone(), v), None => Loud::Volume(v) });
                }
            }
            WM_CAPTURECHANGED => t.drag = None,
            WM_LBUTTONUP if island && t.drag.take().is_some() => unsafe { _ = ReleaseCapture() },
            // Con el notch abierto se ve en su barrita: no hace falta la píldora.
            WM_MOUSEWHEEL if island && t.quick.as_ref().is_some_and(|q| q.state().volume.is_some()) => {
                if let Some((v, q)) = t.quick.as_ref().and_then(|q| { let v = q.state().volume?.0; Some((v, q)) }) {
                    q.send(Loud::Volume((v + if (wp.0 >> 16) as i16 > 0 { 0.02 } else { -0.02 }).clamp(0.0, 1.0)));
                }
            }
            WM_MOUSEWHEEL if island || matches!(p.hit(), Some((_, Do::Sound))) => shell::keys(&[if (wp.0 >> 16) as i16 > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN }]),
            WM_LBUTTONUP => match p.hit() {
                Some((_, act @ (Do::Page(_) | Do::Write | Do::Hit(_) | Do::Erase(_) | Do::Clear | Do::Minutes(_) | Do::Go | Do::Quiet | Do::Sync | Do::Beam(_) | Do::BeamOff | Do::Firewall | Do::Shot(_) | Do::Flip("portapapeles")))) => return self.tray_click(h, act),
                Some((_, Do::Hush(i))) => {
                    if let (Some(q), Some(v)) = (&t.quick, self.tray.voice(i)) {
                        q.send(Loud::Hush(v.exe, !v.mute));
                    }
                }
                Some((_, Do::Flip(_))) if island => {
                    if let Some(q) = &t.quick {
                        let quiet = q.state().volume.is_some_and(|v| v.1);
                        q.send(Loud::Mute(!quiet));
                    }
                }
                Some((_, Do::Isle(k))) => self.isle_click(k),
                Some((_, Do::Media(cmd))) => t.media.send(cmd),
                Some((r, Do::Seek)) => t.media.send(Cmd::Seek(((p.mouse.0 - r.x) / r.w).clamp(0.0, 1.0))),
                Some((_, Do::Start)) => self.toggle_start(true),
                Some((_, Do::Notices)) => self.act(Act::Notices),
                Some((_, Do::Quick)) => self.act(Act::Quick),
                Some((_, Do::Tab(tab))) => {
                    self.open_settings(Some(tab));
                }
                Some((_, Do::Settings)) => self.open_settings(None),
                Some((_, Do::Modes)) => self.modes_menu(),
                Some((_, Do::Sound)) => self.open_panel(Some(Part::Sound)),
                Some((_, Do::Search)) => self.toggle_search(),
                Some((_, Do::Network)) => self.open_panel(Some(Part::Wifi)),
                Some((r, Do::Near)) => {
                    let scr = Self::screen();
                    self.clock_icons(POINT { x: scr.left + (r.x + r.w / 2.0) as i32, y: scr.top + (BAR * self.dpi) as i32 });
                }
                _ => {}
            },
            WM_MEDIA => self.panel.iter_mut().for_each(|p| p.pane.dirty = true),
            _ => {}
        }
    }
}

/// Pide a LRCLIB la letra de esa canción (`artista\ntítulo`), en su propio hilo. Lo que llegue queda en lo devuelto.
pub fn words(key: String, length: f32) -> Arc<Mutex<Option<lyrics::Verses>>> {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let (got, n) = (Arc::new(Mutex::new(None)), ASKED.fetch_add(1, Relaxed));
    let out = got.clone();
    std::thread::spawn(move || {
        let (artist, title) = key.split_once('\n').unwrap_or_default();
        let found = super::gadget::fetch(&lyrics::url(title, artist, super::gadget::encode), &format!("letras-{}-{n}.tmp", std::process::id())).and_then(|j| lyrics::pick(&j, length));
        if let Ok(mut o) = out.lock() {
            *o = found;
        }
    });
    got
}

/// Ancho del título recogido, sin la escala de pantalla.
fn shell_width(texts: &mut Texts, title: &str, dpi: f32) -> f32 {
    let size = 12.0 * dpi;
    texts.entry((title.into(), size as u32, 600)).or_insert_with(|| Rc::new(shell::text(&[(title, size, 600)]))).w as f32 / dpi
}
