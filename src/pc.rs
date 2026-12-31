//! Lo de Windows que la ventana Configuración muestra y cambia sin abrir la suya.

use crate::{draw::Img, shell::{self, wide}};
use std::sync::{Arc, OnceLock};
use windows::{
    Win32::{
        Foundation::*, Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{Com::{COINIT_MULTITHREADED, CoInitializeEx}, Registry::*, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

const GAMES: PCWSTR = w!(r"Software\Microsoft\GameBar");

const DVR: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\GameDVR");

/// Lo que no cambia mientras la ventana está abierta.
pub struct Facts {
    /// Nombre y foto del usuario; tardan un poco más.
    pub user: Arc<OnceLock<(String, Option<Img>)>>,
    pub pc: String,
    pub model: String,
    pub cpu: String,
    pub windows: String,
}

/// `n`: tamaño de la foto. Al llegar, envía `msg` a `hwnd`.
pub fn facts(hwnd: HWND, msg: u32, n: i32) -> Facts {
    let user = Arc::new(OnceLock::new());
    let (out, hwnd) = (user.clone(), hwnd.0 as isize);
    // Leer la foto espera por otro hilo de Windows: en el del dock lo congelaría.
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = out.set(shell::user(n));
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
    });
    let bios = |name| text(w!(r"HARDWARE\DESCRIPTION\System\BIOS"), name);
    let (maker, model) = (bios(w!("SystemManufacturer")), bios(w!("SystemProductName")));
    Facts {
        user,
        pc: std::env::var("COMPUTERNAME").unwrap_or_default(),
        model: if model.starts_with(&maker) { model } else { format!("{maker} {model}") },
        cpu: text(w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), w!("ProcessorNameString")),
        windows: windows(),
    }
}

/// Edición y compilación: "Windows 11 25H2 (26200)".
pub fn windows() -> String {
    let nt = |name| text(w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), name);
    let version = Some(nt(w!("DisplayVersion"))).filter(|v| !v.is_empty()).unwrap_or_else(|| nt(w!("ReleaseId")));
    // En el registro, Windows 11 todavía dice que es el 10.
    format!("Windows {} {version} ({})", if shell::windows_11() { 11 } else { 10 }, nt(w!("CurrentBuild")))
}

/// Un texto de la parte del registro que es de todo el PC.
pub fn text(key: PCWSTR, name: PCWSTR) -> String {
    let mut b = [0u16; 128];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    let s = String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]);
    if r == ERROR_SUCCESS { s.trim_matches('\0').trim().into() } else { String::new() }
}

/// Libre y total, en bytes, del disco de Windows.
pub fn disk() -> Option<(u64, u64)> {
    let root = wide(&format!(r"{}\", std::env::var("SystemDrive").unwrap_or("C:".into())));
    let (mut free, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None) }.ok()?;
    (total > 0).then_some((free, total))
}

/// Libre y total, en bytes.
pub fn memory() -> Option<(u64, u64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    (m.ullTotalPhys > 0).then_some((m.ullAvailPhys, m.ullTotalPhys))
}

fn ask(what: SYSTEM_PARAMETERS_INFO_ACTION) -> f32 {
    let mut v = 0u32;
    let _ = unsafe { SystemParametersInfoW(what, 0, Some((&raw mut v).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    v as f32
}

/// Valor actual; los interruptores valen 0 o 1.
pub fn get(key: &str) -> f32 {
    match key {
        "pc_oscuro" => shell::dark() as u8 as f32,
        "pc_transparencia" => shell::dword(shell::PERSONALIZE, w!("EnableTransparency")).unwrap_or(1).min(1) as f32,
        "pc_animaciones" => shell::animations_enabled() as u8 as f32,
        "pc_juego" => shell::dword(GAMES, w!("AutoGameModeEnabled")).unwrap_or(1).min(1) as f32,
        "pc_grabar" => shell::dword(DVR, w!("HistoricalCaptureEnabled")).unwrap_or(0).min(1) as f32,
        "pc_sugerencias" => crate::tune::ads() as u8 as f32,
        "pc_raton" => ask(SPI_GETMOUSESPEED),
        "pc_rueda" => ask(SPI_GETWHEELSCROLLLINES).clamp(1.0, 20.0),
        "pc_zurdo" => (unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0) as u8 as f32,
        _ => 0.0,
    }
}

pub fn set(key: &str, v: f32) {
    let on = v > 0.5;
    let put = |what, n: u32, p: usize| _ = unsafe { SystemParametersInfoW(what, n, Some(p as *mut _), SPIF_UPDATEINIFILE) };
    match key {
        "pc_oscuro" => shell::set_dark(on),
        "pc_transparencia" => {
            shell::set_dword(shell::PERSONALIZE, w!("EnableTransparency"), on as u32);
            shell::recolor();
        }
        "pc_juego" => shell::set_dword(GAMES, w!("AutoGameModeEnabled"), on as u32),
        "pc_grabar" => shell::set_dword(DVR, w!("HistoricalCaptureEnabled"), on as u32),
        "pc_sugerencias" => crate::tune::set_ads(on),
        // En otro hilo: avisa a todas las ventanas, y alguna puede no responder.
        "pc_animaciones" => _ = std::thread::spawn(move || unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(on as usize as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }),
        "pc_raton" => put(SPI_SETMOUSESPEED, 0, v as usize),
        "pc_rueda" => put(SPI_SETWHEELSCROLLLINES, v as u32, 0),
        "pc_zurdo" => put(SPI_SETMOUSEBUTTONSWAP, on as u32, 0),
        _ => {}
    }
}

pub fn current_wallpaper() -> String {
    let mut b = [0u16; 520];
    let _ = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr().cast()), Default::default()) };
    shell::text_of(&b)
}

pub fn set_wallpaper(path: &str) {
    let path = wide(path);
    let _ = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(path.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
}
