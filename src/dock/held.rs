//! Qué app está usando un archivo, cuando Windows dice que «está abierto en otro programa» y no dice en cuál. Lo
//! cuenta el Administrador de reinicio de Windows, el mismo que usan los instaladores; aquí solo se lee. Cerrar una
//! app siempre es un clic: se le pide como con su X, para que pregunte si hay algo sin guardar.

use super::{own::{self, NEWS, Page, Shape, TOP, Win}, settings::*, *};
use crate::swift;
use std::{cell::Cell, os::windows::fs::MetadataExt, path::Path, sync::{Arc, Mutex, atomic::AtomicBool}};
use windows::Win32::{Storage::FileSystem::*, System::RestartManager::{CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmCritical, RmExplorer, RmService}};

const W: f32 = 480.0;
const LINE: f32 = 56.0;
const SEEN: usize = 5;
/// De una carpeta se miran los primeros: a Windows le cuesta cada uno.
const MOST: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
struct Holder {
    path: String,
    /// Como la llama Windows, si no se puede ver su .exe.
    said: String,
    pids: Vec<u32>,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Con ventana: se le pide que se cierre y ella pregunta si hay algo sin guardar.
    Window,
    /// Sin ventana: cerrarla es terminarla.
    Hidden,
    /// De Windows, o de Dockito: no se toca.
    Keep,
}

/// Junta los procesos de una misma app. Los que no dejan ver su .exe quedan por nombre.
fn group(all: Vec<Holder>) -> Vec<Holder> {
    let mut out: Vec<Holder> = vec![];
    for h in all {
        let same = |o: &&mut Holder| if h.path.is_empty() { o.path.is_empty() && o.said == h.said } else { o.path.eq_ignore_ascii_case(&h.path) };
        match out.iter_mut().find(same) {
            Some(o) => {
                o.pids.extend(h.pids);
                o.kind = match (o.kind, h.kind) {
                    (Kind::Keep, _) | (_, Kind::Keep) => Kind::Keep,
                    (Kind::Window, _) | (_, Kind::Window) => Kind::Window,
                    _ => Kind::Hidden,
                };
            }
            None => out.push(h),
        }
    }
    out
}

crate::from_dll! { "rstrtmgr.dll",
    fn RmStartSession(session: *mut u32, flags: u32, key: PWSTR) -> WIN32_ERROR;
    fn RmRegisterResources(session: u32, files: u32, names: *const PCWSTR, apps: u32, app: *const std::ffi::c_void, services: u32, service: *const PCWSTR) -> WIN32_ERROR;
    fn RmGetList(session: u32, need: *mut u32, n: *mut u32, all: *mut RM_PROCESS_INFO, why: *mut u32) -> WIN32_ERROR;
    fn RmEndSession(session: u32) -> WIN32_ERROR;
}

/// Quién tiene abierto alguno de esos archivos.
fn holders(files: &[Vec<u16>]) -> Result<Vec<Holder>> {
    let (mut session, mut key) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
    unsafe {
        RmStartSession(&mut session, 0, PWSTR(key.as_mut_ptr())).ok_or(E_NOTIMPL)?.ok()?;
        let names: Vec<PCWSTR> = files.iter().map(|f| PCWSTR(f.as_ptr())).collect();
        let look = || -> Result<Vec<RM_PROCESS_INFO>> {
            RmRegisterResources(session, names.len() as u32, names.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()).ok_or(E_NOTIMPL)?.ok()?;
            let mut all = vec![];
            // Entre preguntar cuántos son y pedirlos se puede abrir otro.
            for _ in 0..5 {
                let (mut need, mut n, mut why) = (0, all.len() as u32, 0);
                let r = RmGetList(session, &mut need, &mut n, all.as_mut_ptr(), &mut why).ok_or(E_NOTIMPL)?;
                if r == ERROR_MORE_DATA {
                    all = vec![RM_PROCESS_INFO::default(); need as usize + 4];
                    continue;
                }
                r.ok()?;
                all.truncate(n as usize);
                return Ok(all);
            }
            Ok(vec![])
        };
        let all = look();
        let _ = RmEndSession(session);
        let me = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
        Ok(group(all?.iter().filter(|p| p.Process.dwProcessId != std::process::id()).map(|p| {
            let pid = p.Process.dwProcessId;
            let path = shell::exe_of_pid(pid).unwrap_or_default();
            let keep = [RmService, RmCritical, RmExplorer].contains(&p.ApplicationType) || path.to_lowercase() == me || shell::vital(pid);
            let kind = if keep { Kind::Keep } else if shell::windows_of(&[pid]).is_empty() { Kind::Hidden } else { Kind::Window };
            Holder { said: shell::text_of(&p.strAppName), path, pids: vec![pid], kind }
        }).collect()))
    }
}

/// Lo que hay que preguntar: el archivo, o los primeros de la carpeta. Y si quedaron sin mirar.
fn files(path: &Path) -> (Vec<Vec<u16>>, bool) {
    if !path.is_dir() {
        return (vec![wide(&path.to_string_lossy())], false);
    }
    let all = Mutex::new(vec![]);
    let stop = AtomicBool::new(false);
    swift::sweep(vec![(path.to_path_buf(), ())], false, &stop, |dir, ()| {
        let mut more = vec![];
        swift::each(dir, |name, d| {
            if d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                let mut all = all.lock().unwrap();
                all.push(wide(&dir.join(name).to_string_lossy()));
                stop.fetch_or(all.len() > MOST, std::sync::atomic::Ordering::Relaxed);
            } else if d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                more.push((dir.join(name), ()));
            }
            !stop.load(std::sync::atomic::Ordering::Relaxed)
        });
        more
    });
    let mut all = all.into_inner().unwrap();
    let cut = all.len() > MOST;
    all.truncate(MOST);
    (all, cut)
}

#[derive(Default)]
struct Look {
    /// `None` mientras se mira la primera vez.
    all: Option<Vec<Holder>>,
    error: String,
    cut: bool,
}

struct Held {
    name: String,
    place: String,
    folder: bool,
    icon: Option<Img>,
    look: Arc<Mutex<Look>>,
    /// Cómo se llama y el icono de cada app, por su ruta.
    faces: RefCell<HashMap<String, (String, Option<Img>)>>,
    /// A las que ya se les pidió cerrarse, y cuándo.
    asked: RefCell<Vec<(String, Instant)>>,
    first: Cell<usize>,
}

/// Lo que se mira: un archivo o carpeta del disco.
pub fn suits(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute() && p.parent().is_some() && p.symlink_metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_OFFLINE.0 == 0)
}

pub const VERB: &str = "quien";

/// Lo que dice el clic derecho, si está encendido y es algo que se pueda mirar.
pub fn word(cfg: &Config, path: &str) -> Option<(&'static str, &'static str)> {
    (cfg.finder_who && suits(path)).then(|| (VERB, tr("¿Qué app lo está usando?", "What app is using it?")))
}

pub fn open(path: &str) -> bool {
    super::finder::spawn(&["--quien", path])
}

/// `--finder --quien ruta`
pub fn run(path: &str) {
    let path = PathBuf::from(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let title = say!("Quién usa {name}", "What is using {name}");
    own::run(Shape { class: w!("DockitoQuien"), title, size: (W, TOP + 92.0 + SEEN as f32 * LINE + 58.0), min: None }, 0, |hwnd| {
        let look = Arc::new(Mutex::new(Look::default()));
        let (weak, at, from) = (Arc::downgrade(&look), hwnd.0 as isize, path.clone());
        std::thread::spawn(move || {
            let (all, cut) = files(&from);
            while let Some(look) = weak.upgrade() {
                let now = holders(&all);
                {
                    let mut l = look.lock().unwrap();
                    l.cut = cut;
                    l.error = now.as_ref().err().map(|e| e.message()).unwrap_or_default();
                    l.all = Some(now.unwrap_or_default());
                }
                let _ = unsafe { PostMessageW(Some(HWND(at as *mut _)), NEWS, WPARAM(0), LPARAM(0)) };
                std::thread::sleep(Duration::from_millis(1500));
            }
        });
        Rc::new(Held {
            icon: shell::icon(&path.to_string_lossy(), 96, true), folder: path.is_dir(), name,
            place: path.parent().map_or(String::new(), |p| p.to_string_lossy().into_owned()),
            look, faces: Default::default(), asked: Default::default(), first: Cell::new(0),
        })
    });
}

impl Held {
    fn called(&self, h: &Holder) -> String {
        self.faces.borrow().get(&h.path).map(|f| f.0.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| h.said.clone())
    }

    fn shut(&self, i: usize, win: &Win) {
        let Some(h) = self.look.lock().unwrap().all.as_ref().and_then(|a| a.get(i).cloned()) else { return };
        let name = self.called(&h);
        let again = self.asked.borrow().iter().any(|a| a.0 == h.path);
        let hard = h.kind == Kind::Hidden || again;
        let text = if hard {
            say!("¿Terminar {name}?\n\nSe cierra sin preguntar: lo que no hayas guardado en ella se pierde.", "End {name}?\n\nIt closes without asking: anything you have not saved in it is lost.")
        } else {
            say!("¿Cerrar {name}?\n\nSe cierra completa, con todo lo que tenga abierto. Si hay algo sin guardar, te debería preguntar; guárdalo antes si no estás seguro.", "Close {name}?\n\nThe whole app closes, with everything it has open. If something is not saved it should ask you; save it first if you are not sure.")
        };
        if !win.sure(&text) {
            return;
        }
        // Mientras se pensaba pudo cerrarse, y su número pasar a otra.
        let pids: Vec<u32> = h.pids.iter().copied().filter(|&p| shell::exe_of_pid(p).is_some_and(|e| e.eq_ignore_ascii_case(&h.path))).collect();
        let done = if hard { shell::end(&pids) } else { shell::ask_to_close(&pids) };
        if !done {
            return win.tell(&say!("Windows no dejó cerrar {name}. Suele pasar si se abrió como administrador.", "Windows did not let {name} be closed. This usually happens if it was opened as administrator."));
        }
        self.asked.borrow_mut().retain(|a| a.0 != h.path);
        self.asked.borrow_mut().push((h.path, Instant::now()));
    }
}

impl Page for Held {
    fn act(&self, act: Do, win: &Win) {
        if let Do::Hit(i) = act {
            self.shut(i, win);
        }
    }

    fn wheel(&self, n: isize, _win: &Win) {
        let all = self.look.lock().unwrap().all.as_ref().map_or(0, Vec::len);
        self.first.set(self.first.get().saturating_add_signed(n.signum()).min(all.saturating_sub(SEEN)));
    }

    fn news(&self, _win: &Win) {
        let l = self.look.lock().unwrap();
        for h in l.all.iter().flatten() {
            self.faces.borrow_mut().entry(h.path.clone()).or_insert_with(|| if h.path.is_empty() { Default::default() } else { (shell::name(&h.path), shell::icon(&h.path, 64, false)) });
        }
        self.asked.borrow_mut().retain(|a| l.all.iter().flatten().any(|h| h.path == a.0));
    }

    fn draw(&self, ui: &mut Ui, w: f32, h: f32) {
        let l = self.look.lock().unwrap();
        ui.crown(tr("Quién lo está usando", "What is using it"), w / 2.0);
        if let Some(i) = &self.icon {
            let r = ui.px(24.0, TOP + 6.0, 48.0, 48.0);
            ui.c.image(i, r, 1.0);
        }
        ui.fit(&self.name, 86.0, TOP + 21.0, 0.0, 15.0, 600, ui.fg, w - 110.0);
        ui.fit(&self.place, 86.0, TOP + 41.0, 0.0, 12.0, 400, ui.dim(), w - 110.0);
        let y = TOP + 72.0;
        let note = |ui: &mut Ui, glyph: &str, big: &str, small: &str| {
            let mid = y + SEEN as f32 * LINE / 2.0;
            ui.text(glyph, w / 2.0, mid - 42.0, 0.5, 30.0, 400, ui.dim());
            ui.text(big, w / 2.0, mid, 0.5, 15.0, 600, ui.fg);
            ui.text(small, w / 2.0, mid + 22.0, 0.5, 12.5, 400, ui.dim());
        };
        match &l.all {
            None => note(ui, "\u{e721}", tr("Buscando…", "Looking…"), ""),
            _ if !l.error.is_empty() => note(ui, "\u{e783}", tr("Windows no dejó mirarlo", "Windows did not allow a look"), l.error.trim()),
            Some(all) if all.is_empty() => note(ui, "\u{e930}", tr("Ninguna app lo está usando", "No app is using it"), tr("Ya lo puedes mover, renombrar o borrar.", "You can move, rename or delete it now.")),
            Some(all) => {
                let first = self.first.get().min(all.len().saturating_sub(SEEN));
                ui.plate(16.0, y, w - 32.0, all.len().min(SEEN) as f32 * LINE);
                for (n, one) in all.iter().enumerate().skip(first).take(SEEN) {
                    let top = y + (n - first) as f32 * LINE;
                    let cy = top + LINE / 2.0;
                    if n > first {
                        ui.fill(32.0, top, w - 64.0, 1.0 / ui.s, 0.0, ui.fg, 0.12);
                    }
                    match self.faces.borrow().get(&one.path).and_then(|f| f.1.as_ref()) {
                        Some(i) => {
                            let r = ui.px(30.0, cy - 16.0, 32.0, 32.0);
                            ui.c.image(i, r, 1.0);
                        }
                        None => ui.text("\u{e7ac}", 46.0, cy, 0.5, 20.0, 400, ui.dim()),
                    }
                    let wait = self.asked.borrow().iter().find(|a| a.0 == one.path).map(|a| a.1.elapsed());
                    let under = match (one.kind, wait) {
                        (Kind::Keep, _) => tr("De Windows o de Dockito: no se cierra desde aquí", "Part of Windows or Dockito: not closed from here"),
                        (_, Some(t)) if t.as_secs() < 5 => tr("Cerrando…", "Closing…"),
                        (_, Some(_)) => tr("Sigue abierta: mira si te está preguntando algo", "Still open: check if it is asking you something"),
                        (Kind::Window, _) => tr("Guarda lo que tengas en ella antes de cerrarla", "Save your work in it before closing it"),
                        (Kind::Hidden, _) => tr("Sin ventana. Lo que no haya guardado se pierde", "No window. Anything not saved is lost"),
                    };
                    ui.fit(&self.called(one), 76.0, cy - 9.0, 0.0, 14.0, 400, ui.fg, w - 210.0);
                    ui.fit(under, 76.0, cy + 10.0, 0.0, 11.5, 400, ui.dim(), w - 200.0);
                    if one.kind != Kind::Keep && wait.is_none_or(|t| t.as_secs() >= 5) {
                        let word = if wait.is_some() || one.kind == Kind::Hidden { tr("Terminar", "End") } else { tr("Cerrar", "Close") };
                        ui.button(word, w - 32.0 - 84.0, cy, 84.0, 0xff453a, Do::Hit(n));
                    }
                }
            }
        }
        let foot = if l.cut {
            say!("Se miraron los primeros {MOST} archivos de la carpeta.", "Only the first {MOST} files in the folder were checked.")
        } else if self.folder {
            tr("Una terminal que esté parada en esta carpeta no aparece: Windows no lo informa.", "A terminal sitting in this folder does not show up: Windows does not report it.").into()
        } else {
            tr("Se actualiza solo.", "It updates by itself.").into()
        };
        ui.fit(&foot, w / 2.0, h - 22.0, 0.5, 11.5, 400, ui.dim(), w - 32.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_app_is_one_row() {
        let h = |path: &str, said: &str, pid, kind| Holder { path: path.into(), said: said.into(), pids: vec![pid], kind };
        let all = group(vec![h(r"C:\W.exe", "Word", 1, Kind::Hidden), h(r"c:\w.EXE", "Word", 2, Kind::Window), h("", "Antivirus", 3, Kind::Keep), h("", "Otro", 4, Kind::Hidden)]);
        assert_eq!(all.iter().map(|h| (h.pids.clone(), h.kind)).collect::<Vec<_>>(), [(vec![1, 2], Kind::Window), (vec![3], Kind::Keep), (vec![4], Kind::Hidden)]);
    }

    /// Para verla: con apps de mentira.
    #[test]
    #[ignore]
    fn on_a_desktop() {
        own::run(Shape { class: w!("DockitoQuien"), title: "Quién usa informe.docx".into(), size: (W, TOP + 92.0 + SEEN as f32 * LINE + 58.0), min: None }, 0, |_| {
            let h = |said: &str, pid, kind| Holder { path: format!("C:\\{said}.exe"), said: said.into(), pids: vec![pid], kind };
            let all = vec![h("Microsoft Word", 1, Kind::Window), h("OneDrive", 2, Kind::Hidden), h("Explorador de Windows", 3, Kind::Keep), h("Adobe Acrobat", 4, Kind::Window)];
            let asked = vec![(all[3].path.clone(), Instant::now() - Duration::from_secs(9))];
            Rc::new(Held { name: "informe final.docx".into(), place: r"C:\Users\yo\Documentos".into(), folder: false, icon: None, look: Arc::new(Mutex::new(Look { all: Some(all), ..Default::default() })), faces: Default::default(), asked: RefCell::new(asked), first: Cell::new(0) })
        });
    }

    #[test]
    fn a_folder_gives_its_files() {
        let dir = std::env::temp_dir().join(format!("dockito-quien-{}", std::process::id()));
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("uno.txt"), "x").unwrap();
        fs::write(dir.join("a").join("dos.txt"), "x").unwrap();
        assert_eq!((files(&dir).0.len(), files(&dir).1, files(&dir.join("uno.txt")).0.len()), (2, false, 1));
        let _ = fs::remove_dir_all(dir);
    }
}
