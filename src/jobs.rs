//! Actividades en vivo: las copias, descargas e instalaciones que están pasando, para el notch.
//!
//! Un hilo mira una vez por segundo lo que Windows deja ver, sin tocar nada: el título de la ventana
//! de copia (trae el porcentaje), lo que crece en Descargas y las apps nuevas. Los navegadores no
//! comparten cuánto falta: de una descarga se sabe cuánto lleva y a qué velocidad.

use crate::{find, lang::tr, query, shell, space};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, Weak}, time::{Duration, Instant, SystemTime}};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE}},
        UI::{Accessibility::*, Shell::FOLDERID_Downloads, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Copy,
    Download,
    Install,
    /// Alguien ve la pantalla desde el celular.
    Seen,
    /// La transformación (ver `dock::change`).
    Change,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Job {
    pub kind: Kind,
    pub name: String,
    pub note: String,
    /// De 0 a 1, si se sabe.
    pub part: Option<f32>,
    pub done: bool,
    /// Su ventana, o el archivo.
    pub window: isize,
    pub path: String,
}

/// Lo terminado se queda un momento a la vista.
const LINGER: Duration = Duration::from_secs(8);
/// Sin crecer en este tiempo, está en pausa o quedó abandonada.
const STILL: Duration = Duration::from_secs(8);

/// Mientras exista, un hilo está mirando.
pub struct Watch(Arc<Mutex<Vec<Job>>>);

impl Watch {
    pub fn new() -> Self {
        let list = Arc::new(Mutex::new(vec![]));
        let weak = Arc::downgrade(&list);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            look(&weak);
            unsafe { CoUninitialize() };
        });
        Self(list)
    }

    pub fn list(&self) -> Vec<Job> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn look(out: &Weak<Mutex<Vec<Job>>>) {
    let (mut copies, mut loads, mut apps) = (Copies::default(), Loads::new(find::known_folder(&FOLDERID_Downloads)), Apps::new());
    let mut done: Vec<(Job, Instant)> = vec![];
    while out.strong_count() > 0 {
        let mut ended = vec![];
        let mut now = copies.look(&mut ended);
        now.extend(loads.look(&mut ended));
        now.extend(apps.look(&mut ended));
        done.extend(ended.into_iter().map(|j| (Job { part: Some(1.0), done: true, ..j }, Instant::now())));
        done.retain(|d| d.1.elapsed() < LINGER);
        // Lo que acaba de terminar va primero.
        now.splice(0..0, done.iter().rev().map(|d| d.0.clone()));
        let busy = !now.is_empty();
        let Some(list) = out.upgrade() else { return };
        *list.lock().unwrap_or_else(|e| e.into_inner()) = now;
        drop(list);
        std::thread::sleep(Duration::from_millis(if busy { 1000 } else { 2000 }));
    }
}

/// "45% complete", "45 % completado": el número que va antes del signo, o después en otros idiomas.
fn percent(title: &str) -> Option<f32> {
    let at = title.find('%')?;
    let (before, after) = (title[..at].trim_end(), title[at + 1..].trim_start());
    let start = before.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    let digits = if start < before.len() { &before[start..] } else { &after[..after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len())] };
    digits.parse::<f32>().ok().filter(|v| *v <= 100.0).map(|v| v / 100.0)
}

#[derive(Default)]
struct Copies(HashMap<isize, Job>);

impl Copies {
    fn look(&mut self, ended: &mut Vec<Job>) -> Vec<Job> {
        let (mut h, mut seen) = (HWND::default(), vec![]);
        while let Ok(next) = unsafe { FindWindowExW(None, Some(h), w!("OperationStatusWindow"), None) } {
            h = next;
            let id = h.0 as isize;
            let Some(part) = percent(&shell::title(h)).filter(|_| unsafe { IsWindowVisible(h) }.as_bool()) else { continue };
            let job = self.0.entry(id).or_insert_with(|| Job { kind: Kind::Copy, name: about(h).unwrap_or_else(|| tr("Copiando archivos", "Copying files").into()), note: String::new(), part: None, done: false, window: id, path: String::new() });
            job.part = Some(part);
            seen.push(id);
        }
        // Cancelada o terminada, su ventana se va igual: solo casi al final se da por hecha.
        ended.extend(self.0.iter().filter(|(id, j)| !seen.contains(id) && j.part.is_some_and(|p| p >= 0.9)).map(|(_, j)| j.clone()));
        self.0.retain(|id, _| seen.contains(id));
        let mut all: Vec<_> = self.0.values().cloned().collect();
        all.sort_by_key(|j| j.window);
        all
    }
}

/// "Copiando 3 elementos de" queda en "Copiando 3 elementos": el origen va aparte, en un enlace.
fn brief(t: &str) -> Option<String> {
    let words: Vec<_> = t.split_whitespace().collect();
    let n = words.iter().position(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    (words.len() > 1 && !t.contains('%')).then(|| words[..words.len().min(n + 2)].join(" "))
}

/// Lo que dice su ventana.
fn about(h: HWND) -> Option<String> {
    unsafe {
        let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let all = auto.ElementFromHandle(h).ok()?.FindAll(TreeScope_Descendants, &auto.CreateTrueCondition().ok()?).ok()?;
        (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()?.CurrentName().ok()).find_map(|n| brief(&n.to_string()))
    }
}

/// El nombre que tendrá, si es una descarga a medias.
fn partial(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    ["crdownload", "part", "partial", "opdownload", "download"].contains(&&*ext.to_ascii_lowercase()).then_some(stem)
}

struct Load {
    size: u64,
    at: Instant,
    /// La última vez que creció; nada mientras no lo haya hecho.
    grew: Option<Instant>,
    speed: f32,
}

struct Loads {
    dir: Option<PathBuf>,
    /// La carpeta solo se vuelve a leer si algo entró, salió o cambió de nombre.
    stamp: Option<SystemTime>,
    all: HashMap<PathBuf, Load>,
    /// Las que ya se contaron, con su fecha: cancelar otra no las vuelve a contar.
    told: HashSet<(PathBuf, Option<SystemTime>)>,
}

impl Loads {
    fn new(dir: Option<PathBuf>) -> Self {
        Self { dir, stamp: None, all: HashMap::new(), told: HashSet::new() }
    }

    fn look(&mut self, ended: &mut Vec<Job>) -> Vec<Job> {
        let Some(dir) = &self.dir else { return vec![] };
        let stamp = fs::metadata(dir).and_then(|m| m.modified()).ok();
        if stamp != self.stamp {
            // Recién cambiada, algo más pudo entrar en el mismo instante: se vuelve a leer.
            self.stamp = stamp.filter(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(1)));
            self.scan(ended);
        }
        let mut out = vec![];
        for (path, l) in &mut self.all {
            // Así, y no al leer la carpeta: lo que sigue abierto allí sale con el tamaño viejo.
            let Ok(size) = fs::metadata(path).map(|m| m.len()) else { continue };
            let secs = l.at.elapsed().as_secs_f32().max(0.001);
            let speed = size.saturating_sub(l.size) as f32 / secs;
            if size > l.size {
                l.speed = if l.grew.is_some() { l.speed * 0.6 + speed * 0.4 } else { speed };
                l.grew = Some(Instant::now());
            }
            (l.size, l.at) = (size, Instant::now());
            if l.grew.is_some_and(|g| g.elapsed() < STILL) {
                out.push(Self::job(path, &format!("{} · {}/s", query::bytes(size), query::bytes(l.speed as u64))));
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    fn scan(&mut self, ended: &mut Vec<Job>) {
        let Some(files) = self.dir.as_ref().and_then(|d| fs::read_dir(d).ok()) else { return };
        let (mut half, mut whole) = (vec![], vec![]);
        for f in files.flatten() {
            let path = f.path();
            if partial(&f.file_name().to_string_lossy()).is_some() { half.push(path) } else { whole.push(path) }
        }
        let gone: Vec<_> = self.all.keys().filter(|p| !half.contains(p)).cloned().collect();
        half.retain(|p| !self.all.contains_key(p));
        for old in gone {
            let l = self.all.remove(&old).unwrap();
            let len = |p: &PathBuf| fs::metadata(p).map_or(0, |m| m.len());
            // Chrome empieza con un nombre provisional y luego le pone el suyo.
            if let Some(i) = half.iter().position(|p| l.size > 0 && len(p) >= l.size) {
                self.all.insert(half.swap_remove(i), l);
            } else if l.grew.is_some() {
                let fresh = |p: &&PathBuf| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() >= l.size && [m.modified(), m.created()].into_iter().flatten().any(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(20))));
                let stem = old.file_name().and_then(|n| n.to_str()).and_then(partial).unwrap_or_default();
                let dated = |p: &PathBuf| (p.clone(), fs::metadata(p).and_then(|m| m.modified()).ok());
                // Si no está el archivo entero, se canceló.
                if let Some(p) = whole.iter().filter(fresh).filter(|p| !self.told.contains(&dated(p))).max_by_key(|p| p.file_name().is_some_and(|n| n == stem)) {
                    self.told.insert(dated(p));
                    ended.push(Self::job(p, &say!("Descargado, {}", "Downloaded, {}", query::bytes(len(p)))));
                }
            }
        }
        for p in half {
            // Con lo que ya tenía: una abandonada hace días no cuenta como que acaba de crecer.
            let size = fs::metadata(&p).map_or(0, |m| m.len());
            self.all.insert(p, Load { size, at: Instant::now(), grew: None, speed: 0.0 });
        }
    }

    fn job(path: &Path, note: &str) -> Job {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = match partial(&name) {
            // "Sin confirmar 1234": todavía no tiene nombre.
            Some(stem) if !stem.contains('.') => tr("Descarga", "Download").into(),
            Some(stem) => stem.to_string(),
            None => name.into_owned(),
        };
        Job { kind: Kind::Download, name, note: note.into(), part: None, done: false, window: 0, path: path.to_string_lossy().into_owned() }
    }
}

struct Apps {
    count: u32,
    known: HashSet<String>,
    /// Un instalador tarda en escribir todos sus datos: se vuelve a mirar unas veces más.
    again: u32,
    busy: bool,
}

impl Apps {
    fn new() -> Self {
        Self { count: space::installed(), known: space::programs().into_iter().map(|p| p.name).collect(), again: 0, busy: false }
    }

    fn look(&mut self, ended: &mut Vec<Job>) -> Vec<Job> {
        let job = |name: String, note: &str| Job { kind: Kind::Install, name, note: note.into(), part: None, done: false, window: 0, path: String::new() };
        // Solo se mira si existe: tomarlo haría fallar a otro instalador.
        let busy = match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Global\\_MSIExecute")) } {
            Ok(h) => { let _ = unsafe { CloseHandle(h) }; true }
            Err(e) => e.code() == E_ACCESSDENIED,
        };
        // Al cambiar una versión por otra quedan las mismas.
        let count = space::installed();
        if count != self.count || self.busy && !busy {
            (self.count, self.again) = (count, 5);
        }
        self.busy = busy;
        if self.again > 0 {
            self.again -= 1;
            let now: HashSet<String> = space::programs().into_iter().map(|p| p.name).collect();
            ended.extend(now.difference(&self.known).map(|n| job(n.clone(), tr("Quedó instalada", "Installed"))));
            self.known = now;
        }
        if busy { vec![job(tr("Instalando un programa", "Installing a program").into(), "Windows Installer")] } else { vec![] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_titles() {
        assert_eq!(brief("Copying 1 item from").as_deref(), Some("Copying 1 item"));
        assert_eq!(brief("Moviendo 1.234 elementos de").as_deref(), Some("Moviendo 1.234 elementos"));
        assert_eq!((brief("45% complete"), brief("Nombre: x")), (None, None));
        assert_eq!(percent("45% complete"), Some(0.45));
        assert_eq!(percent("Paused - 7 % completado"), Some(0.07));
        assert_eq!(percent("已完成 100%"), Some(1.0));
        assert_eq!(percent("%30 tamamlandı"), Some(0.3));
        assert_eq!((percent("Copiando"), percent("%"), percent("999%")), (None, None, None));
    }

    #[test]
    fn a_download_from_start_to_end() {
        let dir = std::env::temp_dir().join(format!("dockito-bajadas-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("vieja.zip.crdownload"), [0; 50]).unwrap();
        fs::write(dir.join("otra.txt"), "x").unwrap();
        let (mut l, mut ended) = (Loads::new(Some(dir.clone())), vec![]);
        assert!(l.look(&mut ended).is_empty(), "una abandonada no sale");
        let step = |l: &mut Loads, ended: &mut Vec<Job>| { std::thread::sleep(Duration::from_millis(30)); l.look(ended) };
        let first = dir.join("Sin confirmar 12.crdownload");
        fs::write(&first, [0; 100]).unwrap();
        step(&mut l, &mut ended);
        fs::write(&first, [0; 5000]).unwrap();
        let now = step(&mut l, &mut ended);
        assert_eq!((now.len(), &*now[0].name == tr("Descarga", "Download")), (1, true));
        let second = dir.join("peli.mp4.crdownload");
        fs::rename(&first, &second).unwrap();
        fs::write(&second, [0; 9000]).unwrap();
        let now = step(&mut l, &mut ended);
        assert_eq!((now.len(), &*now[0].name), (1, "peli.mp4"));
        fs::rename(&second, dir.join("peli.mp4")).unwrap();
        assert!(step(&mut l, &mut ended).is_empty());
        assert_eq!((ended.len(), &*ended[0].name), (1, "peli.mp4"));
        // Cancelada: no se da por terminada.
        fs::write(&first, [0; 10]).unwrap();
        step(&mut l, &mut ended);
        fs::write(&first, [0; 60_000]).unwrap();
        assert_eq!(step(&mut l, &mut ended).len(), 1);
        fs::remove_file(&first).unwrap();
        assert!(step(&mut l, &mut ended).is_empty() && ended.len() == 1);
        // Tampoco si es más chica que la que acaba de terminar, que ya se contó.
        fs::write(&first, [0; 10]).unwrap();
        step(&mut l, &mut ended);
        fs::write(&first, [0; 200]).unwrap();
        assert_eq!(step(&mut l, &mut ended).len(), 1);
        fs::remove_file(&first).unwrap();
        assert!(step(&mut l, &mut ended).is_empty() && ended.len() == 1, "la de antes no vuelve a salir");
        let _ = fs::remove_dir_all(&dir);
    }
}
