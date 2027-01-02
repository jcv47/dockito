//! Panel de notificaciones propio: música, accesos rápidos, volumen, avisos y
//! calendario. Cada parte es una tarjeta de cristal que se puede quitar.

use super::{liquid::{AIR, Liquid}, settings::*, spot::{Typed, ends, field, read}, top::{BAR, Pane}, *};
use crate::{config::TILES, media::{Cmd as Play, Media, Song}, query::{ago, date, days, sheet}, quick::{Cmd, Quick, State}, wifi::{Fail, Lock, Wifi, valid}};

pub const COL: f32 = 336.0;
const GAP: f32 = 12.0;
const TILE: f32 = 78.0;
const NOTE: f32 = 70.0;
/// Avisos a la vez; con más, la rueda los recorre.
const NOTES: usize = 6;
const CALENDAR: f32 = 318.0;
const LINE: f32 = 42.0;
const OUTPUT: f32 = 42.0;
/// Salidas de audio a la vez; con más, la rueda las recorre.
const OUTPUTS: usize = 6;

/// Cada red, los botones de la conectada y lo que se abre al elegir otra.
const NET: f32 = 44.0;
const LINKED: f32 = 42.0;
const PICK: f32 = 92.0;

/// En el orden de `config::TILES`.
pub const INFO: [([&str; 2], &str); TILES.len()] = [
    (["Wi-Fi", "Wi-Fi"], "\u{e701}"),
    (["Bluetooth", "Bluetooth"], "\u{e702}"),
    (["Modo oscuro", "Dark mode"], "\u{e793}"),
    (["Luz nocturna", "Night light"], "\u{e708}"),
    (["Modo avión", "Airplane mode"], "\u{e709}"),
    (["Proyectar", "Project"], "\u{ebc6}"),
    (["Capturar", "Screenshot"], "\u{e7a8}"),
    (["Ahorro", "Energy saver"], "\u{e83f}"),
    (["Zona Wi-Fi", "Hotspot"], "\u{e704}"),
    (["Transmitir", "Cast"], "\u{ec15}"),
    (["Subtítulos", "Live captions"], "\u{e7f0}"),
    (["Accesibilidad", "Accessibility"], "\u{e776}"),
    (["Compartir", "Nearby sharing"], "\u{e72d}"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Music,
    Quick,
    Notes,
    Calendar,
    Sound,
    Wifi,
    /// Las de los widgets del dock (ver `gadget`).
    Song,
    Weather,
    System,
    Usage,
}

/// La red elegida en la lista.
struct Pick {
    net: String,
    /// Donde se escribe la contraseña, si pide.
    edit: Option<HWND>,
    /// A la vista, en vez de puntos.
    show: bool,
    caret: bool,
}

impl Drop for Pick {
    fn drop(&mut self) {
        self.edit.iter().for_each(|e| _ = unsafe { DestroyWindow(*e) });
    }
}

pub struct Panel {
    pub pane: Pane,
    /// Una sola tarjeta, la de su icono; sin ella, el panel entero.
    card: Option<Part>,
    pick: Option<Pick>,
    liquid: Liquid,
    texts: Texts,
    quick: Quick,
    /// Solo si la barra superior no lo está escuchando ya.
    media: Option<Media>,
    at: POINT,
    room: f32,
    shown: f32,
    /// Meses de más o de menos respecto a hoy.
    month: i64,
    /// Primer aviso a la vista.
    first: usize,
    drag: Option<(Rect, Do)>,
    /// Control con el foco del teclado; solo se ve al usar Tab.
    focus: Option<usize>,
}

impl Panel {
    /// Si es el que puede mostrar las notificaciones.
    pub fn lists(&self) -> bool {
        self.card.is_none() && self.quick.state().allowed != Some(false)
    }
}

/// Ancho, alto y sitio de cada tarjeta. `song` y `lit`: si hay música y brillo que mostrar.
/// `notes`: cuántos avisos hay; la tarjeta crece con ellos hasta donde quepa.
fn layout(c: &Config, song: bool, lit: bool, notes: usize, room: f32) -> (f32, f32, Vec<(Part, Rect)>) {
    let tiles = 16.0 + c.tiles.len().div_ceil(3) as f32 * TILE + if lit { 2.0 } else { 1.0 } * LINE + 46.0;
    let left: Vec<_> = [(Part::Music, 152.0, c.panel_music && song), (Part::Quick, tiles, c.panel_quick)].into_iter().filter(|p| p.2).collect();
    let right: Vec<_> = [(Part::Notes, 200.0, c.panel_notes), (Part::Calendar, CALENDAR, c.panel_calendar)].into_iter().filter(|p| p.2).collect();
    let tall = |v: &[(Part, f32, bool)]| v.iter().map(|p| p.1 + GAP).sum::<f32>() - GAP;
    let one: Vec<_> = left.iter().chain(&right).copied().collect();
    // Si en una columna no cabe todo, se reparte en dos.
    let split = !left.is_empty() && !right.is_empty() && (c.panel_cols == "2" || tall(&one) > room);
    let columns = if split { vec![left, right] } else { vec![one] };
    let holds = |col: &[(Part, f32, bool)]| col.iter().any(|p| p.0 == Part::Notes);
    let more = notes.clamp(2, NOTES) as f32 * NOTE - 2.0 * NOTE;
    let h = columns.iter().map(|c| tall(c) + if holds(c) { more.min(room - tall(c)).max(0.0) } else { 0.0 }).fold(0.0, f32::max);
    let mut out = vec![];
    for (i, col) in columns.iter().enumerate() {
        // Los avisos se quedan con lo que sobre.
        let spare = h - tall(col);
        let mut y = 0.0;
        for &(part, tall, _) in col {
            let tall = if part == Part::Notes { tall + spare } else { tall };
            out.push((part, Rect { x: i as f32 * (COL + GAP), y, w: COL, h: tall }));
            y += tall + GAP;
        }
    }
    (columns.len() as f32 * (COL + GAP) - GAP, h, out)
}

/// La tarjeta de sonido sola, con `n` salidas.
fn sound_card(n: usize) -> (f32, f32, Vec<(Part, Rect)>) {
    let h = 146.0 + n.clamp(1, OUTPUTS) as f32 * OUTPUT;
    (COL, h, vec![(Part::Sound, Rect { x: 0.0, y: 0.0, w: COL, h })])
}

/// Cuántas redes caben a la vez, además de la conectada.
fn nets_seen(room: f32) -> usize {
    ((room - 114.0 - NET - LINKED - PICK) / NET).clamp(2.0, 6.0) as usize
}

/// Las redes sin la conectada, desde cuál se ven y si la elegida está entre ellas.
fn nets_from(w: &Wifi, pick: Option<&str>, first: usize, seen: usize) -> (usize, bool) {
    let mut others = w.nets.iter().filter(|n| !n.on);
    let last = others.clone().count().saturating_sub(seen);
    match pick.and_then(|p| others.position(|n| n.name == p)) {
        // Lo que se está escribiendo no se pierde de vista.
        Some(i) => (first.min(last).clamp((i + 1).saturating_sub(seen), i), true),
        None => (first.min(last), false),
    }
}

/// La tarjeta de las redes.
fn wifi_card(w: &Wifi, pick: Option<&str>, room: f32) -> (f32, f32, Vec<(Part, Rect)>) {
    let on = w.nets.iter().any(|n| n.on);
    let others = w.nets.iter().filter(|n| !n.on).count().min(nets_seen(room));
    let h = 114.0 + if on { NET + LINKED } else { 0.0 } + others.max(if on { 0 } else { 2 }) as f32 * NET + if nets_from(w, pick, 0, 1).1 { PICK } else { 0.0 };
    (COL, h, vec![(Part::Wifi, Rect { x: 0.0, y: 0.0, w: COL, h })])
}

/// Una sola tarjeta de ese alto.
fn solo(part: Part) -> Option<(f32, f32, Vec<(Part, Rect)>)> {
    let h = match part { Part::Song => 152.0, Part::Weather => 250.0, Part::System => 248.0, Part::Usage => 336.0, _ => return None };
    Some((COL, h, vec![(part, Rect { x: 0.0, y: 0.0, w: COL, h })]))
}

/// Lo que muestran las tarjetas de los widgets.
#[derive(Default)]
struct Facts {
    weather: Option<crate::widget::Weather>,
    cpu: f32,
    days: Vec<u32>,
    apps: Vec<(String, u32)>,
}

struct Look<'a> {
    facts: &'a Facts,
    parts: &'a [(Part, Rect)],
    state: &'a State,
    song: Option<&'a Song>,
    month: i64,
    first: usize,
    focus: Option<usize>,
    /// La red elegida, lo escrito y si se ve.
    pick: Option<(&'a str, Option<Typed<'a>>, bool)>,
    /// Días con algún evento.
    busy: &'a [i64],
    seen: usize,
}

impl App {
    pub fn toggle_panel(&mut self) {
        self.open_panel(None);
    }

    /// El panel entero, o una sola tarjeta debajo de su icono. Otra vez, lo cierra.
    pub fn open_panel(&mut self, card: Option<Part>) {
        if self.panel.take_if(|p| p.card == card).is_some() {
            return;
        }
        self.close_panels();
        let (scr, d) = (Self::screen(), self.dpi);
        let bar = if self.cfg.top == "completa" { BAR } else { 0.0 };
        let dock = (self.thick() + self.margin()) / d;
        let below = if self.cfg.edge == Edge::Bottom { dock } else { 0.0 };
        let sh = (scr.bottom - scr.top) as f32 / d;
        let room = sh - bar - below - 2.0 * GAP;
        // Con todo lo que podría llegar a mostrar.
        let (w, h, parts) = match card {
            Some(Part::Wifi) => (COL, 114.0 + NET + LINKED + PICK + nets_seen(room) as f32 * NET, vec![(Part::Wifi, Rect::default())]),
            Some(p) => solo(p).unwrap_or_else(|| sound_card(OUTPUTS)),
            None => layout(&self.cfg, true, shell::battery().is_some(), NOTES, room),
        };
        if parts.is_empty() {
            return shell::notifications();
        }
        let end = (scr.right - scr.left) as f32 / d - w - GAP - if self.cfg.edge == Edge::Right { dock } else { 0.0 };
        let x = card.and_then(|c| self.top_icon(c)).map_or(end, |x| (x / d - w / 2.0).clamp(GAP, end));
        let y = if bar > 0.0 { bar + GAP } else { (sh - below - GAP - h).max(GAP) };
        // La de un widget sale junto a él.
        let (x, y) = match (card.and_then(|c| self.gadget_at(c)), self.cfg.edge) {
            (Some(mid), Edge::Bottom) => (((mid - scr.left as f32) / d - w / 2.0).clamp(GAP, end.max(GAP)), (sh - below - GAP - h).max(GAP)),
            (Some(mid), edge) => (if edge == Edge::Left { dock + GAP } else { end }, ((mid - scr.top as f32) / d - h / 2.0).clamp(bar + GAP, (sh - GAP - h).max(bar + GAP))),
            _ => (x, y),
        };
        let at = POINT { x: scr.left + ((x - AIR) * d) as i32, y: scr.top + ((y - AIR) * d) as i32 };
        let size = SIZE { cx: ((w + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoPanel"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers) = (true, true);
        let hwnd = pane.hwnd;
        unsafe {
            // Con el foco se cierra sola al hacer clic en otra parte.
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        let media = if card.is_none() && self.media().is_none() && self.cfg.panel_music { Some(Media::new(hwnd, WM_MEDIA, (24.0 * d).ceil() as u32 * 4)) } else { None };
        self.panel = Some(Panel {
            quick: Quick::new(hwnd, WM_QUICK, match card { None => Some((30.0 * d) as i32), Some(Part::Wifi) => Some(0), _ => None }, card == Some(Part::Wifi)),
            pane, card, pick: None, liquid, texts: Texts::new(), media, at, room, shown: 0.0, month: 0, first: 0, drag: None, focus: None,
        });
        self.draw_panel();
        self.toast_news();
        shell::focus(hwnd);
    }

    /// Cierra los paneles abiertos: el nuevo no debe fotografiarlos.
    pub fn close_panels(&mut self) {
        self.panel.iter_mut().for_each(|p| p.pane.lingers = false);
        self.spot.iter_mut().for_each(|p| p.pane.lingers = false);
        self.cal.iter_mut().for_each(|p| p.pane.lingers = false);
        self.fan.iter_mut().for_each(|f| f.pane.lingers = false);
        top::vanish();
        let any = self.fan.take().is_some() | self.panel.take().is_some() | self.spot.take().is_some() | self.cal.take().is_some();
        if any {
            let _ = unsafe { DwmFlush() };
        }
    }

    pub fn step_panel(&mut self, dt: f32) -> bool {
        let Some(p) = self.panel.as_mut().filter(|p| p.shown < 1.0) else { return false };
        p.shown = (p.shown + dt / 0.16).min(1.0);
        p.pane.alpha = p.shown;
        if !p.pane.dirty {
            p.pane.show(p.place(self.dpi), p.pane.size.cy);
        }
        true
    }

    fn song(&self, p: &Panel) -> Option<std::sync::Arc<Song>> {
        p.media.as_ref().or(self.media()).filter(|_| self.cfg.panel_music || p.is(Part::Song))?.song()
    }

    pub fn draw_panel(&mut self) {
        let Some(mut p) = self.panel.take_if(|p| p.pane.dirty) else { return };
        if p.texts.len() > 300 {
            p.texts.clear();
        }
        let d = self.dpi;
        let song = self.song(&p);
        let state = p.quick.state();
        let net = p.pick.as_ref().map(|k| &*k.net);
        let (_, _, parts) = match p.card {
            Some(Part::Wifi) => wifi_card(&state.wifi, net, p.room),
            // Ya no hay nada sonando.
            Some(Part::Song) if song.is_none() => return,
            Some(c) if solo(c).is_some() => solo(c).unwrap_or_default(),
            Some(_) => sound_card(state.outputs.as_ref().map_or(1, Vec::len)),
            None => layout(&self.cfg, song.is_some(), state.light.is_some(), state.notes.len(), p.room),
        };
        let edit = p.pick.as_ref().and_then(|k| k.edit);
        let mut text = edit.map(read).unwrap_or_default();
        let (mut from, mut to) = edit.map(|e| ends(e, &text)).unwrap_or_default();
        if p.pick.as_ref().is_some_and(|k| !k.show) {
            [&mut text, &mut from, &mut to].into_iter().for_each(|t| *t = "•".repeat(t.chars().count()));
        }
        let pick = p.pick.as_ref().map(|k| (&*k.net, k.edit.map(|_| Typed { text: &text, from: &from, to: &to, caret: k.caret, note: "" }), k.show));
        let cards = parts.iter().map(|(_, r)| Rect { x: ((r.x + AIR) * d).round(), y: ((r.y + AIR) * d).round(), w: (r.w * d).round(), h: (r.h * d).round() }).collect();
        let mut busy = vec![];
        if parts.iter().any(|p| p.0 == Part::Calendar) {
            let (y, m, _) = shell::today();
            let from = days(y, m + p.month, 1) - 7;
            busy = (from..from + 50).filter({ let all = self.book.between(from, from + 49); move |d| all.iter().any(|e| e.at.on(*d)) }).collect();
        }
        let mut facts = Facts { weather: self.gadgets.weather(), cpu: self.gadgets.cpu, ..Default::default() };
        if let (Some(Part::Usage), Some(u)) = (p.card, &self.gadgets.usage) {
            let now = shell::minute().div_euclid(crate::agenda::DAY);
            facts.days = (now - 6..=now).map(|d| u.total(d)).collect();
            let top: Vec<_> = u.top(now, 5).into_iter().map(|(a, n)| (a.to_string(), n)).collect();
            facts.apps = top.into_iter().map(|(a, n)| (self.name_at(&a), n)).collect();
        }
        let look = Look { facts: &facts, parts: &parts, state: &state, song: song.as_deref(), month: p.month, first: p.first, focus: p.focus, pick, seen: nets_seen(p.room), busy: &busy };
        let (blur, lens, at, rows) = (self.cfg.glass[0] * d, self.crystal(), p.place(d), p.pane.size.cy);
        let (liquid, home) = (&mut p.liquid, p.at);
        p.pane.paint(&self.cfg, self.dpi, &mut p.texts, ink(self.background()), at, rows, |ui| {
            liquid.draw(&mut ui.c, home, cards, blur, lens);
            ui.panel(&look);
        });
        drop(state);
        self.panel = Some(p);
    }

    pub fn panel_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let d = self.dpi;
        let song = self.panel.as_ref().and_then(|p| self.song(p));
        let Some(p) = &mut self.panel else { return };
        p.pane.dirty = true;
        match msg {
            // El aviso puede ser de la tarjeta anterior, que esta acaba de reemplazar.
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE && unsafe { GetForegroundWindow() } != p.pane.hwnd => self.panel = None,
            WM_TIMER => p.pick.iter_mut().for_each(|k| k.caret = !k.caret),
            WM_KEYDOWN => {
                let n = p.pane.zones().len();
                p.pick.iter_mut().for_each(|k| k.caret = true);
                let typing = p.pick.as_ref().is_some_and(|k| k.edit.is_some());
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_ESCAPE if p.pick.is_some() => p.choose(None),
                    VK_ESCAPE => self.panel = None,
                    VK_RETURN if typing && p.focus.is_none() => self.panel_click(Do::Join),
                    // Lo demás es texto.
                    k if typing && ![VK_TAB, VK_RETURN].contains(&k) => {}
                    VK_TAB if n > 0 => {
                        let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                        p.focus = Some(p.focus.map_or(0, |f| (f + if back { n - 1 } else { 1 }) % n));
                    }
                    k @ (VK_LEFT | VK_RIGHT) => {
                        let step = if k == VK_LEFT { -0.05 } else { 0.05 };
                        match p.focus.and_then(|f| p.pane.zones().get(f)).map(|z| &z.1) {
                            Some(Do::Volume) => p.nudge(step),
                            None if p.card == Some(Part::Sound) => p.nudge(step),
                            Some(Do::Light) => {
                                let v = p.quick.state().light;
                                v.iter().for_each(|v| p.quick.send(Cmd::Light((v + step).clamp(0.0, 1.0))));
                            }
                            _ => {}
                        }
                    }
                    VK_RETURN | VK_SPACE => {
                        if let Some((_, act)) = p.focus.and_then(|f| p.pane.zones().get(f)).cloned() {
                            self.panel_click(act);
                        }
                    }
                    _ => {}
                }
            }
            WM_MOUSEMOVE => {
                p.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                p.slide(d);
            }
            WM_MOUSELEAVE => p.pane.mouse = (-1.0, -1.0),
            WM_LBUTTONDOWN => {
                p.focus = None;
                p.drag = p.pane.hit().filter(|h| matches!(h.1, Do::Volume | Do::Light));
                if p.drag.is_some() {
                    unsafe { SetCapture(p.pane.hwnd) };
                    p.slide(d);
                }
            }
            WM_LBUTTONUP => {
                if p.drag.take().is_some() {
                    let _ = unsafe { ReleaseCapture() };
                    return;
                }
                match p.pane.hit() {
                    Some((r, Do::Seek)) => {
                        let k = ((p.pane.mouse.0 - r.x) / r.w).clamp(0.0, 1.0);
                        if song.is_some() {
                            self.play(Play::Seek(k));
                        }
                    }
                    Some((_, act)) => self.panel_click(act),
                    None => {}
                }
            }
            WM_MOUSEWHEEL => {
                let up = (wp.0 >> 16) as i16 > 0;
                match p.pane.hit() {
                    Some((_, Do::Volume)) => p.nudge(if up { 0.02 } else { -0.02 }),
                    Some((_, Do::Month(_) | Do::Day(_))) => p.month += if up { -1 } else { 1 },
                    _ => {
                        let s = p.quick.state();
                        let last = match p.card {
                            Some(Part::Wifi) => s.wifi.nets.iter().filter(|n| !n.on).count().saturating_sub(nets_seen(p.room)),
                            Some(_) => s.outputs.as_ref().map_or(0, Vec::len).saturating_sub(OUTPUTS),
                            None => s.notes.len().saturating_sub(1),
                        };
                        drop(s);
                        p.first = if up { p.first.saturating_sub(1) } else { (p.first + 1).min(last) };
                    }
                }
            }
            _ => {} // Llegó algo nuevo: basta con redibujar.
        }
    }

    fn play(&self, cmd: Play) {
        if let Some(m) = self.panel.as_ref().and_then(|p| p.media.as_ref()).or(self.media()) {
            m.send(cmd);
        }
    }

    fn panel_click(&mut self, act: Do) {
        let Some(p) = &mut self.panel else { return };
        match act {
            Do::Media(cmd) => self.play(cmd),
            Do::Month(0) => p.month = 0,
            Do::Month(n) => p.month += n,
            Do::Mute => {
                let v = p.quick.state().volume;
                v.iter().for_each(|v| p.quick.send(Cmd::Mute(!v.1)));
            }
            Do::Sound => self.open_panel(Some(Part::Sound)),
            Do::Network => self.open_panel(Some(Part::Wifi)),
            Do::Net(name) => {
                let Some(net) = p.quick.state().wifi.nets.iter().find(|n| n.name == name).cloned() else { return };
                let same = p.pick.as_ref().is_some_and(|k| k.net == name);
                let bad = p.quick.state().wifi.failed.as_ref().is_some_and(|f| f.0 == name);
                match net.lock {
                    _ if same => p.choose(None),
                    // Una conocida se conecta sin más, como en el Mac.
                    _ if !net.profile.is_empty() && !bad => {
                        p.choose(None);
                        p.quick.send(Cmd::Join(name, None));
                    }
                    Lock::Other => {
                        self.panel = None;
                        shell::open("ms-availablenetworks:", "");
                    }
                    l => p.choose(Some((name, l.key()))),
                }
            }
            Do::Join => {
                let Some(k) = &p.pick else { return };
                let key = k.edit.map(read);
                if key.as_ref().is_none_or(|t| valid(t)) {
                    p.quick.send(Cmd::Join(k.net.clone(), key));
                }
            }
            Do::Leave => p.quick.send(Cmd::Leave),
            Do::Eye => p.pick.iter_mut().for_each(|k| k.show = !k.show),
            Do::Output(i) => {
                p.quick.pick(i);
            }
            Do::Dismiss(id) => p.quick.send(Cmd::Dismiss(id)),
            Do::Clear => p.quick.send(Cmd::Clear),
            Do::Note(i) => {
                let note = p.quick.state().notes.get(i).map(|n| (n.id, n.path.clone())).filter(|n| !n.1.is_empty());
                if let Some((id, path)) = note {
                    p.quick.send(Cmd::Dismiss(id));
                    self.panel = None;
                    self.act(Act::Launch(path));
                }
            }
            Do::Open(what) => {
                self.panel = None;
                self.open_place(what);
            }
            Do::Tab(tab) => {
                self.panel = None;
                self.open_settings(Some(tab));
            }
            Do::Day(d) => self.toggle_calendar(Some(d)),
            Do::Forget => {
                self.gadgets.usage = Some(Default::default());
                self.gadgets.save();
                self.refresh();
            }
            Do::Tasks => {
                self.panel = None;
                shell::open("taskmgr.exe", "");
            }
            Do::Tile(i) => self.tile(i),
            _ => {}
        }
    }

    fn tile(&mut self, i: usize) {
        let Some(p) = &mut self.panel else { return };
        let radio = p.quick.state().radios.get(i).copied().flatten();
        if let Some(on) = radio {
            return p.quick.send(Cmd::Radio(i, !on));
        }
        if TILES[i] == "captura" && self.cfg.snap {
            self.panel = None;
            return self.shot_click(super::shot::Key::Take(crate::reel::Kind::Photo, false));
        }
        if TILES[i] == "oscuro" {
            return shell::set_dark(!shell::dark());
        }
        self.panel = None;
        let page = match TILES[i] {
            "wifi" => "ms-settings:network",
            "bluetooth" => "ms-settings:bluetooth",
            "nocturna" => "ms-settings:nightlight",
            "avion" => "ms-settings:network-airplanemode",
            "energia" => "ms-settings:batterysaver",
            "zona" => "ms-settings:network-mobilehotspot",
            "accesibilidad" => "ms-settings:easeofaccess",
            "compartir" => "ms-settings:crossdevice",
            other => {
                // Que el panel no salga en la captura.
                top::vanish();
                let _ = unsafe { DwmFlush() };
                if other == "proyectar" && self.cfg.project {
                    return self.toggle_pick(true);
                }
                return shell::keys(match other {
                    "proyectar" => &[VK_LWIN, VK_P],
                    "transmitir" => &[VK_LWIN, VK_K],
                    "subtitulos" => &[VK_LWIN, VK_CONTROL, VK_L],
                    _ => &[VK_LWIN, VK_SHIFT, VK_S],
                });
            }
        };
        shell::open(page, "");
    }
}

impl Panel {
    pub fn is(&self, card: Part) -> bool {
        self.card == Some(card)
    }

    /// Si lo que se escribe en esa ventana es la contraseña de esta tarjeta.
    pub fn typing(&self, h: HWND) -> bool {
        self.pick.as_ref().is_some_and(|k| k.edit == Some(h))
    }

    /// Abre una red de la lista, con un campo si pide contraseña, o cierra la que había.
    fn choose(&mut self, net: Option<(String, bool)>) {
        let h = self.pane.hwnd;
        self.focus = None;
        self.pick = net.map(|(net, key)| Pick { net, edit: key.then(|| field(h, 64)).flatten(), show: false, caret: true });
        let edit = self.pick.as_ref().and_then(|k| k.edit);
        unsafe {
            let _ = SetFocus(edit.or(Some(h)));
            if edit.is_some() { SetTimer(Some(h), 1, 530, None); } else { let _ = KillTimer(Some(h), 1); }
        }
    }

    fn place(&self, dpi: f32) -> POINT {
        POINT { y: self.at.y - ((1.0 - self.shown).powi(2) * 14.0 * dpi) as i32, ..self.at }
    }

    fn nudge(&mut self, by: f32) {
        let v = self.quick.state().volume;
        if let Some((v, _)) = v {
            self.quick.send(Cmd::Volume((v + by).clamp(0.0, 1.0)));
        }
    }

    fn slide(&mut self, dpi: f32) {
        let Some((r, act)) = &self.drag else { return };
        let knob = 18.0 * dpi;
        let v = ((self.pane.mouse.0 - r.x - knob / 2.0) / (r.w - knob)).clamp(0.0, 1.0);
        self.quick.send(if matches!(act, Do::Volume) { Cmd::Volume(v) } else { Cmd::Light(v) });
    }
}

impl Ui<'_> {
    fn panel(&mut self, l: &Look) {
        for &(part, r) in l.parts {
            let r = Rect { x: r.x + AIR, y: r.y + AIR, ..r };
            match part {
                Part::Music | Part::Song => self.music(r, l.song),
                Part::Weather => self.weather_card(r, l.facts.weather.as_ref()),
                Part::System => self.system_card(r, l.facts.cpu),
                Part::Usage => self.usage_card(r, &l.facts.days, &l.facts.apps),
                Part::Quick => self.quick(r, l.state),
                Part::Notes => self.notes(r, l.state, l.first),
                Part::Calendar => self.calendar(r, l.month, l.busy),
                Part::Sound => self.sound(r, l.state, l.first),
                Part::Wifi => self.wifi(r, l),
            }
        }
        if let Some((r, _)) = l.focus.and_then(|f| self.zones.get(f)).cloned() {
            self.c.rrect(r, 12.0 * self.s, accent(), 1.0, 2.0 * self.s);
        }
    }

    pub fn music(&mut self, r: Rect, song: Option<&Song>) {
        let Some(song) = song else { return };
        let (x, y) = (r.x + 18.0, r.y + 18.0);
        let place = self.px(x, y, 60.0, 60.0);
        match &song.art {
            Some(a) => self.c.image(&a.big, place, 1.0),
            None => {
                self.fill(x, y, 60.0, 60.0, 11.0, self.fg, 0.14);
                self.text("\u{e8d6}", x + 30.0, y + 30.0, 0.5, 24.0, 400, self.dim());
            }
        }
        self.fit(&song.title, x + 74.0, y + 20.0, 0.0, 15.0, 600, self.fg, r.w - 110.0);
        self.fit(&song.artist, x + 74.0, y + 41.0, 0.0, 12.5, 400, self.dim(), r.w - 110.0);
        if song.length > 0.0 {
            let w = r.w - 36.0;
            self.zone(x, y + 64.0, w, 18.0, Do::Seek);
            self.fill(x, y + 71.0, w, 4.0, 2.0, self.fg, 0.2);
            self.fill(x, y + 71.0, (w * song.position() / song.length).max(4.0), 4.0, 2.0, self.fg, 0.9);
        }
        self.controls(r.x + r.w / 2.0, r.y + 124.0, song.playing, true);
    }

    fn quick(&mut self, r: Rect, s: &State) {
        let w = (r.w - 24.0) / 3.0;
        let ids = TILES.iter().enumerate().filter(|(_, t)| self.cfg.tiles.iter().any(|c| c == *t));
        for (n, (i, id)) in ids.enumerate() {
            let (x, y) = (r.x + 12.0 + (n % 3) as f32 * w, r.y + 16.0 + (n / 3) as f32 * TILE);
            let on = match *id {
                "oscuro" => shell::dark(),
                _ => s.radios.get(i).copied().flatten().unwrap_or(false),
            };
            // Lo que además de encenderse tiene una lista para elegir.
            let more = match (*id, s.radios.get(i).copied().flatten()) {
                ("wifi", Some(_)) => Some(Do::Network),
                ("bluetooth", Some(_)) => Some(Do::Open("ms-settings:bluetooth")),
                _ => None,
            };
            let (px, pw) = (x + 6.0, w - 12.0);
            let hot = self.zone(px, y, pw, 46.0, Do::Tile(i));
            self.fill(px, y, pw, 46.0, 23.0, self.fg, if hot { 0.2 } else { 0.11 });
            self.outline(px, y, pw, 46.0, 23.0);
            let mid = if more.is_some() { 23.0 } else { pw / 2.0 };
            if on {
                let wide = if more.is_some() { 46.0 } else { pw };
                self.fill(px, y, wide, 46.0, 23.0, if self.fg > 0x808080 { 0xffffff } else { accent() }, 0.92);
            }
            let ink = match on {
                true if self.fg > 0x808080 => accent(),
                true => 0xffffff,
                false => self.fg,
            };
            self.text(INFO[i].1, px + mid, y + 23.0, 0.5, 19.0, 400, ink);
            if let Some(act) = more {
                self.zone(px + 48.0, y, pw - 48.0, 46.0, act);
                self.text("\u{e76c}", px + 66.0, y + 23.0, 0.5, 11.0, 400, self.fg);
            }
            let name = if *id == "wifi" && on && !s.network.is_empty() { &s.network } else { INFO[i].0[lang::en() as usize] };
            self.fit(name, x + w / 2.0, y + 58.0, 0.5, 11.5, 400, self.fg, w - 4.0);
        }
        // A la derecha del volumen va el botón de las salidas.
        let line = Rect { w: r.w - 32.0, ..r };
        let mut y = r.y + 16.0 + self.cfg.tiles.len().div_ceil(3) as f32 * TILE;
        if let Some(v) = s.light {
            self.level("\u{e706}", line, y, Some(v), Do::Nothing, Do::Light);
            y += LINE;
        }
        self.volume(line, y, s);
        self.round("\u{e76c}", r.x + r.w - 44.0, y + LINE / 2.0, Do::Sound);
        let cy = r.y + r.h - 25.0;
        if let Some((level, plugged)) = shell::battery() {
            let t = if plugged { say!("Batería: {level} %, cargando", "Battery: {level}%, charging") } else { say!("Batería: {level} %", "Battery: {level}%") };
            self.text(&t, r.x + 20.0, cy, 0.0, 12.0, 400, self.dim());
        }
        self.round("\u{e771}", r.x + r.w - 82.0, cy, Do::Tab(PANEL));
        self.round("\u{e713}", r.x + r.w - 44.0, cy, Do::Open("ms-settings:"));
    }

    fn volume(&mut self, r: Rect, y: f32, s: &State) {
        let quiet = s.volume.is_none_or(|v| v.1 || v.0 == 0.0);
        if s.volume.is_some() || s.outputs.is_some() {
            self.level(if quiet { "\u{e74f}" } else { "\u{e767}" }, r, y, s.volume.map(|v| if v.1 { 0.0 } else { v.0 }), Do::Mute, Do::Volume);
        }
    }

    fn sound(&mut self, r: Rect, s: &State, first: usize) {
        self.text(tr("Sonido", "Sound"), r.x + 20.0, r.y + 27.0, 0.0, 15.0, 600, self.fg);
        if let Some((v, mute)) = s.volume {
            let t = if mute { tr("En silencio", "Muted").into() } else { let v = (v * 100.0).round(); say!("{v} %", "{v}%") };
            self.text(&t, r.x + r.w - 20.0, r.y + 27.0, 1.0, 13.0, 400, self.dim());
        }
        self.volume(r, r.y + 44.0, s);
        self.text(tr("Salida", "Output"), r.x + 20.0, r.y + 102.0, 0.0, 12.5, 600, self.dim());
        self.round("\u{e713}", r.x + r.w - 44.0, r.y + 102.0, Do::Open("ms-settings:sound"));
        let list = s.outputs.as_deref().unwrap_or_default();
        let top = r.y + 122.0;
        if s.outputs.is_some() && list.is_empty() {
            self.text(tr("Conecta unos audífonos o altavoces.", "Connect headphones or speakers."), r.x + 20.0, top + OUTPUT / 2.0, 0.0, 12.5, 400, self.fg);
        }
        let first = first.min(list.len().saturating_sub(OUTPUTS));
        for (i, o) in list.iter().enumerate().skip(first).take(OUTPUTS) {
            let (x, y, w) = (r.x + 10.0, top + (i - first) as f32 * OUTPUT, r.w - 20.0);
            if self.zone(x, y, w, OUTPUT, Do::Output(i)) {
                self.fill(x, y, w, OUTPUT, 12.0, self.fg, 0.12);
            }
            let (rgb, a, ink) = if o.on { (accent(), 1.0, 0xffffff) } else { (self.fg, 0.14, self.fg) };
            self.fill(x + 8.0, y + 6.0, 30.0, 30.0, 15.0, rgb, a);
            self.text(o.glyph, x + 23.0, y + OUTPUT / 2.0, 0.5, 14.0, 400, ink);
            self.fit(&o.name, x + 50.0, y + OUTPUT / 2.0, 0.0, 13.0, if o.on { 600 } else { 400 }, self.fg, w - 64.0);
        }
        self.bar(Rect { x: r.x, y: top, w: r.w, h: OUTPUTS as f32 * OUTPUT }, first as f32, OUTPUTS as f32, list.len() as f32);
    }

    fn wifi(&mut self, r: Rect, l: &Look) {
        let (s, w) = (l.state, &l.state.wifi);
        self.text("Wi-Fi", r.x + 20.0, r.y + 29.0, 0.0, 15.0, 600, self.fg);
        if let Some(on) = s.radios[0] {
            self.zone(r.x + r.w - 66.0, r.y + 11.0, 54.0, 36.0, Do::Tile(0));
            self.toggle(r.x + r.w - 60.0, r.y + 29.0, on);
        }
        let mut y = r.y + 54.0;
        let left = r.x + 20.0;
        for n in w.nets.iter().filter(|n| n.on).take(1) {
            let what = if n.lock == Lock::Open { tr("Conectada, sin contraseña", "Connected, no password") } else { tr("Conectada, segura", "Connected, secured") };
            self.net(r, y, &n.name, what, n.bars, None, true);
            y += NET;
            let half = (r.w - 48.0) / 2.0;
            for (x, t, act) in [(left, tr("Propiedades", "Properties"), Do::Open("ms-settings:network")), (left + half + 8.0, tr("Desconectar", "Disconnect"), Do::Leave)] {
                self.pill(Rect { x, y: y + 2.0, w: half, h: 30.0 }, act);
                self.text(t, x + half / 2.0, y + 17.0, 0.5, 12.5, 400, self.fg);
            }
            y += LINKED;
        }
        let others = w.nets.iter().filter(|n| !n.on);
        let count = others.clone().count();
        if w.nets.is_empty() {
            let (a, b) = match () {
                _ if s.radios[0] == Some(false) => (tr("El Wi-Fi está apagado", "Wi-Fi is off"), ""),
                _ if w.blocked => (tr("Windows pide el permiso de ubicación", "Windows needs location access"), tr("para mostrar las redes cercanas.", "to show nearby networks.")),
                _ if !w.ready => ("…", ""),
                _ if s.radios[0].is_none() && !s.network.is_empty() => (tr("Este PC no tiene Wi-Fi", "This PC has no Wi-Fi"), tr("Está conectado por cable.", "It is connected by cable.")),
                _ if s.radios[0].is_none() => (tr("Este PC no tiene Wi-Fi", "This PC has no Wi-Fi"), ""),
                _ => (tr("Buscando redes…", "Looking for networks…"), ""),
            };
            self.text(a, r.x + r.w / 2.0, y + 20.0, 0.5, 13.0, 400, self.fg);
            self.text(b, r.x + r.w / 2.0, y + 38.0, 0.5, 12.0, 400, self.dim());
            if w.blocked {
                self.pill(Rect { x: r.x + r.w / 2.0 - 60.0, y: y + 52.0, w: 120.0, h: 28.0 }, Do::Open("ms-settings:privacy-location"));
                self.text(tr("Dar permiso", "Allow"), r.x + r.w / 2.0, y + 66.0, 0.5, 12.0, 400, self.fg);
            }
        }
        let top = y;
        let (first, _) = nets_from(w, l.pick.as_ref().map(|p| p.0), l.first, l.seen);
        for n in others.skip(first).take(l.seen) {
            let failed = w.failed.as_ref().filter(|f| f.0 == n.name).map(|f| f.1);
            let what = match failed {
                _ if w.trying.as_ref() == Some(&n.name) => tr("Conectando…", "Connecting…"),
                Some(Fail::Key) => tr("No se pudo: revisa la contraseña", "Couldn't connect: check the password"),
                Some(Fail::Other) => tr("No se pudo conectar", "Couldn't connect"),
                None if !n.profile.is_empty() => tr("Guardada", "Saved"),
                None => "",
            };
            self.net(r, y, &n.name, what, n.bars, Some(n.lock != Lock::Open), false);
            y += NET;
            let Some((_, typed, show)) = l.pick.as_ref().filter(|p| p.0 == n.name) else { continue };
            let wide = r.w - 40.0;
            let mut ready = true;
            if let Some(t) = typed {
                self.fill(left, y + 4.0, wide, 34.0, 17.0, self.fg, 0.12);
                self.ring(left, y + 4.0, wide, 34.0, 17.0, accent(), 0.9, 1.5);
                self.typed(left + 16.0, y + 21.0, wide - 60.0, 14.0, t, tr("Contraseña", "Password"));
                self.zone(left + wide - 38.0, y + 4.0, 34.0, 34.0, Do::Eye);
                self.text(if *show { "\u{ed1a}" } else { "\u{e7b3}" }, left + wide - 21.0, y + 21.0, 0.5, 14.0, 400, self.fg);
                // Con puntos, `text` ya no es la contraseña: basta con lo que mide.
                ready = t.text.chars().count() >= 8;
            } else {
                let t = if n.lock == Lock::Open { tr("Sin contraseña: otros podrían ver lo que envías.", "No password: others could see what you send.") } else { "" };
                self.fit(t, left, y + 21.0, 0.0, 12.0, 400, self.dim(), wide);
            }
            let (x, half) = (left + wide / 2.0 + 4.0, wide / 2.0 - 4.0);
            self.pill(Rect { x: left, y: y + 48.0, w: half, h: 32.0 }, Do::Net(n.name.clone()));
            self.text(tr("Cancelar", "Cancel"), left + half / 2.0, y + 64.0, 0.5, 13.0, 400, self.fg);
            self.zone(x, y + 48.0, half, 32.0, Do::Join);
            self.fill(x, y + 48.0, half, 32.0, 16.0, accent(), if ready { 1.0 } else { 0.4 });
            self.text(tr("Conectar", "Connect"), x + half / 2.0, y + 64.0, 0.5, 13.0, 600, 0xffffff);
            y += PICK;
        }
        self.bar(Rect { x: r.x, y: top, w: r.w, h: y - top }, first as f32, l.seen as f32, count as f32);
        let (y, half) = (r.y + r.h - 46.0, (r.w - 86.0) / 2.0);
        for (i, x) in [(4, left), (8, left + half + 8.0)] {
            self.pill(Rect { x, y, w: half, h: 32.0 }, Do::Tile(i));
            let name = INFO[i].0[lang::en() as usize];
            let wide = self.mask(name, 12.0, 400).w as f32 / self.s;
            self.text(INFO[i].1, x + (half - wide) / 2.0 - 3.0, y + 16.0, 0.5, 14.0, 400, self.fg);
            self.text(name, x + half / 2.0 + 9.0, y + 16.0, 0.5, 12.0, 400, self.fg);
        }
        self.round("\u{e713}", r.x + r.w - 46.0, y + 16.0, Do::Open("ms-settings:network"));
    }

    /// Una red de la lista. `lock`: si pide contraseña; la conectada no se elige.
    fn net(&mut self, r: Rect, y: f32, name: &str, what: &str, bars: u8, lock: Option<bool>, on: bool) {
        let (x, w, cy) = (r.x + 10.0, r.w - 20.0, y + NET / 2.0);
        if !on && self.zone(x, y, w, NET, Do::Net(name.into())) {
            self.fill(x, y, w, NET, 12.0, self.fg, 0.12);
        }
        let (rgb, a, ink) = if on { (accent(), 1.0, 0xffffff) } else { (self.fg, 0.14, self.fg) };
        self.fill(x + 8.0, y + 7.0, 30.0, 30.0, 15.0, rgb, a);
        let glyph = match bars { 0 | 1 => "\u{e872}", 2 => "\u{e873}", 3 => "\u{e874}", _ => "\u{e701}" };
        self.text(glyph, x + 23.0, cy, 0.5, 15.0, 400, ink);
        let up = if what.is_empty() { 0.0 } else { 8.0 };
        self.fit(name, x + 50.0, cy - up, 0.0, 13.0, if on { 600 } else { 400 }, self.fg, w - 86.0);
        self.fit(what, x + 50.0, cy + 9.0, 0.0, 11.5, 400, self.dim(), w - 86.0);
        if lock == Some(true) {
            self.text("\u{e72e}", x + w - 18.0, cy, 0.5, 12.0, 400, self.dim());
        }
    }

    /// Botón redondo solo con un símbolo.
    pub fn round(&mut self, glyph: &str, x: f32, cy: f32, act: Do) {
        if self.zone(x, cy - 16.0, 32.0, 32.0, act) {
            self.fill(x, cy - 16.0, 32.0, 32.0, 16.0, self.fg, 0.15);
        }
        self.text(glyph, x + 16.0, cy, 0.5, 14.5, 400, self.fg);
    }

    fn level(&mut self, glyph: &str, r: Rect, y: f32, v: Option<f32>, press: Do, slide: Do) {
        let cy = y + LINE / 2.0;
        self.round(glyph, r.x + 12.0, cy, press);
        let Some(v) = v else {
            return self.text(tr("No hay salida de audio", "No audio output"), r.x + 54.0, cy, 0.0, 12.5, 400, self.dim());
        };
        let (x, w) = (r.x + 54.0, r.w - 74.0);
        self.zone(x, cy - 15.0, w, 30.0, slide);
        let at = v.clamp(0.0, 1.0) * (w - 18.0);
        self.fill(x, cy - 4.0, w, 8.0, 4.0, self.fg, 0.2);
        self.fill(x, cy - 4.0, at + 9.0, 8.0, 4.0, accent(), 1.0);
        self.fill(x + at - 0.5, cy - 9.5, 19.0, 19.0, 9.5, 0x000000, 0.25);
        self.fill(x + at, cy - 9.0, 18.0, 18.0, 9.0, 0xffffff, 1.0);
    }

    fn notes(&mut self, r: Rect, s: &State, first: usize) {
        self.text(tr("Notificaciones", "Notifications"), r.x + 20.0, r.y + 27.0, 0.0, 15.0, 600, self.fg);
        let mid = (r.x + r.w / 2.0, r.y + 20.0 + r.h / 2.0);
        if s.allowed == Some(false) {
            self.text(tr("Windows aún no deja leerlas aquí.", "Windows does not let them be read here yet."), mid.0, mid.1 - 26.0, 0.5, 12.5, 400, self.fg);
            self.text(tr("Activa “Acceso a las notificaciones”.", "Turn on “Notification access”."), mid.0, mid.1 - 8.0, 0.5, 12.0, 400, self.dim());
            self.pill(Rect { x: mid.0 - 62.0, y: mid.1 + 10.0, w: 124.0, h: 28.0 }, Do::Open("ms-settings:privacy-notifications"));
            self.text(tr("Dar permiso", "Allow"), mid.0, mid.1 + 24.0, 0.5, 12.0, 400, self.fg);
            return;
        }
        if s.notes.is_empty() {
            return self.text(if s.allowed.is_none() { "…" } else { tr("No hay notificaciones nuevas", "No new notifications") }, mid.0, mid.1, 0.5, 13.0, 400, self.dim());
        }
        self.round("\u{e74d}", r.x + r.w - 44.0, r.y + 27.0, Do::Clear);
        let seen = ((r.h - 54.0) / NOTE) as usize;
        let first = first.min(s.notes.len().saturating_sub(seen));
        for (i, n) in s.notes.iter().enumerate().skip(first).take(seen) {
            let (x, y, w) = (r.x + 10.0, r.y + 48.0 + (i - first) as f32 * NOTE, r.w - 20.0);
            let hot = self.zone(x, y, w, NOTE - 4.0, Do::Note(i));
            self.fill(x, y, w, NOTE - 4.0, 14.0, self.fg, if hot { 0.17 } else { 0.09 });
            self.outline(x, y, w, NOTE - 4.0, 14.0);
            let place = self.px(x + 10.0, y + 18.0, 30.0, 30.0);
            match &n.icon {
                Some(i) => self.c.image(i, place, 1.0),
                None => self.text("\u{e7e7}", x + 25.0, y + 33.0, 0.5, 18.0, 400, self.dim()),
            }
            let left = x + 50.0;
            self.fit(&n.app, left, y + 14.0, 0.0, 11.0, 400, self.dim(), w - 150.0);
            if hot {
                self.zone(x + w - 30.0, y + 2.0, 26.0, 26.0, Do::Dismiss(n.id));
                self.text("\u{e711}", x + w - 17.0, y + 14.0, 0.5, 10.0, 400, self.fg);
            } else {
                self.text(&ago((shell::now() - n.when) / 10_000_000, lang::en()), x + w - 10.0, y + 14.0, 1.0, 11.0, 400, self.dim());
            }
            self.fit(&n.title, left, y + 32.0, 0.0, 13.0, 600, self.fg, w - 62.0);
            self.fit(&n.body, left, y + 50.0, 0.0, 12.0, 400, self.fg, w - 62.0);
        }
        self.bar(Rect { x: r.x, y: r.y + 48.0, w: r.w, h: seen as f32 * NOTE }, first as f32, seen as f32, s.notes.len() as f32);
    }

    pub fn calendar(&mut self, r: Rect, month: i64, busy: &[i64]) {
        let today = shell::today();
        let (y, m, _) = date(days(today.0, today.1 + month, 1));
        self.zone(r.x, r.y, r.w, r.h, Do::Month(0));
        self.text(&shell::day(today, w!("dddd, d MMMM")), r.x + 20.0, r.y + 26.0, 0.0, 15.0, 600, self.fg);
        self.text(&shell::day((y, m, 1), w!("MMMM yyyy")), r.x + 20.0, r.y + 50.0, 0.0, 12.5, 400, self.dim());
        self.round("\u{e70e}", r.x + r.w - 80.0, r.y + 32.0, Do::Month(-1));
        self.round("\u{e70d}", r.x + r.w - 44.0, r.y + 32.0, Do::Month(1));
        let start = sheet(y, m, shell::week_start());
        let (w, now) = ((r.w - 24.0) / 7.0, days(today.0, today.1, today.2));
        for i in 0..49 {
            let (x, cy) = (r.x + 12.0 + (i % 7) as f32 * w + w / 2.0, r.y + 80.0 + (i / 7) as f32 * 35.0);
            if i < 7 {
                let name: String = shell::day(date(start + i), w!("ddd")).chars().take(2).collect();
                self.text(&name, x, cy, 0.5, 11.5, 600, self.dim());
                continue;
            }
            let n = start + i - 7;
            let d = date(n);
            if n == now {
                self.fill(x - 15.0, cy - 15.0, 30.0, 30.0, 15.0, accent(), 1.0);
            }
            let other = d.1 != m;
            if self.zone(x - w / 2.0, cy - 17.0, w, 34.0, Do::Day(n)) && n != now {
                self.fill(x - 15.0, cy - 15.0, 30.0, 30.0, 15.0, self.fg, 0.14);
            }
            self.a = if other && n != now { 0.4 } else { 1.0 };
            if busy.contains(&n) {
                self.fill(x - 2.0, cy + 8.0, 4.0, 4.0, 2.0, if n == now { 0xffffff } else { accent() }, 1.0);
            }
            self.text(&d.2.to_string(), x, cy, 0.5, 13.0, if n == now { 600 } else { 400 }, if n == now { 0xffffff } else { self.fg });
            self.a = 1.0;
        }
    }
}
