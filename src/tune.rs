//! Lo de la pestaña Optimizar: archivos temporales, papelera, apps que abren con
//! Windows y sugerencias. Todo es del usuario: no pide permiso de administrador.

use crate::shell::{self, wide};
use std::{fs, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, SystemTime}};
use windows::{
    Win32::{Foundation::*, System::Registry::*, UI::{Shell::{SHQUERYRBINFO, SHQueryRecycleBinW}, WindowsAndMessaging::PostMessageW}},
    core::*,
};

const DAY: Duration = Duration::from_secs(24 * 3600);

#[derive(Default, Clone, Copy)]
pub struct Found {
    /// Lo que se puede borrar y lo que hay en la papelera, en bytes; sin dato mientras se cuenta.
    pub temp: Option<u64>,
    pub bin: Option<u64>,
    /// Lo que se liberó con el botón.
    pub freed: Option<u64>,
    pub busy: bool,
}

pub struct Tune {
    pub found: Arc<Mutex<Found>>,
    pub boot: Vec<Boot>,
}

impl Tune {
    pub fn new() -> Self {
        Self { found: Default::default(), boot: boots() }
    }

    /// Cuenta, y con `clean` borra antes. Al acabar, envía `msg` a `hwnd`.
    pub fn look(&self, hwnd: HWND, msg: u32, clean: bool) {
        let (out, hwnd) = (self.found.clone(), hwnd.0 as isize);
        if std::mem::replace(&mut out.lock().unwrap().busy, true) {
            return;
        }
        std::thread::spawn(move || {
            let dir = junk();
            let freed = clean.then(|| dir.as_deref().map_or(0, |d| sweep(d, DAY, true)));
            let temp = dir.as_deref().map_or(0, |d| sweep(d, DAY, false));
            let mut b = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            let bin = unsafe { SHQueryRecycleBinW(None, &mut b) }.map_or(0, |_| b.i64Size as u64);
            let mut f = out.lock().unwrap();
            *f = Found { temp: Some(temp), bin: Some(bin), freed: freed.or(f.freed), busy: false };
            drop(f);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
        });
    }
}

/// La carpeta de temporales. Cualquiera puede apuntarla a otro sitio: si no se llama así, no se toca.
fn junk() -> Option<PathBuf> {
    let dir = fs::canonicalize(std::env::temp_dir()).ok()?;
    is_junk(&dir).then_some(dir)
}

fn is_junk(dir: &Path) -> bool {
    dir.components().any(|c| ["temp", "tmp"].contains(&c.as_os_str().to_string_lossy().to_lowercase().as_str()))
}

/// Lo que ocupa lo que nadie usa, en bytes; con `clean`, lo que se borró de verdad.
/// Cada cosa de la carpeta sale entera o se queda entera.
fn sweep(dir: &Path, age: Duration, clean: bool) -> u64 {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let (path, size) = (e.path(), idle(&e.path(), age)?);
        if clean {
            // Con un enlace borra el enlace, nunca lo que hay al otro lado.
            let link = fs::symlink_metadata(&path).ok()?;
            let gone = if link.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            gone.ok()?;
        }
        Some(size)
    }).sum()
}

/// Tamaño, si todo lo de dentro es viejo y ningún programa lo tiene abierto.
fn idle(path: &Path, age: Duration) -> Option<u64> {
    let m = fs::symlink_metadata(path).ok()?;
    // Lo que sale de un .zip trae su fecha de antes: cuenta cuándo llegó aquí.
    let last = m.modified().ok()?.max(m.created().ok()?);
    if SystemTime::now().duration_since(last).ok()? < age || m.file_type().is_symlink() {
        return None;
    }
    if m.is_dir() {
        return fs::read_dir(path).ok()?.map(|e| idle(&e.ok()?.path(), age)).sum();
    }
    // Pedir escribir a solas falla si está abierto, y también si es un programa en marcha.
    match fs::OpenOptions::new().write(true).share_mode(0).open(path) {
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) => None,
        _ => Some(m.len()),
    }
}

/// Una app que abre con Windows.
pub struct Boot {
    pub name: String,
    pub on: bool,
    list: PCWSTR,
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_OK: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const LINKS_OK: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder");

/// Las del usuario. Las de todo el PC solo las cambia un administrador; Dockito tiene su propio interruptor.
fn boots() -> Vec<Boot> {
    let mut all: Vec<Boot> = names(RUN).into_iter().filter(|n| n != "Dockito").map(|n| Boot { on: allowed(RUN_OK, &n), name: n, list: RUN_OK }).collect();
    let dir = std::env::var("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    for e in dir.ok().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !n.eq_ignore_ascii_case("desktop.ini") {
            all.push(Boot { on: allowed(LINKS_OK, &n), name: n, list: LINKS_OK });
        }
    }
    all.sort_by_cached_key(|b| b.name.to_lowercase());
    all
}

impl Boot {
    pub fn label(&self) -> &str {
        self.name.strip_suffix(".lnk").unwrap_or(&self.name)
    }

    /// Igual que el Administrador de tareas: la app sigue en la lista, solo deja de abrirse sola.
    pub fn set(&mut self, on: bool) {
        let mut v = [0u8; 12];
        v[0] = if on { 2 } else { 3 };
        let name = wide(&self.name);
        let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, self.list, PCWSTR(name.as_ptr()), REG_BINARY.0, Some(v.as_ptr().cast()), 12) };
        if r == ERROR_SUCCESS {
            self.on = on;
        }
    }
}

fn allowed(list: PCWSTR, name: &str) -> bool {
    let (name, mut v, mut n) = (wide(name), [0u8; 12], 12u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, list, PCWSTR(name.as_ptr()), RRF_RT_REG_BINARY, None, Some(v.as_mut_ptr().cast()), Some(&mut n)) };
    r != ERROR_SUCCESS || v[0] & 1 == 0
}

fn names(path: PCWSTR) -> Vec<String> {
    let (mut key, mut all) = (HKEY::default(), vec![]);
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &mut key).is_err() {
            return all;
        }
        // Lo más largo que puede ser el nombre de un valor.
        let mut b = vec![0u16; 16384];
        let mut n = b.len() as u32;
        while RegEnumValueW(key, all.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
            all.push(String::from_utf16_lossy(&b[..n as usize]));
            n = b.len() as u32;
        }
        let _ = RegCloseKey(key);
    }
    all
}

const TIPS: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager");
/// Consejos, apps sugeridas en Inicio y en Configuración, y las que se instalan solas.
const ADS: [PCWSTR; 8] = [
    w!("SoftLandingEnabled"), w!("SilentInstalledAppsEnabled"), w!("SystemPaneSuggestionsEnabled"), w!("SubscribedContent-310093Enabled"),
    w!("SubscribedContent-338388Enabled"), w!("SubscribedContent-338389Enabled"), w!("SubscribedContent-353694Enabled"), w!("SubscribedContent-353696Enabled"),
];

pub fn ads() -> bool {
    ADS.iter().any(|n| shell::dword(TIPS, *n) != Some(0))
}

pub fn set_ads(on: bool) {
    ADS.iter().for_each(|n| shell::set_dword(TIPS, *n, on as u32));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_nobody_uses_goes() {
        assert!(is_junk(Path::new(r"C:\Users\ana\AppData\Local\Temp\2")) && !is_junk(Path::new(r"C:\Users\ana")) && !is_junk(Path::new(r"D:\")));
        let root = std::env::temp_dir().join(format!("dockito-limpia-{}", std::process::id()));
        let (dir, out) = (root.join("temp"), root.join("fuera"));
        for d in ["vieja", "usada"] {
            fs::create_dir_all(dir.join(d)).unwrap();
            fs::write(dir.join(d).join("a"), [0; 100]).unwrap();
            fs::write(dir.join(d).join("b"), [0; 50]).unwrap();
        }
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("mia"), [0; 10]).unwrap();
        // Un enlace a otra carpeta no se sigue.
        let link = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(dir.join("enlace")).arg(&out).output().unwrap();
        assert!(link.status.success());
        let open = fs::File::open(dir.join("usada").join("b")).unwrap();
        assert_eq!(sweep(&dir, DAY, true), 0, "lo de hoy no se toca");
        assert_eq!(sweep(&dir, Duration::ZERO, false), 150);
        assert_eq!(sweep(&dir, Duration::ZERO, true), 150);
        assert!(!dir.join("vieja").exists() && dir.join("usada").join("a").exists() && out.join("mia").exists());
        drop(open);
        let _ = fs::remove_dir(dir.join("enlace"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn startup_switch_goes_and_comes_back() {
        let mut b = Boot { name: "DockitoPrueba".into(), on: true, list: RUN_OK };
        for on in [false, true] {
            b.set(on);
            assert_eq!(allowed(RUN_OK, "DockitoPrueba"), on);
        }
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_OK, w!("DockitoPrueba")) };
    }
}
