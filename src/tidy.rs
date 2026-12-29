//! Ordena los archivos sueltos de una carpeta en subcarpetas por tipo. Nunca
//! pisa ni borra nada, y anota cada movimiento para poder volver atrás.

use crate::query::TYPES;
use std::{fs, io::{self, Write}, path::{Path, PathBuf}};

/// Accesos directos y descargas a medias: se quedan donde están.
const SKIP: [&str; 8] = ["lnk", "url", "ini", "tmp", "crdownload", "part", "partial", "opdownload"];

/// Archivos sueltos de la carpeta y a cuál irían, con el nombre en inglés o en español.
pub fn plan(dir: &Path, en: bool) -> Vec<(PathBuf, &'static str)> {
    let mut out = vec![];
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = f.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let own = f.file_name().to_str().is_none_or(|n| n.starts_with('.') || n.starts_with("~$"));
        if own || SKIP.contains(&ext.as_str()) || !f.metadata().is_ok_and(|m| m.is_file() && !hidden(&m)) {
            continue;
        }
        let kind = TYPES.iter().find(|k| k.2.split(' ').any(|e| e == ext)).map_or(["Otros", "Other"], |k| k.0);
        // Si ya se ordenó en el otro idioma, sigue en esas carpetas.
        let (kind, other) = (kind[en as usize], kind[!en as usize]);
        out.push((path, if !dir.join(kind).exists() && dir.join(other).exists() { other } else { kind }));
    }
    out
}

/// Devuelve cuántos se movieron y cuántos no se pudo (abiertos en otra app, por ejemplo).
pub fn run(dir: &Path, log: &Path, en: bool) -> io::Result<(usize, usize)> {
    let (mut done, mut failed) = (0, 0);
    let files = plan(dir, en);
    if files.is_empty() {
        return Ok((0, 0)); // Sin perder las notas de la vez anterior.
    }
    let mut notes = fs::File::create(log)?;
    for (from, kind) in files {
        let folder = dir.join(kind);
        if !folder.exists() && fs::create_dir(&folder).is_ok() {
            writeln!(notes, "\t{}", folder.display())?;
        }
        let part = |s: Option<&std::ffi::OsStr>| s.unwrap_or_default().to_string_lossy().into_owned();
        let (stem, ext) = (part(from.file_stem()), part(from.extension()));
        let name = |n: u32| format!("{stem}{}{}{ext}", if n > 1 { format!(" ({n})") } else { String::new() }, if ext.is_empty() { "" } else { "." });
        let to = (1..1000).map(|n| folder.join(name(n))).find(|p| !p.exists());
        // Se anota antes de mover: si algo se corta a mitad, igual se puede deshacer.
        let moved = to.is_some_and(|to| writeln!(notes, "{}\t{}", from.display(), to.display()).and_then(|_| shift(&from, &to)).is_ok());
        if moved { done += 1 } else { failed += 1 }
    }
    Ok((done, failed))
}

/// Devuelve todo a su lugar. Lo que no se pueda sigue anotado.
pub fn undo(log: &Path) -> io::Result<(usize, usize)> {
    let text = fs::read_to_string(log)?;
    let (mut done, mut left) = (0, vec![]);
    for line in text.lines().rev() {
        match line.split_once('\t') {
            // Solo se va si quedó vacía.
            Some(("", folder)) => drop(fs::remove_dir(folder)),
            Some((from, to)) if Path::new(to).exists() => match shift(Path::new(to), Path::new(from)) {
                Ok(()) => done += 1,
                Err(_) => left.push(line),
            },
            _ => {} // Ya no está ahí: se movió o se borró después.
        }
    }
    let failed = left.len();
    left.reverse();
    if left.is_empty() { fs::remove_file(log)? } else { fs::write(log, left.join("\n"))? }
    Ok((done, failed))
}

/// Mover sin pisar: `fs::rename` reemplaza lo que haya en el destino.
#[cfg(windows)]
fn shift(from: &Path, to: &Path) -> io::Result<()> {
    use crate::shell::wide;
    use windows::{Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW}, core::PCWSTR};
    let (from, to) = (wide(&from.to_string_lossy()), wide(&to.to_string_lossy()));
    unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(io::Error::other)
}

#[cfg(windows)]
fn hidden(m: &fs::Metadata) -> bool {
    std::os::windows::fs::MetadataExt::file_attributes(m) & 6 != 0 // Oculto o del sistema.
}

#[cfg(not(windows))]
fn shift(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() { Err(io::ErrorKind::AlreadyExists.into()) } else { fs::rename(from, to) }
}

#[cfg(not(windows))]
fn hidden(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let root = std::env::temp_dir().join(format!("dockito-{}", std::process::id()));
        let (dir, log) = (root.join("d"), root.join("log.txt"));
        fs::create_dir_all(dir.join("Imágenes")).unwrap();
        fs::create_dir_all(dir.join("proyecto")).unwrap();
        let put = |n: &str, t: &str| fs::write(dir.join(n), t).unwrap();
        let read = |n: &str| fs::read_to_string(dir.join(n)).ok();
        for n in ["a.JPG", "b.pdf", "raro.xyz", "sin extension", "app.lnk", "x.crdownload", "~$b.docx", "proyecto/c.pdf"] {
            put(n, n);
        }
        put("Imágenes/a.JPG", "otra");
        // En inglés, pero "Imágenes" ya existe.
        let kinds = |en| { let mut k: Vec<_> = plan(&dir, en).into_iter().map(|p| p.1).collect(); k.sort(); k };
        assert_eq!((kinds(true), kinds(false)), (vec!["Documents", "Imágenes", "Other", "Other"], vec!["Documentos", "Imágenes", "Otros", "Otros"]));
        assert_eq!(run(&dir, &log, false).unwrap(), (4, 0));
        // La que ya estaba no se pisa.
        assert_eq!((read("Imágenes/a.JPG").as_deref(), read("Imágenes/a (2).JPG").as_deref()), (Some("otra"), Some("a.JPG")));
        assert!(read("Documentos/b.pdf").is_some() && read("Otros/sin extension").is_some());
        assert!(["app.lnk", "x.crdownload", "~$b.docx", "proyecto/c.pdf"].iter().all(|n| read(n).is_some()));
        // Al volver tampoco se pisa lo nuevo, y queda pendiente.
        put("b.pdf", "nuevo");
        assert_eq!(undo(&log).unwrap(), (3, 1));
        assert_eq!(read("b.pdf").as_deref(), Some("nuevo"));
        fs::remove_file(dir.join("b.pdf")).unwrap();
        assert_eq!(undo(&log).unwrap(), (1, 0));
        assert_eq!(read("b.pdf").as_deref(), Some("b.pdf"));
        assert!(!dir.join("Otros").exists() && dir.join("Imágenes").exists() && !log.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
