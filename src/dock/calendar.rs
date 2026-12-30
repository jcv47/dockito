//! El calendario grande: el mes con sus eventos, la agenda del día y los
//! calendarios de internet. Los eventos propios son un archivo de texto; los de
//! Google, Outlook o iCloud se leen por su enlace iCal, sin cuentas ni claves; los de Google,
//! también conectando la cuenta (ver `google.rs`).

use super::{liquid::{AIR, Liquid}, settings::*, spot::{Typed, ends, field, read}, top::Pane, *};
use crate::{agenda::{self, DAY, Entry, Occurrence}, config::Feed, query::{date, sheet}};
use std::{collections::HashSet, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}};
use windows::Win32::UI::Controls::EM_SETSEL;

const W: f32 = 880.0;
const H: f32 = 552.0;
const SIDE: f32 = 270.0;
const TOP: f32 = 62.0;
const CELL: (f32, f32) = (82.0, 64.0);
const ROW: f32 = 54.0;
/// Eventos de la agenda y calendarios que caben a la vez.
const SEEN: usize = 7;
const COLORS: [u32; 7] = [0x30b158, 0xff9f0a, 0xbf5af2, 0xff453a, 0x32ade6, 0xff2d92, 0xffd60a];
/// Cada cuánto se vuelven a leer los calendarios de internet.
const FRESH: Duration = Duration::from_secs(30 * 60);

struct Source {
    feed: Feed,
    list: Vec<Entry>,
    failed: bool,
}

/// Todos los eventos que se conocen.
#[derive(Default)]
pub struct Book {
    own: Vec<Entry>,
    feeds: Arc<Mutex<Vec<Source>>>,
    busy: Arc<AtomicBool>,
    synced: Option<Instant>,
    /// Avisos ya dados.
    told: HashSet<(i64, String)>,
}

/// Un evento de un día, listo para mostrarse.
#[derive(Clone, PartialEq)]
pub struct Event {
    pub at: Occurrence,
    pub title: String,
    place: String,
    source: String,
    pub link: String,
    pub rgb: u32,
    /// Su número entre los propios, que sí se pueden cambiar.
    own: Option<usize>,
}

fn file() -> PathBuf {
    shell::dir().join("eventos.txt")
}

/// Un nombre de archivo para cada enlace.
fn cache(url: &str) -> PathBuf {
    let n = url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    shell::dir().join(format!("calendario-{n:016x}.ics"))
}

/// Lo que ya pasó hace más de un año no se va a mirar.
fn parse(text: &str) -> Vec<Entry> {
    let old = shell::minute() - 400 * DAY;
    let mut all = agenda::parse_ics(text);
    all.retain(|e| e.rule.is_some() || e.start + e.len > old);
    all.shrink_to_fit();
    all
}

impl Book {
    pub fn new() -> Self {
        Self { own: agenda::parse_own(&fs::read_to_string(file()).unwrap_or_default()), ..Default::default() }
    }

    fn save(&self) {
        let _ = fs::create_dir_all(shell::dir());
        // Primero aparte: un corte de luz no deja el archivo a medias.
        let new = file().with_extension("nuevo");
        if fs::write(&new, agenda::dump_own(&self.own)).is_ok() {
            let _ = fs::rename(new, file());
        }
    }

    /// Lee los calendarios de internet, primero lo guardado. `now`: aunque sean recientes.
    pub fn sync(&mut self, feeds: &[Feed], hwnd: HWND, now: bool) {
        if feeds.is_empty() {
            self.feeds.lock().map(|mut f| f.clear()).ok();
            return;
        }
        if self.busy.load(Relaxed) || !(now || self.synced.is_none_or(|t| t.elapsed() > FRESH)) {
            return;
        }
        self.synced = Some(Instant::now());
        self.busy.store(true, Relaxed);
        let (feeds, out, busy, to) = (feeds.to_vec(), self.feeds.clone(), self.busy.clone(), hwnd.0 as isize);
        std::thread::spawn(move || {
            let tell = || _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
            let load = |f: &Feed, failed| Source { list: parse(&fs::read(cache(&f.url)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()), feed: f.clone(), failed };
            let put = |s: Source| if let Ok(mut o) = out.lock() {
                match o.iter_mut().find(|x| x.feed.url == s.feed.url) { Some(x) => *x = s, None => o.push(s) }
            };
            if let Ok(mut o) = out.lock() {
                o.retain(|s| feeds.iter().any(|f| f.url == s.feed.url));
            }
            for f in &feeds {
                if out.lock().is_ok_and(|o| !o.iter().any(|s| s.feed == *f)) {
                    put(load(f, false));
                }
            }
            tell();
            for f in &feeds {
                let (to, tmp) = (cache(&f.url), cache(&f.url).with_extension("nuevo"));
                let recent = fs::metadata(&to).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < FRESH));
                if recent && !now {
                    continue;
                }
                // Una página de error o de inicio de sesión no es un calendario.
                let got = match google::parts(&f.url) {
                    Some((who, id)) => google::read(who, id).is_ok_and(|t| fs::write(&tmp, t).is_ok()),
                    None => update::download(&f.url, &tmp, 180).is_ok(),
                };
                let ok = got && fs::read(&tmp).is_ok_and(|b| b.windows(15).take(200).any(|w| w == b"BEGIN:VCALENDAR")) && fs::rename(&tmp, &to).is_ok();
                let _ = fs::remove_file(&tmp);
                put(load(f, !ok));
                tell();
            }
            busy.store(false, Relaxed);
            tell();
        });
    }

    pub fn syncing(&self) -> bool {
        self.busy.load(Relaxed)
    }

    /// Lo que cae entre esos días, de todos los calendarios.
    pub fn between(&self, from: i64, to: i64) -> Vec<Event> {
        let mine = agenda::between(self.own.iter(), from, to, &shell::here);
        let mut out: Vec<Event> = mine.into_iter().map(|at| {
            let e = &self.own[at.from];
            Event { at, title: e.title.clone(), place: String::new(), source: tr("Dockito", "Dockito").into(), link: e.link.clone(), rgb: accent(), own: Some(at.from) }
        }).collect();
        for s in self.feeds.lock().iter().flat_map(|f| f.iter()) {
            out.extend(agenda::between(s.list.iter(), from, to, &shell::here).into_iter().map(|at| {
                let e = &s.list[at.from];
                Event { at, title: e.title.clone(), place: e.place.clone(), source: s.feed.name.clone(), link: e.link.clone(), rgb: s.feed.rgb, own: None }
            }));
        }
        out.sort_by_key(|e| (e.at.start.div_euclid(DAY), !e.at.all, e.at.start));
        out
    }

    /// Lo próximo de hoy o mañana que aún no termina.
    pub fn next(&self) -> Option<Event> {
        let now = shell::minute();
        let today = now.div_euclid(DAY);
        self.between(today, today + 1).into_iter().find(|e| !e.at.all && e.at.start + e.at.len.min(15) > now)
    }

    /// Los que hay que avisar ahora.
    pub fn due(&mut self, before: i64) -> Vec<Event> {
        let now = shell::minute();
        self.told.retain(|t| t.0 + DAY > now);
        if before == 0 {
            return vec![];
        }
        let day = now.div_euclid(DAY);
        let mut out = self.between(day, day + 1);
        out.retain(|e| !e.at.all && (now..=now + before).contains(&e.at.start) && self.told.insert((e.at.start, e.title.clone())));
        out
    }
}

/// `10:30`, en el formato del usuario.
pub fn hour(min: i64) -> String {
    shell::hour(min.rem_euclid(DAY))
}

/// La ventana abierta.
pub struct Cal {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    pub edit: HWND,
    caret: bool,
    shown: f32,
    /// Mes a la vista, en meses desde el año cero, y día elegido.
    month: i64,
    day: i64,
    /// Lo de las seis semanas que se ven.
    list: Vec<Event>,
    first: usize,
    /// La página de los calendarios de internet.
    feeds: bool,
    /// Evento propio que se está cambiando, y el que se va a borrar si se confirma.
    editing: Option<usize>,
    erase: Option<usize>,
    /// Por qué no se pudo añadir lo escrito.
    note: &'static str,
}

impl Cal {
    fn start(&self) -> i64 {
        sheet(self.month.div_euclid(12), self.month.rem_euclid(12) + 1, shell::week_start())
    }

    fn load(&mut self, book: &Book) {
        let from = self.start();
        // El día elegido puede ser de otro mes.
        self.list = book.between(from.min(self.day), (from + 41).max(self.day));
        self.pane.dirty = true;
    }

    fn go(&mut self, day: i64, book: &Book) {
        let (y, m, _) = date(day);
        (self.day, self.month, self.first, self.erase) = (day, y * 12 + m - 1, 0, None);
        self.load(book);
    }

    fn write(&mut self, text: &str) {
        unsafe {
            let _ = SetWindowTextW(self.edit, &HSTRING::from(text));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(text.encode_utf16().count())), Some(LPARAM(-1)));
        }
    }

    fn place(&self, dpi: f32) -> POINT {
        POINT { y: self.at.y + ((1.0 - self.shown).powi(2) * 14.0 * dpi) as i32, ..self.at }
    }
}

impl App {
    /// Abre el calendario en ese día, o lo cierra si ya estaba.
    pub fn toggle_calendar(&mut self, day: Option<i64>) {
        if self.cal.take().is_some() && day.is_none() {
            return;
        }
        self.close_panels();
        let (scr, d) = (Self::screen(), self.dpi);
        // En una pantalla baja se encoge entero.
        let bar = if self.cfg.top == "completa" { super::top::BAR } else { 0.0 };
        let (sw, sh) = ((scr.right - scr.left) as f32, (scr.bottom - scr.top) as f32);
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
        let below = if self.cfg.edge == Edge::Bottom { self.thick() + self.margin() } else { 0.0 };
        let y = ((sh - below - (12.0 + H) * d).min((sh - H * d) / 2.0)).max(bar * d + 6.0);
        let at = POINT { x: scr.left + (sw / 2.0) as i32 - size.cx / 2, y: scr.top + (y - AIR * d) as i32 };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoCalendario"), size.cx as f32, size.cy as f32) else { return };
        let Some(edit) = field(pane.hwnd, 250) else { return };
        let hwnd = pane.hwnd;
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            SetTimer(Some(hwnd), 1, 530, None);
        }
        pane.alpha = 0.0;
        let mut c = Cal { pane, liquid, texts: Texts::new(), at, edit, caret: true, shown: 0.0, month: 0, day: 0, list: vec![], first: 0, feeds: false, editing: None, erase: None, note: "" };
        c.go(day.unwrap_or(shell::minute().div_euclid(DAY)), &self.book);
        self.cal = Some(c);
        self.draw_calendar();
        shell::focus(hwnd);
        let _ = unsafe { SetFocus(Some(edit)) };
        self.book.sync(&self.cfg.feeds, self.hwnd, false);
    }

    pub fn step_calendar(&mut self, dt: f32) -> bool {
        let Some(c) = self.cal.as_mut().filter(|c| c.shown < 1.0) else { return false };
        c.shown = (c.shown + dt / 0.16).min(1.0);
        c.pane.alpha = c.shown;
        if !c.pane.dirty {
            c.pane.show(c.place(self.dpi), c.pane.size.cy);
        }
        true
    }

    pub fn draw_calendar(&mut self) {
        let Some(mut c) = self.cal.take_if(|c| c.pane.dirty) else { return };
        if c.texts.len() > 500 {
            c.texts.clear();
        }
        let d = self.dpi;
        let text = read(c.edit);
        let (from, to) = ends(c.edit, &text);
        let note = if !c.note.is_empty() { c.note.to_string() } else { String::new() };
        let typed = Typed { text: &text, from: &from, to: &to, caret: c.caret, note: &note };
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let (blur, lens, at) = (self.cfg.glass[0] * d, self.crystal(), c.place(d));
        let see = See { month: c.month, start: c.start(), day: c.day, now: shell::minute(), list: &c.list, first: c.first, editing: c.editing, erase: c.erase, syncing: self.book.syncing() };
        let failed: Vec<(bool, usize)> = self.cfg.feeds.iter().map(|f| self.book.feeds.lock().ok().and_then(|l| l.iter().find(|s| s.feed.url == f.url).map(|s| (s.failed, s.list.len()))).unwrap_or_default()).collect();
        let (liquid, home, feeds) = (&mut c.liquid, c.at, c.feeds);
        c.pane.paint(&self.cfg, d, &mut c.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, home, vec![card], blur, lens);
            if feeds { ui.sources(&failed, &see, &typed) } else { ui.month(&see, &typed) }
        });
        self.cal = Some(c);
    }

    pub fn calendar_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(c) = &mut self.cal else { return };
        c.pane.dirty = true;
        match msg {
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE && unsafe { GetForegroundWindow() } != c.pane.hwnd => self.cal = None,
            WM_TIMER => c.caret = !c.caret,
            WM_MOUSEMOVE => c.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32),
            WM_MOUSELEAVE => c.pane.mouse = (-1.0, -1.0),
            WM_LBUTTONUP => {
                let _ = unsafe { SetFocus(Some(c.edit)) };
                if let Some((_, act)) = c.pane.hit() {
                    self.calendar_click(act);
                }
            }
            WM_MOUSEWHEEL => {
                let up = (wp.0 >> 16) as i16 > 0;
                // Sobre la agenda corre la lista; sobre el mes, los meses.
                if c.feeds || c.pane.mouse.0 > (AIR + W - SIDE - 16.0) * self.dpi {
                    let n = if c.feeds { self.cfg.feeds.len() } else { c.list.iter().filter(|e| e.at.on(c.day)).count() };
                    c.first = if up { c.first.saturating_sub(1) } else { (c.first + 1).min(n.saturating_sub(SEEN)) };
                } else {
                    self.calendar_click(Do::Month(if up { -1 } else { 1 }));
                }
            }
            WM_KEYDOWN => {
                (c.caret, c.note) = (true, "");
                let empty = read(c.edit).is_empty();
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_ESCAPE if c.editing.take().is_some() => c.write(""),
                    VK_ESCAPE if c.feeds => self.calendar_click(Do::Feeds),
                    VK_ESCAPE => self.cal = None,
                    VK_RETURN => self.calendar_click(Do::Enter),
                    VK_PRIOR => self.calendar_click(Do::Month(-1)),
                    VK_NEXT => self.calendar_click(Do::Month(1)),
                    k if !c.feeds => {
                        let by = match k { VK_UP => -7, VK_DOWN => 7, VK_LEFT if empty => -1, VK_RIGHT if empty => 1, _ => return };
                        c.go(c.day + by, &self.book);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn calendar_click(&mut self, act: Do) {
        let Some(c) = &mut self.cal else { return };
        let erase = c.erase.take();
        match act {
            Do::Close => self.cal = None,
            Do::Month(0) => c.go(shell::minute().div_euclid(DAY), &self.book),
            Do::Month(n) => {
                c.month += n;
                c.load(&self.book);
            }
            Do::Day(d) => {
                let month = c.month;
                c.go(d, &self.book);
                // Elegir un día no mueve la hoja.
                c.month = month;
                c.load(&self.book);
            }
            Do::Google => {
                c.note = "";
                google::sign_in(self.hwnd);
            }
            Do::Sync => self.book.sync(&self.cfg.feeds, self.hwnd, true),
            Do::Feeds => {
                (c.feeds, c.first, c.editing, c.note) = (!c.feeds, 0, None, "");
                c.write("");
                c.load(&self.book);
            }
            Do::Link(url) => {
                self.cal = None;
                shell::open(&url, "");
            }
            Do::Event(i) => {
                if let Some(e) = self.book.own.get(i) {
                    c.write(&agenda::write(e, lang::en()));
                    (c.editing, c.note) = (Some(i), "");
                }
            }
            // El segundo clic borra; el primero solo pregunta.
            Do::Erase(i) if erase == Some(i) => {
                if i < self.book.own.len() {
                    self.book.own.remove(i);
                    self.book.save();
                }
                c.editing = None;
                c.write("");
                c.load(&self.book);
                self.dirty = true;
            }
            Do::Erase(i) => c.erase = Some(i),
            Do::FeedColor(i) => {
                if let Some(f) = self.cfg.feeds.get_mut(i) {
                    f.rgb = COLORS[COLORS.iter().position(|c| *c == f.rgb).map_or(0, |n| (n + 1) % COLORS.len())];
                    self.feeds_changed();
                }
            }
            Do::Erased(i) if i < self.cfg.feeds.len() => {
                let f = self.cfg.feeds.remove(i);
                let _ = fs::remove_file(cache(&f.url));
                if let Some((who, _)) = google::parts(&f.url) && !self.cfg.feeds.iter().any(|f| google::parts(&f.url).is_some_and(|p| p.0 == who)) {
                    google::forget(who);
                }
                self.feeds_changed();
            }
            // Un enlace pegado en el mes también es un calendario que añadir.
            Do::Enter if c.feeds || { let t = read(c.edit).trim().to_lowercase(); link(&t).is_some() && (t.starts_with("webcal") || t.contains(".ics")) } => {
                let text = read(c.edit);
                let url = link(&text);
                match url {
                    None => c.note = tr("Ese no es un enlace de calendario", "That is not a calendar link"),
                    Some(u) if self.cfg.feeds.iter().any(|f| f.url == u) => c.note = tr("Ya está en la lista", "It is already in the list"),
                    Some(url) => {
                        c.write("");
                        c.feeds = true;
                        let rgb = COLORS[self.cfg.feeds.len() % COLORS.len()];
                        let name = url[8..].split('/').next().unwrap_or("").replace("calendar.google.com", "Google").replace("outlook.live.com", "Outlook").replace("outlook.office365.com", "Outlook");
                        let name = if name.ends_with("icloud.com") { "iCloud".into() } else { name.replace('|', "") };
                        self.cfg.feeds.push(Feed { rgb, name, url });
                        self.feeds_changed();
                    }
                }
            }
            Do::Enter => {
                let Some((min, len, title, every)) = agenda::read(&read(c.edit)) else { return };
                let new = agenda::own(c.day, min, len, &title, every);
                match c.editing.take().and_then(|i| self.book.own.get_mut(i)) {
                    Some(old) => {
                        // Uno que se repite conserva desde cuándo.
                        let day = if new.rule.is_some() && old.rule.is_some() { old.start.div_euclid(DAY) } else { c.day };
                        *old = agenda::own(day, min, len, &title, every);
                    }
                    None => self.book.own.push(new),
                }
                self.book.save();
                c.write("");
                c.load(&self.book);
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn feeds_changed(&mut self) {
        self.save_config();
        self.book.synced = None;
        self.book.sync(&self.cfg.feeds, self.hwnd, false);
        if let Some(c) = &mut self.cal {
            c.load(&self.book);
        }
    }

    /// Llegaron eventos o el clima, o pasó un minuto.
    pub fn calendar_news(&mut self) {
        match google::found() {
            Some(Ok(new)) => {
                for f in new {
                    if !self.cfg.feeds.iter().any(|o| o.url == f.url) {
                        self.cfg.feeds.push(f);
                    }
                }
                // Al volver a conectar, se leen aunque sean recientes.
                self.save_config();
                self.book.synced = None;
                self.book.sync(&self.cfg.feeds, self.hwnd, true);
            }
            Some(Err(_)) => if let Some(c) = &mut self.cal {
                c.note = tr("No se pudo conectar", "Could not connect");
            },
            None => {}
        }
        if let Some(c) = &mut self.cal {
            c.load(&self.book);
        }
        self.panel.iter_mut().for_each(|p| p.pane.dirty = true);
    }

    /// Avisa de lo que está por empezar. En un juego, Windows lo guarda para después.
    pub fn remind(&mut self) {
        for e in self.book.due(self.cfg.remind as i64) {
            let left = e.at.start - shell::minute();
            let when = if left <= 0 { tr("Empieza ahora", "Starting now").to_string() } else { say!("En {left} min, a las {}", "In {left} min, at {}", hour(e.at.start)) };
            shell::toast(self.hwnd, WM_NEWS, &e.title, &when);
        }
    }
}

/// Un enlace para suscribirse a un calendario: siempre por https.
fn link(text: &str) -> Option<String> {
    let t = text.trim();
    let rest = ["webcal://", "webcals://", "https://", "http://"].iter().find_map(|p| t.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &t[p.len()..]))?;
    (rest.contains('.') && rest.chars().all(|c| c.is_ascii_graphic() && !"\"<>\\^`{|}".contains(c))).then(|| format!("https://{rest}"))
}

struct See<'a> {
    month: i64,
    start: i64,
    day: i64,
    now: i64,
    list: &'a [Event],
    first: usize,
    editing: Option<usize>,
    erase: Option<usize>,
    syncing: bool,
}

impl Ui<'_> {
    fn head(&mut self, title: &str, s: &See, feeds: bool) {
        let cy = AIR + 32.0;
        self.text(title, AIR + 24.0, cy, 0.0, 21.0, 600, self.fg);
        let mut x = AIR + W - 16.0;
        let mut put = |ui: &mut Self, t: &str, w: f32, size: f32, act: Do| {
            x -= w;
            ui.pill(Rect { x, y: cy - 15.0, w, h: 30.0 }, act);
            ui.text(t, x + w / 2.0, cy, 0.5, size, 400, ui.fg);
            x -= 8.0;
        };
        put(self, "\u{e711}", 30.0, 10.0, Do::Close);
        if feeds {
            return put(self, tr("Volver al mes", "Back to Month"), 120.0, 12.5, Do::Feeds);
        }
        put(self, "\u{e76c}", 30.0, 11.0, Do::Month(1));
        put(self, "\u{e76b}", 30.0, 11.0, Do::Month(-1));
        put(self, tr("Hoy", "Today"), 60.0, 12.5, Do::Month(0));
        put(self, tr("Calendarios", "Calendars"), 100.0, 12.5, Do::Feeds);
        if !self.cfg.feeds.is_empty() {
            put(self, if s.syncing { tr("Sincronizando…", "Syncing…") } else { tr("Sincronizar", "Sync") }, 112.0, 12.5, Do::Sync);
        }
    }

    fn entry(&mut self, t: &Typed, label: &str, hint: &str, button: &str) {
        let (x, y, w) = (AIR + 16.0, AIR + H - 56.0, W - 32.0);
        self.fill(x, y, w, 40.0, 20.0, self.fg, 0.1);
        self.ring(x, y, w, 40.0, 20.0, self.fg, 0.18, 1.0);
        let cy = y + 20.0;
        let lw = self.mask(label, 12.5, 600).w as f32 / self.s;
        self.text(label, x + 18.0, cy, 0.0, 12.5, 600, self.dim());
        let left = x + 30.0 + lw;
        let nw = if t.note.is_empty() { 0.0 } else { self.mask(t.note, 12.0, 400).w as f32 / self.s + 14.0 };
        self.typed(left, cy, w - 160.0 - lw - nw, 14.0, t, hint);
        if nw > 0.0 {
            self.text(t.note, x + w - 116.0, cy, 1.0, 12.0, 400, self.dim());
        }
        self.zone(x + w - 102.0, y + 5.0, 97.0, 30.0, Do::Enter);
        self.fill(x + w - 102.0, y + 5.0, 97.0, 30.0, 15.0, accent(), if t.text.trim().is_empty() { 0.45 } else { 1.0 });
        self.text(button, x + w - 53.5, cy, 0.5, 13.0, 600, 0xffffff);
    }

    fn month(&mut self, s: &See, typed: &Typed) {
        let (y, m) = (s.month.div_euclid(12), s.month.rem_euclid(12) + 1);
        self.head(&shell::day((y, m, 1), w!("MMMM yyyy")), s, false);
        let today = s.now.div_euclid(DAY);
        for i in 0..7 {
            let name = shell::day(date(s.start + i), w!("ddd"));
            self.text(&name.trim_end_matches('.').to_uppercase(), AIR + 16.0 + (i as f32 + 0.5) * CELL.0, AIR + TOP + 10.0, 0.5, 10.5, 600, self.dim());
        }
        for i in 0..42 {
            let n = s.start + i;
            let (d, x, y) = (date(n), AIR + 16.0 + (i % 7) as f32 * CELL.0, AIR + TOP + 24.0 + (i / 7) as f32 * CELL.1);
            let (w, h) = (CELL.0 - 4.0, CELL.1 - 4.0);
            let hot = self.zone(x, y, CELL.0, CELL.1, Do::Day(n));
            let here = d.1 == m;
            self.fill(x + 2.0, y + 2.0, w, h, 10.0, self.fg, if n == s.day { 0.2 } else if hot { 0.14 } else if here { 0.07 } else { 0.03 });
            if n == s.day {
                self.ring(x + 2.0, y + 2.0, w, h, 10.0, accent(), 1.0, 1.5);
            }
            if n == today {
                self.fill(x + 7.0, y + 6.0, 22.0, 20.0, 10.0, accent(), 1.0);
            }
            self.a = if here { 1.0 } else { 0.45 };
            self.text(&d.2.to_string(), x + 18.0, y + 16.0, 0.5, 12.5, if n == today { 600 } else { 400 }, if n == today { 0xffffff } else { self.fg });
            let all: Vec<_> = s.list.iter().filter(|e| e.at.on(n)).collect();
            for (k, e) in all.iter().take(2).enumerate() {
                let y = y + 28.0 + k as f32 * 15.0;
                self.fill(x + 7.0, y, w - 10.0, 13.0, 4.0, e.rgb, 0.34);
                self.fill(x + 7.0, y, 2.5, 13.0, 1.0, e.rgb, 1.0);
                self.fit(&e.title, x + 13.0, y + 6.5, 0.0, 10.0, 400, self.fg, w - 18.0);
            }
            if all.len() > 2 {
                self.text(&format!("+{}", all.len() - 2), x + CELL.0 - 9.0, y + 16.0, 1.0, 10.0, 600, self.dim());
            }
            self.a = 1.0;
        }
        self.agenda(s, today);
        let label = shell::day(date(s.day), w!("ddd d MMM"));
        let known = agenda::read(typed.text);
        let every = |e| match e { agenda::Every::Day => tr("cada día", "every day"), agenda::Every::Week => tr("cada semana", "every week"), agenda::Every::Month => tr("cada mes", "every month"), agenda::Every::Year => tr("cada año", "every year") };
        // Cómo se entendió lo escrito.
        let note = known.map_or(String::new(), |(t, len, _, e)| {
            let t = t.map_or(tr("Todo el día", "All day").into(), |t| format!("{} – {}", hour(t), hour(t + len)));
            e.map_or(t.clone(), |e| format!("{t}, {}", every(e)))
        });
        self.entry(&Typed { note: &note, ..*typed }, &label, tr("Agregar evento: “10:30 Dentista”, “Gym a las 7 pm cada semana”…", "Add event: “10:30 Dentist”, “Gym at 7 pm every week”…"), if s.editing.is_some() { tr("Guardar", "Save") } else { tr("Agregar", "Add") });
    }

    fn agenda(&mut self, s: &See, today: i64) {
        let (x, w) = (AIR + W - SIDE - 16.0 + 8.0, SIDE - 8.0);
        let all: Vec<_> = s.list.iter().filter(|e| e.at.on(s.day)).collect();
        let name = match s.day - today { 0 => tr("Hoy", "Today").into(), 1 => tr("Mañana", "Tomorrow").into(), -1 => tr("Ayer", "Yesterday").into(), _ => shell::day(date(s.day), w!("dddd d")) };
        let count = match all.len() { 0 => tr("SIN EVENTOS", "NO EVENTS").into(), 1 => tr("1 EVENTO", "1 EVENT").into(), n => say!("{n} EVENTOS", "{n} EVENTS") };
        self.text(&format!("{} · {count}", name.to_uppercase()), x + 6.0, AIR + TOP + 10.0, 0.0, 10.5, 600, self.dim());
        let top = AIR + TOP + 26.0;
        if all.is_empty() {
            self.text("\u{e787}", x + w / 2.0, top + 130.0, 0.5, 30.0, 400, self.dim());
            self.text(tr("Nada para este día", "Nothing on this day"), x + w / 2.0, top + 168.0, 0.5, 13.0, 400, self.dim());
        }
        let first = s.first.min(all.len().saturating_sub(SEEN));
        for (i, e) in all.iter().enumerate().skip(first).take(SEEN) {
            let y = top + (i - first) as f32 * ROW;
            let hot = self.zone(x, y, w, ROW - 4.0, e.own.map_or(Do::Nothing, Do::Event));
            let live = !e.at.all && (e.at.start..e.at.start + e.at.len).contains(&s.now);
            let edited = e.own.is_some() && e.own == s.editing;
            self.fill(x, y, w, ROW - 4.0, 11.0, if live { e.rgb } else { self.fg }, if live { 0.28 } else if hot || edited { 0.14 } else { 0.07 });
            if edited {
                self.ring(x, y, w, ROW - 4.0, 11.0, accent(), 1.0, 1.5);
            }
            // Lo que ya pasó, más tenue.
            self.a = if e.at.start + e.at.len <= s.now { 0.5 } else { 1.0 };
            self.fill(x + 8.0, y + 9.0, 3.0, ROW - 22.0, 1.5, e.rgb, 1.0);
            let sure = e.own.is_some() && e.own == s.erase;
            let more = if sure { 74.0 } else if !e.link.is_empty() { 66.0 } else if hot && e.own.is_some() { 30.0 } else { 6.0 };
            self.fit(&e.title, x + 19.0, y + 17.0, 0.0, 13.0, 600, self.fg, w - 25.0 - more);
            let when = if e.at.all { tr("Todo el día", "All day").to_string() } else { hour(e.at.start) };
            let from = if e.place.is_empty() { e.source.clone() } else { format!("{} · {}", e.source, e.place) };
            self.fit(&format!("{when} · {from}"), x + 19.0, y + 35.0, 0.0, 11.5, 400, self.dim(), w - 25.0 - more);
            self.a = 1.0;
            if let Some(n) = e.own.filter(|_| hot || sure) {
                if sure {
                    self.zone(x + w - 74.0, y + 11.0, 66.0, 28.0, Do::Erase(n));
                    self.fill(x + w - 74.0, y + 11.0, 66.0, 28.0, 14.0, 0xff453a, 1.0);
                    self.text(tr("¿Borrar?", "Delete?"), x + w - 41.0, y + 25.0, 0.5, 12.0, 600, 0xffffff);
                    continue;
                }
                let at = if e.link.is_empty() { x + w - 32.0 } else { x + w - 96.0 };
                self.zone(at, y + 11.0, 28.0, 28.0, Do::Erase(n));
                self.text("\u{e74d}", at + 14.0, y + 25.0, 0.5, 12.5, 400, self.fg);
            }
            if !e.link.is_empty() {
                self.zone(x + w - 66.0, y + 11.0, 58.0, 28.0, Do::Link(e.link.clone()));
                self.fill(x + w - 66.0, y + 11.0, 58.0, 28.0, 14.0, 0x30b158, 1.0);
                self.text(tr("Unirse", "Join"), x + w - 37.0, y + 25.0, 0.5, 12.0, 600, 0xffffff);
            }
        }
        self.bar(Rect { x, y: top, w: w + 10.0, h: SEEN as f32 * ROW }, first as f32, SEEN as f32, all.len() as f32);
    }

    fn sources(&mut self, state: &[(bool, usize)], s: &See, typed: &Typed) {
        self.head(tr("Calendarios", "Calendars"), s, true);
        let (x, w) = (AIR + 16.0, W - 32.0);
        let mut y = AIR + TOP + 4.0;
        self.text(tr("Pega abajo el enlace iCal (.ics) de tu calendario. Dockito solo lo lee, sin pedirte la cuenta.", "Paste your calendar's iCal (.ics) link below. Dockito only reads it, without asking for your account."), x + 8.0, y + 6.0, 0.0, 13.0, 400, self.fg);
        let link = google::ready();
        if link {
            let r = Rect { x: x + w - 172.0, y: y - 9.0, w: 172.0, h: 30.0 };
            self.pill(r, Do::Google);
            self.text(if google::waiting() { tr("Sigue en el navegador…", "Continue in the browser…") } else { tr("Conectar con Google", "Connect to Google") }, r.x + r.w / 2.0, y + 6.0, 0.5, 12.5, 600, self.fg);
        }
        let how = [
            ("Google", tr("calendar.google.com > Configuración > tu calendario > “Dirección secreta en formato iCal”", "calendar.google.com > Settings > your calendar > “Secret address in iCal format”")),
            ("Outlook", tr("outlook.com > Configuración > Calendario > Calendarios compartidos > Publicar un calendario > ICS", "outlook.com > Settings > Calendar > Shared calendars > Publish a calendar > ICS")),
            ("iCloud", tr("icloud.com > Calendario > compartir > Calendario público > copiar el enlace", "icloud.com > Calendar > share > Public Calendar > copy the link")),
        ];
        for (i, (a, b)) in how.into_iter().enumerate() {
            let cy = y + 32.0 + i as f32 * 21.0;
            self.text(a, x + 8.0, cy, 0.0, 12.0, 600, self.fg);
            self.fit(b, x + 68.0, cy, 0.0, 12.0, 400, self.dim(), w - 80.0);
        }
        y += 100.0;
        if self.cfg.feeds.is_empty() {
            self.text(tr("Aún no hay calendarios. Los eventos que escribes aquí se guardan solo en este PC.", "No calendars yet. The events you type here are kept only on this PC."), AIR + W / 2.0, y + 130.0, 0.5, 13.0, 400, self.dim());
        }
        let n = SEEN - 1;
        let first = s.first.min(self.cfg.feeds.len().saturating_sub(n));
        let cfg = self.cfg;
        for (i, f) in cfg.feeds.iter().enumerate().skip(first).take(n) {
            let y = y + (i - first) as f32 * ROW;
            self.fill(x, y, w, ROW - 6.0, 12.0, self.fg, 0.08);
            self.zone(x + 6.0, y + 6.0, 36.0, 36.0, Do::FeedColor(i));
            self.fill(x + 15.0, y + 15.0, 18.0, 18.0, 9.0, f.rgb, 1.0);
            let (failed, count) = state.get(i).copied().unwrap_or_default();
            self.fit(&f.name, x + 52.0, y + 16.0, 0.0, 14.0, 600, self.fg, w - 200.0);
            let what = if failed && google::parts(&f.url).is_some() { tr("No se pudo leer: revisa la conexión o conecta otra vez la cuenta", "Couldn't be read: check the connection or connect the account again").to_string() } else if failed { tr("No se pudo leer: revisa el enlace o la conexión", "Couldn't be read: check the link or the connection").to_string() } else if s.syncing && count == 0 { tr("Leyendo…", "Reading…").into() } else { say!("{count} eventos", "{count} events") };
            self.text(&what, x + 52.0, y + 34.0, 0.0, 11.5, 400, if failed { 0xff6961 } else { self.dim() });
            self.pill(Rect { x: x + w - 92.0, y: y + 10.0, w: 82.0, h: 28.0 }, Do::Erased(i));
            self.text(tr("Quitar", "Remove"), x + w - 51.0, y + 24.0, 0.5, 12.5, 400, self.fg);
        }
        self.entry(typed, "\u{e71b}", "https://…", tr("Agregar", "Add"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn links() {
        for (a, b) in [("webcal://p1.icloud.com/x", Some("https://p1.icloud.com/x")), (" https://a.b/c?d=1&e ", Some("https://a.b/c?d=1&e")), ("file:///c:/x.y", None), ("https://a.b/\" -o c", None), ("hola", None), ("ñ", None)] {
            assert_eq!(super::link(a).as_deref(), b, "{a}");
        }
    }
}
