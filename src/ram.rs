//! Memoria para los juegos: quién la usa, y cómo dejarla libre sin cerrar nada que tenga ventana.
//! El juego no se toca. La limpieza a fondo hace además lo de RAMMap con lo de Windows y la caché: eso pide ser
//! administrador, así que lo hace una copia aparte de este programa, en una carpeta donde solo escribe un administrador.

use crate::{back::Group, lean, shell};
use std::{ffi::c_void, fs, os::windows::process::CommandExt, path::PathBuf, process::Command, sync::Mutex, time::Duration};
use windows::{
    Win32::{Foundation::*, Security::*, System::{Memory::SetSystemFileCacheSize, ProcessStatus::EmptyWorkingSet, RemoteDesktop::ProcessIdToSessionId, SystemInformation::*, Threading::*}, UI::{Shell::FOLDERID_ProgramFiles, WindowsAndMessaging::*}},
    core::*,
};

/// En uso y en caché: antes y después.
pub type Freed = [(u64, u64); 2];
/// En eso está, y cómo fue la última vez.
pub static LAST: Mutex<(bool, Option<Freed>)> = Mutex::new((false, None));

// Sin documentar, pero son las de siempre: las usan RAMMap, System Informer y Mem Reduct.
windows_core::link!("ntdll.dll" "system" fn NtSetSystemInformation(class: i32, info: *mut c_void, len: u32) -> NTSTATUS);
windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(class: i32, info: *mut c_void, len: u32, out: *mut u32) -> NTSTATUS);
/// Las listas de la memoria, y juntar las páginas iguales.
const LISTS: i32 = 80;
const COMBINE: i32 = 130;

/// El programa que limpia a fondo, su tarea, y la señal de que quedó todo puesto.
const HELPER: &str = "dockito-memoria.exe";
const TASK: &str = "Dockito memoria";
const MARK: &str = "memoria.xml";
/// Con lo que se llama.
pub const ORDER: &str = "--memoria";

/// En uso, y toda.
pub fn used() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

/// Lo que Windows guarda por si acaso. Cuenta como libre: lo suelta cuando alguien lo pide.
pub fn cached() -> u64 {
    // Lo quinto en adelante son las páginas en espera, por prioridad.
    let mut b = [0usize; 22];
    let r = unsafe { NtQuerySystemInformation(LISTS, b.as_mut_ptr().cast(), size_of_val(&b) as u32, &mut 0) };
    if r.is_ok() { b[5..13].iter().sum::<usize>() as u64 * 4096 } else { 0 }
}

fn home() -> Option<PathBuf> {
    // La carpeta, preguntada a Windows: la variable de entorno la puede cambiar cualquiera.
    crate::find::known_folder(&FOLDERID_ProgramFiles).map(|p| p.join("Dockito"))
}

/// Si la limpieza a fondo está puesta.
pub fn deep() -> bool {
    home().is_some_and(|h| h.join(MARK).exists())
}

/// La tarea: corre como Windows, solo cuando se le pide, y la puede pedir quien esté usando el PC.
/// No recibe nada de fuera, así que pedirla solo sirve para limpiar.
fn task(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Dockito: libera la memoria a fondo cuando se lo pides.</Description><SecurityDescriptor>D:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;GRGX;;;IU)</SecurityDescriptor></RegistrationInfo>
<Principals><Principal id="A"><UserId>S-1-5-18</UserId></Principal></Principals>
<Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT1M</ExecutionTimeLimit></Settings>
<Actions Context="A"><Exec><Command>{exe}</Command><Arguments>{ORDER}</Arguments></Exec></Actions>
</Task>"#)
}

/// Las órdenes para quitar la limpieza a fondo; ninguna si no está.
pub fn remove() -> Vec<String> {
    let Some(h) = home().filter(|_| deep()) else { return vec![] };
    vec![format!(r#"{}\schtasks.exe /delete /tn "{TASK}" /f"#, shell::system32()), format!(r#"rd /s /q "{}""#, h.display())]
}

/// Pone o quita la limpieza a fondo, con un permiso.
pub fn set_deep(on: bool) {
    if std::mem::replace(&mut LAST.lock().unwrap().0, true) {
        return;
    }
    std::thread::spawn(move || {
        if let (true, Some(h), Ok(me)) = (on, home(), std::env::current_exe()) {
            let (exe, xml, dir) = (h.join(HELPER), shell::dir().join(MARK), shell::system32());
            let text: Vec<u8> = std::iter::once(0xfeff).chain(task(&exe.to_string_lossy()).encode_utf16()).flat_map(u16::to_le_bytes).collect();
            if fs::write(&xml, text).is_ok() {
                // La señal va de última, y solo si lo demás salió bien.
                shell::elevated(&[format!(
                    r#"(if not exist "{h}" md "{h}") & copy /y "{}" "{}" && {dir}\schtasks.exe /create /f /tn "{TASK}" /xml "{x}" && copy /y "{x}" "{}""#,
                    me.display(), exe.display(), h.join(MARK).display(), h = h.display(), x = xml.display(),
                )]);
                let _ = fs::remove_file(&xml);
            }
        } else if !on {
            shell::elevated(&remove());
        }
        LAST.lock().unwrap().0 = false;
    });
}

/// Pide la limpieza a fondo y espera a que acabe.
fn ask_deep() {
    let run = Command::new(format!(r"{}\schtasks.exe", shell::system32())).args(["/run", "/tn", TASK]).creation_flags(0x08000000).output();
    if !run.is_ok_and(|r| r.status.success()) {
        return;
    }
    let mut seen = false;
    for i in 0..100 {
        std::thread::sleep(Duration::from_millis(200));
        let here = lean::running(HELPER);
        if seen && !here || !seen && i > 15 {
            break;
        }
        seen |= here;
    }
}

/// Lo que hace esa copia, como administrador, y se acaba: lo mismo que el menú "Empty" de RAMMap, sin tocar
/// las apps de quien usa el PC. Sin permiso no hace nada.
pub fn scrub() {
    unsafe {
        for p in [SE_PROF_SINGLE_PROCESS_NAME, SE_INCREASE_QUOTA_NAME, SE_DEBUG_NAME] {
            let (mut t, mut id) = (HANDLE::default(), LUID::default());
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut t).is_ok() {
                if LookupPrivilegeValueW(None, p, &mut id).is_ok() {
                    let new = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
                    let _ = AdjustTokenPrivileges(t, false, Some(&new), 0, None, None);
                }
                let _ = CloseHandle(t);
            }
        }
        // Los servicios. Los juegos nunca están en su sesión, y el antivirus no se deja.
        for pid in lean::memory().into_keys() {
            let mut session = 1;
            if pid > 4 && ProcessIdToSessionId(pid, &mut session).is_ok() && session == 0 {
                release(pid);
            }
        }
        // La caché de archivos que está en uso.
        let _ = SetSystemFileCacheSize(usize::MAX, usize::MAX, 0);
        // Las páginas repetidas se quedan en una sola.
        let mut same = [0usize; 3];
        let _ = NtSetSystemInformation(COMBINE, same.as_mut_ptr().cast(), size_of_val(&same) as u32);
        // Lo que falta por guardar, al disco; y después la caché en espera.
        for mut order in [3i32, 4] {
            let _ = NtSetSystemInformation(LISTS, (&raw mut order).cast(), 4);
        }
    }
}

/// Que suelte lo que no está usando. Lo que vuelva a necesitar lo recupera solo, sin perder nada.
fn release(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid) {
            let _ = EmptyWorkingSet(h);
            let _ = CloseHandle(h);
        }
    }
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
        let before = (used().0, cached());
        for g in shell::running() {
            match fate(&g, &close, pid) {
                Some(true) => _ = shell::quit(&g.path),
                Some(false) => g.pids.iter().for_each(|&p| release(p)),
                None => {}
            }
        }
        // Lo que se soltó con cambios cuenta como usado hasta que Windows lo guarda.
        std::thread::sleep(Duration::from_millis(if deep() { 500 } else { 2500 }));
        if deep() {
            ask_deep();
        }
        *LAST.lock().unwrap() = (false, Some([(before.0, used().0), (before.1, cached())]));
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
        let g = |path: &str, pid, shown| Group { path: path.into(), pids: vec![pid], mem: 0, shown, system: false };
        let close = [r"c:\a.exe".to_string(), r"c:\b.exe".into(), r"d:\steamapps\common\j\j.exe".into()];
        let what = |g: Group| fate(&g, &close, 7);
        assert_eq!(what(g(r"c:\a.exe", 1, false)), Some(true));
        assert_eq!(what(g(r"c:\b.exe", 2, true)), Some(false));
        assert_eq!(what(g(r"c:\otra.exe", 3, false)), Some(false));
        assert_eq!(what(g(r"c:\a.exe", 7, false)), None);
        assert_eq!(what(g(r"d:\steamapps\common\j\j.exe", 4, false)), None);
    }

    /// El examen de la limpieza a fondo es en un PC de verdad: aquí, que la tarea no acepte nada de fuera.
    #[test]
    fn the_task_only_cleans() {
        let t = task(r"C:\Program Files\Dockito & <x>\a.exe");
        assert!(t.contains("Dockito &amp; &lt;x>") && t.contains("<Arguments>--memoria</Arguments>") && !t.contains("$("));
        assert!(!t.contains("<Triggers>") && home().is_some());
    }

    #[test]
    fn memory_is_measured() {
        let (now, all) = used();
        assert!(now > 0 && now < all);
        assert!(apps().iter().all(|g| !g.pids.is_empty() && !g.path.starts_with(r"c:\windows\")));
    }
}
