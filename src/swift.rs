//! Lo rápido del Finder: copiar muchos archivos a la vez y buscar por nombre recorriendo el disco con
//! varios hilos. Lo raro (choques de nombres, enlaces, discos de los que giran) se le deja a Windows.

use crate::{query, shell::wide};
use std::{
    collections::VecDeque, fs, os::windows::fs::MetadataExt, path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering::Relaxed}, mpsc::SyncSender},
};
use windows::{
    Win32::{
        Foundation::*, Storage::FileSystem::*,
        System::{Com::*, IO::DeviceIoControl, Ioctl::*, Threading::*},
        UI::Shell::*,
    },
    core::*,
};

/// Con menos no se nota, y así Ctrl + Z de Windows sigue sirviendo para lo de todos los días.
const MANY: usize = 100;
const HANDS: usize = 8;

/// Lo que hay que hacer para copiar, ya mirado.
pub struct Plan {
    dirs: Vec<(PathBuf, PathBuf)>,
    files: Vec<(PathBuf, PathBuf)>,
    bytes: u64,
    /// Cuántos a la vez.
    hands: usize,
    /// Son pocos: se cuenta lo que pesan, y se anota lo hecho para poder deshacerlo.
    small: bool,
}

#[derive(Default)]
pub struct Copy {
    /// Cero mientras se mira qué hay.
    pub total: AtomicUsize,
    pub done: AtomicUsize,
    /// Un BOOL de Windows: cortar también para el archivo que va por la mitad.
    stop: AtomicI32,
    pub over: AtomicBool,
    /// Lo que no se pudo, y por qué.
    pub failed: Mutex<Vec<(PathBuf, String)>>,
    /// Con pocos archivos: lo que pesan en total, lo que va, y lo que quedó hecho en la carpeta donde se pegó.
    pub size: AtomicU64,
    pub moved: AtomicU64,
    pub made: Mutex<Vec<PathBuf>>,
}

/// Mira qué se va a copiar. `None` si es algo para lo que Windows es mejor.
fn plan(from: &[PathBuf], to: &Path, small: bool) -> Option<Plan> {
    let mut p = Plan { dirs: vec![], files: vec![], bytes: 0, hands: HANDS, small };
    let add = |src: PathBuf, m: &fs::Metadata, dst: PathBuf, p: &mut Plan| {
        // Enlaces, y archivos de la nube que todavía no están aquí.
        let odd = FILE_ATTRIBUTE_REPARSE_POINT.0 | FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_ENCRYPTED.0;
        if m.file_attributes() & odd != 0 {
            return None;
        }
        if m.is_dir() {
            p.dirs.push((src, dst));
        } else {
            p.bytes += m.len();
            p.files.push((src, dst));
        }
        Some(())
    };
    for src in from {
        let dst = to.join(src.file_name()?);
        // Ya hay algo con ese nombre, o la carpeta va dentro de ella misma: que pregunte Windows.
        if dst.symlink_metadata().is_ok() || to.starts_with(src) {
            return None;
        }
        add(src.clone(), &src.symlink_metadata().ok()?, dst, &mut p)?;
    }
    let mut at = 0;
    while at < p.dirs.len() {
        let (src, dst) = p.dirs[at].clone();
        for f in fs::read_dir(&src).ok()? {
            let f = f.ok()?;
            add(f.path(), &f.metadata().ok()?, dst.join(f.file_name()), &mut p)?;
        }
        at += 1;
    }
    if free(to)? <= p.bytes {
        return None;
    }
    let quick = flash(&from[0]) && flash(to);
    if small {
        p.hands = if quick { HANDS } else { 1 };
        return (!p.files.is_empty() && from.iter().all(|f| matches!(drive(f), 2 | 3)) && homely(to)).then_some(p);
    }
    (p.files.len() >= MANY && quick).then_some(p)
}

/// La unidad donde está algo.
fn root(path: &Path) -> Option<[u16; 260]> {
    let mut root = [0u16; 260];
    unsafe { GetVolumePathNameW(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), &mut root) }.ok()?;
    Some(root)
}

/// Extraíble es 2; fija, 3; de red, 4.
fn drive(path: &Path) -> u32 {
    root(path).map_or(0, |r| unsafe { GetDriveTypeW(PCWSTR(r.as_ptr())) })
}

/// Si una copia ahí queda igual de completa que la de Windows y se puede mandar a la papelera: un disco fijo, que
/// guarde lo que algunos archivos llevan aparte (de dónde se bajaron, por ejemplo), y donde se pueda escribir sin
/// permiso de administrador.
fn homely(to: &Path) -> bool {
    let (Some(r), 3) = (root(to), drive(to)) else { return false };
    let mut can = 0;
    unsafe {
        if GetVolumeInformationW(PCWSTR(r.as_ptr()), None, None, None, Some(&mut can), None).is_err() || can & windows::Win32::System::SystemServices::FILE_NAMED_STREAMS == 0 {
            return false;
        }
        // Se crea uno y Windows lo borra al soltarlo. Solo si no existía.
        let probe = long(&to.join(format!(".dockito-{}.tmp", std::process::id())));
        let how = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE;
        CreateFileW(PCWSTR(probe.as_ptr()), GENERIC_WRITE.0, FILE_SHARE_NONE, None, CREATE_NEW, how, None).is_ok_and(|h| CloseHandle(h).is_ok())
    }
}

/// Suma lo que avanza un archivo a lo de todos.
struct Step<'a> {
    all: &'a AtomicU64,
    last: AtomicU64,
}

unsafe extern "system" fn step(_: i64, sent: i64, _: i64, _: i64, _: u32, _: LPPROGRESS_ROUTINE_CALLBACK_REASON, _: HANDLE, _: HANDLE, data: *const std::ffi::c_void) -> COPYPROGRESSROUTINE_PROGRESS {
    let s = unsafe { &*data.cast::<Step>() };
    let was = s.last.swap(sent as u64, Relaxed);
    s.all.fetch_add((sent as u64).saturating_sub(was), Relaxed);
    PROGRESS_CONTINUE
}

fn free(to: &Path) -> Option<u64> {
    let mut n = 0;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide(&to.to_string_lossy()).as_ptr()), Some(&mut n), None, None) }.ok()?;
    Some(n)
}

/// Si el disco no gira. En los que giran, varios archivos a la vez van más lento que uno por uno.
fn flash(path: &Path) -> bool {
    let (Some(root), 3) = (root(path), drive(path)) else { return false };
    unsafe {
        let name = format!(r"\\.\{}", crate::shell::text_of(&root).trim_end_matches('\\'));
        // Sin pedir leer ni escribir: preguntar no necesita ser administrador.
        let Ok(h) = CreateFileW(PCWSTR(wide(&name).as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let (mut out, mut n) = (DEVICE_SEEK_PENALTY_DESCRIPTOR::default(), 0);
        let ok = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some((&raw const ask).cast()), size_of_val(&ask) as u32, Some((&raw mut out).cast()), size_of_val(&out) as u32, Some(&mut n), None).is_ok();
        let _ = CloseHandle(h);
        // Un disco virtual no sabe contestar: se trata como los de ahora.
        !ok || !out.IncursSeekPenalty
    }
}

impl Copy {
    pub fn cancel(&self) {
        self.stop.store(1, Relaxed);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Relaxed) != 0
    }

    /// Copia con varios hilos y espera a que acaben.
    fn run(&self, p: Plan) {
        self.total.store(p.files.len(), Relaxed);
        if p.small {
            self.size.store(p.bytes, Relaxed);
        }
        // Solo lo de la primera carpeta: lo demás va dentro.
        let tops: Vec<&PathBuf> = p.dirs.iter().chain(&p.files).map(|d| &d.1).collect();
        let to = tops.iter().map(|d| d.components().count()).min().unwrap_or(0);
        let made = |d: &PathBuf| if p.small && d.components().count() == to { self.made.lock().unwrap().push(d.clone()) };
        let fail = |path: &Path, e: String| self.failed.lock().unwrap().push((path.into(), e));
        for (src, dst) in &p.dirs {
            // Con los atributos de la original.
            match unsafe { CreateDirectoryExW(PCWSTR(long(src).as_ptr()), PCWSTR(long(dst).as_ptr()), None) } {
                Ok(()) => made(dst),
                Err(e) => fail(src, e.message()),
            }
        }
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..p.hands.min(p.files.len()) {
                s.spawn(|| {
                    while let Some((src, dst)) = p.files.get(next.fetch_add(1, Relaxed)).filter(|_| !self.stopped()) {
                        let walk = Step { all: &self.moved, last: AtomicU64::new(0) };
                        let (tell, data): (LPPROGRESS_ROUTINE, _) = if p.small { (Some(step), Some((&raw const walk).cast())) } else { (None, None) };
                        // Si ya hubiera algo con ese nombre no lo toca; y si se corta a la mitad, Windows quita el pedazo.
                        let r = unsafe { CopyFileExW(PCWSTR(long(src).as_ptr()), PCWSTR(long(dst).as_ptr()), tell, data, Some(self.stop.as_ptr().cast()), COPY_FILE_FAIL_IF_EXISTS) };
                        match r {
                            Ok(()) => {
                                self.done.fetch_add(1, Relaxed);
                                made(dst);
                            }
                            Err(_) if self.stopped() => return,
                            Err(e) => fail(src, e.message()),
                        }
                    }
                });
            }
        });
    }
}

/// Si son muchos archivos: para pocos, Windows ya va bien y además deja deshacer.
pub fn many(from: &[PathBuf]) -> bool {
    let (mut n, mut dirs) = (from.len(), from.to_vec());
    while n < MANY && let Some(d) = dirs.pop() {
        for f in fs::read_dir(d).into_iter().flatten().flatten() {
            n += 1;
            if f.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(f.path());
            }
        }
    }
    n >= MANY
}

/// Copia todo eso a `to`, aparte. Si no es para esto, lo hace Windows con sus preguntas.
pub fn paste(from: Vec<PathBuf>, to: PathBuf) -> Arc<Copy> {
    let c = Arc::new(Copy::default());
    let out = c.clone();
    std::thread::spawn(move || {
        match plan(&from, &to, false) {
            Some(p) => c.run(p),
            None => _ = by_windows(&from, &to),
        }
        c.over.store(true, Relaxed);
    });
    out
}

/// Con pocos archivos se mira antes de empezar: si no es un caso sencillo, la ventana de Windows de siempre.
pub fn few(from: &[PathBuf], to: &Path) -> Option<Plan> {
    plan(from, to, true)
}

/// Hace lo que dice `few`, aparte.
pub fn start(p: Plan) -> Arc<Copy> {
    let c = Arc::new(Copy::default());
    let out = c.clone();
    std::thread::spawn(move || {
        c.run(p);
        c.over.store(true, Relaxed);
    });
    out
}

/// Manda esas copias a la papelera. Si alguna no cupiera en ella, Windows pregunta antes.
pub fn undo(made: Vec<PathBuf>) {
    std::thread::spawn(move || unsafe {
        let run = || -> Result<()> {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE)?;
            for f in &made {
                let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(&f.to_string_lossy()).as_ptr()), None)?;
                op.DeleteItem(&item, None)?;
            }
            op.PerformOperations()
        };
        let _ = run();
    });
}

fn by_windows(from: &[PathBuf], to: &Path) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let item = |p: &Path| SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide(&p.to_string_lossy()).as_ptr()), None);
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // En su misma carpeta, Windows las llama "copia".
        let twin = from.iter().any(|f| f.parent() == Some(to));
        op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | if twin { FOF_RENAMEONCOLLISION } else { FILEOPERATION_FLAGS(0) })?;
        let to = item(to)?;
        for f in from {
            op.CopyItem(&item(f)?, &to, None, None)?;
        }
        op.PerformOperations()
    }
}

/// Con el prefijo que deja pasar de 260 letras.
pub fn long(p: &Path) -> Vec<u16> {
    let s = p.to_string_lossy();
    wide(&if s.starts_with(r"\\") { s.into() } else { format!(r"\\?\{s}") })
}

/// Lo que se manda a buscar: los nombres van llegando por `out`. Se corta con `stop`, o si nadie escucha.
/// ponytail: sin índice propio, que ocuparía memoria siempre; en un disco entero tarda lo que tarde en recorrerlo.
pub fn search(roots: Vec<PathBuf>, text: &str, stop: Arc<AtomicBool>, out: SyncSender<PathBuf>) {
    let words: Vec<String> = query::fold(text).split_whitespace().map(String::from).collect();
    std::thread::spawn(move || {
        sweep(roots.into_iter().map(|r| (r, ())).collect(), false, &stop, |dir, ()| {
            let mut more = vec![];
            each(dir, |name, d| {
                let secret = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
                if d.dwFileAttributes & secret == secret {
                    return true;
                }
                let folded = query::fold(name);
                if words.iter().all(|w| folded.contains(w.as_str())) && out.send(dir.join(name)).is_err() {
                    stop.store(true, Relaxed);
                }
                // Un enlace a otra carpeta puede dar vueltas sin fin.
                if d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                    more.push((dir.join(name), ()));
                }
                !stop.load(Relaxed)
            });
            more
        });
    });
}

/// Recorre carpetas con varios hilos y espera a que acaben. Primero las de más arriba o, con `deep`, las de adentro
/// de la que se acaba de mirar: suelen estar juntas en el disco y quedan menos esperando turno.
/// `look` mira una y dice cuáles de adentro siguen; cada una lleva lo suyo en `T`.
pub fn sweep<T: Send>(roots: Vec<(PathBuf, T)>, deep: bool, stop: &AtomicBool, look: impl Fn(&Path, T) -> Vec<(PathBuf, T)> + Sync) {
    // Las que faltan por mirar, contando las que alguien mira.
    let left = roots.len();
    let (todo, wake) = (Mutex::new((VecDeque::from(roots), left)), Condvar::new());
    let work = || {
        // Que no le quite el sitio a lo que se está usando.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
        let mut q = todo.lock().unwrap();
        while q.1 > 0 && !stop.load(Relaxed) {
            let Some((dir, with)) = (if deep { q.0.pop_back() } else { q.0.pop_front() }) else {
                q = wake.wait(q).unwrap();
                continue;
            };
            drop(q);
            let more = look(&dir, with);
            q = todo.lock().unwrap();
            q.1 = q.1 + more.len() - 1;
            q.0.extend(more);
            wake.notify_all();
        }
        wake.notify_all();
    };
    std::thread::scope(|s| (0..HANDS).for_each(|_| _ = s.spawn(work)));
}

/// `f` de cada uno, varios a la vez y en el mismo orden.
pub fn together<A: Sync, B: Send>(all: &[A], f: impl Fn(&A) -> B + Sync) -> Vec<B> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let work = || while let Some((i, a)) = { let i = next.fetch_add(1, Relaxed); all.get(i).map(|a| (i, a)) } {
        let b = f(a);
        done.lock().unwrap().push((i, b));
    };
    std::thread::scope(|s| (0..HANDS.min(all.len())).for_each(|_| _ = s.spawn(work)));
    let mut done = done.into_inner().unwrap();
    done.sort_unstable_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Lo que hay en una carpeta, con lo que Windows dice de cada cosa.
pub fn each(dir: &Path, mut f: impl FnMut(&str, &WIN32_FIND_DATAW) -> bool) {
    let mut d = WIN32_FIND_DATAW::default();
    unsafe {
        // Sin nombres cortos y pidiendo mucho de una vez: en carpetas grandes es varias veces más rápido.
        let Ok(h) = FindFirstFileExW(PCWSTR(long(&dir.join("*")).as_ptr()), FindExInfoBasic, (&raw mut d).cast(), FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH) else { return };
        loop {
            let name = crate::shell::text_of(&d.cFileName);
            if name != "." && name != ".." && !f(&name, &d) || FindNextFileW(h, &mut d).is_err() {
                break;
            }
        }
        let _ = FindClose(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn copies_everything_and_finds_it() {
        let root = std::env::temp_dir().join(format!("dockito-swift-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(a.join("uno/dos")).unwrap();
        fs::create_dir_all(&b).unwrap();
        for i in 0..300 {
            fs::write(a.join(["", "uno", "uno/dos"][i % 3]).join(format!("Canción {i}.txt")), i.to_string().repeat(i)).unwrap();
        }
        // Pocos: los copia Windows.
        assert!(many(std::slice::from_ref(&a)) && !many(&[a.join("Canción 0.txt")]));
        let p = plan(std::slice::from_ref(&a), &b, false).expect("un disco normal");
        assert_eq!(p.files.len(), 300);
        let c = Copy::default();
        c.run(p);
        assert_eq!((c.done.load(Relaxed), c.failed.lock().unwrap().len()), (300, 0));
        assert_eq!(fs::read_to_string(b.join("a/uno/dos/Canción 299.txt")).unwrap(), "299".repeat(299));
        // Ya está ahí, y dentro de sí misma: que pregunte Windows.
        assert!([false, true].iter().all(|s| plan(std::slice::from_ref(&a), &b, *s).is_none() && plan(std::slice::from_ref(&a), &a.join("uno"), *s).is_none()));

        // Pocos, con lo que pesan y lo hecho para deshacerlo.
        let c = Copy::default();
        fs::create_dir_all(root.join("c")).unwrap();
        c.run(few(&[a.join("Canción 297.txt"), a.join("uno")], &root.join("c")).expect("un caso sencillo"));
        assert_eq!((c.done.load(Relaxed), c.moved.load(Relaxed)), (201, c.size.load(Relaxed)));
        let mut made = c.made.lock().unwrap().clone();
        made.sort();
        assert_eq!(made, [root.join("c/Canción 297.txt"), root.join("c/uno")]);
        fs::remove_dir_all(root.join("c")).unwrap();

        let (tx, rx) = sync_channel(64);
        search(vec![root.clone()], "CANCION 29", Default::default(), tx);
        // 29, 129, 229 y del 290 al 299, en las dos carpetas.
        assert_eq!(rx.iter().count(), 26);
        fs::remove_dir_all(root).unwrap();
    }
}
