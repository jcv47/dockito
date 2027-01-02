//! Descargas: se pega un enlace y se baja en varias partes, con pausa. Cerrar la ventana con algo bajando solo la
//! esconde, y el proceso se va cuando termina. Lo que baja es de `fetch`; aquí está la lista y cómo se ve.

use super::{finder, own::{self, NEWS, Page, Shape, TOP, Win}, settings::*, *};
use crate::{fetch::{self, Facts, Job, State, Why}, find, query};
use std::{cell::Cell, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

const CLASS: PCWSTR = w!("DockitoDescargas");
const LINE: f32 = 62.0;
/// Archivos a la vez.
const MOST: usize = 3;
/// Cuántos se recuerdan en la lista.
const KEPT: usize = 100;

const START: u8 = 0;
const PAUSE: u8 = 1;
const SEE: u8 = 2;
const DROP: u8 = 3;
const CLEAN: u8 = 4;
const FOLDER: u8 = 5;

struct Row {
    job: Job,
    /// Bytes por segundo, y cuánto había cuando se midió.
    speed: Mutex<(f32, u64)>,
    /// Parado porque hay un juego abierto.
    held: AtomicBool,
}

type List = Arc<Mutex<Vec<Arc<Row>>>>;

struct Loads {
    list: List,
    text: RefCell<String>,
    /// Lo que se puso solo, de lo copiado.
    offered: RefCell<String>,
    seq: Cell<u32>,
    first: Cell<usize>,
    hidden: Arc<AtomicBool>,
}

/// Abre la ventana, o trae la que ya está, con un enlace para bajar si se da.
pub fn show(url: Option<&str>) {
    if own::find(CLASS).is_some_and(|h| own::send(h, url.unwrap_or_default())) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() && let Ok(c) = std::process::Command::new(exe).arg("--descargas").args(url).spawn() {
        let _ = unsafe { AllowSetForegroundWindow(c.id()) };
    }
}

/// `--descargas [enlace]`
pub fn run(url: Option<&str>) {
    if own::find(CLASS).is_some_and(|h| own::send(h, url.unwrap_or_default())) {
        return;
    }
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let list: List = Arc::new(Mutex::new(read().into_iter().map(Row::new).collect()));
    own::run(Shape { class: CLASS, title: tr("Descargas", "Downloads").into(), size: (640.0, 460.0), min: Some((520.0, 300.0)) }, 0, |hwnd| {
        let l = Loads { list: list.clone(), text: Default::default(), offered: Default::default(), seq: Cell::new(0), first: Cell::new(0), hidden: Default::default() };
        if let Some(u) = url.and_then(fetch::link) {
            l.add(u);
        }
        let (list, hidden, at) = (list.clone(), l.hidden.clone(), hwnd.0 as isize);
        std::thread::spawn(move || drive(&list, &hidden, at));
        Rc::new(l)
    });
    save(&list);
}

fn file() -> PathBuf {
    shell::dir().join("descargas.txt")
}

fn read() -> Vec<Job> {
    fs::read_to_string(file()).unwrap_or_default().lines().filter_map(Job::read).collect()
}

fn lines(list: &List) -> String {
    list.lock().unwrap().iter().map(|r| r.job.line() + "\n").collect()
}

fn save(list: &List) {
    let (to, new) = (file(), file().with_extension("new"));
    if fs::write(&new, lines(list)).is_ok() {
        let _ = fs::rename(new, to);
    }
}

impl Row {
    fn new(job: Job) -> Arc<Self> {
        let got = job.got();
        Arc::new(Row { job, speed: Mutex::new((0.0, got)), held: AtomicBool::new(false) })
    }
}

/// Dos veces por segundo: empieza lo que espera, mide, guarda, y cierra el proceso si ya no hace falta.
fn drive(list: &List, hidden: &AtomicBool, at: isize) {
    let hwnd = || HWND(at as *mut _);
    let (mut saved, mut when, mut gaming) = (lines(list), Instant::now(), false);
    for n in 0u32.. {
        if n % 4 == 0 {
            gaming = shell::is_game(unsafe { GetForegroundWindow() });
        }
        let all = list.lock().unwrap().clone();
        let facts: Vec<Facts> = all.iter().map(|r| r.job.facts()).collect();
        let mut going = facts.iter().filter(|f| f.state == State::Going).count();
        for (r, f) in all.iter().zip(&facts) {
            match f.state {
                // Un juego abierto tiene la conexión para él solo.
                State::Going if gaming && f.ranged => {
                    r.held.store(true, Relaxed);
                    r.job.pause();
                }
                State::Paused if !gaming && r.held.swap(false, Relaxed) => r.job.again(),
                State::Waiting if !gaming && going < MOST => {
                    going += 1;
                    r.job.set(State::Going);
                    *r.speed.lock().unwrap() = (0.0, r.job.got());
                    let r = r.clone();
                    std::thread::spawn(move || r.job.run());
                }
                _ => {}
            }
            let got: u64 = r.job.got();
            let mut s = r.speed.lock().unwrap();
            let now = got.saturating_sub(s.1) as f32 * 2.0;
            *s = (if s.0 == 0.0 { now } else { s.0 * 0.8 + now * 0.2 }, got);
        }
        let left = facts.iter().zip(&all).any(|(f, r)| matches!(f.state, State::Going | State::Waiting) || r.held.load(Relaxed));
        if when.elapsed() > Duration::from_secs(5) || !left {
            facts.iter().zip(&all).filter(|(f, _)| f.state == State::Going).for_each(|(_, r)| r.job.flush());
            let now = lines(list);
            if now != saved {
                save(list);
                saved = now;
            }
            when = Instant::now();
        }
        // Escondida y sin nada por hacer.
        if hidden.load(Relaxed) && !left {
            let _ = unsafe { PostMessageW(Some(hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            return;
        }
        if unsafe { IsWindowVisible(hwnd()).as_bool() && !IsIconic(hwnd()).as_bool() } {
            let _ = unsafe { PostMessageW(Some(hwnd()), NEWS, WPARAM(0), LPARAM(0)) };
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Lo que falta, como se dice.
fn left(secs: f32) -> String {
    match secs as u64 {
        s @ 0..60 => say!("{} s", "{} s", s.max(1)),
        s @ 60..3600 => say!("{} min", "{} min", s.div_ceil(60)),
        s @ 3600..86_400 => say!("{} h {} min", "{} h {} min", s / 3600, s % 3600 / 60),
        _ => tr("más de un día", "more than a day").into(),
    }
}

fn reason(w: &Why) -> String {
    match w {
        Why::Link => tr("Ese enlace no sirve", "That link does not work").into(),
        Why::Page => tr("Es una página, no un archivo. Copia el enlace del botón de descarga.", "It is a page, not a file. Copy the link of the download button.").into(),
        Why::Gone => tr("El archivo ya no está ahí", "The file is no longer there").into(),
        Why::Denied => tr("El sitio pide entrar con tu cuenta: bájalo desde el navegador", "The site wants you signed in: download it in your browser").into(),
        Why::Server(c) => say!("El sitio falló ({c})", "The site failed ({c})"),
        Why::Net => tr("Se cortó la conexión", "The connection was lost").into(),
        Why::Cert => tr("El sitio no es seguro: su certificado no es válido", "The site is not safe: its certificate is not valid").into(),
        Why::Changed => tr("El archivo cambió en el sitio mientras bajaba", "The file changed on the site while downloading").into(),
        Why::Disk(t) => say!("No se pudo guardar: {t}", "It could not be saved: {t}"),
        Why::Stopped => tr("En pausa", "Paused").into(),
    }
}

impl Loads {
    fn add(&self, url: String) {
        let Some(dir) = find::known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads) else { return };
        let mut l = self.list.lock().unwrap();
        // El mismo enlace dos veces solo baja una.
        if let Some(r) = l.iter().find(|r| r.job.url == url && r.job.facts().state != State::Done) {
            r.job.again();
            return;
        }
        l.insert(0, Row::new(Job::new(url, dir)));
        // Las más viejas que ya terminaron se olvidan.
        while l.len() > KEPT && let Some(i) = l.iter().rposition(|r| r.job.facts().state == State::Done) {
            l.remove(i);
        }
        self.first.set(0);
    }

    fn begin(&self, win: &Win) {
        let url = fetch::link(&self.text.borrow());
        match url {
            Some(u) => {
                self.add(u);
                self.text.borrow_mut().clear();
            }
            None if self.text.borrow().trim().is_empty() => {}
            None => win.tell(tr("Eso no es un enlace.\n\nTiene que empezar por https:// o http://, y no llevar espacios.", "That is not a link.\n\nIt has to start with https:// or http:// and have no spaces.")),
        }
    }

    fn paste(&self, win: &Win) {
        let t: String = shell::pasted(win.hwnd).trim().chars().filter(|c| !c.is_control()).take(8000).collect();
        self.text.borrow_mut().push_str(&t);
    }

    fn row(&self, i: usize) -> Option<Arc<Row>> {
        self.list.lock().unwrap().get(i).cloned()
    }
}

impl Page for Loads {
    fn act(&self, act: Do, win: &Win) {
        let Do::Own(what, i) = act else { return };
        match what {
            START => self.begin(win),
            CLEAN => self.list.lock().unwrap().retain(|r| r.job.facts().state != State::Done),
            FOLDER => {
                if let Some(d) = find::known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads) {
                    finder::spawn(&[&d.to_string_lossy()]);
                }
            }
            _ => {
                let Some(r) = self.row(i) else { return };
                let f = r.job.facts();
                match what {
                    PAUSE if matches!(f.state, State::Going | State::Waiting) => {
                        if f.state == State::Going && !f.ranged && !win.sure(tr("¿Parar esta descarga?\n\nEste sitio no deja seguir desde donde iba: después empezará de cero.", "Stop this download?\n\nThis site cannot pick up where it was: it will start over.")) {
                            return;
                        }
                        r.job.pause();
                    }
                    PAUSE => {
                        r.held.store(false, Relaxed);
                        r.job.again();
                    }
                    SEE if f.path.exists() => _ = finder::spawn(&["--ver", &f.path.to_string_lossy()]),
                    SEE => win.tell(tr("El archivo ya no está donde quedó.\n\nSe movió, se borró o cambió de nombre.", "The file is no longer where it was saved.\n\nIt was moved, deleted or renamed.")),
                    DROP if f.state == State::Done || win.sure(&say!("¿Quitar “{}”?\n\nSe borra lo que ya había bajado.", "Remove “{}”?\n\nWhat was already downloaded is deleted.", f.name)) => {
                        self.list.lock().unwrap().retain(|x| !Arc::ptr_eq(x, &r));
                        r.job.pause();
                        std::thread::spawn(move || {
                            // Primero que suelte el archivo.
                            while r.job.facts().state == State::Going {
                                std::thread::sleep(Duration::from_millis(50));
                            }
                            r.job.forget();
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    fn key(&self, key: VIRTUAL_KEY, win: &Win) -> bool {
        match key {
            VK_RETURN => self.begin(win),
            VK_DELETE => self.text.borrow_mut().clear(),
            VK_ESCAPE if !self.text.borrow().is_empty() => self.text.borrow_mut().clear(),
            _ => return false,
        }
        true
    }

    fn typed(&self, c: char, win: &Win) {
        match c {
            '\u{8}' => _ = self.text.borrow_mut().pop(),
            // Ctrl + V.
            '\u{16}' => self.paste(win),
            c if !c.is_control() && self.text.borrow().len() < 8000 => self.text.borrow_mut().push(c),
            _ => {}
        }
    }

    fn wheel(&self, n: isize, _win: &Win) {
        self.first.set(self.first.get().saturating_add_signed(n.signum()));
    }

    /// Otro Dockito pidió la ventana, quizá con un enlace.
    fn told(&self, text: &str, _win: &Win) {
        self.hidden.store(false, Relaxed);
        if let Some(u) = fetch::link(text) {
            self.add(u);
        }
    }

    fn news(&self, win: &Win) {
        // Un enlace copiado aparece ya puesto al volver a la ventana. Solo se mira con ella delante.
        let seq = unsafe { GetClipboardSequenceNumber() };
        if unsafe { GetForegroundWindow() } == win.hwnd && self.seq.replace(seq) != seq {
            let free = self.text.borrow().is_empty() || *self.text.borrow() == *self.offered.borrow();
            if free && let Some(u) = fetch::link(&shell::pasted(win.hwnd)) && *self.offered.borrow() != u && !self.list.lock().unwrap().iter().any(|r| r.job.url == u) {
                self.offered.replace(u.clone());
                self.text.replace(u);
            }
        }
    }

    fn leave(&self, win: &Win) -> bool {
        let busy = self.list.lock().unwrap().iter().any(|r| matches!(r.job.facts().state, State::Going | State::Waiting) || r.held.load(Relaxed));
        if busy {
            self.hidden.store(true, Relaxed);
            let _ = unsafe { ShowWindow(win.hwnd, SW_HIDE) };
        }
        !busy
    }

    fn draw(&self, ui: &mut Ui, w: f32, h: f32) {
        ui.crown(tr("Descargas", "Downloads"), w / 2.0);
        // La casilla del enlace.
        let (x, y, go) = (16.0, TOP + 4.0, 110.0);
        let wide = w - 2.0 * x - go - 10.0;
        ui.fill(x, y, wide, 34.0, 11.0, ui.fg, 0.1);
        let text = self.text.borrow();
        ui.text("\u{e71b}", x + 18.0, y + 17.0, 0.5, 12.5, 400, ui.dim());
        let end = text.len();
        let typed = spot::Typed { text: &text, from: &text, to: &text[..end], note: "", caret: true };
        ui.typed(x + 34.0, y + 17.0, wide - 48.0, 13.5, &typed, tr("Pega aquí el enlace de un archivo", "Paste the link of a file here"));
        let hot = ui.zone(w - x - go, y, go, 34.0, Do::Own(START, 0));
        ui.fill(w - x - go, y, go, 34.0, 11.0, accent(), if hot { 0.85 } else { 1.0 });
        ui.text(tr("Descargar", "Download"), w - x - go / 2.0, y + 17.0, 0.5, 13.0, 600, 0xffffff);

        let all = self.list.lock().unwrap().clone();
        let (top, foot) = (y + 46.0, 44.0);
        let seen = ((h - top - foot) / LINE).max(1.0) as usize;
        self.first.set(self.first.get().min(all.len().saturating_sub(seen)));
        if all.is_empty() {
            ui.text("\u{e896}", w / 2.0, h / 2.0 - 10.0, 0.5, 34.0, 400, ui.dim());
            ui.text(tr("Copia un enlace y vuelve a esta ventana: ya estará puesto.", "Copy a link and come back to this window: it will be filled in."), w / 2.0, h / 2.0 + 32.0, 0.5, 13.0, 400, ui.dim());
        }
        for (i, r) in all.iter().enumerate().skip(self.first.get()).take(seen) {
            self.line(ui, r, i, top + (i - self.first.get()) as f32 * LINE, w);
        }
        ui.slip(w - 9.0, top, seen as f32 * LINE - 8.0, self.first.get(), all.len(), seen);
        ui.button(tr("Abrir la carpeta", "Open the folder"), x, h - 24.0, 130.0, ui.fg, Do::Own(FOLDER, 0));
        if all.iter().any(|r| r.job.facts().state == State::Done) {
            ui.button(tr("Quitar terminadas", "Clear finished"), w - x - 140.0, h - 24.0, 140.0, ui.fg, Do::Own(CLEAN, 0));
        }
    }
}

impl Loads {
    fn line(&self, ui: &mut Ui, r: &Row, i: usize, y: f32, w: f32) {
        let f = r.job.facts();
        let (x, got) = (16.0, r.job.got());
        let (glyph, rgb) = match f.state {
            State::Done => ("\u{e73e}", 0x30b158),
            State::Failed(_) => ("\u{e783}", 0xff453a),
            State::Paused => ("\u{e769}", 0xff9f0a),
            _ => ("\u{e896}", 0x0a84ff),
        };
        ui.plate(x, y, w - 2.0 * x, LINE - 8.0);
        ui.fill(x + 12.0, y + 12.0, 30.0, 30.0, 9.0, rgb, 1.0);
        ui.text(glyph, x + 27.0, y + 27.0, 0.5, 14.0, 400, 0xffffff);
        // Los botones, de derecha a izquierda.
        let mut at = w - x - 38.0;
        let small = |ui: &mut Ui, at: f32, g: &str, act: Do| {
            let hot = ui.zone(at, y + 13.0, 28.0, 28.0, act);
            ui.fill(at, y + 13.0, 28.0, 28.0, 14.0, ui.fg, if hot { 0.2 } else { 0.1 });
            ui.text(g, at + 14.0, y + 27.0, 0.5, 11.0, 400, ui.fg);
        };
        small(ui, at, "\u{e711}", Do::Own(DROP, i));
        at -= 34.0;
        match f.state {
            State::Done => small(ui, at, "\u{e838}", Do::Own(SEE, i)),
            State::Going | State::Waiting => small(ui, at, "\u{e769}", Do::Own(PAUSE, i)),
            _ => small(ui, at, "\u{e768}", Do::Own(PAUSE, i)),
        }
        let (tx, max) = (x + 54.0, at - x - 66.0);
        let size = f.size.map(query::bytes);
        let part = match &size { Some(s) => say!("{} de {s}", "{} of {s}", query::bytes(got)), None => query::bytes(got) };
        let note = match &f.state {
            _ if r.held.load(Relaxed) => say!("Espera a que cierres el juego · {part}", "Waiting for your game to end · {part}"),
            State::Waiting => tr("En fila", "In line").into(),
            State::Going if got == 0 => say!("Conectando con {}…", "Connecting to {}…", fetch::host(&r.job.url)),
            State::Going => {
                let v = r.speed.lock().unwrap().0;
                let more = f.size.filter(|_| v > 1.0).map(|s| s.saturating_sub(got) as f32 / v).map_or(String::new(), |s| say!(" · faltan {}", " · {} left", left(s)));
                format!("{part} · {}{more}", tasks::speed(v))
            }
            State::Paused => say!("En pausa · {part}", "Paused · {part}"),
            State::Done => format!("{} · {}", query::bytes(got), fetch::host(&r.job.url)),
            State::Failed(w) => reason(w),
        };
        let bar = matches!(f.state, State::Going | State::Paused | State::Waiting) && f.size.is_some_and(|s| s > 0);
        let (a, b) = if bar { (y + 15.0, y + 31.0) } else { (y + 19.0, y + 36.0) };
        ui.fit(&f.name, tx, a, 0.0, 13.5, 600, ui.fg, max);
        ui.fit(&note, tx, b, 0.0, 12.0, 400, ui.dim(), max);
        if bar {
            let k = (got as f32 / f.size.unwrap_or(1).max(1) as f32).clamp(0.0, 1.0);
            ui.fill(tx, y + 42.0, max, 4.0, 2.0, ui.fg, 0.14);
            ui.fill(tx, y + 42.0, max * k, 4.0, 2.0, if f.state == State::Paused { 0xff9f0a } else { accent() }, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_reads_well() {
        assert_eq!([0.2, 59.9, 61.0, 3600.0, 7320.0].map(left), ["1 s", "59 s", "2 min", "1 h 0 min", "2 h 2 min"]);
    }
}
