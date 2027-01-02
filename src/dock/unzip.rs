//! La ventanita que abre un RAR, un 7z o un TAR para Finder: mira qué trae, pregunta si es mucho, lo saca con su avance
//! y le dice a Finder a dónde ir. Es un proceso aparte a propósito: si un archivo dañado la tumba, Finder sigue.

use super::{finder, own::{self, NEWS, Page, Shape, TOP, Win}, settings::*, *};
use crate::{query, unpack::{self, Progress, Sum, Why}};
use std::{hash::{DefaultHasher, Hash, Hasher}, path::Path, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc::channel}};
use windows::Win32::System::{DataExchange::COPYDATASTRUCT, JobObjects::*, Threading::GetCurrentProcess};

/// Lo que se le dice a Finder: ve a esta carpeta.
pub const GO: usize = 2;
const W: f32 = 440.0;
const H: f32 = 190.0;

enum Step {
    Looking,
    /// Es mucho, o no se sabe cuánto: decide el usuario.
    Doubt(Sum),
    Going(Sum),
    Done,
    Failed(Why),
}

struct Task {
    from: PathBuf,
    /// La carpeta que se ve al final.
    to: PathBuf,
    back: HWND,
    here: bool,
    step: Mutex<Step>,
    go: Progress,
    yes: AtomicBool,
}

unsafe impl Send for Task {}
unsafe impl Sync for Task {}

/// Dos gigas de memoria como mucho: algunos piden un diccionario absurdo solo para tumbar el PC.
fn fence() {
    unsafe {
        let Ok(job) = CreateJobObjectW(None, None) else { return };
        let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        l.ProcessMemoryLimit = 2 << 30;
        let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32);
        let _ = AssignProcessToJobObject(job, GetCurrentProcess());
    }
}

/// `--finder --abre ruta ventana [aqui]`
pub fn run(path: &str, back: &str, here: bool) {
    fence();
    let from = PathBuf::from(path);
    let back = HWND(back.parse::<isize>().unwrap_or_default() as *mut _);
    let name = unpack::stem(&from.file_name().unwrap_or_default().to_string_lossy());
    let to = if here {
        let Some(dir) = from.parent() else { return };
        let Some(to) = (1..1000).map(|i| dir.join(if i == 1 { name.clone() } else { format!("{name} ({i})") })).find(|p| !p.exists()) else { return };
        to
    } else {
        // El mismo archivo, sin cambios, se reconoce la próxima vez.
        let mut h = DefaultHasher::new();
        let meta = fs::metadata(&from).ok();
        (&from, meta.as_ref().map(|m| m.len()), meta.as_ref().and_then(|m| m.modified().ok())).hash(&mut h);
        unpack::house().join(format!("{:016x}", h.finish())).join(name)
    };
    let t = Arc::new(Task { from, to, back, here, step: Mutex::new(Step::Looking), go: Default::default(), yes: Default::default() });
    if !here && t.to.parent().is_some_and(|p| p.join("listo").exists()) && t.to.is_dir() {
        return t.finish();
    }
    let (tx, rx) = channel();
    let mine = t.clone();
    std::thread::spawn(move || {
        mine.work();
        let _ = tx.send(());
        // La ventana, si llegó a salir.
        tell_window();
    });
    // Los pequeños se abren sin que se alcance a ver nada.
    let _ = rx.recv_timeout(Duration::from_millis(600));
    if matches!(*t.step.lock().unwrap(), Step::Done) {
        return t.finish();
    }
    let title = say!("Abriendo {}", "Opening {}", t.name());
    own::run(Shape { class: CLASS, title, size: (W, H), min: None }, 120, |_| Rc::new(Sheet(t.clone())));
}

const CLASS: PCWSTR = w!("DockitoAbre");

fn tell_window() {
    if let Some(h) = own::find(CLASS) {
        let _ = unsafe { PostMessageW(Some(h), NEWS, WPARAM(0), LPARAM(0)) };
    }
}

impl Task {
    fn name(&self) -> String {
        self.from.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn set(&self, s: Step) {
        *self.step.lock().unwrap() = s;
    }

    fn work(&self) {
        let sum = match unpack::list(&self.from) {
            Ok(s) => s,
            Err(e) => return self.set(Step::Failed(e)),
        };
        let packed: u64 = unpack::volumes(&self.from).iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
        // Si no dice cuánto trae, un tope: lo que se acepta sin preguntar o, tras el sí, lo que quepa en el disco.
        let most = if sum.vague { unpack::QUIET } else { sum.bytes };
        let mut free = 0u64;
        let drive = self.to.ancestors().find(|p| p.exists()).unwrap_or(Path::new("C:\\")).to_string_lossy().into_owned();
        let _ = unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(PCWSTR(wide(&drive).as_ptr()), Some(&mut free), None, None) };
        // Que a Windows le quede algo de aire.
        let room = free.saturating_sub(1 << 30);
        if sum.bytes > room {
            return self.set(Step::Failed(Why::Full(say!("Ocupa {} y solo quedan {}.", "It takes {} and only {} are left.", query::bytes(sum.bytes), query::bytes(free)))));
        }
        let doubt = unpack::doubt(&sum, packed);
        let most = if doubt && sum.vague { room } else { most.min(room) };
        let sum = if doubt {
            self.set(Step::Doubt(Sum { ..sum }));
            tell_window();
            while !self.yes.load(Relaxed) {
                if self.go.stop.load(Relaxed) {
                    return self.set(Step::Failed(Why::Stopped));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            sum
        } else {
            sum
        };
        self.set(Step::Going(sum));
        let house = self.to.parent().filter(|_| !self.here);
        if let Some(h) = house {
            // Uno que quedó a medias.
            let _ = fs::remove_dir_all(h);
        }
        match unpack::open(&self.from, &self.to, most, &self.go) {
            Ok(()) => {
                if let Some(h) = house {
                    let _ = fs::write(h.join("origen"), self.from.to_string_lossy().as_bytes());
                    let _ = fs::write(h.join("listo"), "");
                }
                self.set(Step::Done);
            }
            Err(e) => {
                // La carpeta la creó este proceso hace un momento: no hay nada de nadie más.
                let _ = fs::remove_dir_all(house.unwrap_or(&self.to));
                self.set(Step::Failed(e));
            }
        }
    }

    fn finish(&self) {
        let n = self.go.skipped.load(Relaxed);
        if n > 0 {
            ask(None, &say!("Sin sacar de {}: {n}.\n\nEran enlaces o querían quedar fuera de su carpeta, y eso no es seguro.", "Left out of {}: {n}.\n\nThey were links or wanted to land outside their folder, which is not safe.", self.name()), MB_OK | MB_ICONWARNING);
        }
        if self.here {
            return;
        }
        let path = self.to.to_string_lossy().into_owned();
        let text = wide(&path);
        let d = COPYDATASTRUCT { dwData: GO, cbData: text.len() as u32 * 2, lpData: text.as_ptr() as *mut _ };
        let mut taken = 0;
        unsafe { SendMessageTimeoutW(self.back, WM_COPYDATA, WPARAM(0), LPARAM(&raw const d as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut taken)) };
        if taken != 1 {
            finder::spawn(&[&path]);
        }
    }
}

struct Sheet(Arc<Task>);

impl Page for Sheet {
    fn act(&self, act: Do, win: &Win) {
        match act {
            Do::Hit(0) => {
                self.0.yes.store(true, Relaxed);
            }
            Do::Hit(1) => win.close(),
            // Con el programa que tenga ese tipo de archivo.
            Do::Hit(_) => {
                shell::open(&self.0.from.to_string_lossy(), "");
                win.close();
            }
            _ => {}
        }
    }

    fn leave(&self, _win: &Win) -> bool {
        self.0.go.stop.store(true, Relaxed);
        let over = || matches!(*self.0.step.lock().unwrap(), Step::Done | Step::Failed(_));
        // Que alcance a borrar lo que dejó a medias.
        (0..40).take_while(|_| !over()).for_each(|_| std::thread::sleep(Duration::from_millis(50)));
        true
    }

    fn tick(&self, win: &Win) {
        win.redraw();
    }

    fn news(&self, win: &Win) {
        if matches!(*self.0.step.lock().unwrap(), Step::Done) {
            let _ = unsafe { ShowWindow(win.hwnd, SW_HIDE) };
            self.0.finish();
            win.close();
        }
    }

    fn draw(&self, ui: &mut Ui, w: f32, h: f32) {
        let t = &self.0;
        ui.crown(if t.here { tr("Extraer", "Extract") } else { tr("Abrir comprimido", "Open archive") }, w / 2.0);
        ui.fit(&t.name(), w / 2.0, TOP + 20.0, 0.5, 15.0, 600, ui.fg, w - 48.0);
        let (y, cy) = (TOP + 46.0, h - 30.0);
        let line = |ui: &mut Ui, a: &str, b: &str| {
            ui.fit(a, w / 2.0, y, 0.5, 13.0, 400, ui.fg, w - 40.0);
            ui.fit(b, w / 2.0, y + 19.0, 0.5, 12.0, 400, ui.dim(), w - 40.0);
        };
        match &*t.step.lock().unwrap() {
            Step::Looking | Step::Done => line(ui, tr("Mirando qué trae…", "Looking inside…"), ""),
            Step::Doubt(s) => {
                let n = query::grouped(s.files);
                let a = if s.vague { say!("Archivos: {n}. No dice cuánto ocupan.", "Files: {n}. It does not say how big they are.") } else { say!("Archivos: {n}. Abierto ocupa {}.", "Files: {n}. Once open it takes {}.", query::bytes(s.bytes)) };
                line(ui, &a, tr("Es mucho. Ábrelo solo si sabes de dónde viene.", "That is a lot. Open it only if you know where it comes from."));
                ui.button(tr("Abrirlo", "Open it"), w / 2.0 + 6.0, cy, 120.0, ui.fg, Do::Hit(0));
                ui.button(tr("Cancelar", "Cancel"), w / 2.0 - 126.0, cy, 120.0, ui.fg, Do::Hit(1));
            }
            Step::Going(s) => {
                let (n, b) = (t.go.files.load(Relaxed), t.go.bytes.load(Relaxed));
                line(ui, &say!("Sacando {} de {}", "Extracting {} of {}", query::grouped(n.min(s.files)), query::grouped(s.files)), &if s.vague { query::bytes(b) } else { say!("{} de {}", "{} of {}", query::bytes(b), query::bytes(s.bytes)) });
                let part = if s.vague || s.bytes == 0 { n as f32 / s.files.max(1) as f32 } else { b as f32 / s.bytes as f32 };
                ui.fill(40.0, y + 38.0, w - 80.0, 5.0, 2.5, ui.fg, 0.14);
                ui.fill(40.0, y + 38.0, (w - 80.0) * part.clamp(0.0, 1.0), 5.0, 2.5, accent(), 1.0);
                ui.button(tr("Cancelar", "Cancel"), w / 2.0 - 60.0, cy, 120.0, ui.fg, Do::Hit(1));
            }
            Step::Failed(e) => {
                let (a, b) = match e {
                    Why::Unable => (tr("Este Windows no trae cómo abrirlo", "This Windows cannot open it").into(), tr("Con Windows al día casi siempre se puede.", "An up-to-date Windows usually can.").to_string()),
                    Why::Locked => (tr("Tiene contraseña", "It has a password").into(), tr("Windows no abre los que la tienen: usa el programa con que se hizo.", "Windows does not open those: use the program it was made with.").into()),
                    Why::Broken(t) => (tr("Está dañado, o Windows no conoce ese tipo", "It is damaged, or Windows does not know that type").into(), t.chars().take(90).collect()),
                    Why::Bomb => (tr("Se detuvo: trae más de lo que dice", "Stopped: it holds more than it says").into(), tr("Puede ser un archivo hecho para llenar el disco. Lo que salió se borró.", "It may be made to fill the disk. What came out was deleted.").into()),
                    Why::Full(t) => (tr("No se pudo escribir en el disco", "It could not be written to the disk").to_string(), t.chars().take(90).collect()),
                    Why::Stopped => (tr("Cancelado", "Cancelled").into(), String::new()),
                };
                line(ui, &a, &b);
                ui.button(tr("Abrir con otra app", "Open with another app"), w / 2.0 - 156.0, cy, 150.0, ui.fg, Do::Hit(2));
                ui.button(tr("Cerrar", "Close"), w / 2.0 + 6.0, cy, 150.0, ui.fg, Do::Hit(1));
            }
        }
    }
}
