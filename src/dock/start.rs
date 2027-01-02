//! Menú Inicio propio: apps fijadas o todas, archivos recientes, el usuario y
//! los botones de siempre. El campo de búsqueda y sus resultados son los de `spot`.

use super::{liquid::AIR, settings::*, spot::{LINE, List, Typed}, *};
use crate::{find, lang, query::ago};
use std::sync::{Arc, Mutex, mpsc::{Receiver, Sender, TryRecvError, channel}};

const PAD: f32 = 20.0;
const GAP: f32 = 12.0;
const SEARCH: f32 = 42.0;
const HEAD: f32 = 34.0;
const FOOT: f32 = 54.0;
const RECENT: f32 = 48.0;

/// Dónde va cada cosa, sin la escala de pantalla ni el aire de alrededor.
#[derive(Clone, Default, Debug)]
pub struct Plan {
    pub w: f32,
    pub h: f32,
    pub cards: Vec<Rect>,
    search: Rect,
    /// Donde salen los resultados al escribir.
    body: Rect,
    /// Título de las apps; nada si solo hay una vista.
    head: Option<Rect>,
    grid: Rect,
    cols: usize,
    rows: usize,
    cell: (f32, f32),
    recent: Option<(Rect, usize)>,
    /// Usuario a la izquierda y botones a la derecha.
    foot: Rect,
    who: bool,
    /// Cada app en su ficha de cristal, primero las fijadas y luego el resto.
    tiles: bool,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

/// Columnas y filas que se ven de verdad: las fichas son más grandes, y en Apps caben más.
pub fn size(design: &str, cols: usize, rows: usize) -> (usize, usize) {
    match design {
        "mosaico" => (cols.saturating_sub(3).max(2), rows + 1),
        "apps" => (cols + 2, rows + 2),
        _ => (cols, rows),
    }
}

/// Todas las apps con las fijadas delante, sin repetirlas aunque su acceso directo sea otro.
fn pins_first(pins: &[(String, String)], mut apps: Vec<(String, String)>) -> Vec<(String, String)> {
    apps.retain(|a| !pins.iter().any(|p| p.1.eq_ignore_ascii_case(&a.1) || p.0.to_lowercase() == a.0.to_lowercase()));
    apps.sort_by_cached_key(|a| a.0.to_lowercase());
    pins.iter().cloned().chain(apps).collect()
}

/// Reparte el menú en `room` (ancho y alto). Si no cabe, primero quita filas,
/// luego columnas y al final los recientes.
fn plan(c: &Config, room: (f32, f32)) -> Plan {
    let cell = if c.menu_design == "mosaico" { (c.menu_icon + 90.0, c.menu_icon + 60.0) } else { ((c.menu_icon + 44.0).max(84.0), c.menu_icon + 42.0) };
    let (mut cols, mut rows, mut recent) = (c.menu_cols as usize, c.menu_rows as usize, c.menu_recent);
    loop {
        let p = lay(c, cell, cols, rows, recent);
        if p.h > room.1 && rows > 1 {
            rows -= 1;
        } else if p.w > room.0 && cols > 3 {
            cols -= 1;
        } else if (p.h > room.1 || p.w > room.0) && recent {
            recent = false;
        } else {
            return p;
        }
    }
}

fn lay(c: &Config, cell: (f32, f32), cols: usize, rows: usize, recent: bool) -> Plan {
    let mut p = Plan { cell, cols, rows, who: true, ..Default::default() };
    let (cols, rows) = size(&c.menu_design, cols, rows);
    (p.cols, p.rows) = (cols, rows);
    let inner = cols as f32 * cell.0;
    let tall = rows as f32 * cell.1 + 12.0;
    p.w = inner + 2.0 * PAD;
    match c.menu_design.as_str() {
        "tarjetas" => {
            p.search = rect(0.0, 0.0, p.w, SEARCH + 4.0);
            let y = p.search.h + GAP;
            let apps = rect(0.0, y, p.w, HEAD + tall + 14.0);
            p.head = Some(rect(PAD, y + 8.0, inner, HEAD));
            p.grid = rect(PAD, y + 8.0 + HEAD, inner, tall);
            p.body = rect(0.0, y + 8.0, p.w, apps.h - 16.0);
            p.foot = rect(0.0, y + apps.h + GAP, p.w, FOOT);
            p.h = p.foot.y + FOOT;
            p.cards = vec![p.search, apps, p.foot];
            if recent {
                let side = rect(p.w + GAP, 0.0, 270.0, p.h);
                p.recent = Some((rect(side.x + 8.0, 8.0, side.w - 16.0, side.h - 16.0), 1));
                p.cards.push(side);
                p.w = side.x + side.w;
            }
        }
        "apps" => {
            p.who = false;
            p.search = rect(PAD, PAD, p.w - 2.0 * PAD - 176.0, SEARCH);
            p.foot = rect(p.w - PAD - 170.0, PAD - 6.0, 170.0 + PAD - 8.0, FOOT);
            p.grid = rect(PAD, PAD + SEARCH + 14.0, inner, tall);
            p.body = rect(8.0, p.grid.y, p.w - 16.0, p.grid.h);
            p.h = p.grid.y + p.grid.h + 14.0;
            p.cards = vec![rect(0.0, 0.0, p.w, p.h)];
        }
        "mosaico" => {
            (p.who, p.tiles) = (false, true);
            // Sin que asome la fila siguiente.
            let tall = tall - 4.0;
            p.search = rect(PAD, PAD, inner, SEARCH);
            p.grid = rect(PAD, PAD + SEARCH + 4.0, inner, tall);
            p.body = rect(PAD - 12.0, p.grid.y, inner + 24.0, tall);
            p.foot = rect(PAD, p.grid.y + tall + 4.0, inner, 42.0);
            p.h = p.foot.y + p.foot.h + PAD;
            p.cards = vec![rect(0.0, 0.0, p.w, p.h)];
        }
        _ => {
            p.search = rect(PAD, PAD, inner, SEARCH);
            let mut y = PAD + SEARCH + 10.0;
            p.head = Some(rect(PAD, y, inner, HEAD));
            p.grid = rect(PAD, y + HEAD, inner, tall);
            let top = y;
            y += HEAD + tall + 8.0;
            if recent {
                let h = HEAD + 2.0 * RECENT + 4.0;
                p.recent = Some((rect(PAD, y, inner, h), 2));
                y += h;
            }
            p.body = rect(PAD - 12.0, top, inner + 24.0, y - top);
            p.foot = rect(PAD - 8.0, y + 4.0, inner + 16.0, FOOT);
            p.h = y + FOOT + 12.0;
            p.cards = vec![rect(0.0, 0.0, p.w, p.h)];
        }
    }
    p
}

/// Lo que se va leyendo en otro hilo.
#[derive(Default)]
struct Data {
    /// Todas las apps, por orden alfabético: nombre y ruta.
    apps: Vec<(String, String)>,
    icons: HashMap<String, Arc<Img>>,
    recent: Vec<(String, String, i64)>,
    user: (String, Option<Img>),
}

pub struct Home {
    pub plan: Plan,
    data: Arc<Mutex<Data>>,
    /// Al soltarlo, el hilo termina. Un mensaje pide los iconos de todas las apps.
    tx: Sender<()>,
    /// Apps fijadas en el menú: nombre y ruta.
    pins: Vec<(String, String)>,
    all: bool,
    pub sel: Option<usize>,
    /// Fila de arriba, y por dónde va el deslizamiento hacia ella.
    top: usize,
    glide: f32,
    total: usize,
}

impl Home {
    pub fn step(&mut self, dt: f32) -> bool {
        let far = self.top as f32 - self.glide;
        self.glide = if far.abs() < 0.003 { self.top as f32 } else { self.glide + far * (1.0 - (-dt * 18.0).exp()) };
        far != 0.0
    }

    pub fn scroll(&mut self, rows: isize) {
        // Las apps se siguen leyendo después de abrir.
        self.count();
        let last = self.total.div_ceil(self.plan.cols).saturating_sub(self.plan.rows);
        self.top = self.top.saturating_add_signed(rows).min(last);
    }

    fn show_all(&mut self, all: bool) {
        (self.all, self.top, self.glide, self.sel) = (all, 0, 0.0, None);
        if all {
            let _ = self.tx.send(());
        }
        self.count();
    }

    fn data(&self) -> std::sync::MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn count(&mut self) {
        let n = if self.all { self.data().apps.len() } else { self.pins.len() };
        self.total = n;
    }

    fn app(&self, i: usize) -> Option<String> {
        if self.all { self.data().apps.get(i).map(|a| a.1.clone()) } else { self.pins.get(i).map(|a| a.1.clone()) }
    }
}

fn load(rx: &Receiver<()>, data: &Mutex<Data>, pins: Vec<(String, String)>, first: bool, n: i32, (skin, plate): (Skin, bool), recent: bool, tell: impl Fn()) {
    let put = |f: &mut dyn FnMut(&mut Data)| {
        if let Ok(mut d) = data.lock() {
            f(&mut d);
        }
        tell();
    };
    let icon = |path: &str, app: bool| {
        let img = shell::icon(path, n, false).map(|i| if app && (skin, plate) != (Skin::Plain, false) { i.dressed(skin, plate) } else { i });
        if let Some(i) = img.map(Arc::new) {
            put(&mut |d| _ = d.icons.insert(path.into(), i.clone()));
        }
    };
    pins.iter().for_each(|p| icon(&p.1, true));
    let mut user = Some(shell::user(n.max(48)));
    put(&mut |d| d.user = user.take().unwrap_or_default());
    if recent {
        let list = shell::recent(12);
        put(&mut |d| d.recent = list.clone());
        list.iter().for_each(|r| icon(&r.1, false));
    }
    let mut apps = find::installed();
    // Los enlaces a páginas y manuales que dejan los instaladores no son apps.
    apps.retain(|(_, p)| !p.contains("://") && ![".url", ".txt", ".html", ".htm", ".chm", ".pdf"].iter().any(|e| p.to_lowercase().ends_with(e)));
    let apps = pins_first(if first { &pins } else { &[] }, apps);
    put(&mut |d| d.apps = apps.clone());
    if rx.recv().is_err() {
        return;
    }
    for (_, path) in &apps[if first { pins.len() } else { 0 }..] {
        if rx.try_recv() == Err(TryRecvError::Disconnected) {
            return;
        }
        icon(path, true);
    }
}

impl App {
    /// Abre el menú Inicio, o lo cierra. `top`: se pidió desde la barra superior.
    pub fn toggle_start(&mut self, top: bool) {
        if self.spot.as_ref().is_some_and(|s| s.home.is_some()) {
            return self.close_search(true);
        }
        if !self.cfg.menu {
            return shell::keys(&[VK_LWIN]);
        }
        let scr = if top { Self::screen() } else { self.home() };
        let d = self.dpi;
        let bar = if self.cfg.top == "completa" && !self.visiting() { top::BAR } else { 0.0 };
        let dock = (self.thick() + self.margin()) / d;
        let below = if self.cfg.edge == Edge::Bottom { dock } else { 0.0 };
        let (sw, sh) = ((scr.right - scr.left) as f32 / d, (scr.bottom - scr.top) as f32 / d);
        let side = if self.cfg.edge == Edge::Bottom { 0.0 } else { dock };
        let p = plan(&self.cfg, (sw - side - 2.0 * GAP, sh - bar - below - 2.0 * GAP));
        // Junto a donde se pidió, o donde diga la configuración.
        let place = if top && self.cfg.menu_place == "dock" { "esquina" } else { &self.cfg.menu_place };
        let mid = ((sw - p.w) / 2.0, bar + (sh - bar - below - p.h) / 2.0);
        let (x, y) = match (place, self.cfg.edge) {
            ("esquina", e) => (if e == Edge::Left { dock + GAP } else { GAP }, bar + GAP),
            ("centro", _) => mid,
            (_, Edge::Bottom) => (mid.0, sh - below - GAP - p.h),
            (_, Edge::Left) => (dock + GAP, mid.1),
            (_, Edge::Right) => (sw - dock - GAP - p.w, mid.1),
        };
        let at = POINT { x: scr.left + ((x - AIR) * d) as i32, y: scr.top + ((y - AIR) * d) as i32 };
        let size = SIZE { cx: ((p.w + 2.0 * AIR) * d) as i32, cy: ((p.h + 2.0 * AIR) * d) as i32 };
        let max = ((p.body.h / LINE) as usize).clamp(1, find::MAX);

        let pins: Vec<_> = self.menu_pins().into_iter().map(|p| (self.name_at(&p), p)).collect();
        let (tx, rx) = channel();
        // Las fijadas salen ya; el resto, en cuanto se lea.
        let data = Arc::new(Mutex::new(Data { apps: if p.tiles { pins.clone() } else { vec![] }, ..Default::default() }));
        let (out, paths, hwnd) = (data.clone(), pins.clone(), self.hwnd.0 as isize);
        let dress = self.dressed;
        let first = p.tiles;
        let (n, recent) = ((self.cfg.menu_icon * d).ceil() as i32, p.recent.is_some());
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            load(&rx, &out, paths, first, n, dress, recent, || {
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_FOUND, WPARAM(1), LPARAM(0)) };
            });
        });
        let mut home = Home { data, tx, total: pins.len(), pins, all: false, sel: None, top: 0, glide: 0.0, plan: p };
        if home.plan.head.is_none() {
            home.show_all(true);
        }
        self.open_spot(at, size, max, Some(home));
    }

    /// Mientras no se fije nada en el menú, son las del dock.
    fn menu_pins(&self) -> Vec<String> {
        if self.cfg.menu_apps.is_empty() { self.cfg.pins.iter().map(|p| p.path.clone()).collect() } else { self.cfg.menu_apps.clone() }
    }

    pub fn pin_menu(&mut self, path: &str, on: bool) {
        let mut pins = self.menu_pins();
        pins.retain(|p| !p.eq_ignore_ascii_case(path));
        if on {
            pins.push(path.into());
        }
        self.cfg.menu_apps = pins;
        self.save_config();
        let pins: Vec<_> = self.menu_pins().into_iter().map(|p| (self.name_at(&p), p)).collect();
        if let Some(h) = self.spot.as_mut().and_then(|s| s.home.as_mut()) {
            if h.plan.tiles {
                let mut d = h.data();
                d.apps = pins_first(&pins, std::mem::take(&mut d.apps));
            }
            h.pins = pins;
            h.count();
        }
    }

    pub fn home_key(&mut self, key: VIRTUAL_KEY) {
        let Some(h) = self.spot.as_mut().and_then(|s| s.home.as_mut()) else { return };
        h.count();
        let (n, cols) = (h.total, h.plan.cols as isize);
        let step = match key {
            VK_LEFT => -1,
            VK_RIGHT | VK_TAB => 1,
            VK_UP => -cols,
            VK_DOWN => cols,
            VK_RETURN => {
                if let Some(path) = h.sel.and_then(|i| h.app(i)) {
                    self.close_search(false);
                    self.act(Act::Launch(path));
                }
                return;
            }
            _ => return,
        };
        if n == 0 {
            return;
        }
        let i = h.sel.map_or(0, |i| (i as isize + step).clamp(0, n as isize - 1) as usize);
        h.sel = Some(i);
        let row = i / h.plan.cols;
        h.top = h.top.clamp((row + 1).saturating_sub(h.plan.rows), row);
    }

    pub fn home_click(&mut self, act: Do, right: bool) {
        let Some(s) = &mut self.spot else { return };
        let Some(h) = &mut s.home else { return };
        let owner = s.pane.hwnd;
        match act {
            Do::Home(i) => {
                let Some(path) = h.app(i) else { return };
                if right {
                    return self.app_menu(owner, path);
                }
                self.close_search(false);
                self.act(Act::Launch(path));
            }
            Do::Recent(i) => {
                let Some(path) = h.data().recent.get(i).map(|r| r.1.clone()) else { return };
                if right {
                    if shell::file_menu(owner, self.hwnd, &path) {
                        self.close_search(false);
                    }
                    return;
                }
                self.close_search(false);
                self.act(Act::Launch(path));
            }
            _ if right => {}
            Do::All(all) => h.show_all(all),
            Do::Open(what) => {
                self.close_search(false);
                self.open_place(what);
            }
            Do::Tab(tab) => {
                self.close_search(false);
                self.open_settings(Some(tab));
            }
            Do::Network => {
                self.close_search(false);
                self.open_panel(Some(Part::Wifi));
            }
            Do::Phone(what) => {
                self.close_search(false);
                self.open_settings(Some(PHONES));
                self.run_phone(what);
            }
            Do::Power => {
                let mut m = Menu { acts: vec![] };
                let root = m.new();
                for (i, t) in [tr("Bloquear", "Lock"), tr("Suspender", "Sleep"), tr("Reiniciar", "Restart"), tr("Apagar", "Shut Down"), tr("Cerrar sesión", "Sign Out")].into_iter().enumerate() {
                    m.add(root, t, false, Act::Power(i));
                }
                self.choose(m, root, owner, None);
            }
            _ => {}
        }
    }

    fn app_menu(&mut self, owner: HWND, path: String) {
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        let pinned = self.menu_pins().iter().any(|p| p.eq_ignore_ascii_case(&path));
        m.add(root, tr("Abrir", "Open"), false, Act::Launch(path.clone()));
        m.add(root, if pinned { tr("Quitar del menú", "Remove from Menu") } else { tr("Fijar en el menú", "Pin to Menu") }, false, Act::PinMenu(path.clone(), !pinned));
        match pin_of(&self.cfg.pins, &path) {
            Some(p) => m.add(root, tr("Quitar del dock", "Remove from Dock"), false, Act::Unpin(p)),
            None => m.add(root, tr("Fijar al dock", "Pin to Dock"), false, Act::Pin(path.clone())),
        }
        m.sep(root);
        m.add(root, tr("Más opciones…", "More Options…"), false, Act::More(owner, path));
        self.choose(m, root, owner, None);
    }

    /// Carpeta o página de Configuración.
    pub fn open_place(&self, what: &str) {
        if what.starts_with("ms-") || !(self.cfg.finder && finder::spawn(&[what])) {
            shell::open(what, "");
        }
    }
}

impl Ui<'_> {
    pub fn home(&mut self, app: &App, h: &Home, t: &Typed, l: &List, base: &[u32]) {
        let at = |r: Rect| Rect { x: r.x + AIR, y: r.y + AIR, ..r };
        let p = &h.plan;
        let data = h.data();
        let searching = !t.text.trim().is_empty();
        if searching {
            self.hits(at(p.body), l);
        } else {
            self.grid(app, h, &data, at(p.grid), base);
            if let Some(r) = p.head.map(at) {
                let cy = r.y + r.h / 2.0;
                self.text(if h.all { tr("Todas las apps", "All Apps") } else { tr("Fijadas", "Pinned") }, r.x + 6.0, cy, 0.0, 14.0, 600, self.fg);
                let name = if h.all { tr("‹  Volver", "‹  Back") } else { tr("Todas las apps  ›", "All Apps  ›") };
                let w = self.mask(name, 12.5, 400).w as f32 / self.s + 24.0;
                self.pill(rect(r.x + r.w - w, cy - 13.0, w, 26.0), Do::All(!h.all));
                self.text(name, r.x + r.w - w / 2.0, cy, 0.5, 12.5, 400, self.fg);
            }
        }
        if let Some((r, cols)) = p.recent.filter(|_| !searching || p.cards.len() > 1) {
            self.recent(at(r), cols, &data);
        }
        // El campo es un cristal aparte, o un hueco dentro del panel.
        let r = at(p.search);
        if p.tiles {
            self.slab(r, 0.13);
        } else if p.cards.len() == 1 {
            self.fill(r.x, r.y, r.w, r.h, r.h / 2.0, self.fg, 0.09);
            self.ring(r.x, r.y, r.w, r.h, r.h / 2.0, self.fg, 0.16, 1.0);
            self.outline(r.x, r.y, r.w, r.h, r.h / 2.0);
        }
        self.field(r, 15.5, t);

        let r = at(p.foot);
        let cy = r.y + r.h / 2.0;
        if p.tiles {
            let name = tr("Conectar un celular", "Link a phone");
            let w = self.mask(name, 13.0, 600).w as f32 / self.s + 56.0;
            // Con pocas columnas, solo el icono.
            let w = if w + 3.0 * 52.0 > r.w { 44.0 } else { w };
            let link = rect(r.x + 4.0, r.y, w, r.h);
            let hot = self.zone(link.x, link.y, link.w, link.h, Do::Phone(0));
            self.slab(link, if hot { 0.22 } else { 0.11 });
            self.text("\u{e8ea}", link.x + 22.0, cy, 0.5, 16.0, 400, self.fg);
            if w > 44.0 {
                self.text(name, link.x + 40.0, cy, 0.0, 13.0, 600, self.fg);
            }
            for (i, (glyph, act)) in [("\u{e701}", Do::Network), ("\u{e713}", Do::Open("ms-settings:")), ("\u{e7e8}", Do::Power)].into_iter().enumerate() {
                let b = rect(r.x + r.w - 4.0 - 44.0 - (2 - i) as f32 * 52.0, r.y, 44.0, r.h);
                let hot = self.zone(b.x, b.y, b.w, b.h, act);
                self.slab(b, if hot { 0.22 } else { 0.11 });
                self.text(glyph, b.x + 22.0, cy, 0.5, 16.0, 400, self.fg);
            }
            return;
        }
        if p.cards.len() == 1 && p.who {
            self.fill(r.x, r.y, r.w, r.h, 18.0, self.fg, 0.06);
            self.outline(r.x, r.y, r.w, r.h, 18.0);
        }
        if p.who {
            let x = r.x + 12.0;
            let place = self.px(x, cy - 16.0, 32.0, 32.0);
            match &data.user.1 {
                Some(i) => self.c.image(i, place, 1.0),
                None => {
                    self.fill(x, cy - 16.0, 32.0, 32.0, 16.0, accent(), 1.0);
                    let first: String = data.user.0.chars().take(1).collect();
                    self.text(&first.to_uppercase(), x + 16.0, cy, 0.5, 15.0, 600, 0xffffff);
                }
            }
            self.fit(&data.user.0, x + 42.0, cy, 0.0, 13.5, 600, self.fg, r.w - 42.0 - 190.0);
        }
        let buttons = [("\u{e896}", Do::Open("shell:Downloads")), ("\u{e713}", Do::Open("ms-settings:")), ("\u{e771}", Do::Tab(START)), ("\u{e7e8}", Do::Power)];
        for (i, (glyph, act)) in buttons.into_iter().enumerate() {
            let x = r.x + r.w - 8.0 - (4 - i) as f32 * 42.0;
            if self.zone(x, cy - 19.0, 38.0, 38.0, act) {
                self.fill(x, cy - 19.0, 38.0, 38.0, 19.0, self.fg, 0.14);
            }
            self.text(glyph, x + 19.0, cy, 0.5, 16.0, 400, self.fg);
        }
    }

    /// Una ficha de cristal: clara por dentro y con el canto iluminado.
    fn slab(&mut self, r: Rect, a: f32) {
        const ROUND: f32 = 13.0;
        let light = self.fg < 0x808080;
        let (rgb, a) = if light { (0xffffff, 0.08 + 2.5 * a) } else { (self.fg, a) };
        self.fill(r.x, r.y, r.w, r.h, ROUND, rgb, a);
        let (line, px) = (self.cfg.glass[4], self.px(r.x, r.y, r.w, r.h));
        if line > 0.0 {
            // Una banda ancha y tenue, y encima la línea: juntas parecen el grosor del cristal.
            self.c.rim(px, ROUND * self.s, 4.0 * self.s, 0.14);
            self.c.rim(px, ROUND * self.s, line.min(1.5) * self.s, 0.5);
        } else {
            self.ring(r.x, r.y, r.w, r.h, ROUND, self.fg, 0.16, 1.0);
        }
    }

    /// Botón de borde redondo; se aclara con el mouse encima.
    pub fn pill(&mut self, r: Rect, act: Do) -> bool {
        let hot = self.zone(r.x, r.y, r.w, r.h, act);
        self.fill(r.x, r.y, r.w, r.h, r.h / 2.0, self.fg, if hot { 0.2 } else { 0.1 });
        self.outline(r.x, r.y, r.w, r.h, r.h / 2.0);
        hot
    }

    fn grid(&mut self, app: &App, h: &Home, data: &Data, r: Rect, base: &[u32]) {
        let (p, icon) = (&h.plan, app.cfg.menu_icon);
        let list = if h.all { &data.apps } else { &h.pins };
        let (first, end) = (h.glide.floor() as usize, r.y + r.h);
        for (i, (name, path)) in list.iter().enumerate().skip(first * p.cols).take((p.rows + 1) * p.cols) {
            let (x, y) = (r.x + (i % p.cols) as f32 * p.cell.0, r.y + 6.0 + ((i / p.cols) as f32 - h.glide) * p.cell.1);
            let mid = y + p.cell.1 / 2.0;
            let hot = mid > r.y && mid < end && self.zone(x, y, p.cell.0, p.cell.1, Do::Home(i));
            let sel = h.sel == Some(i);
            if p.tiles {
                self.slab(rect(x + 4.0, y + 4.0, p.cell.0 - 8.0, p.cell.1 - 8.0), if sel { 0.24 } else if hot { 0.17 } else { 0.05 });
            } else if hot || sel {
                self.fill(x + 3.0, y + 1.0, p.cell.0 - 6.0, p.cell.1 - 2.0, 14.0, self.fg, if sel { 0.2 } else { 0.13 });
            }
            let low = if p.tiles { 15.0 } else { 9.0 };
            let mut b = rect(x + (p.cell.0 - icon) / 2.0, y + low, icon, icon);
            if app.cfg.menu_plates && !app.cfg.plate {
                let rgb = if self.fg > 0x808080 { 0x101014 } else { 0xffffff };
                self.fill(b.x, b.y, b.w, b.h, icon * 0.26, rgb, 0.5);
                self.ring(b.x, b.y, b.w, b.h, icon * 0.26, 0xffffff, 0.22, 1.0);
                let d = icon * 0.17;
                b = rect(b.x + d, b.y + d, icon - 2.0 * d, icon - 2.0 * d);
            }
            let place = self.px(b.x, b.y, b.w, b.h);
            // El del dock ya está cargado, y puede ser uno propio.
            let ready = app.icons.get(&path.to_lowercase()).and_then(|i| i.as_deref()).filter(|_| !h.all || (p.tiles && i < h.pins.len()));
            match ready.or_else(|| data.icons.get(path).map(|i| &**i)) {
                Some(img) => self.c.image(img, place, 1.0),
                None if (app.cfg.menu_plates && !app.cfg.plate) => {}
                None => self.fill(b.x + 4.0, b.y + 4.0, b.w - 8.0, b.h - 8.0, icon * 0.22, self.fg, 0.1),
            }
            let (size, weight, edge) = if p.tiles { (12.5, 600, 24.0) } else { (12.0, 400, 8.0) };
            self.fit(name, x + p.cell.0 / 2.0, y + low + icon + 14.0, 0.5, size, weight, self.fg, p.cell.0 - edge);
        }
        // Lo que se salió por arriba o por abajo mientras se desliza.
        let w = self.c.w as usize;
        let (top, low) = ((r.y * self.s) as usize * w, ((end * self.s) as usize * w).min(base.len()));
        self.c.px[..top].copy_from_slice(&base[..top]);
        self.c.px[low..].copy_from_slice(&base[low..]);
        if list.is_empty() {
            let t = if h.all { tr("Un momento…", "One moment…") } else { tr("Clic derecho en una app para fijarla aquí", "Right-click an app to pin it here") };
            self.text(t, r.x + r.w / 2.0, r.y + r.h / 2.0, 0.5, 13.0, 400, self.dim());
        }
        self.bar(rect(r.x, r.y, r.w + 12.0, r.h), h.glide, p.rows as f32, list.len().div_ceil(p.cols) as f32);
    }

    fn recent(&mut self, r: Rect, cols: usize, data: &Data) {
        self.text(tr("Recientes", "Recent"), r.x + 6.0, r.y + HEAD / 2.0, 0.0, 14.0, 600, self.fg);
        let rows = ((r.h - HEAD) / RECENT) as usize;
        let w = r.w / cols as f32;
        for (i, (name, path, age)) in data.recent.iter().enumerate().take(rows * cols) {
            let (x, y) = (r.x + (i % cols) as f32 * w, r.y + HEAD + (i / cols) as f32 * RECENT);
            if self.zone(x, y, w, RECENT, Do::Recent(i)) {
                self.fill(x, y + 1.0, w - 2.0, RECENT - 2.0, 12.0, self.fg, 0.13);
            }
            let cy = y + RECENT / 2.0;
            if let Some(i) = data.icons.get(path) {
                let place = self.px(x + 8.0, cy - 15.0, 30.0, 30.0);
                self.c.image(i, place, 1.0);
            }
            self.fit(name, x + 48.0, cy - 8.0, 0.0, 13.0, 400, self.fg, w - 60.0);
            self.text(&ago(*age, lang::en()), x + 48.0, cy + 9.0, 0.0, 11.5, 400, self.dim());
        }
        if data.recent.is_empty() {
            self.text(tr("Aún no hay archivos recientes", "No recent files yet"), r.x + 6.0, r.y + HEAD + 14.0, 0.0, 12.5, 400, self.dim());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fit_and_pins_go_first() {
        let c = Config { menu_design: "mosaico".into(), ..Config::default() };
        let p = plan(&c, (1900.0, 1000.0));
        assert_eq!((p.cols, p.rows), (3, 4));
        // En una pantalla baja pierde filas, no el pie.
        let low = plan(&c, (1300.0, 480.0));
        assert!(low.h <= 480.0 && low.rows < 4 && low.foot.y + low.foot.h < low.h);
        let app = |n: &str, p: &str| (n.to_string(), p.to_string());
        let all = pins_first(&[app("Paint", "C:\\paint.exe")], vec![app("Word", "w.lnk"), app("paint", "p.lnk"), app("Excel", "e.lnk")]);
        assert_eq!(all.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["Paint", "Excel", "Word"]);
    }
}
