//! El escáner de espacio: en qué se va el disco, archivos repetidos, los más pesados y las apps.
//! Solo propone borrar de las carpetas personales, y siempre a la Papelera.

use crate::{find, pc, shell::{self, wide}, swift};
use std::{
    collections::HashMap, fs, hash::{DefaultHasher, Hasher}, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::Instant,
};
use windows::{
    Win32::{Foundation::*, Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT}, System::Registry::*, UI::{Shell::*, WindowsAndMessaging::PostMessageW}},
    core::*,
};

/// En qué se va el disco, en el orden de `Found::kinds`.
pub const KINDS: usize = 8;
pub const APPS: usize = 0;
pub const VIDEO: usize = 1;
pub const PICTURE: usize = 2;
pub const MUSIC: usize = 3;
pub const DOCUMENT: usize = 4;
pub const PACKED: usize = 5;
const OTHER: usize = 6;
const DATA: usize = 7;

/// Lo más pequeño no libera nada y llenaría la lista.
const SMALL: u64 = 10 << 10;
const BIG: u64 = 20 << 20;
const HEAD: usize = 64 << 10;
const HUGE: u64 = 32 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub size: u64,
    /// Última modificación, en unidades de Windows.
    pub time: u64,
}

impl File {
    pub fn name(&self) -> &str {
        self.path.rsplit('\\').next().unwrap_or("")
    }

    pub fn kind(&self) -> usize {
        kind(self.name())
    }

    /// La carpeta que la contiene, sin lo que todos comparten.
    pub fn place(&self) -> String {
        let dir = self.path.rsplit_once('\\').map_or("", |p| p.0);
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        dir.strip_prefix(&home).unwrap_or(dir).trim_start_matches('\\').into()
    }
}

/// Varios archivos: iguales byte por byte (el primero es el que se queda), o solo con el nombre parecido.
#[derive(Clone)]
pub struct Group {
    pub same: bool,
    pub files: Vec<File>,
}

impl Group {
    /// Lo que se libera al dejar uno solo.
    pub fn spare(&self) -> u64 {
        self.files.iter().skip(1).map(|f| f.size).sum()
    }
}

#[derive(Clone)]
pub struct Program {
    pub name: String,
    pub size: u64,
    pub remove: String,
}

#[derive(Default)]
pub struct Found {
    pub busy: bool,
    /// Ya están los repetidos y los pesados.
    pub done: bool,
    /// Aún se suma lo demás del disco, para el resumen.
    pub adding: bool,
    pub seen: usize,
    pub kinds: [u64; KINDS],
    /// Libre y total del disco de Windows.
    pub disk: Option<(u64, u64)>,
    pub groups: Vec<Group>,
    pub big: Vec<File>,
    pub apps: Vec<Program>,
    /// Lo último que se mandó a la Papelera: cuántos, cuánto y cuántos no se dejaron.
    pub gone: Option<(usize, u64, usize)>,
}

pub struct Space {
    /// Resumen, repetidos, pesados o apps.
    pub view: usize,
    pub found: Arc<Mutex<Found>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Space {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn tell(hwnd: isize, msg: u32) {
    let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
}

impl Space {
    pub fn new() -> Self {
        Self { view: 0, found: Default::default(), stop: Default::default() }
    }

    /// Filas de la lista a la vista.
    pub fn rows(&self) -> usize {
        let f = self.found.lock().unwrap();
        match self.view {
            1 => f.groups.iter().map(|g| 1 + g.files.len()).sum(),
            2 => f.big.len(),
            3 => f.apps.len(),
            _ => 0,
        }
    }

    pub fn scan(&self, hwnd: HWND, msg: u32) {
        let (out, stop, hwnd) = (self.found.clone(), self.stop.clone(), hwnd.0 as isize);
        {
            let mut f = out.lock().unwrap();
            if f.busy || f.adding {
                return;
            }
            (f.busy, f.adding) = (true, true);
        }
        std::thread::spawn(move || {
            if shell::dir().join("mide.txt").exists() {
                use std::io::Write;
                let mut o = fs::File::create(shell::dir().join("medida.txt")).unwrap();
                for k in 0..3 {
                    let own = personal();
                    let mine: Vec<_> = own.iter().map(|p| (p.clone(), None)).collect();
                    let t = Instant::now(); let a = walk(&mine, &own, 0, &stop, &mut |_| ()); let a1 = t.elapsed().as_millis();
                    let n = a.1.len(); let t = Instant::now(); let g = repeated(a.1, &stop); let a2 = t.elapsed().as_millis();
                    let t = Instant::now(); let r = walk(&roots(), &own, 0, &stop, &mut |_| ()); let a3 = t.elapsed().as_millis();
                    let _ = writeln!(o, "medida {k} ahora: suyas {a1} ms, repetidos {a2} ms, resto {a3} ms | {} {n} {:?} {} {:?}", a.2, a.0, r.2, r.0);
                    let _ = writeln!(o, "medida {k} ahora grupos {} {:x}", g.len(), firma(g.iter().map(|g| (g.same, g.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>())).collect()));
                    let t = Instant::now(); let a = crate::viejo::walk(&mine, &own, 0, &stop, &mut |_| ()); let a1 = t.elapsed().as_millis();
                    let n = a.1.len(); let t = Instant::now(); let g = crate::viejo::repeated(a.1, &stop); let a2 = t.elapsed().as_millis();
                    let t = Instant::now(); let r = crate::viejo::walk(&crate::viejo::roots(), &own, 0, &stop, &mut |_| ()); let a3 = t.elapsed().as_millis();
                    let _ = writeln!(o, "medida {k} antes: suyas {a1} ms, repetidos {a2} ms, resto {a3} ms | {} {n} {:?} {} {:?}", a.2, a.0, r.2, r.0);
                    let _ = writeln!(o, "medida {k} antes grupos {} {:x}", g.len(), firma(g.iter().map(|g| (g.same, g.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>())).collect()));
                }
                let _ = writeln!(o, "medida fin");
            }
            let mut last = Instant::now();
            let mut tick = |n| {
                if last.elapsed().as_millis() > 300 {
                    last = Instant::now();
                    out.lock().unwrap().seen = n;
                    tell(hwnd, msg);
                }
            };
            out.lock().unwrap().apps = programs();
            // Primero sus carpetas, que son pocas: el resto del disco puede tardar minutos.
            let own = personal();
            let (kinds, mine, seen) = walk(&own.iter().map(|p| (p.clone(), None)).collect::<Vec<_>>(), &own, 0, &stop, &mut tick);
            let mut big: Vec<File> = mine.iter().filter(|f| f.size >= BIG).cloned().collect();
            big.sort_by_key(|f| std::cmp::Reverse(f.size));
            big.truncate(100);
            let groups = repeated(mine, &stop);
            if stop.load(Relaxed) {
                return;
            }
            {
                let mut f = out.lock().unwrap();
                (f.groups, f.big, f.disk, f.busy, f.done) = (groups, big, pc::disk(), false, true);
            }
            tell(hwnd, msg);
            let (rest, ..) = walk(&roots(), &own, seen, &stop, &mut tick);
            let mut f = out.lock().unwrap();
            (f.kinds, f.adding) = (std::array::from_fn(|i| kinds[i] + rest[i]), false);
            tell(hwnd, msg);
        });
    }

    /// Pudo quitarse alguna desde la última vez.
    pub fn list_apps(&self) {
        let mut f = self.found.lock().unwrap();
        if f.done {
            f.apps = programs();
        }
    }

    /// A la Papelera. Cada elemento: el que se queda, si es una copia, y lo que se va.
    pub fn trash(&self, hwnd: HWND, msg: u32, all: Vec<(Option<String>, String)>) {
        let (out, hwnd) = (self.found.clone(), hwnd.0 as isize);
        if std::mem::replace(&mut out.lock().unwrap().busy, true) {
            return;
        }
        std::thread::spawn(move || {
            let total = all.len();
            // El disco pudo cambiar desde el escaneo: solo se va lo que sigue siendo idéntico al que se queda.
            let sure: Vec<(String, u64)> = all.into_iter()
                .filter(|(keep, go)| keep.as_ref().is_none_or(|k| k != go && equal(Path::new(k), Path::new(go))))
                .map(|(_, go)| { let n = fs::metadata(&go).map_or(0, |m| m.len()); (go, n) }).collect();
            if !sure.is_empty() {
                recycle(HWND(hwnd as *mut _), sure.iter().map(|f| f.0.as_str()));
            }
            let gone: Vec<_> = sure.iter().filter(|f| !Path::new(&f.0).exists()).collect();
            let mut f = out.lock().unwrap();
            f.gone = Some((gone.len(), gone.iter().map(|g| g.1).sum(), total - gone.len()));
            f.big.retain(|b| !gone.iter().any(|g| g.0 == b.path));
            for g in &mut f.groups {
                g.files.retain(|b| !gone.iter().any(|x| x.0 == b.path));
            }
            f.groups.retain(|g| g.files.len() > 1);
            f.disk = pc::disk();
            f.busy = false;
            drop(f);
            tell(hwnd, msg);
        });
    }
}

fn firma(mut g: Vec<(bool, Vec<String>)>) -> u64 { g.sort(); let mut h = DefaultHasher::new(); std::hash::Hash::hash(&g, &mut h); h.finish() }

fn recycle<'a>(owner: HWND, paths: impl Iterator<Item = &'a str>) {
    let mut from: Vec<u16> = paths.flat_map(wide).collect();
    from.push(0);
    // Si algo no cabe en la Papelera, Windows pregunta antes de borrarlo para siempre.
    let flags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING).0 as u16;
    let mut op = SHFILEOPSTRUCTW { hwnd: owner, wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: flags, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) };
}

fn equal(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (fs::File::open(a), fs::File::open(b)) else { return false };
    let (mut x, mut y) = (Vec::with_capacity(1 << 20), Vec::with_capacity(1 << 20));
    loop {
        x.clear();
        y.clear();
        let ok = a.by_ref().take(1 << 20).read_to_end(&mut x).is_ok() && b.by_ref().take(1 << 20).read_to_end(&mut y).is_ok();
        if !ok || x != y {
            return false;
        }
        if x.is_empty() {
            return true;
        }
    }
}

pub fn kind(name: &str) -> usize {
    match name.rsplit_once('.').map_or("", |n| n.1).to_ascii_lowercase().as_str() {
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "wmv" | "mpg" | "mpeg" | "3gp" | "flv" | "ts" => VIDEO,
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff" | "svg" | "psd" | "raw" | "dng" | "cr2" | "nef" | "arw" => PICTURE,
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "wma" | "opus" => MUSIC,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "csv" | "odt" | "ods" | "epub" | "md" => DOCUMENT,
        "zip" | "rar" | "7z" | "gz" | "tar" | "iso" | "exe" | "msi" | "msix" | "apk" | "cab" => PACKED,
        _ => OTHER,
    }
}

/// Dónde más se mira, y como qué cuenta: `Some` si todo lo de adentro es de una sola clase.
fn roots() -> Vec<(PathBuf, Option<usize>)> {
    let var = |n: &str| std::env::var(n).ok().map(PathBuf::from);
    let mut all: Vec<(PathBuf, Option<usize>)> = [var("ProgramFiles"), var("ProgramFiles(x86)")].into_iter().flatten().map(|p| (p, Some(APPS))).collect();
    all.extend(var("USERPROFILE").map(|h| (h, None)));
    all
}

fn personal() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = (0..6).filter_map(find::folder).collect();
    all.sort();
    // Una dentro de otra se miraría dos veces.
    all.dedup_by(|b, a| b.starts_with(&*a));
    all
}

/// Las personales solo se miran si se piden: dentro de otra ya se contaron.
fn walk(roots: &[(PathBuf, Option<usize>)], personal: &[PathBuf], seen: usize, stop: &AtomicBool, tick: &mut (impl FnMut(usize) + Send)) -> ([u64; KINDS], Vec<File>, usize) {
    let system = std::env::var("SystemDrive").unwrap_or("C:".into()).to_lowercase();
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let (data, programs) = (local.parent().map(Path::to_path_buf).unwrap_or_default(), local.join("Programs"));
    let sum = Mutex::new(([0; KINDS], vec![], seen, tick));
    let todo = roots.iter().map(|(p, k)| (p.clone(), (*k, personal.contains(p)))).collect();
    swift::sweep(todo, stop, |dir, (all, own)| {
        let mut items = vec![];
        swift::each(dir, |name, d| {
            let a = d.dwFileAttributes;
            // Solo en la nube (no ocupa, y leerlo lo bajaría) o un enlace a otra parte.
            if a & (0x1000 | 0x40000 | 0x400000) == 0 && (a & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 || d.dwReserved0 & 0x2000_0000 == 0) {
                let pair = |high: u32, low: u32| (high as u64) << 32 | low as u64;
                items.push((name.to_string(), a, pair(d.nFileSizeHigh, d.nFileSizeLow), pair(d.ftLastWriteTime.dwHighDateTime, d.ftLastWriteTime.dwLowDateTime)));
            }
            !stop.load(Relaxed)
        });
        let has = |ext: &str| items.iter().any(|e| e.0.rsplit_once('.').is_some_and(|x| x.1.eq_ignore_ascii_case(ext)));
        // Una carpeta de programa: sus archivos repetidos hacen falta.
        let own = own && !(has("dll") && has("exe"));
        let counts = dir.to_string_lossy().to_lowercase().starts_with(&system);
        let (mut kinds, mut mine, mut more, mut n) = ([0; KINDS], vec![], vec![], 0);
        for (name, a, size, time) in items {
            let hidden = a & 6 != 0 || name.starts_with('.');
            if a & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
                let path = dir.join(&name);
                if !personal.contains(&path) {
                    let all = if path == data { Some(DATA) } else if path == programs { Some(APPS) } else { all };
                    more.push((path, (all, own && all.is_none() && !hidden && name != "node_modules")));
                }
                continue;
            }
            n += 1;
            if counts {
                kinds[all.unwrap_or_else(|| kind(&name))] += size;
            }
            if own && !hidden && size >= SMALL {
                mine.push(File { path: dir.join(&name).to_string_lossy().into_owned(), size, time });
            }
        }
        let mut s = sum.lock().unwrap();
        s.0.iter_mut().zip(kinds).for_each(|(a, b)| *a += b);
        s.1.append(&mut mine);
        s.2 += n;
        let seen = s.2;
        (s.3)(seen);
        more
    });
    let (kinds, mine, seen, _) = sum.into_inner().unwrap();
    (kinds, mine, seen)
}

/// "Foto - copia (2).jpg" → "foto.jpg": el nombre sin lo que se le pone a una copia.
fn plain(name: &str) -> String {
    let low = name.to_lowercase();
    let (stem, ext) = low.rsplit_once('.').unwrap_or((&low, ""));
    let mut s = stem.trim();
    loop {
        let old = s;
        for start in ["copia de ", "copy of "] {
            s = s.strip_prefix(start).unwrap_or(s);
        }
        for end in ["- copia", "- copy", " copia", " copy"] {
            s = s.strip_suffix(end).unwrap_or(s).trim_end();
        }
        if let Some((a, n)) = s.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
            if !n.is_empty() && n.len() < 4 && n.bytes().all(|b| b.is_ascii_digit()) && !a.trim().is_empty() {
                s = a.trim_end();
            }
        }
        if s == old {
            return format!("{s}.{ext}");
        }
    }
}

/// La huella del comienzo.
fn head(f: &File) -> Option<u64> {
    let (mut h, mut b) = (DefaultHasher::new(), vec![]);
    fs::File::open(&f.path).ok()?.take(HEAD as u64).read_to_end(&mut b).ok()?;
    h.write(&b);
    Some(h.finish())
}

/// La del archivo entero. De los muy grandes, dieciséis pedazos repartidos hasta el final: leerlos enteros
/// tarda minutos, y antes de borrar una copia `trash` la compara completa.
fn hash(f: &File) -> Option<u64> {
    const PARTS: u64 = 16;
    let (mut r, mut h, mut b) = (fs::File::open(&f.path).ok()?, DefaultHasher::new(), vec![0; HEAD]);
    if f.size > HUGE {
        for i in 0..PARTS {
            r.seek(SeekFrom::Start((f.size - (HEAD as u64) * 4) * i / (PARTS - 1))).ok()?;
            for _ in 0..4 {
                r.read_exact(&mut b).ok()?;
                h.write(&b);
            }
        }
        return Some(h.finish());
    }
    loop {
        match r.read(&mut b).ok()? {
            0 => return Some(h.finish()),
            n => h.write(&b[..n]),
        }
    }
}

/// Los que coinciden en `key`, con varios hilos leyendo a la vez.
fn alike<K: std::hash::Hash + Eq + Send + Sync>(files: Vec<(K, File)>, stop: &AtomicBool, key: impl Fn(&K, &File) -> Option<u64> + Sync) -> Vec<((u64, u64), File)> {
    let keys = swift::together(&files, |(k, f)| if stop.load(Relaxed) { None } else { key(k, f) });
    let all: Vec<_> = files.into_iter().zip(keys).filter_map(|((_, f), k)| Some(((f.size, k?), f))).collect();
    let mut n: HashMap<(u64, u64), usize> = HashMap::new();
    all.iter().for_each(|a| *n.entry(a.0).or_default() += 1);
    all.into_iter().filter(|a| n[&a.0] > 1).collect()
}

fn split<K: std::hash::Hash + Eq>(files: Vec<File>, key: impl Fn(&File) -> Option<K>) -> impl Iterator<Item = Vec<File>> {
    let mut by: HashMap<K, Vec<File>> = HashMap::new();
    for f in files {
        if let Some(k) = key(&f) {
            by.entry(k).or_default().push(f);
        }
    }
    by.into_values().filter(|g| g.len() > 1)
}

// ponytail: dos enlaces duros al mismo archivo salen como copias, aunque borrar uno no libera nada; se ven muy poco.
fn repeated(files: Vec<File>, stop: &AtomicBool) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    // Del filtro barato al caro: casi nunca hay que leer un archivo entero.
    let sizes = split(files.clone(), |f| Some(f.size)).flatten().map(|f| ((), f)).collect();
    let heads = alike(sizes, stop, |_, f| head(f));
    // El que cabe en el comienzo ya está leído entero.
    let whole = alike(heads, stop, |k, f| if f.size <= HEAD as u64 { Some(k.1) } else { hash(f) });
    let mut same: HashMap<(u64, u64), Vec<File>> = HashMap::new();
    whole.into_iter().for_each(|(k, f)| same.entry(k).or_default().push(f));
    for mut files in same.into_values() {
        // Se queda el que no tiene nombre de copia; si no, el más viejo.
        files.sort_by_cached_key(|f| (plain(f.name()) != plain_ext(f.name()), f.time, f.path.len(), f.path.clone()));
        out.push(Group { same: true, files });
    }
    let taken: std::collections::HashSet<&str> = out.iter().flat_map(|g| &g.files).map(|f| f.path.as_str()).collect();
    let rest: Vec<File> = files.into_iter().filter(|f| !taken.contains(f.path.as_str())).collect();
    // Con muchos, es un nombre común ("index", "portada") y no versiones de lo mismo.
    let mut near: Vec<Group> = split(rest, |f| Some(plain(f.name()))).filter(|g| g.len() <= 6).map(|mut files| {
        files.sort_by_key(|f| std::cmp::Reverse(f.time));
        Group { same: false, files }
    }).collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.spare()));
    near.sort_by_key(|g| std::cmp::Reverse(g.spare()));
    out.truncate(300);
    near.truncate(100);
    out.append(&mut near);
    out
}

/// El nombre tal cual, en la forma en que lo devuelve `plain`.
fn plain_ext(name: &str) -> String {
    let low = name.to_lowercase();
    let (stem, ext) = low.rsplit_once('.').unwrap_or((&low, ""));
    format!("{}.{ext}", stem.trim())
}

/// Donde Windows apunta las apps instaladas.
const LISTS: [(HKEY, &str); 3] = [
    (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
];

/// Cuántas hay apuntadas, sin leerlas: para saber si algo cambió.
pub fn installed() -> u32 {
    LISTS.iter().map(|(root, path)| unsafe {
        let (mut key, mut n, path) = (HKEY::default(), 0, wide(path));
        if RegOpenKeyExW(*root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key).is_ok() {
            let _ = RegQueryInfoKeyW(key, None, None, None, Some(&mut n), None, None, None, None, None, None, None);
            let _ = RegCloseKey(key);
        }
        n
    }).sum()
}

pub fn programs() -> Vec<Program> {
    let mut all: Vec<Program> = vec![];
    for (root, path) in LISTS {
        for key in keys(root, path) {
            let key = wide(&format!(r"{path}\{key}"));
            let key = PCWSTR(key.as_ptr());
            let (name, remove) = (text(root, key, w!("DisplayName")), text(root, key, w!("UninstallString")));
            // Piezas de Windows, y actualizaciones que cuelgan de otra app.
            let piece = number(root, key, w!("SystemComponent")) == Some(1) || !text(root, key, w!("ParentKeyName")).is_empty();
            if name.is_empty() || remove.is_empty() || piece || name == "Dockito" || all.iter().any(|a| a.name == name) {
                continue;
            }
            all.push(Program { name, remove, size: number(root, key, w!("EstimatedSize")).unwrap_or(0) as u64 * 1024 });
        }
    }
    all.sort_by_cached_key(|a| (std::cmp::Reverse(a.size), a.name.to_lowercase()));
    all
}

fn keys(root: HKEY, path: &str) -> Vec<String> {
    let (mut key, mut all, path) = (HKEY::default(), vec![], wide(path));
    unsafe {
        if RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key).is_err() {
            return all;
        }
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        while RegEnumKeyExW(key, all.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
            all.push(String::from_utf16_lossy(&b[..n as usize]));
            n = b.len() as u32;
        }
        let _ = RegCloseKey(key);
    }
    all
}

pub fn text(root: HKEY, key: PCWSTR, name: PCWSTR) -> String {
    let mut b = [0u16; 2048];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    if r == ERROR_SUCCESS { shell::text_of(&b).trim().into() } else { String::new() }
}

fn number(root: HKEY, key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(root, key, name, RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then_some(v)
}

/// El desinstalador de la app y sus opciones, de como lo escribió ella en el registro.
pub fn command(line: &str) -> (String, String) {
    let line = line.trim();
    let (exe, args) = match line.strip_prefix('"').and_then(|l| l.split_once('"')) {
        Some(p) => p,
        // Sin comillas, la ruta puede tener espacios. ASCII en minúsculas: mismos bytes que el original.
        None => match line.to_ascii_lowercase().find(".exe") {
            Some(i) => line.split_at(i + 4),
            None => (line, ""),
        },
    };
    // Con /I, Windows Installer ofrece cambiarla en vez de quitarla.
    let args = if exe.to_lowercase().contains("msiexec") { args.replace("/I{", "/X{").replace("/i{", "/X{") } else { args.into() };
    (exe.into(), args.trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_commands() {
        for n in ["Foto.jpg", "foto (1).jpg", "Foto - copia.jpg", "foto - copia (2).JPG", "Copy of foto.jpg"] {
            assert_eq!(plain(n), "foto.jpg", "{n}");
        }
        for (a, b) in [("IMG_001.jpg", "IMG_002.jpg"), ("a.jpg", "a.png"), ("Informe (2024).pdf", "Informe (2025).pdf")] {
            assert_ne!(plain(a), plain(b));
        }
        assert_eq!(command(r#""C:\A b\u.exe" /S"#), (r"C:\A b\u.exe".into(), "/S".into()));
        assert_eq!(command(r"C:\A b\u.exe /S"), (r"C:\A b\u.exe".into(), "/S".into()));
        assert_eq!(command("MsiExec.exe /I{12}"), ("MsiExec.exe".into(), "/X{12}".into()));
    }

    #[test]
    fn copies_are_found_and_programs_left_alone() {
        let dir = std::env::temp_dir().join(format!("dockito-espacio-{}", std::process::id()));
        let app = dir.join("Juego");
        fs::create_dir_all(&app).unwrap();
        let body = |n: u8| (0..200_000u32).map(|i| if i == 199_999 { n } else { i as u8 }).collect::<Vec<u8>>();
        fs::write(dir.join("foto - copia.jpg"), body(1)).unwrap();
        fs::write(dir.join("foto.jpg"), body(1)).unwrap();
        // Mismo tamaño y mismo comienzo, pero otro.
        fs::write(dir.join("foto (3).jpg"), body(2)).unwrap();
        fs::write(dir.join("foto (4).jpg"), body(3)).unwrap();
        for n in ["a.dll", "b.exe", "c.jpg"] {
            fs::write(app.join(n), body(1)).unwrap();
        }
        let stop = AtomicBool::new(false);
        let (_, mine, seen) = walk(&[(dir.clone(), None)], &[dir.clone()], 0, &stop, &mut |_| ());
        assert_eq!((mine.len(), seen), (4, 7));
        // Lo personal no se cuenta dos veces.
        assert_eq!(walk(&[(dir.clone(), None)], &[app.clone()], 0, &stop, &mut |_| ()).2, 4);
        let all = repeated(mine, &stop);
        assert_eq!(all.iter().map(|g| (g.same, g.files.len())).collect::<Vec<_>>(), [(true, 2), (false, 2)]);
        assert_eq!(all[0].files[0].name(), "foto.jpg");
        assert!(equal(&dir.join("foto.jpg"), &dir.join("foto - copia.jpg")) && !equal(&dir.join("foto.jpg"), &dir.join("foto (3).jpg")));
        // Uno muy grande solo se lee por pedazos: el último cuenta.
        let long = |name: &str, end: &[u8]| {
            let mut f = fs::File::create(dir.join(name)).unwrap();
            f.set_len(HUGE + 12_345 - end.len() as u64).unwrap();
            f.seek(SeekFrom::End(0)).unwrap();
            std::io::Write::write_all(&mut f, end).unwrap();
            File { path: dir.join(name).to_string_lossy().into(), size: HUGE + 12_345, time: 0 }
        };
        let (a, b, c) = (long("a.mp4", b"fin"), long("b.mp4", b"fin"), long("c.mp4", b"FIN"));
        assert!(hash(&a).is_some() && hash(&a) == hash(&b) && hash(&a) != hash(&c));
        fs::remove_dir_all(&dir).unwrap();
    }
}
