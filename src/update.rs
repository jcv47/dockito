//! Actualización desde las versiones publicadas en GitHub.
//!
//! Descarga con el `curl.exe` que trae Windows desde 2018: nada de HTTP ni TLS
//! dentro del dock, y cero memoria mientras no se usa.

use crate::{config::newer, install};
use std::{fs, os::windows::process::CommandExt, path::Path, process::Command, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, thread};
use windows::Win32::{Foundation::*, System::Threading::CREATE_NO_WINDOW, UI::WindowsAndMessaging::PostMessageW};

/// `usuario/repo`. GitHub Actions lo define al compilar; una copia compilada a
/// mano no se actualiza sola.
pub const REPO: Option<&str> = option_env!("GITHUB_REPOSITORY");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, PartialEq)]
pub enum State {
    Idle,
    Busy,
    Latest,
    /// Descargada y en su sitio: falta reiniciar el dock.
    Ready(String),
    Failed(String),
}

static LEAVING: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State::Idle);

pub fn state() -> State {
    STATE.lock().map_or(State::Idle, |s| s.clone())
}

fn set(s: State) {
    if let Ok(mut state) = STATE.lock() {
        *state = s;
    }
}

/// Solo se actualiza la copia instalada: el resto no sabemos de quién es.
pub fn available() -> bool {
    REPO.is_some() && install::is_installed()
}

/// Busca y descarga en segundo plano. Al terminar envía `msg` a `hwnd`.
pub fn check(hwnd: HWND, msg: u32) {
    if !available() || matches!(state(), State::Busy | State::Ready(_)) {
        return;
    }
    set(State::Busy);
    let hwnd = hwnd.0 as isize;
    thread::spawn(move || {
        set(run().unwrap_or_else(State::Failed));
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
    });
}

fn run() -> Result<State, String> {
    let exe = install::exe();
    let (new, old, info) = (exe.with_extension("new"), exe.with_extension("old"), exe.with_extension("txt"));
    let base = format!("https://github.com/{}/releases", REPO.unwrap_or_default());
    download(&format!("{base}/latest/download/version.txt"), &info, 180)?;
    let version = fs::read_to_string(&info).unwrap_or_default().trim().to_string();
    let _ = fs::remove_file(&info);
    if !newer(&version, VERSION) {
        return Ok(State::Latest);
    }
    download(&format!("{base}/download/v{version}/dockito.exe"), &new, 180)?;
    // Ni una página de error, ni una descarga cortada, ni un archivo que no sea el que se publicó.
    let sum = download(&format!("{base}/download/v{version}/dockito.exe.sha256"), &info, 60).map(|_| fs::read_to_string(&info).unwrap_or_default());
    let _ = fs::remove_file(&info);
    let bytes = fs::read(&new).map_err(|e| e.to_string())?;
    if !bytes.starts_with(b"MZ") || !matches(&sum.unwrap_or_default(), &bytes) {
        let _ = fs::remove_file(&new);
        return Err(crate::lang::tr("la descarga llegó dañada", "the download was damaged").into());
    }
    // Un .exe abierto no se puede sobrescribir, pero sí renombrar.
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&new, &exe) {
        let _ = fs::rename(&old, &exe);
        return Err(e.to_string());
    }
    Ok(State::Ready(version))
}

/// Si `bytes` es lo que dice el resumen, en el formato de `sha256sum`.
fn matches(sum: &str, bytes: &[u8]) -> bool {
    use windows::Win32::Security::Cryptography::*;
    let mut h = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut h) }.is_ok();
    let hex: String = h.iter().map(|b| format!("{b:02x}")).collect();
    ok && sum.split_whitespace().next().is_some_and(|s| s.eq_ignore_ascii_case(&hex))
}

/// `wait`: los segundos que se le dan, como mucho.
pub fn download(url: &str, to: &Path, wait: u32) -> Result<(), String> {
    let curl = Path::new(&std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join(r"System32\curl.exe");
    let ok = Command::new(curl)
        .args(["-gfsSL", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", "30000000", "--connect-timeout", &wait.min(20).to_string(), "--max-time", &wait.to_string(), "-o"])
        .arg(to)
        .arg(url)
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    ok.then_some(()).ok_or_else(|| crate::lang::tr("no se pudo conectar", "could not connect").into())
}

/// Abre la versión recién instalada, que espera a que esta se cierre.
/// Si este proceso se va para que entre la versión nueva.
pub fn leaving() -> bool {
    LEAVING.load(Relaxed)
}

pub fn restart(show_settings: bool) {
    LEAVING.store(true, Relaxed);
    let mut c = Command::new(install::exe());
    c.arg("--actualizado");
    if show_settings {
        c.arg("ajustes");
    }
    let _ = c.spawn();
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_was_published() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  dockito.exe\n";
        assert!(super::matches(sum, b"abc"));
        assert!(!super::matches(sum, b"abd") && !super::matches("", b"abc") && !super::matches("Not Found", b"abc"));
    }
}
