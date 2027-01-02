//! El Administrador de tareas de Dockito: qué gasta cada app, las gráficas del PC, la salud de sus componentes y las
//! apps de inicio. Vive en su propio proceso, que termina al cerrarlo, y solo mide mientras se ve. Terminar algo
//! siempre es un clic del usuario; el de Windows queda a un botón.

use super::{own::{self, NEWS, Page, Shape, TOP, Win}, settings::*, *};
use crate::{health::{self, State}, load::{App as Load, Meter, Pc}, query, tune::Tune};
use std::{cell::Cell, collections::VecDeque, sync::{Arc, Mutex}};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

const SIDE: f32 = 184.0;
const LINE: f32 = 36.0;
const PAGES: usize = 4;
const APPS: usize = 0;
const GRAPHS: usize = 1;
const HEALTH: usize = 2;
const BOOT: usize = 3;
/// Cuántas lecturas caben en las gráficas: una por segundo.
const PAST: usize = 60;

// Lo que hace cada clic; `Do::Own` lleva además un número.
const TAB: u8 = 0;
const SORT: u8 = 1;
const ROW_: u8 = 2;
const ONLY: u8 = 3;
const SHUT: u8 = 4;
const PLACE: u8 = 5;
const WINDOWS: u8 = 6;
const START: u8 = 7;
const AGAIN: u8 = 8;
const TEST: u8 = 9;
const UNFIND: u8 = 10;

const CPU: u32 = 0x0a84ff;
const MEM: u32 = 0xbf5af2;
const DISK: u32 = 0x30b158;
const NET: u32 = 0xff9f0a;
const GPU: u32 = 0xff375f;

fn pages() -> [(&'static str, &'static str, u32); PAGES] {
    [(tr("Apps", "Apps"), "\u{e71d}", 0x0a84ff), (tr("Rendimiento", "Performance"), "\u{e9d9}", 0x30b158), (tr("Salud del PC", "PC Health"), "\u{e95e}", 0xff375f), (tr("Al iniciar", "Startup"), "\u{e768}", 0xff9f0a)]
}

#[derive(Default)]
struct Data {
    pc: Pc,
    apps: Vec<Load>,
    past: VecDeque<Pc>,
}

type Faces = Arc<Mutex<HashMap<String, (String, Option<Img>)>>>;

struct Tasks {
    page: Cell<usize>,
    find: RefCell<String>,
    /// Por cuál columna, y si de mayor a menor.
    sort: Cell<(usize, bool)>,
    only: Cell<usize>,
    chosen: RefCell<String>,
    first: Cell<usize>,
    /// Que lo elegido con el teclado quede a la vista.
    reveal: Cell<bool>,
    /// A las que se les pidió cerrarse.
    asked: RefCell<Vec<(String, Instant)>>,
    data: Arc<Mutex<Data>>,
    faces: Faces,
    health: Arc<Mutex<Option<Vec<health::Part>>>>,
    boot: RefCell<Option<Tune>>,
    at: isize,
}

/// Cómo se llama lo que no deja ver su .exe o no dice su nombre.
fn plain(file: &str) -> Option<&'static str> {
    Some(match file {
        "svchost.exe" => tr("Servicios de Windows", "Windows services"),
        "system" => tr("Sistema de Windows", "Windows system"),
        "memory compression" => tr("Memoria comprimida", "Compressed memory"),
        "registry" => tr("Registro de Windows", "Windows registry"),
        "explorer.exe" => tr("Explorador de Windows", "Windows Explorer"),
        "dwm.exe" => tr("Ventanas de Windows", "Windows window manager"),
        "msmpeng.exe" => "Microsoft Defender",
        "csrss.exe" | "wininit.exe" | "winlogon.exe" | "services.exe" | "lsass.exe" | "smss.exe" => tr("Núcleo de Windows", "Windows core"),
        _ => return None,
    })
}

fn file(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Lo que se ve de la lista, en orden. Devuelve los sitios en `apps`.
fn sorted(apps: &[Load], name: impl Fn(&Load) -> String, find: &str, only: usize, (by, down): (usize, bool)) -> Vec<usize> {
    let words = query::fold(find);
    let mut all: Vec<(usize, String)> = apps.iter().enumerate().filter(|(_, a)| match only { 1 => a.shown && !a.system, 2 => !a.shown && !a.system, 3 => a.system, _ => true })
        .map(|(i, a)| (i, query::fold(&name(a)))).filter(|(i, n)| words.trim().is_empty() || n.contains(words.trim()) || file(&apps[*i].path).contains(words.trim())).collect();
    let key = |i: usize| {
        let a = &apps[i];
        match by { 1 => a.cpu as f64, 2 => a.mem as f64, 3 => a.disk as f64, 4 => a.links as f64, _ => a.gpu as f64 }
    };
    all.sort_by(|a, b| {
        let o = if by == 0 { a.1.cmp(&b.1) } else { key(a.0).total_cmp(&key(b.0)) };
        // A igual gasto, por nombre: así no saltan.
        (if down { o.reverse() } else { o }).then_with(|| a.1.cmp(&b.1))
    });
    all.into_iter().map(|a| a.0).collect()
}

const CLASS: PCWSTR = w!("DockitoTareas");

/// Abre la ventana, o trae la que ya está.
pub fn show() {
    if let Some(h) = own::find(CLASS) {
        return shell::focus(h);
    }
    if let Ok(exe) = std::env::current_exe() && let Ok(c) = std::process::Command::new(exe).arg("--tareas").spawn() {
        let _ = unsafe { AllowSetForegroundWindow(c.id()) };
    }
}

/// El de aquí, o el de Windows si así se quiere.
pub fn open(cfg: &Config) {
    if cfg.tasks { show() } else { shell::open("taskmgr.exe", "") }
}

/// `--tareas [salud]`
pub fn run(page: Option<&str>) {
    if let Some(h) = own::find(CLASS) {
        return shell::focus(h);
    }
    // Para los iconos.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let page = match page { Some("salud") => HEALTH, Some("rendimiento") => GRAPHS, Some("inicio") => BOOT, _ => APPS };
    own::run(Shape { class: CLASS, title: tr("Administrador de tareas", "Task Manager").into(), size: (920.0, 620.0), min: Some((760.0, 480.0)) }, 0, |hwnd| {
        let t = Rc::new(Tasks {
            page: Cell::new(page), find: Default::default(), sort: Cell::new((2, true)), only: Cell::new(0), chosen: Default::default(), first: Cell::new(0), reveal: Cell::new(false), asked: Default::default(),
            data: Default::default(), faces: Default::default(), health: Default::default(), boot: Default::default(), at: hwnd.0 as isize,
        });
        measure(hwnd, Arc::downgrade(&t.data), t.faces.clone());
        t.turn(page);
        t
    });
}

fn news(at: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(at as *mut _)), NEWS, WPARAM(0), LPARAM(0)) };
}

/// Mide cada segundo, menos con la ventana minimizada, y busca el nombre y el icono de cada app nueva.
fn measure(hwnd: HWND, data: std::sync::Weak<Mutex<Data>>, faces: Faces) {
    let at = hwnd.0 as isize;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for path in rx {
            let whole = path.contains('\\');
            let name = plain(file(&path)).map(String::from).or_else(|| whole.then(|| shell::name(&path))).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| file(&path).trim_end_matches(".exe").into());
            let icon = whole.then(|| shell::icon(&path, 48, false)).flatten();
            faces.lock().unwrap().insert(path, (name, icon));
            news(at);
        }
    });
    std::thread::spawn(move || {
        let mut meter = Meter::new(true);
        let mut known = std::collections::HashSet::new();
        meter.look(false);
        let mut pause = 300;
        loop {
            std::thread::sleep(Duration::from_millis(pause));
            pause = 1000;
            let Some(data) = data.upgrade() else { return };
            if unsafe { IsIconic(HWND(at as *mut _)) }.as_bool() {
                continue;
            }
            let Some((pc, apps)) = meter.look(true) else { continue };
            for a in apps.iter().filter(|a| known.insert(a.path.clone())) {
                let _ = tx.send(a.path.clone());
            }
            {
                let mut d = data.lock().unwrap();
                (d.pc, d.apps) = (pc, apps);
                d.past.push_back(pc);
                let extra = d.past.len().saturating_sub(PAST);
                d.past.drain(..extra);
            }
            news(at);
        }
    });
}

impl Tasks {
    fn name(&self, a: &Load) -> String {
        self.faces.lock().unwrap().get(&a.path).map_or_else(|| file(&a.path).into(), |f| f.0.clone())
    }

    fn turn(&self, page: usize) {
        self.page.set(page);
        self.first.set(0);
        match page {
            HEALTH if self.health.lock().unwrap().is_none() => self.check(),
            BOOT if self.boot.borrow().is_none() => _ = self.boot.replace(Some(Tune::new())),
            _ => {}
        }
    }

    fn check(&self) {
        *self.health.lock().unwrap() = None;
        let (out, at) = (Arc::downgrade(&self.health), self.at);
        std::thread::spawn(move || {
            let all = health::all();
            if let Some(out) = out.upgrade() {
                *out.lock().unwrap() = Some(all);
            }
            news(at);
        });
    }

    fn picked(&self) -> Option<Load> {
        let path = self.chosen.borrow();
        self.data.lock().unwrap().apps.iter().find(|a| a.path == *path).cloned()
    }

    fn shut(&self, win: &Win) {
        let Some(a) = self.picked() else { return };
        let name = self.name(&a);
        let asked = self.asked.borrow().iter().any(|x| x.0 == a.path);
        let hard = a.system || asked || shell::windows_of(&a.pids).is_empty();
        let text = match (a.system, hard) {
            (true, _) => say!("¿Terminar {name}?\n\nEs parte de Windows. Algo puede dejar de andar hasta que reinicies, y lo que no hayas guardado se puede perder.", "End {name}?\n\nIt is part of Windows. Something may stop working until you restart, and unsaved work may be lost."),
            (_, true) => say!("¿Terminar {name}?\n\nSe cierra sin preguntar: lo que no hayas guardado en ella se pierde.", "End {name}?\n\nIt closes without asking: anything you have not saved in it is lost."),
            _ => say!("¿Cerrar {name}?\n\nSe cierran todas sus ventanas. Si hay algo sin guardar, te debería preguntar.", "Close {name}?\n\nAll its windows close. If something is not saved, it should ask you."),
        };
        if !win.sure(&text) {
            return;
        }
        // Mientras se pensaba pudo cerrarse, y su número pasar a otra.
        let pids: Vec<u32> = a.pids.iter().copied().filter(|&p| shell::exe_of_pid(p).is_some_and(|e| a.pids.len() > 1 || e.eq_ignore_ascii_case(&a.path))).collect();
        if !(if hard { shell::end(&pids) } else { shell::ask_to_close(&pids) }) {
            return win.tell(&say!("Windows no dejó cerrar {name}. Suele pasar si se abrió como administrador; con el Administrador de tareas de Windows sí se puede.", "Windows did not let {name} be closed. This usually happens if it was opened as administrator; the Windows Task Manager can do it."));
        }
        self.asked.borrow_mut().push((a.path, Instant::now()));
    }

    fn rows(&self, h: f32) -> usize {
        ((h - TOP - 74.0 - 56.0) / LINE).max(1.0) as usize
    }
}

impl Page for Tasks {
    fn act(&self, act: Do, win: &Win) {
        let Do::Own(what, i) = act else { return };
        match what {
            TAB => self.turn(i),
            SORT => {
                let (by, down) = self.sort.get();
                // Los nombres empiezan por la A; lo demás, por lo que más gasta.
                self.sort.set((i, if by == i { !down } else { i != 0 }));
                self.first.set(0);
            }
            ONLY => {
                self.only.set(i);
                self.first.set(0);
            }
            ROW_ => {
                let d = self.data.lock().unwrap();
                if let Some(a) = d.apps.get(i) {
                    self.chosen.replace(a.path.clone());
                }
            }
            SHUT => self.shut(win),
            PLACE => {
                if let Some(a) = self.picked() {
                    shell::open("explorer.exe", &format!("/select,\"{}\"", a.path));
                }
            }
            WINDOWS => shell::open("taskmgr.exe", ""),
            START => {
                if let Some(b) = self.boot.borrow_mut().as_mut().and_then(|t| t.boot.get_mut(i)) {
                    b.set(!b.on);
                }
            }
            AGAIN => self.check(),
            TEST => shell::open("mdsched.exe", ""),
            UNFIND => self.find.borrow_mut().clear(),
            _ => {}
        }
    }

    fn key(&self, key: VIRTUAL_KEY, win: &Win) -> bool {
        let list = |d: isize| {
            let d_ = self.data.lock().unwrap();
            let all = sorted(&d_.apps, |a| self.name(a), &self.find.borrow(), self.only.get(), self.sort.get());
            let now = all.iter().position(|&i| d_.apps[i].path == *self.chosen.borrow());
            if let Some(&i) = all.get(now.map_or(0, |n| n.saturating_add_signed(d).min(all.len().saturating_sub(1)))) {
                self.chosen.replace(d_.apps[i].path.clone());
            }
            drop(d_);
            self.reveal.set(true);
        };
        match key {
            VK_ESCAPE if !self.find.borrow().is_empty() => self.find.borrow_mut().clear(),
            VK_DOWN if self.page.get() == APPS => list(1),
            VK_UP if self.page.get() == APPS => list(-1),
            VK_DELETE if self.page.get() == APPS => self.shut(win),
            VK_TAB => self.turn((self.page.get() + 1) % PAGES),
            _ => return false,
        }
        true
    }

    fn typed(&self, c: char, _win: &Win) {
        if self.page.get() != APPS {
            return;
        }
        let mut f = self.find.borrow_mut();
        match c {
            '\u{8}' => _ = f.pop(),
            c if !c.is_control() && f.chars().count() < 40 => f.push(c),
            _ => return,
        }
        self.first.set(0);
    }

    fn wheel(&self, n: isize, _win: &Win) {
        let n = if self.page.get() == HEALTH { n.signum() } else { n };
        self.first.set(self.first.get().saturating_add_signed(n));
    }

    fn news(&self, _win: &Win) {
        let d = self.data.lock().unwrap();
        self.asked.borrow_mut().retain(|a| d.apps.iter().any(|x| x.path == a.0));
    }

    fn draw(&self, ui: &mut Ui, w: f32, h: f32) {
        ui.fill(0.0, 0.0, SIDE, h, 0.0, ui.fg, 0.05);
        let page = self.page.get();
        ui.crown(pages()[page].0, SIDE + (w - SIDE) / 2.0);
        for (i, (name, glyph, rgb)) in pages().into_iter().enumerate() {
            let y = TOP + 10.0 + i as f32 * 38.0;
            let hot = ui.zone(12.0, y, SIDE - 24.0, 34.0, Do::Own(TAB, i));
            let on = i == page;
            if on || hot {
                ui.fill(12.0, y, SIDE - 24.0, 34.0, 11.0, if on { accent() } else { ui.fg }, if on { 1.0 } else { 0.08 });
            }
            ui.fill(20.0, y + 6.0, 22.0, 22.0, 6.5, if on { 0xffffff } else { rgb }, if on { 0.25 } else { 1.0 });
            ui.text(glyph, 31.0, y + 17.0, 0.5, 12.5, 400, 0xffffff);
            ui.text(name, 52.0, y + 17.0, 0.0, 14.0, 400, if on { 0xffffff } else { ui.fg });
        }
        ui.button(tr("El de Windows…", "Windows one…"), 16.0, h - 30.0, SIDE - 32.0, ui.fg, Do::Own(WINDOWS, 0));
        match page {
            APPS => self.apps(ui, w, h),
            GRAPHS => self.graphs(ui, w, h),
            HEALTH => self.sick(ui, w, h),
            _ => self.boots(ui, w, h),
        }
    }
}

/// El porcentaje como se lee: con un decimal solo si es poco.
fn share(v: f32) -> String {
    let t = crate::lang::decimals(if v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") });
    say!("{t} %", "{t}%")
}

pub fn speed(v: f32) -> String {
    format!("{}/s", query::bytes(v as u64))
}

impl Tasks {
    fn apps(&self, ui: &mut Ui, w: f32, h: f32) {
        let d = self.data.lock().unwrap();
        let x = SIDE + 16.0;
        let all_w = w - x - 16.0;
        // Buscar y qué se ve.
        let y = TOP + 2.0;
        let find = self.find.borrow();
        ui.fill(x, y, 210.0, 28.0, 9.0, ui.fg, 0.1);
        ui.text("\u{e721}", x + 15.0, y + 14.0, 0.5, 11.5, 400, ui.dim());
        let (t, rgb) = if find.is_empty() { (tr("Escribe para buscar", "Type to search").to_string(), ui.dim()) } else { (format!("{find}|"), ui.fg) };
        ui.fit(&t, x + 28.0, y + 14.0, 0.0, 12.5, 400, rgb, 160.0);
        if !find.is_empty() {
            ui.zone(x + 182.0, y, 28.0, 28.0, Do::Own(UNFIND, 0));
            ui.text("\u{e711}", x + 196.0, y + 14.0, 0.5, 9.0, 400, ui.dim());
        }
        let only = [tr("Todo", "All"), "Apps", tr("De fondo", "Background"), "Windows"];
        let cell = 82.0;
        let x0 = w - 16.0 - cell * only.len() as f32;
        ui.fill(x0, y, cell * only.len() as f32, 28.0, 14.0, ui.fg, 0.1);
        for (i, t) in only.into_iter().enumerate() {
            let at = x0 + i as f32 * cell;
            ui.zone(at, y, cell, 28.0, Do::Own(ONLY, i));
            let on = self.only.get() == i;
            if on {
                ui.fill(at + 2.0, y + 2.0, cell - 4.0, 24.0, 12.0, accent(), 1.0);
            }
            ui.text(t, at + cell / 2.0, y + 14.0, 0.5, 12.5, 400, if on { 0xffffff } else { ui.fg });
        }
        // Los títulos, cada uno con el total del PC.
        let (by, down) = self.sort.get();
        let p = &d.pc;
        let total = [
            tr("Nombre", "Name").to_string(), share(p.cpu), if p.all_mem > 0 { share(p.mem as f32 / p.all_mem as f32 * 100.0) } else { String::new() }, share(p.disk),
            d.apps.iter().map(|a| a.links).sum::<u32>().to_string(), p.gpu.map_or("—".into(), share),
        ];
        let names = ["", tr("Procesador", "Processor"), tr("Memoria", "Memory"), tr("Disco", "Disk"), tr("Conexiones", "Connections"), tr("Gráfica", "Graphics")];
        let col = 88.0;
        let left = |i: usize| w - 16.0 - (6 - i) as f32 * col;
        let y = TOP + 38.0;
        for i in 0..6 {
            let (cx, cw) = if i == 0 { (x, left(1) - x) } else { (left(i), col) };
            let hot = ui.zone(cx, y, cw, 32.0, Do::Own(SORT, i));
            let rgb = if hot || by == i { ui.fg } else { ui.dim() };
            let mark = if by != i { "" } else if down { " ↓" } else { " ↑" };
            if i == 0 {
                ui.text(&format!("{}{mark}", total[0]), x + 12.0, y + 16.0, 0.0, 12.0, 600, rgb);
            } else {
                ui.text(&total[i], cx + cw - 10.0, y + 8.0, 1.0, 13.0, 600, ui.fg);
                ui.text(&format!("{}{mark}", names[i]), cx + cw - 10.0, y + 23.0, 1.0, 11.0, 400, rgb);
            }
        }
        let y = TOP + 74.0;
        let rows = self.rows(h);
        let all = sorted(&d.apps, |a| self.name(a), &find, self.only.get(), self.sort.get());
        let chosen = self.chosen.borrow();
        let at = all.iter().position(|&i| d.apps[i].path == *chosen);
        if let Some(at) = at.filter(|_| self.reveal.take()) {
            self.first.set(self.first.get().clamp((at + 1).saturating_sub(rows), at));
        }
        let first = self.first.get().min(all.len().saturating_sub(rows));
        self.first.set(first);
        ui.plate(x, y, all_w, rows as f32 * LINE);
        if all.is_empty() {
            let t = if d.apps.is_empty() { tr("Midiendo…", "Measuring…") } else { tr("Nada con ese nombre", "Nothing with that name") };
            ui.text(t, x + all_w / 2.0, y + 60.0, 0.5, 14.0, 400, ui.dim());
        }
        let faces = self.faces.lock().unwrap();
        for (n, &i) in all.iter().enumerate().skip(first).take(rows) {
            let a = &d.apps[i];
            let top = y + (n - first) as f32 * LINE;
            let cy = top + LINE / 2.0;
            let hot = ui.zone(x, top, all_w, LINE, Do::Own(ROW_, i));
            let on = Some(n) == at;
            // Lo que más gasta se pinta más, como en el de Windows.
            let heat = [0.0, a.cpu / 50.0, a.mem as f32 / p.all_mem.max(1) as f32 * 4.0, a.disk / 50e6, 0.0, a.gpu / 50.0];
            for (c, k) in heat.into_iter().enumerate().filter(|(_, k)| *k > 0.02) {
                ui.fill(left(c) + 2.0, top + 2.0, col - 4.0, LINE - 4.0, 7.0, [0, CPU, MEM, DISK, 0, GPU][c], k.min(1.0) * 0.45);
            }
            if on || hot {
                ui.fill(x + 3.0, top + 1.0, all_w - 6.0, LINE - 2.0, 9.0, if on { accent() } else { ui.fg }, if on { 0.35 } else { 0.06 });
            }
            let face = faces.get(&a.path);
            match face.and_then(|f| f.1.as_ref()) {
                Some(img) => {
                    let r = ui.px(x + 10.0, cy - 12.0, 24.0, 24.0);
                    ui.c.image(img, r, 1.0);
                }
                None => ui.text("\u{e7ac}", x + 22.0, cy, 0.5, 15.0, 400, ui.dim()),
            }
            let name = face.map_or(file(&a.path), |f| &f.0);
            let many = if a.pids.len() > 1 { format!("{name} ({})", a.pids.len()) } else { name.into() };
            ui.fit(&many, x + 44.0, cy, 0.0, 13.5, 400, ui.fg, left(1) - x - 50.0);
            let cells = [String::new(), if a.cpu < 0.05 { "0".into() } else { share(a.cpu) }, query::bytes(a.mem), if a.disk < 1024.0 { "0".into() } else { speed(a.disk) }, a.links.to_string(), if p.gpu.is_none() { "—".into() } else if a.gpu < 0.05 { "0".into() } else { share(a.gpu) }];
            for (c, t) in cells.iter().enumerate().skip(1) {
                ui.text(t, left(c) + col - 10.0, cy, 1.0, 12.5, 400, if t == "0" || t == "—" { ui.dim() } else { ui.fg });
            }
        }
        ui.slip(w - 12.0, y, rows as f32 * LINE, first, all.len(), rows);
        // Lo elegido, y qué hacer con ello.
        let cy = h - 28.0;
        match at.map(|n| &d.apps[all[n]]) {
            Some(a) => {
                let wait = self.asked.borrow().iter().find(|x| x.0 == a.path).map(|x| x.1.elapsed().as_secs());
                let core = a.pids.iter().any(|&p| shell::vital(p));
                let whole = a.path.contains('\\');
                let bx = w - 16.0 - if core { 126.0 } else { 96.0 };
                if core {
                    ui.text(tr("Windows lo necesita", "Windows needs it"), w - 20.0, cy, 1.0, 12.0, 400, ui.dim());
                } else {
                    let word = match wait { Some(..5) => tr("Cerrando…", "Closing…"), None if !a.system && a.shown => tr("Cerrar", "Close"), _ => tr("Terminar", "End") };
                    ui.button(word, bx, cy, 96.0, 0xff453a, Do::Own(SHUT, 0));
                }
                if whole {
                    ui.button(tr("Abrir ubicación", "Open location"), bx - 134.0, cy, 126.0, ui.fg, Do::Own(PLACE, 0));
                }
                let t = if whole { a.path.as_str() } else { tr("Windows no dice dónde está", "Windows does not say where it is") };
                ui.fit(t, x + 4.0, cy, 0.0, 12.0, 400, ui.dim(), bx - 150.0 - x);
            }
            None => ui.fit(tr("Elige una app para cerrarla o ver dónde está.", "Pick an app to close it or see where it is."), x + 4.0, cy, 0.0, 12.0, 400, ui.dim(), all_w),
        }
    }

    fn graphs(&self, ui: &mut Ui, w: f32, h: f32) {
        let d = self.data.lock().unwrap();
        let p = &d.pc;
        let top_net = d.past.iter().map(|p| p.down.max(p.up)).fold(128.0 * 1024.0, f32::max);
        let line = |f: &dyn Fn(&Pc) -> f32| -> Vec<f32> { d.past.iter().map(|p| (f(p) / 100.0).clamp(0.0, 1.0)).collect() };
        let mem = |p: &Pc| p.mem as f32 / p.all_mem.max(1) as f32 * 100.0;
        let charts: [(&str, u32, String, String, Vec<Vec<f32>>); 5] = [
            (tr("Procesador", "Processor"), CPU, share(p.cpu), say!("{} apps abiertas", "{} apps open", d.apps.len()), vec![line(&|p| p.cpu)]),
            (tr("Memoria", "Memory"), MEM, share(mem(p)), say!("{} de {}", "{} of {}", query::bytes(p.mem), query::bytes(p.all_mem)), vec![line(&mem)]),
            (tr("Disco", "Disk"), DISK, share(p.disk), say!("Lee {}, escribe {}", "Reads {}, writes {}", speed(p.read), speed(p.write)), vec![line(&|p| p.disk)]),
            (tr("Internet", "Internet"), NET, format!("↓ {}", speed(p.down)), format!("↑ {}", speed(p.up)), vec![line(&|p| p.down / top_net * 100.0), line(&|p| p.up / top_net * 100.0)]),
            (tr("Gráfica", "Graphics"), GPU, p.gpu.map_or_else(|| "—".into(), share), if p.gpu.is_some() { tr("El motor más ocupado", "The busiest engine").into() } else { health::untold() }, vec![line(&|p| p.gpu.unwrap_or(0.0))]),
        ];
        let (x, y) = (SIDE + 16.0, TOP + 6.0);
        let (gw, gh) = ((w - x - 16.0 - 12.0) / 2.0, (h - y - 16.0 - 24.0) / 3.0);
        for (i, (name, rgb, now, more, lines)) in charts.iter().enumerate() {
            // El procesador, a lo ancho; los demás, de dos en dos.
            let (cx, cy, cw) = if i == 0 { (x, y, gw * 2.0 + 12.0) } else { (x + ((i - 1) % 2) as f32 * (gw + 12.0), y + (1 + (i - 1) / 2) as f32 * (gh + 12.0), gw) };
            ui.plate(cx, cy, cw, gh);
            for (n, l) in lines.iter().enumerate() {
                ui.trail(cx + 1.0, cy + 46.0, cw - 2.0, gh - 47.0, l, PAST, *rgb, n == 0);
            }
            ui.text(name, cx + 16.0, cy + 18.0, 0.0, 13.0, 600, ui.fg);
            ui.text(more, cx + 16.0, cy + 35.0, 0.0, 11.5, 400, ui.dim());
            ui.text(now, cx + cw - 16.0, cy + 22.0, 1.0, 18.0, 600, *rgb);
        }
    }

    fn sick(&self, ui: &mut Ui, w: f32, h: f32) {
        let x = SIDE + 16.0;
        let all_w = w - x - 24.0;
        let all = self.health.lock().unwrap();
        let Some(all) = all.as_ref() else {
            return ui.text(tr("Mirando cada componente…", "Checking each component…"), x + all_w / 2.0, h / 2.0, 0.5, 14.0, 400, ui.dim());
        };
        let tall = |p: &health::Part| 52.0 + p.more.len().div_ceil(2) as f32 * 17.0 + if p.more.is_empty() { 0.0 } else { 6.0 };
        // Hasta que lo último quepa entero.
        let room = h - TOP - 58.0;
        let mut last = all.len();
        let mut sum = 0.0;
        while last > 0 && sum + tall(&all[last - 1]) + 8.0 <= room {
            sum += tall(&all[last - 1]) + 8.0;
            last -= 1;
        }
        let first = self.first.get().min(last);
        self.first.set(first);
        let mut y = TOP + 6.0;
        for p in all.iter().skip(first) {
            let t = tall(p);
            if y + t > h - 46.0 {
                break;
            }
            let (word, rgb) = match p.state {
                State::Good => (tr("Bien", "Good"), 0x30b158),
                State::Watch => (tr("Atención", "Check it"), 0xff9f0a),
                State::Bad => (tr("Mal", "Bad"), 0xff453a),
                State::Unknown => (tr("Sin dato", "No data"), 0x8e8e93),
            };
            ui.plate(x, y, all_w, t);
            ui.fill(x + 14.0, y + 11.0, 30.0, 30.0, 9.0, rgb, 1.0);
            ui.text(p.glyph, x + 29.0, y + 26.0, 0.5, 15.0, 400, 0xffffff);
            let test = p.glyph == "\u{e964}" && p.name == tr("Memoria RAM", "RAM");
            let pill = 84.0;
            ui.fit(&p.name, x + 56.0, y + 17.0, 0.0, 13.5, 600, ui.fg, all_w - 56.0 - pill - 24.0 - if test { 140.0 } else { 0.0 });
            ui.fit(&p.main, x + 56.0, y + 35.0, 0.0, 12.5, 400, ui.fg, all_w - 56.0 - pill - 24.0 - if test { 140.0 } else { 0.0 });
            ui.fill(x + all_w - 14.0 - pill, y + 14.0, pill, 24.0, 12.0, rgb, 0.2);
            ui.fill(x + all_w - 14.0 - pill + 10.0, y + 23.0, 6.0, 6.0, 3.0, rgb, 1.0);
            ui.text(word, x + all_w - 14.0 - pill + 22.0, y + 26.0, 0.0, 12.0, 600, ui.fg);
            if test {
                ui.button(tr("Probar…", "Test…"), x + all_w - 14.0 - pill - 104.0, y + 26.0, 92.0, ui.fg, Do::Own(TEST, 0));
            }
            for (i, l) in p.more.iter().enumerate() {
                let half = (all_w - 70.0) / 2.0;
                // Uno solo puede usar todo el ancho.
                let wide = if p.more.len() == 1 { half * 2.0 } else { half - 8.0 };
                ui.fit(l, x + 56.0 + (i % 2) as f32 * half, y + 56.0 + (i / 2) as f32 * 17.0, 0.0, 11.5, 400, ui.dim(), wide);
            }
            y += t + 8.0;
        }
        ui.slip(w - 12.0, TOP + 6.0, room, first, all.len(), all.len() - last);
        ui.fit(tr("Todo sale de lo que Windows lee. Donde no hay dato, no se inventa.", "Everything comes from what Windows reads. Where there is no data, nothing is made up."), x + 4.0, h - 24.0, 0.0, 11.5, 400, ui.dim(), all_w - 150.0);
        ui.button(tr("Mirar otra vez", "Check again"), w - 24.0 - 124.0, h - 24.0, 124.0, ui.fg, Do::Own(AGAIN, 0));
    }

    fn boots(&self, ui: &mut Ui, w: f32, h: f32) {
        let x = SIDE + 16.0;
        let all_w = w - x - 24.0;
        let b = self.boot.borrow();
        let all = b.as_ref().map_or(&[][..], |t| &t.boot);
        const TALL: f32 = 44.0;
        let y = TOP + 6.0;
        let rows = (((h - y - 46.0) / TALL) as usize).max(1);
        let first = self.first.get().min(all.len().saturating_sub(rows));
        self.first.set(first);
        ui.plate(x, y, all_w, all.len().clamp(1, rows) as f32 * TALL);
        if all.is_empty() {
            ui.text(tr("Ninguna app tuya abre con Windows.", "None of your apps open with Windows."), x + 20.0, y + TALL / 2.0, 0.0, 13.5, 400, ui.fg);
        }
        for (i, one) in all.iter().enumerate().skip(first).take(rows) {
            let top = y + (i - first) as f32 * TALL;
            if i > first {
                ui.fill(x + 16.0, top, all_w - 32.0, 1.0 / ui.s, 0.0, ui.fg, 0.12);
            }
            ui.zone(x, top, all_w, TALL, Do::Own(START, i));
            ui.fit(one.label(), x + 20.0, top + TALL / 2.0, 0.0, 13.5, 400, ui.fg, all_w - 100.0);
            ui.toggle(x + all_w - 62.0, top + TALL / 2.0, one.on);
        }
        ui.slip(w - 12.0, y, rows as f32 * TALL, first, all.len(), rows);
        ui.fit(tr("Apagarla no la borra: solo deja de abrirse sola. Las de todo el PC se cambian en el de Windows.", "Turning it off does not remove it: it just stops opening by itself. PC-wide ones change in the Windows one."), x + 4.0, h - 24.0, 0.0, 11.5, 400, ui.dim(), all_w);
    }
}

impl Ui<'_> {
    /// La barrita que dice por dónde va la lista.
    pub fn slip(&mut self, x: f32, top: f32, h: f32, first: usize, total: usize, seen: usize) {
        if total > seen {
            self.fill(x, top + h * first as f32 / total as f32, 4.0, h * seen as f32 / total as f32, 2.0, self.fg, 0.35);
        }
    }

    /// Una gráfica: valores de 0 a 1, lo último a la derecha. `room`: cuántos caben a lo ancho.
    pub fn trail(&mut self, x: f32, y: f32, w: f32, h: f32, all: &[f32], room: usize, rgb: u32, filled: bool) {
        if all.len() < 2 {
            return;
        }
        let (n, step) = ((w * self.s) as usize, 1.0 / self.s);
        let from = (room - all.len()) as f32;
        for i in 0..n {
            let at = i as f32 / n as f32 * (room - 1) as f32 - from;
            if at < 0.0 {
                continue;
            }
            let (a, k) = (at as usize, at.fract());
            let v = all[a] * (1.0 - k) + all.get(a + 1).unwrap_or(&all[a]) * k;
            let (px, top) = (x + i as f32 * step, y + h * (1.0 - v.clamp(0.0, 1.0)) * 0.98);
            if filled {
                self.fill(px, top, step, y + h - top, 0.0, rgb, 0.22);
            }
            self.fill(px, top, step, 2.0, 0.0, rgb, if filled { 1.0 } else { 0.6 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str, cpu: f32, mem: u64, shown: bool, system: bool) -> Load {
        Load { path: path.into(), pids: vec![1], shown, system, cpu, mem, disk: 0.0, gpu: 0.0, links: 0 }
    }

    /// Para verla: con un PC de mentira.
    #[test]
    #[ignore]
    fn on_a_desktop() {
        let page = std::env::var("PAGINA").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
        own::run(Shape { class: CLASS, title: "Administrador de tareas".into(), size: (920.0, 620.0), min: Some((760.0, 480.0)) }, 0, |hwnd| {
            let names = [("Google Chrome", 12.4, 3200), ("Spotify", 0.8, 410), ("Discord", 2.1, 520), ("Visual Studio Code", 31.0, 1800), ("Steam", 0.0, 260), ("Servicios de Windows", 1.2, 900), ("Microsoft Defender", 3.3, 310), ("OneDrive", 0.0, 96)];
            let apps = names.iter().enumerate().map(|(i, (n, cpu, mb))| Load { pids: vec![i as u32 + 9000; 1 + i * 3 % 7], disk: cpu * 1e6, gpu: cpu / 2.0, links: i as u32 * 2, ..app(&format!(r"c:\{n}"), *cpu, mb << 20, i < 5, (5..7).contains(&i)) }).collect::<Vec<_>>();
            let past = (0..60).map(|i| { let v = (i as f32 / 7.0).sin() * 20.0 + 35.0 + (i * 37 % 11) as f32; Pc { cpu: v, mem: (9 << 30) + (i << 24), all_mem: 16 << 30, disk: v / 3.0, read: 4e6, write: 1e6, down: v * 1e5, up: v * 2e4, gpu: Some(90.0 - v) } }).collect::<VecDeque<_>>();
            let s = |n: &str, state, main: &str, more: &[&str]| health::Part { glyph: "\u{e950}", name: n.into(), state, main: main.into(), more: more.iter().map(|m| m.to_string()).collect() };
            let part = vec![
                s("AMD Ryzen 7 5800H", State::Good, "Sin errores en 30 días", &["Temperatura y voltaje: Windows no los informa"]),
                s("Memoria RAM", State::Good, "La prueba de memoria del 2026-12-20 no encontró errores", &["Sin errores en 30 días"]),
                s("NVIDIA GeForce RTX 3060", State::Watch, "Está demasiado caliente y baja su velocidad", &["91 °C; avisa a los 90 °C"]),
                s("Samsung SSD 980 1TB", State::Good, "7 % de su vida útil gastada", &["Repuesto interno: 100 %", "21 TB escritos", "3120 horas encendido", "44 apagones sin avisar", "38 °C"]),
                s("Batería", State::Watch, "Guarda el 71 % de lo que guardaba nueva", &["42,6 Wh de 60,0 Wh de fábrica"]),
                s("Dispositivos y controladores", State::Bad, "1 tiene problemas", &["Adaptador Bluetooth (código 43)"]),
                s("Ventiladores y fuente de poder", State::Unknown, &health::untold(), &["Habría que instalar un controlador con permisos totales, y Dockito no lo hace."]),
            ];
            Rc::new(Tasks {
                page: Cell::new(page), find: Default::default(), sort: Cell::new((2, true)), only: Cell::new(0), chosen: RefCell::new(r"c:\Discord".into()), first: Cell::new(0), reveal: Cell::new(false), asked: Default::default(),
                data: Arc::new(Mutex::new(Data { pc: past[59], apps, past })), faces: Default::default(), health: Arc::new(Mutex::new(Some(part))), boot: RefCell::new(Some(Tune::new())), at: hwnd.0 as isize,
            })
        });
    }

    #[test]
    fn the_list_is_sorted_and_found() {
        let all = [app(r"c:\b.exe", 1.0, 30, true, false), app(r"c:\a.exe", 9.0, 10, false, false), app("svchost.exe", 1.0, 20, false, true)];
        let see = |find: &str, only, sort| sorted(&all, |a| file(&a.path).into(), find, only, sort);
        assert_eq!((see("", 0, (0, false)), see("", 0, (1, true)), see("", 0, (2, true))), (vec![1, 0, 2], vec![1, 0, 2], vec![0, 2, 1]));
        assert_eq!((see("", 1, (0, false)), see("", 2, (0, false)), see("", 3, (0, false)), see(" SVC ", 0, (0, false))), (vec![0], vec![1], vec![2], vec![2]));
    }
}
