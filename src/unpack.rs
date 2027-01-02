//! Abrir un RAR, un 7z o un TAR como si fuera una carpeta. Los lee la biblioteca que Windows ya trae para su propio
//! `tar` (archiveint.dll): Dockito no añade ninguna. Un archivo comprimido puede venir de cualquiera, así que se abre en
//! un proceso aparte y con poca memoria, nada puede escribir fuera de su carpeta ni pasarse de lo que dijo que ocupaba,
//! y lo que sale conserva la marca de «bajado de internet».

use std::{fs, path::{Path, PathBuf}};

/// Lo que se abre aquí. Los ZIP, y en Windows 11 al día también estos, ya los abre Windows como carpetas.
pub const KINDS: [&str; 12] = [".rar", ".7z", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".cab", ".cpio"];

pub fn suits(path: &str) -> bool {
    let p = path.to_lowercase();
    KINDS.iter().any(|k| p.ends_with(k))
}

/// El nombre sin lo que dice que está comprimido: así se llama su carpeta.
pub fn stem(name: &str) -> String {
    let low = name.to_lowercase();
    let cut = KINDS.iter().filter(|k| low.ends_with(*k)).map(|k| k.len()).max().unwrap_or(0);
    let t = name[..name.len() - cut].trim_end_matches(['.', ' ']);
    let t = volume(name).map_or(t, |(head, _)| head);
    if t.is_empty() { "archivo".into() } else { t.into() }
}

/// "fotos.part2.rar": lo de antes y qué parte es.
fn volume(name: &str) -> Option<(&str, u32)> {
    let low = name.to_ascii_lowercase();
    let at = low.strip_suffix(".rar")?.rfind(".part")?;
    Some((&name[..at], low[at + 5..low.len() - 4].parse().ok()?))
}

/// Todas las partes, desde la primera, si está en varias.
pub fn volumes(path: &Path) -> Vec<PathBuf> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some((head, _)) = volume(&name) else { return vec![path.into()] };
    let wide = name.len() - head.len() - ".part".len() - ".rar".len();
    let all: Vec<PathBuf> = (1..10_000).map(|i| path.with_file_name(format!("{head}.part{i:0wide$}.rar"))).take_while(|p| p.is_file()).collect();
    if all.is_empty() { vec![path.into()] } else { all }
}

/// Letras invisibles que dan vuelta al texto: con ellas «fotoexe.jpg» puede ser un programa.
fn turns(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Dónde cae algo del comprimido dentro de su carpeta. `None` si intenta salirse o no tiene nombre: eso no se saca.
pub fn safe(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    let mut deep = 0;
    for part in name.split(['/', '\\']) {
        if part == ".." {
            return None;
        }
        // "C:", ".", "//servidor" y los nombres que Windows no acepta o entiende de otra forma.
        let clean: String = part.chars().filter(|c| !turns(*c)).map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        let clean = clean.trim_end_matches(['.', ' ']);
        if clean.is_empty() {
            continue;
        }
        let root = clean.split('.').next().unwrap_or_default().trim_end().to_uppercase();
        let port = root.len() == 4 && (root.starts_with("COM") || root.starts_with("LPT")) && root.ends_with(|c: char| c.is_ascii_digit());
        let device = port || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&root.as_str());
        let clean: String = clean.chars().take(200).collect();
        out.push(if device { format!("_{clean}") } else { clean });
        deep += 1;
    }
    (deep > 0 && deep < 64).then_some(out)
}

#[cfg(windows)]
pub fn long(p: &Path) -> PathBuf {
    let w = crate::swift::long(p);
    PathBuf::from(String::from_utf16_lossy(&w[..w.len() - 1]))
}

#[cfg(not(windows))]
pub fn long(p: &Path) -> PathBuf {
    p.into()
}

/// Lo crea sin pisar nada: dos nombres que Windows ve iguales quedan los dos.
pub fn fresh(at: &Path) -> std::io::Result<(PathBuf, fs::File)> {
    let (stem, ext) = (at.file_stem().unwrap_or_default().to_string_lossy().into_owned(), at.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
    for i in 1..1000 {
        let p = if i == 1 { at.to_path_buf() } else { at.with_file_name(format!("{stem} ({i}){ext}")) };
        match fs::OpenOptions::new().write(true).create_new(true).open(long(&p)) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// Lo que dice que trae.
#[derive(Debug, Default, PartialEq)]
pub struct Sum {
    pub files: u64,
    pub bytes: u64,
    /// Alguno no dice cuánto pesa.
    pub vague: bool,
}

/// Cuántas cosas se sacan como mucho, y cuánto sin preguntar.
pub const MOST: u64 = 200_000;
pub const QUIET: u64 = 2 << 30;

/// Si hay que preguntar antes: es mucho, no dice cuánto, o es una cantidad absurda para lo que pesa.
pub fn doubt(s: &Sum, packed: u64) -> bool {
    s.bytes > QUIET || s.vague && packed > 200 << 20 || s.bytes > 50 << 20 && s.bytes / packed.max(1) > 200
}

#[cfg(windows)]
pub use live::{Progress, Why, house, list, open, tidy};

#[cfg(windows)]
mod live {
    use super::*;
    use crate::swift;
    use std::{ffi::{CStr, c_char, c_void}, io::Write, os::windows::ffi::OsStrExt, sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, time::{Duration, SystemTime}};
    use windows::core::PCWSTR;

    crate::from_dll! { "archiveint.dll",
        fn archive_read_new() -> *mut c_void;
        fn archive_read_support_filter_all(a: *mut c_void) -> i32;
        fn archive_read_support_format_all(a: *mut c_void) -> i32;
        fn archive_read_open_filename_w(a: *mut c_void, name: *const u16, block: usize) -> i32;
        fn archive_read_open_filenames(a: *mut c_void, names: *const *const u8, block: usize) -> i32;
        fn archive_read_next_header(a: *mut c_void, entry: *mut *mut c_void) -> i32;
        fn archive_read_data(a: *mut c_void, to: *mut u8, n: usize) -> isize;
        fn archive_read_free(a: *mut c_void) -> i32;
        fn archive_error_string(a: *mut c_void) -> *const c_char;
        fn archive_entry_pathname_w(e: *mut c_void) -> *const u16;
        fn archive_entry_pathname_utf8(e: *mut c_void) -> *const c_char;
        fn archive_entry_hardlink_w(e: *mut c_void) -> *const u16;
        fn archive_entry_filetype(e: *mut c_void) -> u16;
        fn archive_entry_size(e: *mut c_void) -> i64;
        fn archive_entry_size_is_set(e: *mut c_void) -> i32;
        fn archive_entry_mtime(e: *mut c_void) -> i64;
        fn archive_entry_is_encrypted(e: *mut c_void) -> i32;
    }

    #[derive(Debug, PartialEq)]
    pub enum Why {
        /// Este Windows no trae cómo leerlo.
        Unable,
        /// Con contraseña.
        Locked,
        /// Dañado o de un tipo que no se entiende.
        Broken(String),
        /// Quiso sacar más de lo que dijo.
        Bomb,
        Full(String),
        Stopped,
    }

    #[derive(Default)]
    pub struct Progress {
        pub stop: AtomicBool,
        pub files: AtomicU64,
        pub bytes: AtomicU64,
        /// Lo que no se sacó por no ser seguro: enlaces y nombres que salen de la carpeta.
        pub skipped: AtomicU64,
    }

    /// Un comprimido abierto. Se cierra al soltarlo.
    struct Reader(*mut c_void);

    impl Drop for Reader {
        fn drop(&mut self) {
            unsafe { archive_read_free(self.0) };
        }
    }

    struct Entry {
        name: String,
        dir: bool,
        file: bool,
        size: Option<u64>,
        time: i64,
        locked: bool,
    }

    /// El nombre en las letras del idioma de Windows, terminado en cero, si no pierde ninguna.
    fn ansi(p: &Path) -> Option<Vec<u8>> {
        use windows::Win32::Globalization::{CP_ACP, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte};
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let (mut out, mut lost) = (vec![0u8; w.len() * 4], windows::core::BOOL(0));
        let n = unsafe { WideCharToMultiByte(CP_ACP, WC_NO_BEST_FIT_CHARS, &w, Some(&mut out), None, Some(&mut lost)) };
        out.truncate(n as usize);
        (n > 0 && !lost.as_bool()).then_some(out)
    }

    impl Reader {
        fn open(path: &Path) -> Result<Self, Why> {
            unsafe {
                let a = archive_read_new().filter(|a| !a.is_null()).ok_or(Why::Unable)?;
                let r = Reader(a);
                archive_read_support_filter_all(a).ok_or(Why::Unable)?;
                archive_read_support_format_all(a).ok_or(Why::Unable)?;
                let parts = volumes(path);
                let opened = if let [one] = &parts[..] {
                    let name: Vec<u16> = one.as_os_str().encode_wide().chain([0]).collect();
                    archive_read_open_filename_w(a, name.as_ptr(), 1 << 16)
                } else {
                    // ponytail: para varios solo hay la versión con letras del idioma de Windows; un nombre en otro
                    // alfabeto no abre si viene en partes. Con funciones de lectura propias sí se podría.
                    let names: Vec<Vec<u8>> = parts.iter().map(|p| ansi(p)).collect::<Option<_>>().ok_or_else(|| Why::Broken(String::new()))?;
                    let list: Vec<*const u8> = names.iter().map(|n| n.as_ptr()).chain([std::ptr::null()]).collect();
                    archive_read_open_filenames(a, list.as_ptr(), 1 << 16)
                };
                match opened.ok_or(Why::Unable)? {
                    // -20 es un aviso: se puede seguir.
                    -20.. => Ok(r),
                    _ => Err(r.why()),
                }
            }
        }

        fn why(&self) -> Why {
            let t = unsafe { archive_error_string(self.0).filter(|t| !t.is_null()).map(|t| CStr::from_ptr(t).to_string_lossy().into_owned()) }.unwrap_or_default();
            let low = t.to_lowercase();
            if ["encrypt", "passphrase", "password"].iter().any(|w| low.contains(w)) { Why::Locked } else { Why::Broken(t) }
        }

        fn next(&self) -> Result<Option<Entry>, Why> {
            let mut e = std::ptr::null_mut();
            unsafe {
                match archive_read_next_header(self.0, &mut e).ok_or(Why::Unable)? {
                    1 => return Ok(None),
                    -20.. => {}
                    _ => return Err(self.why()),
                }
                let name = match archive_entry_pathname_w(e).filter(|n| !n.is_null()) {
                    Some(n) => String::from_utf16_lossy(PCWSTR(n).as_wide()),
                    None => archive_entry_pathname_utf8(e).filter(|n| !n.is_null()).map(|n| CStr::from_ptr(n).to_string_lossy().into_owned()).unwrap_or_default(),
                };
                let kind = archive_entry_filetype(e).unwrap_or(0) & 0o170000;
                // Un enlace puede apuntar fuera: no se sacan.
                let linked = archive_entry_hardlink_w(e).is_some_and(|l| !l.is_null());
                Ok(Some(Entry {
                    name, dir: kind == 0o040000, file: kind == 0o100000 && !linked,
                    size: archive_entry_size_is_set(e).filter(|s| *s != 0).and_then(|_| archive_entry_size(e)).map(|s| s.max(0) as u64),
                    time: archive_entry_mtime(e).unwrap_or(0), locked: archive_entry_is_encrypted(e).unwrap_or(0) == 1,
                }))
            }
        }
    }

    /// Lo que trae, sin sacar nada.
    pub fn list(path: &Path) -> Result<Sum, Why> {
        let r = Reader::open(path)?;
        let mut s = Sum::default();
        while let Some(e) = r.next()? {
            if e.locked {
                return Err(Why::Locked);
            }
            s.files += 1;
            s.bytes = s.bytes.saturating_add(e.size.unwrap_or(0));
            s.vague |= e.file && e.size.is_none();
            if s.files > MOST {
                return Err(Why::Bomb);
            }
        }
        // Un .tar.gz suelto no dice nada de sí hasta abrirlo entero; un archivo que no es un comprimido, tampoco trae nada.
        if s.files == 0 { Err(Why::Broken(String::new())) } else { Ok(s) }
    }

    /// Saca todo a `to`, que no existe todavía. `most`: los bytes que se aceptan, diga lo que diga el archivo.
    pub fn open(path: &Path, to: &Path, most: u64, p: &Progress) -> Result<(), Why> {
        let r = Reader::open(path)?;
        let full = |e: std::io::Error| Why::Full(e.to_string());
        fs::create_dir_all(to).map_err(full)?;
        // La marca de «bajado de internet»: Windows avisa antes de abrir un programa que la tenga.
        let mark = fs::read(stream(path)).ok().filter(|m| m.len() < 64 << 10);
        let mut b = vec![0u8; 1 << 18];
        while let Some(e) = r.next()? {
            if p.stop.load(Relaxed) {
                return Err(Why::Stopped);
            }
            if e.locked {
                return Err(Why::Locked);
            }
            let Some(at) = safe(&e.name).filter(|_| e.dir || e.file) else {
                p.skipped.fetch_add(1, Relaxed);
                continue;
            };
            let at = to.join(at);
            if e.dir {
                let _ = fs::create_dir_all(long(&at));
                continue;
            }
            if p.files.fetch_add(1, Relaxed) >= MOST {
                return Err(Why::Bomb);
            }
            if let Some(d) = at.parent() {
                fs::create_dir_all(long(d)).map_err(full)?;
            }
            let (at, mut f) = fresh(&at).map_err(full)?;
            loop {
                let n = unsafe { archive_read_data(r.0, b.as_mut_ptr(), b.len()) }.ok_or(Why::Unable)?;
                // -20 es un aviso, no un error; -10, que lo intente otra vez.
                match n {
                    0 => break,
                    -10 => continue,
                    n if n < 0 => return Err(r.why()),
                    _ => {}
                }
                if p.bytes.fetch_add(n as u64, Relaxed) + n as u64 > most {
                    return Err(Why::Bomb);
                }
                if p.stop.load(Relaxed) {
                    return Err(Why::Stopped);
                }
                f.write_all(&b[..n as usize]).map_err(full)?;
            }
            if e.time > 0 {
                // Nunca en el futuro: por la fecha se sabe después si alguien lo cambió.
                let when = (SystemTime::UNIX_EPOCH + Duration::from_secs(e.time.min(1 << 40) as u64)).min(SystemTime::now());
                let _ = f.set_modified(when);
            }
            drop(f);
            if let Some(m) = &mark {
                // En un disco que no las guarda (exFAT) no hay cómo.
                let _ = fs::write(stream(&at), m);
            }
        }
        Ok(())
    }

    fn stream(p: &Path) -> PathBuf {
        let mut s = long(p).into_os_string();
        s.push(":Zone.Identifier");
        s.into()
    }

    /// Donde quedan los que se abren como carpeta. Fuera de Roaming: pueden ser pesados.
    pub fn house() -> PathBuf {
        PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Dockito").join("abiertos")
    }

    /// Si alguien cambió algo de lo que se sacó ahí: entonces no se borra.
    pub fn touched(dir: &Path, since: SystemTime) -> bool {
        let yes = AtomicBool::new(false);
        swift::sweep(vec![(dir.to_path_buf(), ())], false, &yes, |d, ()| {
            let mut more = vec![];
            for e in fs::read_dir(long(d)).into_iter().flatten().flatten() {
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    more.push((e.path(), ()));
                } else if m.modified().is_ok_and(|t| t > since) {
                    yes.store(true, Relaxed);
                }
            }
            more
        });
        yes.load(Relaxed)
    }

    /// Borra los que se abrieron hace más de un día y nadie cambió. Lo que esté en uso se queda para la próxima.
    pub fn tidy(older: Duration) {
        for e in fs::read_dir(house()).into_iter().flatten().flatten() {
            // `listo` se escribe al terminar de sacarlo; sin él quedó a medias.
            let done = fs::metadata(e.path().join("listo")).and_then(|m| m.modified()).ok();
            let Some(born) = done.or_else(|| e.metadata().and_then(|m| m.modified()).ok()) else { continue };
            if born.elapsed().is_ok_and(|t| t > older) && !(done.is_some() && touched(&e.path(), born + Duration::from_secs(2))) {
                let _ = fs::remove_dir_all(long(&e.path()));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Con los archivos de prueba de libarchive, si están: `COMPRIMIDOS` dice dónde. Necesita archiveint.dll.
        #[test]
        #[ignore]
        fn real_ones_open() {
            let from = PathBuf::from(std::env::var("COMPRIMIDOS").unwrap());
            let out = std::env::temp_dir().join(format!("dockito-abre-{}", std::process::id()));
            let mut names: Vec<_> = fs::read_dir(&from).unwrap().flatten().map(|e| e.path()).filter(|p| suits(&p.to_string_lossy())).collect();
            names.sort();
            for p in names {
                let to = out.join(p.file_name().unwrap());
                let (s, go) = (list(&p), Progress::default());
                let r = open(&p, &to, 64 << 20, &go);
                println!("{} lista={s:?} saca={r:?} {} archivos, {} bytes, {} saltados", p.file_name().unwrap().to_string_lossy(), go.files.load(Relaxed), go.bytes.load(Relaxed), go.skipped.load(Relaxed));
            }
            // Nada cayó fuera de su carpeta.
            assert!(!out.parent().unwrap().join("afuera.txt").exists() && !out.join("afuera.txt").exists());
            let _ = fs::remove_dir_all(out);
        }

        #[test]
        fn nothing_is_overwritten() {
            let dir = std::env::temp_dir().join(format!("dockito-fresco-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let names: Vec<_> = (0..3).map(|_| fresh(&dir.join("a.txt")).unwrap().0.file_name().unwrap().to_string_lossy().into_owned()).collect();
            assert_eq!(names, ["a.txt", "a (2).txt", "a (3).txt"]);
            let since = SystemTime::now() - Duration::from_secs(5);
            assert!(touched(&dir, since) && !touched(&dir, SystemTime::now() + Duration::from_secs(5)));
            let _ = fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_escapes() {
        let s = |n: &str| safe(n).map(|p| p.to_string_lossy().replace('\\', "/"));
        for bad in ["../afuera.txt", "a/../../b", r"a\..\..\b", "..", "", "/", "./.", "...", r"\\"] {
            assert_eq!(s(bad), None, "{bad}");
        }
        for (name, want) in [("a/b.txt", "a/b.txt"), ("/etc/x", "etc/x"), (r"C:\Windows\x.dll", "C_/Windows/x.dll"), (r"\\servidor\x", "servidor/x"), ("./a//b", "a/b"), ("foto.jpg:oculto", "foto.jpg_oculto"), ("nul.txt", "_nul.txt"), ("com1", "_com1"), ("a. ", "a"), ("x\u{0}y", "x_y")] {
            assert_eq!(s(name).as_deref(), Some(want), "{name}");
        }
        assert_eq!(safe(&"a/".repeat(100)), None);
    }

    #[test]
    fn names_and_volumes() {
        assert_eq!(["Fotos.RAR", "x.tar.gz", "y.part01.rar", ".7z"].map(stem), ["Fotos", "x", "y", "archivo"]);
        assert!(suits("A.Tar.Gz") && !suits("a.zip") && !suits("a.gz"));
        let dir = std::env::temp_dir().join(format!("dockito-partes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 1..=3 {
            std::fs::write(dir.join(format!("z.part0{i}.rar")), "x").unwrap();
        }
        assert_eq!((volumes(&dir.join("z.part02.rar")).len(), volumes(&dir.join("z.rar")).len()), (3, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bomb_is_doubted() {
        let s = |bytes, vague| Sum { files: 1, bytes, vague };
        assert!(!doubt(&s(40 << 20, false), 1000) && !doubt(&s(1 << 30, false), 300 << 20));
        assert!(doubt(&s(1 << 30, false), 1 << 20) && doubt(&s(3 << 30, false), 2 << 30) && doubt(&s(0, true), 300 << 20));
    }
}
