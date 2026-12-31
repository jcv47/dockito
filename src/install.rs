//! Instalación para el usuario actual, sin permisos de administrador.

use crate::{config::newer, find, lang::tr, shell::{self, wide}};
use std::{env, fs, io, path::{Path, PathBuf}};
use windows::{
    Win32::{Foundation::*, System::{Com::*, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}},
    core::*,
};

const UNINSTALL: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Dockito");

const PLAYER: &str = r"Software\Classes\Dockito.Video";
const ABILITIES: &str = r"Software\Dockito\Capabilities";

pub fn exe() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Programs\Dockito\dockito.exe")
}

/// Si vino de la Microsoft Store: ella la instala, la actualiza y la quita.
pub fn packaged() -> bool {
    static IS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        let mut n = 0;
        unsafe { windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName(&mut n, None) == ERROR_INSUFFICIENT_BUFFER }
    });
    *IS
}

pub fn is_installed() -> bool {
    env::current_exe().is_ok_and(|me| me.to_string_lossy().eq_ignore_ascii_case(&exe().to_string_lossy()))
}

fn shortcut() -> PathBuf {
    shell::dir().with_file_name(r"Microsoft\Windows\Start Menu\Programs\Dockito.lnk")
}

pub fn ask(text: &str, buttons: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, PCWSTR(wide(text).as_ptr()), w!("Dockito"), buttons | MB_SETFOREGROUND) }
}

/// Al abrir una copia que no es la instalada, ofrece instalarla. Devuelve si
/// este proceso ya terminó su trabajo.
pub fn offer() -> bool {
    let Ok(me) = env::current_exe() else { return false };
    let exe = exe();
    if is_installed() || packaged() {
        return false;
    }
    let update = exe.exists();
    // La que se descargó el primer día se queda vieja mientras la instalada se
    // actualiza sola: abrirla no debe volver atrás.
    if update && !newer(env!("CARGO_PKG_VERSION"), &installed_version()) {
        shell::open(&exe.to_string_lossy(), "");
        return true;
    }
    let text = if update {
        tr("¿Actualizar Dockito a esta versión?\n\nTus ajustes y apps fijadas se conservan.", "Update Dockito to this version?\n\nYour settings and pinned apps are kept.")
    } else {
        tr("¿Instalar Dockito en tu PC?\n\nQuedará en el menú Inicio y se abrirá solo al encender el equipo.\n\nSi eliges No, se abrirá esta vez sin instalarse.", "Install Dockito on your PC?\n\nIt will be in the Start menu and open by itself when you turn on your computer.\n\nIf you choose No, it will open this time without installing.")
    };
    match ask(text, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => {}
        IDNO => return false,
        _ => return true,
    }
    close_running();
    close_finders();
    crate::boost::settle();
    match install(&me, &exe, update) {
        Ok(()) => {
            shell::open(&exe.to_string_lossy(), "");
            true
        }
        Err(e) => {
            ask(&say!("No se pudo instalar: {e}\n\nDockito se abrirá sin instalarse.", "Could not install: {e}\n\nDockito will open without installing."), MB_ICONWARNING);
            false
        }
    }
}

pub fn installed_version() -> String {
    let mut b = [0u16; 32];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, UNINSTALL, w!("DisplayVersion"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    if r == ERROR_SUCCESS { String::from_utf16_lossy(&b).trim_end_matches('\0').into() } else { String::new() }
}

/// Pone al día las copias que quedaron en el escritorio y en Descargas: las de
/// antes de la 0.14.1 instalarían su propia versión encima de la nueva.
fn refresh_copies() {
    let exe = exe();
    let Ok(new) = fs::read(&exe) else { return };
    // Un nombre interno que ha tenido siempre: así no se toca nada ajeno.
    let mark: Vec<u8> = r"Local\Dockito".encode_utf16().flat_map(u16::to_le_bytes).collect();
    for dir in [find::folder(0), find::folder(2)].into_iter().flatten() {
        for f in fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()) {
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if !name.starts_with("dockito") || !name.ends_with(".exe") || f == exe {
                continue;
            }
            let old = fs::read(&f).unwrap_or_default();
            if old != new && old.windows(mark.len()).any(|w| w == mark) {
                let _ = fs::copy(&exe, &f);
            }
        }
    }
}

fn install(me: &Path, exe: &Path, update: bool) -> io::Result<()> {
    if let Some(dir) = exe.parent() {
        fs::create_dir_all(dir)?;
    }
    // Leer y escribir en vez de `copy`: la copia no arrastra la marca de
    // "descargado de internet", que haría preguntar a Windows en cada arranque.
    fs::write(exe, fs::read(me)?)?;
    register(exe)?;
    // Al actualizar se respeta si el usuario lo había apagado.
    if !update || shell::autostart() {
        shell::set_autostart(Some(exe));
    }
    Ok(())
}

/// Acceso directo y ficha en Configuración > Aplicaciones.
fn register(exe: &Path) -> io::Result<()> {
    let path = wide(&exe.to_string_lossy());
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(path.as_ptr()))?;
        // Por su número de recurso: con el puesto, Windows seguiría mostrando el logo anterior a la 0.39.0 que tiene guardado.
        link.SetIconLocation(PCWSTR(path.as_ptr()), -1)?;
        link.SetDescription(PCWSTR(wide(tr("Dock estilo macOS", "macOS-style dock")).as_ptr()))?;
        link.cast::<IPersistFile>()?.Save(PCWSTR(wide(&shortcut().to_string_lossy()).as_ptr()), true)?;
    }
    offer_player(exe);
    let quoted = format!("\"{}\" --desinstalar", exe.display());
    for (name, value) in [
        (w!("DisplayName"), "Dockito"),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION")),
        (w!("DisplayIcon"), &*format!("{},-1", exe.display())),
        (w!("UninstallString"), &*quoted),
    ] {
        let v = wide(value);
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, UNINSTALL, name, REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2) }.ok()?;
    }
    let yes = 1u32;
    for name in [w!("NoModify"), w!("NoRepair")] {
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, UNINSTALL, name, REG_DWORD.0, Some((&raw const yes).cast()), 4) }.ok()?;
    }
    Ok(())
}

/// El reproductor de Dockito, entre los que Windows ofrece para abrir videos. Cuál se usa siempre
/// solo lo puede elegir la persona, en la Configuración de Windows.
pub fn offer_player(exe: &Path) {
    let set = |key: &str, name: &str, v: &str| shell::set_text(PCWSTR(wide(key).as_ptr()), PCWSTR(wide(name).as_ptr()), v);
    let kind = tr("Video", "Video");
    set(PLAYER, "", kind);
    set(&format!(r"{PLAYER}\DefaultIcon"), "", &format!("{},0", exe.display()));
    set(&format!(r"{PLAYER}\shell\open\command"), "", &format!("\"{}\" --video \"%1\"", exe.display()));
    set(ABILITIES, "ApplicationName", "Dockito");
    set(ABILITIES, "ApplicationDescription", tr("Reproductor de video de cristal", "Glass video player"));
    for ext in crate::dock::VIDEOS {
        set(&format!(r"{ABILITIES}\FileAssociations"), &format!(".{ext}"), "Dockito.Video");
        set(&format!(r"Software\Classes\.{ext}\OpenWithProgids"), "Dockito.Video", "");
    }
    set(r"Software\RegisteredApplications", "Dockito", ABILITIES);
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn withdraw_player() {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide(PLAYER).as_ptr()));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide(r"Software\Dockito").as_ptr()));
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(r"Software\RegisteredApplications"), w!("Dockito"));
        for ext in crate::dock::VIDEOS {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(wide(&format!(r"Software\Classes\.{ext}\OpenWithProgids")).as_ptr()), w!("Dockito.Video"));
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/// Primer arranque tras actualizarse solo.
pub fn finish_update() {
    close_running();
    let _ = fs::remove_file(exe().with_extension("old"));
    let _ = register(&exe());
    refresh_copies();
}

pub fn uninstall() {
    if ask(tr("¿Desinstalar Dockito?\n\nLa barra de Windows volverá a la normalidad.", "Uninstall Dockito?\n\nThe Windows taskbar will go back to normal."), MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
        return;
    }
    close_running();
    close_finders();
    crate::boost::settle();
    crate::theme::undress(&shell::dir());
    shell::restore_taskbar();
    shell::desktop_icons(true);
    shell::set_autostart(None);
    let _ = fs::remove_file(shortcut());
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL) };
    withdraw_player();
    // Un .exe en ejecución no se puede borrar pero sí mover: queda en la
    // carpeta temporal, que Windows limpia.
    let exe = exe();
    let _ = fs::rename(&exe, env::temp_dir().join(format!("dockito-{}.old", std::process::id())));
    if let Some(dir) = exe.parent() {
        let _ = fs::remove_dir_all(dir);
    }
    ask(tr("Dockito se desinstaló.", "Dockito was uninstalled."), MB_ICONINFORMATION);
}

/// Las ventanas de archivos son el mismo .exe, que abierto no se puede reemplazar.
fn close_finders() {
    // ponytail: hasta 3 s en total; si alguna no se cierra, la instalación avisa.
    for _ in 0..30 {
        let Ok(h) = (unsafe { FindWindowW(w!("DockitoFinder"), None).or_else(|_| FindWindowW(w!("DockitoVideo"), None)) }) else { return };
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Cierra el dock abierto y espera a que devuelva la barra de Windows.
fn close_running() {
    unsafe {
        let Ok(h) = FindWindowW(w!("Dockito"), None) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let process = OpenProcess(PROCESS_SYNCHRONIZE, false, pid);
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        if let Ok(p) = process {
            WaitForSingleObject(p, 5000);
            let _ = CloseHandle(p);
        }
    }
}
