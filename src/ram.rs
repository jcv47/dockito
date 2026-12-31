//! Memoria para los juegos: quién la usa, y cómo dejarla libre sin cerrar nada que tenga ventana.
//! No toca el juego, lo de Windows ni la reserva: esa la suelta Windows solo cuando alguien la pide.

use crate::{back::Group, lean, shell};
use std::{sync::Mutex, time::Duration};
use windows::Win32::{Foundation::*, System::{ProcessStatus::EmptyWorkingSet, SystemInformation::*, Threading::*}, UI::WindowsAndMessaging::*};

/// En eso está, y lo que había en uso antes y después de la última vez.
pub static LAST: Mutex<(bool, Option<(u64, u64)>)> = Mutex::new((false, None));

/// En uso, y toda.
pub fn used() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

/// Las apps abiertas, con y sin ventana, con la memoria que solo usa cada una.
pub fn apps() -> Vec<Group> {
    let mem = lean::memory();
    let mut all = shell::running();
    all.iter_mut().for_each(|g| g.mem = g.pids.iter().filter_map(|p| mem.get(p)).sum());
    all
}

/// Lo que se hace con una app: `None`, nada; `Some(true)`, cerrarla; `Some(false)`, que suelte lo que no usa.
fn fate(g: &Group, close: &[String], front: u32) -> Option<bool> {
    // La que está delante es el juego, o lo que el usuario mira. Otro juego abierto tampoco se toca.
    let kept = g.pids.contains(&front) || crate::draw::is_game(&g.path);
    (!kept).then(|| !g.shown && close.contains(&g.path))
}

/// Libera la memoria en otro hilo: cierra las de `close` que no tengan ventana, y las demás sueltan lo que
/// no están usando. Al acabar llega `news` a esa ventana.
pub fn free(close: Vec<String>, front: HWND, news: Option<(HWND, u32, usize)>) {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(front, Some(&mut pid)) };
    if std::mem::replace(&mut LAST.lock().unwrap().0, true) {
        return;
    }
    let news = news.map(|n| (n.0.0 as isize, n.1, n.2));
    std::thread::spawn(move || {
        let before = used().0;
        for g in shell::running() {
            match fate(&g, &close, pid) {
                Some(true) => _ = shell::quit(&g.path),
                Some(false) => g.pids.iter().for_each(|&p| unsafe {
                    // Lo que vuelva a necesitar lo recupera solo, sin perder nada.
                    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, p) {
                        let _ = EmptyWorkingSet(h);
                        let _ = CloseHandle(h);
                    }
                }),
                None => {}
            }
        }
        // Lo que se soltó con cambios cuenta como usado hasta que Windows lo guarda.
        std::thread::sleep(Duration::from_millis(2500));
        *LAST.lock().unwrap() = (false, Some((before, used().0)));
        if let Some((h, msg, w)) = news {
            let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(w), LPARAM(0)) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_and_open_windows_are_safe() {
        let g = |path: &str, pid, shown| Group { path: path.into(), pids: vec![pid], mem: 0, shown };
        let close = [r"c:\a.exe".to_string(), r"c:\b.exe".into(), r"d:\steamapps\common\j\j.exe".into()];
        let what = |g: Group| fate(&g, &close, 7);
        assert_eq!(what(g(r"c:\a.exe", 1, false)), Some(true));
        assert_eq!(what(g(r"c:\b.exe", 2, true)), Some(false));
        assert_eq!(what(g(r"c:\otra.exe", 3, false)), Some(false));
        assert_eq!(what(g(r"c:\a.exe", 7, false)), None);
        assert_eq!(what(g(r"d:\steamapps\common\j\j.exe", 4, false)), None);
    }

    #[test]
    fn memory_is_measured() {
        let (now, all) = used();
        assert!(now > 0 && now < all);
        assert!(apps().iter().all(|g| !g.pids.is_empty() && !g.path.starts_with(r"c:\windows\")));
    }
}
