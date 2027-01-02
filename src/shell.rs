//! Todo lo que se le pregunta o se le pide a Windows: ventanas, iconos, taskbar.

use crate::{back::{Group, Proc}, config::Config, draw::{self, Img, Mask, Photo}, lang::{self, tr}};
use std::{sync::atomic::{AtomicBool, Ordering::Relaxed}, cell::RefCell, ffi::c_void, fs, mem::size_of, os::windows::ffi::OsStrExt, path::{Path, PathBuf}};
use windows::{
    Networking::Connectivity::NetworkInformation,
    Win32::{
        Foundation::*,
        Globalization::*,
        Graphics::{Dwm::*, Gdi::*},
        Storage::{EnhancedStorage::*, FileSystem::WIN32_FIND_DATAW, Packaging::Appx::GetApplicationUserModelId},
        Security::Authentication::Identity::{GetUserNameExW, NameDisplay},
        System::{Com::*, DataExchange::*, Memory::*, Diagnostics::ToolHelp::*, Power::*, Shutdown::LockWorkStation, ProcessStatus::*, RemoteDesktop::ProcessIdToSessionId, Time::SystemTimeToTzSpecificLocalTime, LibraryLoader::GetModuleHandleW, Registry::*, SystemInformation::{GetLocalTime, GetSystemDirectoryW, GetSystemTimeAsFileTime}, Threading::*},
        UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, PropertiesSystem::*, *}, WindowsAndMessaging::*},
    },
    core::*,
};

pub const TRASH: &str = "shell:::{645FF040-5081-101B-9F08-00AA002F954E}";

pub fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
}

pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Dockito")
}

// ---------------------------------------------------------------- ventanas

/// Ventanas que Windows mostraría en su barra, de la más reciente a la más antigua.
pub fn windows() -> Vec<HWND> {
    let mut all = all_windows();
    all.retain(|&h| {
        let mut cloaked = 0u32;
        let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4) };
        cloaked == 0
    });
    all
}

/// Las mismas más las de otros escritorios virtuales y las de apps en pausa.
pub fn all_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(out.0 as *mut Vec<HWND>);
            let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
            let app = ex.contains(WS_EX_APPWINDOW);
            let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            let skip = ex.contains(WS_EX_TOOLWINDOW) || (!app && (owned || ex.contains(WS_EX_NOACTIVATE)));
            if IsWindowVisible(h).as_bool() && !skip && GetWindowTextLengthW(h) > 0 {
                out.push(h);
            }
            true.into()
        }
    }
    let mut out: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut out as isize)) };
    out
}

fn image(process: HANDLE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..n as usize]))
}

/// Ruta del .exe dueño de la ventana.
pub fn exe_of(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        exe_of_pid(pid)
    }
}

pub fn exe_of_pid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let exe = image(p);
        let _ = CloseHandle(p);
        exe
    }
}

/// Se le puede cambiar el tamaño. Algunas apps que dibujan su barra de título se quedan sin la de Windows, y
/// maximizadas sin nada reservado arriba miden lo mismo que un video a pantalla completa.
fn sized(h: HWND) -> bool {
    framed(h) || WINDOW_STYLE(unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32).contains(WS_THICKFRAME)
}

/// Con marco normal de ventana (barra de título), aunque la dibuje la app.
fn framed(h: HWND) -> bool {
    WINDOW_STYLE(unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32).contains(WS_CAPTION)
}

/// Si la ventana ocupa toda la pantalla: un juego, un video. Maximizada no
/// cuenta, ni las capas del propio Windows (menú Inicio, recortes).
pub fn covers(h: HWND, scr: RECT) -> bool {
    let mut r = RECT::default();
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut r).is_err() || (sized(h) && IsZoomed(h).as_bool()) {
            return false;
        }
    }
    if r.left > scr.left || r.top > scr.top || r.right < scr.right || r.bottom < scr.bottom {
        return false;
    }
    // Tampoco la captura de Dockito, que solo está un momento.
    if unsafe { FindWindowW(w!("DockitoCaptura"), None) }.is_ok_and(|c| c == h) {
        return false;
    }
    let windir = std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()).to_lowercase();
    exe_of(h).is_some_and(|e| {
        let e = e.to_lowercase();
        !e.starts_with(&windir) && !e.contains("snippingtool") && !e.contains("screensketch")
    })
}

/// Un juego, por su carpeta o porque la Barra de juego de Windows lo reconoció.
/// A esta última se le puede decir que cualquier app "es un juego" (para
/// grabarla), así que ahí se exige que no tenga marco de ventana normal.
pub fn is_game(h: HWND) -> bool {
    let Some(exe) = exe_of(h) else { return false };
    crate::draw::is_game(&exe) || (!framed(h) && known_game(&exe))
}

fn known_game(exe: &str) -> bool {
    let root = r"System\GameConfigStore\Children";
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wide(root).as_ptr()), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let found = (0..).map_while(|i| {
            let (mut name, mut n) = ([0u16; 80], 80u32);
            (RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) == ERROR_SUCCESS).then_some(name)
        }).any(|name| {
            let (mut path, mut n) = ([0u16; 520], 1040u32);
            RegGetValueW(key, PCWSTR(name.as_ptr()), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, None, Some(path.as_mut_ptr().cast()), Some(&mut n)) == ERROR_SUCCESS
                && String::from_utf16_lossy(path.split(|&c| c == 0).next().unwrap_or_default()).eq_ignore_ascii_case(exe)
        });
        let _ = RegCloseKey(key);
        found
    }
}

/// Identidad de la app dueña de la ventana, que sirve también para abrirla: la
/// ruta del .exe o `shell:AppsFolder\<AUMID>` si es de la Store (la ruta de
/// esas cambia con cada actualización).
pub fn app_of(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let exe = image(p);
        let lower = exe.as_deref().unwrap_or_default().to_lowercase();
        let mut n = buf.len() as u32;
        let packaged = (lower.contains(r"\windowsapps\") || lower.contains(r"\systemapps\"))
            && GetApplicationUserModelId(p, &mut n, Some(PWSTR(buf.as_mut_ptr()))) == ERROR_SUCCESS;
        let _ = CloseHandle(p);
        let exe = exe?;
        let store = |id: String| format!(r"shell:AppsFolder\{id}");
        // Las UWP viven dentro de ApplicationFrameHost; el AUMID está en la ventana.
        if lower.ends_with(r"\applicationframehost.exe") {
            let props: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
            let id = props.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
            return (!id.is_empty()).then(|| store(id));
        }
        if packaged && n > 1 {
            return Some(store(String::from_utf16_lossy(&buf[..n as usize - 1])));
        }
        if class_is(h, w!("DockitoFinder")) {
            return Some(explorer());
        }
        Some(exe)
    }
}

// ---------------------------------------------------------------- segundo plano

/// Apps del usuario que siguen abiertas sin ninguna ventana.
pub fn background() -> Vec<Group> {
    running().into_iter().filter(|g| !g.shown).collect()
}

/// Los procesos con ventana.
pub fn with_window() -> Vec<u32> {
    let pid_of = |h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        pid
    };
    // En las UWP el marco es de Windows y la app está en la ventana de adentro.
    let inner = |h| unsafe { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) }.ok();
    all_windows().into_iter().flat_map(|h| [Some(h), inner(h)]).flatten().map(pid_of).collect()
}

/// Todas las apps abiertas, con ventana o sin ella.
pub fn running() -> Vec<Group> {
    let shown = with_window();
    let mut procs = vec![];
    unsafe {
        let session = |pid| {
            let mut s = u32::MAX;
            ProcessIdToSessionId(pid, &mut s).ok().map(|_| s)
        };
        let mine = session(GetCurrentProcessId());
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let pid = e.th32ProcessID;
            // Los servicios corren en otra sesión.
            if let Some(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().filter(|_| session(pid) == mine) {
                let (mut born, mut x) = (FILETIME::default(), [FILETIME::default(); 3]);
                let [a, b, c] = &mut x;
                let _ = GetProcessTimes(p, &mut born, a, b, c);
                let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
                let _ = GetProcessMemoryInfo(p, (&raw mut m).cast(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                if let Some(path) = image(p) {
                    let born = (born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64;
                    procs.push(Proc { pid, parent: e.th32ParentProcessID, path, born, mem: m.PrivateUsage as u64, shown: shown.contains(&pid) });
                }
                let _ = CloseHandle(p);
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    let me = std::env::current_exe().unwrap_or_default();
    crate::back::groups(procs, &std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()), &me.to_string_lossy())
}

/// Todas las ventanas de esos procesos, las escondidas también.
fn every_window(pids: &[u32], mut f: impl FnMut(HWND)) {
    unsafe extern "system" fn each(h: HWND, all: LPARAM) -> BOOL {
        unsafe { (*(all.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    for h in all {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pids.contains(&pid) {
            f(h);
        }
    }
}

/// Las que se ven y tienen título.
pub fn windows_of(pids: &[u32]) -> Vec<HWND> {
    let mut out = vec![];
    every_window(pids, |h| if unsafe { IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 } { out.push(h) });
    out
}

/// Como tocar la X de cada ventana: si hay algo sin guardar, la app pregunta. Devuelve si había a quién pedírselo.
pub fn ask_to_close(pids: &[u32]) -> bool {
    windows_of(pids).into_iter().filter(|&h| unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()).count() > 0
}

/// Las termina sin preguntar. Solo si se puede con todas.
pub fn end(pids: &[u32]) -> bool {
    unsafe {
        let open: Vec<HANDLE> = pids.iter().filter(|&&p| !vital(p)).filter_map(|&p| OpenProcess(PROCESS_TERMINATE, false, p).ok()).collect();
        let all = !open.is_empty() && open.len() == pids.len();
        let done = all && open.iter().filter(|&&p| TerminateProcess(p, 1).is_ok()).count() > 0;
        open.into_iter().for_each(|p| _ = CloseHandle(p));
        done
    }
}

/// Sin él Windows se cae o se queda sin sesión. Si no deja preguntarlo, también es de los suyos.
pub fn vital(pid: u32) -> bool {
    const CORE: [&str; 11] = ["csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "smss.exe", "svchost.exe", "dwm.exe", "fontdrvhost.exe", "sihost.exe", "logonui.exe"];
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut yes = BOOL(0);
        let _ = IsProcessCritical(p, &mut yes);
        let windir = std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()).to_lowercase() + "\\";
        let core = image(p).is_some_and(|i| {
            let i = i.to_lowercase();
            i.starts_with(&windir) && CORE.iter().any(|c| i.rsplit('\\').next() == Some(c))
        });
        let _ = CloseHandle(p);
        pid < 8 || yes.as_bool() || core
    }
}

/// Le pide a la app que se cierre y, si solo se esconde, la termina. Espera
/// unos segundos: va en su propio hilo. Devuelve si ya no queda nada.
pub fn quit(path: &str) -> bool {
    // Muchas apps son varios procesos que se cuidan entre sí, y el que queda vuelve a
    // abrir a los demás: se termina con todos de una vez, y se vuelve a mirar.
    let left = || background().into_iter().find(|g| g.path == path);
    for turn in 0..4 {
        let Some(g) = left() else { return true };
        unsafe {
            // Con el proceso abierto, su número no se le puede dar a otro.
            let open: Vec<_> = g.pids.iter().filter_map(|&p| OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, p).ok()).collect();
            if turn == 0 {
                every_window(&g.pids, |h| _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)));
                let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
                for p in &open {
                    WaitForSingleObject(*p, until.saturating_duration_since(std::time::Instant::now()).as_millis() as u32);
                }
            }
            open.iter().for_each(|p| _ = TerminateProcess(*p, 0));
            for p in open {
                WaitForSingleObject(p, 500);
                let _ = CloseHandle(p);
            }
        }
        // Lo que tarda en aparecer una que se abre sola.
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    left().is_none()
}

pub fn class_is(h: HWND, name: PCWSTR) -> bool {
    let mut buf = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    buf[..n] == *unsafe { name.as_wide() }
}

pub fn explorer() -> String {
    format!(r"{}\explorer.exe", std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()))
}

pub fn title(h: HWND) -> String {
    let mut buf = [0u16; 80];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

/// El texto del portapapeles.
pub fn pasted(owner: HWND) -> String {
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return String::new();
        }
        // 13 = CF_UNICODETEXT.
        let text = GetClipboardData(13).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g).cast::<u16>();
            let t = (!p.is_null()).then(|| PCWSTR(p).to_string().unwrap_or_default());
            let _ = GlobalUnlock(g);
            t
        });
        let _ = CloseClipboard();
        text.unwrap_or_default()
    }
}

pub fn focus(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        // Windows solo cede el frente a quien recibió la última entrada: un
        // movimiento de mouse de cero píxeles cuenta como tal.
        SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(h);
    }
}

/// Si la Configuración que se abre es la de Dockito.
static OWN: AtomicBool = AtomicBool::new(true);
/// Las carpetas se abren en el Finder de Dockito.
static FOLDERS: AtomicBool = AtomicBool::new(false);

/// La dirección de este PC en la red de la casa. Las de VPN y máquinas virtuales no sirven: el
/// celular no llega a ellas.
pub fn home_address() -> Option<std::net::IpAddr> {
    let route = || { let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?; s.connect("8.8.8.8:80").ok()?; Some(s.local_addr().ok()?.ip()) };
    let route = route(); // No envía nada: solo dice por dónde saldría.
    let list: Vec<(u32, std::net::IpAddr)> = NetworkInformation::GetHostNames().ok()?.into_iter().filter_map(|h| {
        let kind = h.IPInformation().ok()?.NetworkAdapter().ok()?.IanaInterfaceType().ok()?;
        let ip: std::net::Ipv4Addr = h.CanonicalName().ok()?.to_string().parse().ok()?;
        ([6, 71].contains(&kind) && !ip.is_link_local()).then_some((kind, ip.into()))
    }).collect();
    // Primero por donde sale a internet; si no, el Wi-Fi antes que el cable.
    list.iter().max_by_key(|(kind, ip)| (Some(*ip) == route, *kind)).map(|l| l.1)
}

/// Azar de verdad, para claves.
pub fn chance() -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::*;
    let mut b = [0u8; 32];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(b)
}

pub fn open(target: &str, args: &str) {
    // Por aquí pasa todo lo que abre Dockito: el dock, la búsqueda, el menú Inicio y Finder.
    if OWN.load(Relaxed) && (target == "ms-settings:" || target.contains("windows.immersivecontrolpanel_")) {
        // `WM_SETTINGS` con un 1: la parte de Windows.
        let sent = unsafe { FindWindowW(w!("Dockito"), None).and_then(|h| PostMessageW(Some(h), WM_APP + 2, WPARAM(1), LPARAM(0))) };
        if sent.is_ok() {
            return;
        }
    }
    // Directo, sin esperar a que el Explorador abra la suya. Una de red puede tardar en contestar: esa, por Windows.
    let local = target.as_bytes().get(1..3) == Some(b":\\");
    if FOLDERS.load(Relaxed) && args.is_empty() && local && Path::new(target).is_dir() && crate::dock::finder::spawn(&[target]) {
        return;
    }
    let (t, a) = (wide(target), wide(args));
    // Sin pedir "open": como el doble clic del Explorador, lo que ese tipo de archivo tenga puesto.
    unsafe { ShellExecuteW(None, PCWSTR::null(), PCWSTR(t.as_ptr()), PCWSTR(a.as_ptr()), None, SW_SHOWNORMAL) };
}

thread_local!(static MENU: RefCell<Option<IContextMenu2>> = const { RefCell::new(None) });

/// El mismo menú de clic derecho que da el Explorador: abrir con, copiar,
/// eliminar, propiedades… Devuelve si se eligió algo.
pub fn file_menu(owner: HWND, after: HWND, path: &str) -> bool {
    let menu = item(path).and_then(|i| unsafe { i.BindToHandler::<_, IContextMenu>(None, &BHID_SFUIObject) }.ok());
    menu.is_some_and(|m| context_menu(&m, owner, after, CMF_NORMAL, None, &extras(crate::dock::pin_word(path)), |verb| verb == "extra" && crate::dock::ask_pin(path)))
}

/// Una sola entrada nuestra, si hay.
pub fn extras(word: Option<&str>) -> Vec<(&'static str, &str)> {
    word.map(|w| ("extra", w)).into_iter().collect()
}

/// Muestra un menú del Explorador. `own` recibe el nombre de lo elegido y dice
/// si ya lo hizo.
/// `extras`: entradas nuestras, desde la segunda del menú: cómo se eligen y lo que dicen.
pub fn context_menu(menu: &IContextMenu, owner: HWND, after: HWND, flags: u32, spot: Option<crate::dock::pop::Spot>, extras: &[(&str, &str)], own: impl FnOnce(&str) -> bool) -> bool {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return false };
        let _ = menu.QueryContextMenu(m, 0, 1, 0x7fff, flags);
        for (i, e) in extras.iter().enumerate() {
            let _ = InsertMenuW(m, 1 + i as u32, MF_BYPOSITION | MF_STRING, 0x8000 + i, PCWSTR(wide(e.1).as_ptr()));
        }
        run_menu(menu, m, owner, after, spot, |id, verb| {
            let mine = id.checked_sub(0x8000).and_then(|i| extras.get(i as usize));
            own(mine.map_or(verb, |e| e.0)) || mine.is_some()
        })
    }
}

/// Lo mismo, con el menú ya armado; `own` recibe también el número. Al terminar lo borra.
pub fn run_menu(menu: &IContextMenu, m: HMENU, owner: HWND, after: HWND, spot: Option<crate::dock::pop::Spot>, own: impl FnOnce(u32, &str) -> bool) -> bool {
    unsafe {
        MENU.set(menu.cast().ok());
        let id = crate::dock::pop::track(m, owner, spot);
        if id > 0 {
            let mut verb = [0u16; 64];
            // Lo que ponen otros programas puede no tener nombre.
            if id < 0x7000 {
                let _ = menu.GetCommandString((id - 1) as usize, GCS_VERBW, None, PSTR(verb.as_mut_ptr().cast()), verb.len() as u32 - 1);
            }
            if !own(id, &text_of(&verb)) {
                // `after` sigue viva cuando la búsqueda se cierra: es la dueña de lo que se abra.
                let c = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, hwnd: after, lpVerb: PCSTR((id - 1) as usize as *const u8), nShow: SW_SHOWNORMAL.0, ..Default::default() };
                let _ = menu.InvokeCommand(&c);
            }
        }
        MENU.set(None);
        let _ = DestroyMenu(m);
        id > 0
    }
}

/// "Abrir con" y "Enviar a" se llenan y se dibujan por medio de la ventana dueña.
pub fn menu_message(msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    let menu = MENU.with_borrow(|m| m.clone());
    menu.is_some_and(|m| unsafe { m.HandleMenuMsg(msg, wp, lp) }.is_ok())
}

/// Panel de notificaciones. En Windows 10 es Win + A; Win + N no existe.
pub fn notifications() {
    keys(&[VK_LWIN, if windows_11() { VK_N } else { VK_A }]);
}

/// Volumen, brillo y batería. Windows 10 no tiene un panel aparte: lo más
/// parecido es la página de Configuración.
pub fn quick_settings() {
    if windows_11() {
        keys(&[VK_LWIN, VK_A]);
    } else {
        open(if battery().is_some() { "ms-settings:batterysaver" } else { "ms-settings:sound" }, "");
    }
}

/// La configuración guardada, o la de fábrica.
pub fn config() -> Config {
    fs::read(dir().join("config.ini")).map(|b| Config::parse(&String::from_utf8_lossy(&b))).unwrap_or_default()
}

/// Pone la app en el idioma elegido, o en el de Windows, y con su color de acento.
pub fn speak(cfg: &Config) {
    lang::set(match cfg.lang.as_str() {
        "es" => false,
        "en" => true,
        _ => !spanish(),
    });
    draw::set_accent(cfg.accent);
    OWN.store(cfg.control, Relaxed);
    FOLDERS.store(cfg.finder, Relaxed);
}

/// El programa que abre las páginas.
pub fn browser() -> Option<String> {
    use windows::Win32::UI::Shell::*;
    let mut buf = [0u16; 520];
    let mut n = buf.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), Some(PWSTR(buf.as_mut_ptr())), &mut n) }.ok().ok()?;
    Some(String::from_utf16_lossy(&buf[..n.saturating_sub(1) as usize])).filter(|s| !s.is_empty())
}

/// Si Windows está en español.
fn spanish() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x0a }
}

/// Marca de las teclas que pulsa Dockito, para no tomarlas por las del usuario.
pub const OURS: usize = 0xd0c;

/// Pulsa una combinación de teclas, p. ej. Win+D.
pub fn keys(combo: &[VIRTUAL_KEY]) {
    let key = |vk: VIRTUAL_KEY, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } },
    };
    let mut seq: Vec<INPUT> = combo.iter().map(|&k| key(k, KEYBD_EVENT_FLAGS(0))).collect();
    seq.extend(combo.iter().rev().map(|&k| key(k, KEYEVENTF_KEYUP)));
    unsafe { SendInput(&seq, size_of::<INPUT>() as i32) };
}

/// Escribe eso donde esté el cursor, sin pasar por el portapapeles.
pub fn write(text: &str) {
    let key = |u: u16, up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: u, dwFlags: KEYEVENTF_UNICODE | up, dwExtraInfo: OURS, ..Default::default() } },
    };
    // De una vez: si otra tecla se metiera por medio, un emoji quedaría partido en dos.
    let all: Vec<INPUT> = text.encode_utf16().flat_map(|u| [key(u, KEYBD_EVENT_FLAGS(0)), key(u, KEYEVENTF_KEYUP)]).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

// ---------------------------------------------------------------- accesos directos

/// Destino y argumentos de un .lnk que abre un .exe.
fn link(path: &str) -> Option<(String, String)> {
    points_to(path).filter(|(exe, _)| exe.to_lowercase().ends_with(".exe") && Path::new(exe).exists())
}

/// Destino y argumentos de cualquier .lnk.
pub fn points_to(path: &str) -> Option<(String, String)> {
    if !path.to_lowercase().ends_with(".lnk") {
        return None;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
        let (mut args, mut exe) = ([0u16; 1024], [0u16; 1024]);
        link.GetArguments(&mut args).ok()?;
        link.GetPath(&mut exe, std::ptr::null_mut::<WIN32_FIND_DATAW>(), 0).ok()?;
        let s = |b: &[u16]| String::from_utf16_lossy(b.split(|&c| c == 0).next().unwrap_or_default());
        Some((s(&exe), s(&args)))
    }
}

/// Un .lnk que apunta a un .exe sin argumentos se cambia por el .exe.
pub fn resolve(path: &str) -> String {
    link(path).filter(|l| l.1.is_empty()).map_or_else(|| path.into(), |l| l.0)
}

/// Qué .exe tendrán las ventanas de un fijado (ver `draw::owns`). El .lnk de
/// Chrome lleva el perfil como argumento, y el de Discord y similares abre un
/// Update.exe que a su vez abre la versión instalada.
pub fn target(path: &str) -> String {
    let Some((exe, args)) = link(path) else { return path.into() };
    let app = args.split_once("--processStart").map(|a| a.1.trim_start_matches([' ', '=']));
    match (app, exe.rsplit_once('\\')) {
        (Some(app), Some((dir, _))) => {
            let app = app.strip_prefix('"').map_or_else(|| app.split(' ').next(), |a| a.split('"').next());
            format!(r"{dir}\*\{}", app.unwrap_or_default())
        }
        _ => exe,
    }
}

/// Primer arranque: el Explorador más lo que ya estaba fijado en la barra de Windows.
pub fn taskbar_pins() -> Vec<String> {
    let mut pins = vec![explorer()];
    let folder = dir().with_file_name(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    for f in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = f.path().to_string_lossy().into_owned();
        if path.to_lowercase().ends_with(".lnk") && !path.ends_with("File Explorer.lnk") {
            let path = resolve(&path);
            if !pins.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
                pins.push(path);
            }
        }
    }
    pins
}

// ---------------------------------------------------------------- iconos y texto

fn item(path: &str) -> Option<IShellItem2> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }.ok()
}

/// Icono de cualquier cosa que el shell conozca: exe, lnk, carpeta, app de la Store.
/// `picture`: usar el contenido de la imagen y no el icono de su tipo de archivo.
pub fn icon(path: &str, n: i32, picture: bool) -> Option<Img> {
    unsafe {
        let f: IShellItemImageFactory = item(path)?.cast().ok()?;
        let flags = if picture { SIIGBF_RESIZETOFIT } else { SIIGBF_ICONONLY };
        let bmp = f.GetImage(SIZE { cx: n, cy: n }, flags).ok()?;
        let img = from_bitmap(bmp, n);
        let _ = DeleteObject(bmp.into());
        img
    }
}

/// Plan B si el shell no da el icono: el del propio .exe.
pub fn exe_icon(path: &str, n: i32) -> Option<Img> {
    unsafe {
        let mut name = [0u16; 260];
        let w = wide(path);
        name.get_mut(..w.len())?.copy_from_slice(&w);
        let mut icon = [HICON::default()];
        PrivateExtractIconsW(&name, 0, n, n, Some(&mut icon), None, 0);
        let img = draw_icon(icon[0], n);
        let _ = DestroyIcon(icon[0]);
        img
    }
}

/// Plan C: el icono que la ventana declara.
pub fn window_icon(h: HWND, n: i32) -> Option<Img> {
    unsafe {
        let mut r = 0usize;
        SendMessageTimeoutW(h, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0), SMTO_ABORTIFHUNG, 100, Some(&mut r));
        if r == 0 {
            r = GetClassLongPtrW(h, GCLP_HICON);
        }
        draw_icon(HICON(r as *mut c_void), n)
    }
}

fn draw_icon(icon: HICON, n: i32) -> Option<Img> {
    if icon.is_invalid() {
        return None;
    }
    unsafe {
        let (dc, bmp, px) = dib(n, n)?;
        let _ = DrawIconEx(dc, 0, 0, icon, n, n, 0, None, DI_NORMAL);
        let _ = GdiFlush();
        let img = finish(n, std::slice::from_raw_parts(px, (n * n) as usize).to_vec());
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        img
    }
}

/// DC en memoria con un bitmap de 32 bits, de arriba hacia abajo.
pub fn dib(w: i32, h: i32) -> Option<(HDC, HBITMAP, *mut u32)> {
    unsafe {
        let info = bmi(w, h);
        let mut bits = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        SelectObject(dc, bmp.into());
        Some((dc, bmp, bits.cast()))
    }
}

fn bmi(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Un cuadro de un video, el mismo que muestra el Explorador.
pub fn still(path: &str, w: i32, h: i32) -> Option<crate::draw::Photo> {
    unsafe {
        let f: IShellItemImageFactory = item(path)?.cast().ok()?;
        let bmp = f.GetImage(SIZE { cx: w, cy: h }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let raw = pixels(bmp);
        let _ = DeleteObject(bmp.into());
        raw.map(|(px, w, h)| crate::draw::Photo::new(&px, w, h, (0.0, 0.0), 1))
    }
}

/// De arriba abajo.
fn pixels(bmp: HBITMAP) -> Option<(Vec<u32>, i32, i32)> {
    unsafe {
        let mut b = BITMAP::default();
        GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some((&raw mut b).cast()));
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut raw = vec![0u32; (w * h) as usize];
        let dc = CreateCompatibleDC(None);
        let got = GetDIBits(dc, bmp, 0, h as u32, Some(raw.as_mut_ptr().cast()), &mut bmi(w, h), DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (got != 0).then_some((raw, w, h))
    }
}

pub fn from_bitmap(bmp: HBITMAP, n: i32) -> Option<Img> {
    let (raw, w, h) = pixels(bmp)?;
    // Centrar en un cuadrado (una foto como icono puede no ser cuadrada).
    let n = n.max(w).max(h);
    let mut px = vec![0u32; (n * n) as usize];
    for y in 0..h {
        let to = ((y + (n - h) / 2) * n + (n - w) / 2) as usize;
        px[to..to + w as usize].copy_from_slice(&raw[(y * w) as usize..((y + 1) * w) as usize]);
    }
    finish(n, px)
}

/// Windows entrega alpha premultiplicado, sin premultiplicar o ausente según
/// el origen del icono; el lienzo necesita siempre lo primero.
fn finish(n: i32, mut px: Vec<u32>) -> Option<Img> {
    if px.iter().all(|&p| p == 0) {
        return None;
    }
    let straight = px.iter().any(|p| (0..3).any(|i| (p >> (i * 8)) & 255 > p >> 24));
    let no_alpha = px.iter().all(|p| p >> 24 == 0);
    for p in &mut px {
        if no_alpha {
            *p = if *p == 0 { 0 } else { *p | 0xff000000 };
        } else if straight {
            let a = *p >> 24;
            let c = |s: u32| (((*p >> s) & 255) * a / 255) << s;
            *p = a << 24 | c(16) | c(8) | c(0);
        }
    }
    Some(Img { n, px })
}

pub fn name(path: &str) -> String {
    let stem = Path::new(path).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let Some(i) = item(path) else { return stem };
    let text = |p: Result<PWSTR>| unsafe {
        let p = p.ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.filter(|s| !s.trim().is_empty())
    };
    let exe = path.to_lowercase().ends_with(".exe");
    let desc = if exe { text(unsafe { i.GetString(&PKEY_FileDescription) }) } else { None };
    desc.or_else(|| if exe { None } else { text(unsafe { i.GetDisplayName(SIGDN_NORMALDISPLAY) }) })
        .map(|s| s.trim_end_matches(".lnk").to_string())
        .unwrap_or(stem)
}

/// Líneas de texto centradas: (texto, alto en px, peso). Se dibujan a 4x y se
/// reducen: a tamaños pequeños GDI deja las letras dentadas.
pub fn text(lines: &[(&str, f32, i32)]) -> Mask {
    const K: i32 = 4;
    unsafe {
        let probe = CreateCompatibleDC(None);
        let mut rows = vec![];
        let (mut w, mut h) = (1, 1);
        for &(s, px, weight) in lines {
            // Los símbolos de Windows ocupan la zona privada de Unicode.
            let face = if s.starts_with(|c| ('\u{e000}'..='\u{f8ff}').contains(&c)) { w!("Segoe MDL2 Assets") } else { w!("Segoe UI") };
            let font = CreateFontW(
                -(px * K as f32).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, face,
            );
            let s: Vec<u16> = s.encode_utf16().take(120).collect();
            let old = SelectObject(probe, font.into());
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(probe, &s, &mut size);
            SelectObject(probe, old);
            rows.push((font, s, size.cx, h - 1));
            w = w.max(size.cx);
            h += size.cy;
        }
        let _ = DeleteDC(probe);
        let (mw, mh) = ((w + K - 1) / K, (h + K - 1) / K);
        let mut mask = Mask::default();
        if let Some((dc, bmp, px)) = dib(mw * K, mh * K) {
            SetTextColor(dc, COLORREF(0xffffff));
            SetBkMode(dc, TRANSPARENT);
            for (font, s, cx, y) in &rows {
                let old = SelectObject(dc, (*font).into());
                let _ = TextOutW(dc, (w - cx) / 2, *y, s);
                SelectObject(dc, old);
            }
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(px, (mw * mh * K * K) as usize);
            let cell = |i: i32| {
                let (x, y) = (i % mw * K, i / mw * K);
                let sum: u32 = (0..K * K).map(|j| (px[((y + j / K) * mw * K + x + j % K) as usize] >> 8) & 255).sum();
                (sum / (K * K) as u32) as u8
            };
            mask = Mask { w: mw, h: mh, a: (0..mw * mh).map(cell).collect() };
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
        }
        for r in rows {
            let _ = DeleteObject(r.0.into());
        }
        mask
    }
}

/// Lo que se puede elegir en la ventana de abrir.
#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    App,
    Icon,
    Photo,
    Video,
    Folder,
    Style,
    /// La carpeta donde guardar.
    Keep,
}

impl Pick {
    pub const ALL: [Self; 7] = [Self::App, Self::Icon, Self::Photo, Self::Video, Self::Folder, Self::Style, Self::Keep];

    pub fn title(self) -> &'static str {
        match self {
            Self::App => tr("Elige una app", "Choose an app"),
            Self::Icon => tr("Elige un icono", "Choose an icon"),
            Self::Photo => tr("Elige una foto", "Choose a photo"),
            Self::Video => tr("Elige un video", "Choose a video"),
            Self::Folder => tr("Elige una carpeta", "Choose a folder"),
            Self::Style => tr("Elige un estilo", "Choose a style"),
            Self::Keep => tr("Elige dónde guardarlo", "Choose where to save it"),
        }
    }

    /// Las terminaciones que sirven. Sin ninguna, se eligen carpetas.
    fn ends(self) -> &'static [&'static str] {
        match self {
            Self::App => &["lnk", "exe", "url", "appref-ms", "bat", "cmd"],
            Self::Icon => &["png", "ico", "jpg", "jpeg", "bmp"],
            Self::Photo => &["jpg", "jpeg", "png", "bmp", "gif", "webp", "heic", "tif", "tiff"],
            Self::Video => &["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm"],
            Self::Style => &["dockito", "txt"],
            Self::Folder | Self::Keep => &[],
        }
    }

    pub fn folder(self) -> bool {
        self.ends().is_empty()
    }

    pub fn fits(self, path: &Path) -> bool {
        path.extension().is_some_and(|e| self.ends().iter().any(|k| e.eq_ignore_ascii_case(k)))
    }
}

/// Elegir un archivo o una carpeta: en el Finder de Dockito o, si está apagado o no pudo abrirse, con la
/// ventana de Windows.
pub fn pick_file(owner: Option<HWND>, what: Pick) -> Option<String> {
    if config().finder && let Some(done) = own_picker(owner, what) {
        return done;
    }
    windows_picker(owner, what)
}

/// `None` si no se pudo abrir; `Some(None)` si se canceló.
fn own_picker(owner: Option<HWND>, what: Pick) -> Option<Option<String>> {
    let kind = Pick::ALL.iter().position(|p| *p == what)?.to_string();
    let over = owner.map_or(0, |h| h.0 as isize).to_string();
    let child = std::process::Command::new(std::env::current_exe().ok()?).args(["--finder", "--elegir", &kind, &over]).stdout(std::process::Stdio::piped()).spawn().ok()?;
    let h = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&child));
    unsafe {
        let _ = AllowSetForegroundWindow(child.id());
        owner.iter().for_each(|&o| _ = EnableWindow(o, false));
        // Mientras se elige, lo demás de Dockito sigue vivo.
        let mut msg = MSG::default();
        while MsgWaitForMultipleObjects(Some(&[h]), false, INFINITE, QS_ALLINPUT) == WAIT_EVENT(1) {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam.0 as i32);
                    return Some(None);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        owner.iter().for_each(|&o| _ = EnableWindow(o, true));
    }
    let out = child.wait_with_output().ok().filter(|o| o.status.success())?;
    let path = String::from_utf8(out.stdout).ok()?;
    Some(Some(path.trim_end_matches(['\r', '\n']).to_string()).filter(|p| !p.is_empty()))
}

fn windows_picker(owner: Option<HWND>, what: Pick) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = d.SetTitle(&HSTRING::from(what.title()));
        if what.folder() {
            let _ = d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS);
        } else {
            let ends: Vec<String> = what.ends().iter().map(|e| format!("*.{e}")).collect();
            let ends = wide(&ends.join(";"));
            let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(ends.as_ptr()), pszSpec: PCWSTR(ends.as_ptr()) }]);
        }
        if what == Pick::App {
            let _ = d.SetOptions(d.GetOptions().ok()? | FOS_NODEREFERENCELINKS);
            if let Some(start) = item("shell:Common Programs") {
                let _ = d.SetDefaultFolder(&start);
            }
        }
        d.Show(owner).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

/// Dónde guardar un estilo: se elige la carpeta. Nunca pisa uno que ya esté.
pub fn save_file(owner: Option<HWND>, name: &str) -> Option<String> {
    let dir = PathBuf::from(pick_file(owner, Pick::Keep)?);
    // Lo que Windows no admite en un nombre.
    let name: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let free = (1..1000).map(|i| dir.join(if i == 1 { format!("{name}.dockito") } else { format!("{name} {i}.dockito") })).find(|p| !p.exists())?;
    Some(free.to_string_lossy().into_owned())
}

/// Selector de color de Windows. Entrada y salida en 0xRRGGBB.
pub fn pick_color(owner: Option<HWND>, rgb: u32) -> Option<u32> {
    let swap = |c: u32| (c & 255) << 16 | (c & 0xff00) | (c >> 16) & 255; // COLORREF va al revés
    let mut custom = [COLORREF(0xffffff); 16];
    let mut c = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner.unwrap_or_default(),
        rgbResult: COLORREF(swap(rgb)),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    unsafe { ChooseColorW(&mut c) }.as_bool().then(|| swap(c.rgbResult.0))
}

/// Si esa letra está instalada: Windows da otra cuando no.
pub fn has_font(name: &str) -> bool {
    unsafe {
        let dc = GetDC(None);
        let font = CreateFontW(20, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, PCWSTR(wide(name).as_ptr()));
        let (old, mut got) = (SelectObject(dc, font.into()), [0; 32]);
        GetTextFaceW(dc, Some(&mut got));
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        ReleaseDC(None, dc);
        text_of(&got).eq_ignore_ascii_case(name)
    }
}

/// Idioma de los días y los meses.
fn place() -> PCWSTR {
    match (lang::en(), spanish()) {
        (true, true) => w!("en-US"),
        (false, false) => w!("es-ES"),
        _ => PCWSTR::null(),
    }
}

/// Una fecha escrita con el formato de Windows que se pida, p. ej. `MMMM yyyy`.
pub fn day((y, m, d): (i64, i64, i64), format: PCWSTR) -> String {
    let t = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, ..Default::default() };
    let mut b = [0u16; 60];
    let n = unsafe { GetDateFormatEx(place(), ENUM_DATE_FORMATS_FLAGS(0), Some(&t), format, Some(&mut b), None) };
    let s = String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
    // "diciembre 2026" -> "Diciembre 2026"
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

pub fn today() -> (i64, i64, i64) {
    let t = unsafe { GetLocalTime() };
    (t.wYear as i64, t.wMonth as i64, t.wDay as i64)
}

/// Minutos desde 1970, en la hora de aquí.
pub fn minute() -> i64 {
    let t = unsafe { GetLocalTime() };
    crate::query::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
}

/// De UTC a la hora de aquí, con el horario de verano que tocaba ese día.
pub fn here(utc: i64) -> i64 {
    let (y, m, d) = crate::query::date(utc.div_euclid(1440));
    let min = utc.rem_euclid(1440);
    let from = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (min / 60) as u16, wMinute: (min % 60) as u16, ..Default::default() };
    let mut t = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &from, &mut t) }.is_err() {
        return utc;
    }
    crate::query::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
}

/// Una hora del día, en minutos, con el formato del usuario.
pub fn hour(min: i64) -> String {
    let t = SYSTEMTIME { wYear: 2000, wMonth: 1, wDay: 1, wHour: (min / 60) as u16, wMinute: (min % 60) as u16, ..Default::default() };
    let mut b = [0u16; 40];
    unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&t), None, Some(&mut b)) };
    text_of(&b)
}

/// Un texto en un hueco de tamaño fijo, que ya viene en ceros.
fn put(to: &mut [u16], t: &str) {
    let end = to.len() - 1;
    t.encode_utf16().take(end).enumerate().for_each(|(i, c)| to[i] = c);
}

/// Un aviso de Windows. Al pulsarlo llega `msg` a esa ventana.
pub fn toast(hwnd: HWND, msg: u32, title: &str, text: &str) {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_INFO | NIF_TIP, uCallbackMessage: msg, dwInfoFlags: NIIF_USER, ..Default::default() };
    put(&mut n.szInfoTitle, title);
    put(&mut n.szInfo, text);
    put(&mut n.szTip, "Dockito");
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        n.hIcon = LoadIconW(Some(inst.into()), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default();
        // Si queda el de un aviso anterior, no suena el nuevo.
        let _ = Shell_NotifyIconW(NIM_DELETE, &n);
        let _ = Shell_NotifyIconW(NIM_ADD, &n);
    }
}

/// El sonido de los avisos de Windows, sin aviso.
pub fn chime() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
    let _ = unsafe { PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT) };
}

/// Quita el icono que deja un aviso.
pub fn untoast(hwnd: HWND) {
    let n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &n) };
}

/// El icono junto al reloj de Windows, con el que se maneja Dockito cuando no se ve nada suyo. Con `say`,
/// además cuenta algo. Sus clics llegan a `hwnd` con `msg`.
pub fn tray(hwnd: HWND, msg: u32, on: bool, say: Option<(&str, &str)>) {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 2, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: msg, dwInfoFlags: NIIF_USER, ..Default::default() };
    if !on {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &n) };
        return;
    }
    put(&mut n.szTip, "Dockito");
    if let Some((title, text)) = say {
        n.uFlags |= NIF_INFO;
        put(&mut n.szInfoTitle, title);
        put(&mut n.szInfo, text);
    }
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        n.hIcon = LoadIconW(Some(inst.into()), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default();
        if !Shell_NotifyIconW(NIM_MODIFY, &n).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &n);
        }
    }
}

/// Con qué día empieza la semana en este país, 0 = lunes.
pub fn week_start() -> i64 {
    let mut b = [0u16; 4];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut b)) };
    if n > 0 { (b[0] as i64 - 48).clamp(0, 6) } else { 0 }
}

/// La moneda de este país: "cop".
pub fn money() -> String {
    let mut b = [0u16; 8];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SINTLSYMBOL, Some(&mut b)) };
    String::from_utf16_lossy(&b[..(n - 1).clamp(0, 3) as usize]).to_lowercase()
}

/// Hora y fecha en el formato regional del usuario; el día y el mes, en el idioma de la app.
pub fn clock() -> (String, String) {
    unsafe {
        let t = GetLocalTime();
        let (mut a, mut b) = ([0u16; 40], [0u16; 40]);
        let n = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&t), None, Some(&mut a));
        let m = GetDateFormatEx(place(), ENUM_DATE_FORMATS_FLAGS(0), Some(&t), w!("ddd d MMM"), Some(&mut b), None);
        let s = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
        (s(&a, n), s(&b, m))
    }
}

/// Ahora, en las unidades de WinRT (100 ns desde 1601).
pub fn now() -> i64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

/// Carga de la batería y si está enchufada. Nada en un PC de escritorio.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

/// Icono de la red y si hay conexión.
pub fn network() -> (&'static str, bool) {
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return ("\u{e701}", false) };
    if !p.IsWlanConnectionProfile().unwrap_or(false) {
        return ("\u{e839}", true); // Por cable.
    }
    let bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(5);
    (match bars { 0 | 1 => "\u{e872}", 2 => "\u{e873}", 3 => "\u{e874}", _ => "\u{e701}" }, true)
}

/// Si lo que hay bajo el mouse es esta ventana (lo transparente no cuenta).
pub fn under_mouse(h: HWND) -> bool {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == h }
}

// ---------------------------------------------------------------- registro

pub const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

/// La carpeta de los programas de Windows, preguntada a Windows: una variable de entorno la cambia cualquiera.
pub fn system32() -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemDirectoryW(Some(&mut b)) };
    text_of(&b)
}

/// Órdenes para todo el PC, con un solo permiso de administrador. Las hacen los programas de Windows,
/// para que nada de Dockito corra como administrador.
pub fn elevated(all: &[String]) {
    let system = system32();
    let (exe, args, home) = (wide(&format!(r"{system}\cmd.exe")), wide(&format!("/d /s /c \"{}\"", all.join(" & "))), wide(&system));
    let mut e = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), lpDirectory: PCWSTR(home.as_ptr()), nShow: SW_HIDE.0, ..Default::default()
    };
    unsafe {
        // Falla si se dice que no.
        if ShellExecuteExW(&mut e).is_ok() {
            WaitForSingleObject(e.hProcess, 60000);
            let _ = CloseHandle(e.hProcess);
        }
    }
}

/// Las apps que tienen abierta la cámara (`webcam`) o el micrófono (`microphone`) ahora mismo, con desde cuándo,
/// en hora de Windows. Es lo que Windows anota para su propio icono de privacidad: aquí solo se lee.
pub fn in_use(what: &str) -> Vec<(String, i64)> {
    fn scan(key: HKEY, out: &mut Vec<(String, i64)>) {
        let names: Vec<Vec<u16>> = (0..).map_while(|i| {
            let (mut name, mut n) = ([0u16; 520], 520u32);
            (unsafe { RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) } == ERROR_SUCCESS).then(|| name[..=n as usize].to_vec())
        }).collect();
        for name in names {
            let text = String::from_utf16_lossy(&name[..name.len() - 1]);
            if text == "NonPackaged" {
                let mut sub = HKEY::default();
                if unsafe { RegOpenKeyExW(key, PCWSTR(name.as_ptr()), None, KEY_READ, &mut sub) } == ERROR_SUCCESS {
                    scan(sub, out);
                    let _ = unsafe { RegCloseKey(sub) };
                }
                continue;
            }
            let time = |value: PCWSTR| {
                let (mut v, mut n) = (0i64, 8u32);
                (unsafe { RegGetValueW(key, PCWSTR(name.as_ptr()), value, RRF_RT_REG_QWORD, None, Some((&raw mut v).cast()), Some(&mut n)) } == ERROR_SUCCESS).then_some(v)
            };
            // Mientras la usa, la hora de soltarla está en cero.
            if let (Some(from @ 1..), Some(0)) = (time(w!("LastUsedTimeStart")), time(w!("LastUsedTimeStop"))) {
                out.push((text, from));
            }
        }
    }
    // Un apagón deja la hora de soltarla en cero para siempre: lo de antes de encender el PC no cuenta.
    let boot = now() - unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } as i64 * 10_000;
    let root = wide(&format!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{what}"));
    let (mut key, mut out) = (HKEY::default(), vec![]);
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(root.as_ptr()), None, KEY_READ, &mut key) } == ERROR_SUCCESS {
        scan(key, &mut out);
        let _ = unsafe { RegCloseKey(key) };
    }
    out.retain(|a| a.1 > boot);
    out
}

/// El micrófono de las llamadas: cuánto suena, sin oír lo que dice, y callarlo para todas las apps a la vez.
#[derive(Clone)]
pub struct Mic {
    meter: windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation,
    volume: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume,
}

impl Mic {
    /// El que Windows usa para las comunicaciones.
    pub fn new() -> Option<Self> {
        use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications};
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let d = all.GetDefaultAudioEndpoint(eCapture, eCommunications).ok()?;
            Some(Self { meter: d.Activate(CLSCTX_ALL, None).ok()?, volume: d.Activate(CLSCTX_ALL, None).ok()? })
        }
    }

    /// De 0 a 1: lo más fuerte que sonó hace un momento.
    pub fn level(&self) -> f32 {
        unsafe { self.meter.GetPeakValue() }.unwrap_or(0.0)
    }

    pub fn muted(&self) -> bool {
        unsafe { self.volume.GetMute() }.is_ok_and(|m| m.as_bool())
    }

    pub fn mute(&self, on: bool) {
        let _ = unsafe { self.volume.SetMute(on, std::ptr::null()) };
    }
}

/// Los medidores de todo por donde puede sonar el PC (parlantes, audífonos, cables virtuales), no solo de la salida
/// de siempre: cada app puede sonar por otra.
pub fn outputs() -> Vec<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation> {
    use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eRender};
    let all = || unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        // Una que no se deje medir no quita las demás.
        Ok::<_, Error>((0..all.GetCount()?).filter_map(|i| all.Item(i).ok()?.Activate(CLSCTX_ALL, None).ok()).collect())
    };
    all().unwrap_or_default()
}

pub fn dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then_some(v)
}

pub fn set_dword(key: PCWSTR, name: PCWSTR, v: u32) {
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some((&raw const v).cast()), 4) };
}

pub fn set_text(key: PCWSTR, name: PCWSTR, v: &str) {
    let v = wide(v);
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2) };
}

fn personalize(name: PCWSTR, default: bool) -> bool {
    dword(PERSONALIZE, name).map_or(default, |v| v == 1)
}

pub fn light_theme() -> bool {
    personalize(w!("SystemUsesLightTheme"), false)
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

/// La de la Store no puede usar la lista de arranque de siempre: lleva su propia tarea.
fn startup() -> Option<windows::ApplicationModel::StartupTask> {
    crate::install::packaged().then(|| windows::ApplicationModel::StartupTask::GetAsync(windows::core::h!("Dockito")).and_then(|t| t.join()).ok())?
}

pub fn autostart() -> bool {
    use windows::ApplicationModel::StartupTaskState as On;
    if crate::install::packaged() {
        return startup().and_then(|t| t.State().ok()).is_some_and(|s| s == On::Enabled || s == On::EnabledByPolicy);
    }
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Dockito"), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

/// `--inicio` evita que una copia sin instalar pregunte en cada arranque.
pub fn set_autostart(exe: Option<&Path>) {
    if let Some(t) = startup() {
        // Si se apagó desde el Administrador de tareas, solo se enciende allá.
        let _ = if exe.is_some() { t.RequestEnableAsync().and_then(|s| s.join()).map(|_| ()) } else { t.Disable() };
        return;
    }
    unsafe {
        if let Some(exe) = exe {
            let v = wide(&format!("\"{}\" --inicio", exe.display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Dockito"), REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Dockito"));
        }
    }
}

// ---------------------------------------------------------------- barra de Windows

const GHOST: isize = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;

fn taskbars() -> Vec<HWND> {
    let mut out = vec![];
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut prev = None;
        while let Ok(h) = unsafe { FindWindowExW(None, prev, class, None) } {
            out.push(h);
            prev = Some(h);
        }
    }
    out
}

fn autohide(set: Option<bool>) -> bool {
    let mut d = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: taskbars().first().copied().unwrap_or_default(),
        ..Default::default()
    };
    unsafe {
        if let Some(on) = set {
            d.lParam = LPARAM(if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut d);
        }
        SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0
    }
}

pub fn is_ghost(h: HWND) -> bool {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) & GHOST == GHOST }
}

/// Hace que una ventana ajena no se vea ni reciba clics, o la devuelve.
pub fn ghost(h: HWND, on: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, if on { ex | GHOST } else { ex });
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), if on { 0 } else { 255 }, LWA_ALPHA);
        if !on {
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !GHOST);
        }
    }
}

/// Oculta la barra de Windows. Se llama también cada segundo, porque Explorer
/// la vuelve a mostrar. En Windows 11 SW_HIDE no aguanta: se deja en
/// auto-ocultar (libera el espacio), transparente y sin recibir clics.
/// `others`: también en los demás monitores. Si no, ahí vuelve la suya, que se esconde sola: Windows no deja que
/// una barra se esconda y otra no.
pub fn hide_taskbar(others: bool) {
    let bars = taskbars();
    let file = dir().join("taskbar-original");
    if bars.is_empty() {
        return;
    }
    // El estado original se guarda en disco antes de tocar nada: si el dock
    // muere, el siguiente arranque no confunde nuestro auto-ocultar con el del usuario.
    if !file.exists() && fs::write(&file, if autohide(None) { "1" } else { "0" }).is_err() {
        return;
    }
    unsafe {
        for h in bars {
            if !others && class_is(h, w!("Shell_SecondaryTrayWnd")) {
                if is_ghost(h) {
                    ghost(h, false);
                }
                continue;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let mut alpha = 255u8;
            let _ = GetLayeredWindowAttributes(h, None, Some(&mut alpha), None);
            if ex & GHOST != GHOST || alpha != 0 {
                if !autohide(None) {
                    autohide(Some(true));
                }
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex | GHOST);
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
            }
        }
    }
}

/// Muestra los iconos del escritorio, o los esconde sin moverlos: lo mismo que "Mostrar iconos del
/// escritorio" en Windows. Solo devuelve los que escondimos nosotros.
pub fn desktop_icons(show: bool) {
    let file = dir().join("escritorio-escondido");
    if show && !file.exists() {
        return;
    }
    let list = crate::dock::desktop::host().and_then(|h| unsafe {
        let view = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).ok()?;
        FindWindowExW(Some(view), None, w!("SysListView32"), None).ok()
    });
    // Sin Explorador no hay nada que devolver: al volver los muestra él.
    let Some(list) = list else { return };
    unsafe {
        if show {
            let _ = ShowWindowAsync(list, SW_SHOWNA);
            let _ = fs::remove_file(file);
        } else if IsWindowVisible(list).as_bool() && fs::write(file, "").is_ok() {
            let _ = ShowWindowAsync(list, SW_HIDE);
        }
    }
}

/// Devuelve la barra de Windows como estaba. No hace nada si no la ocultamos.
pub fn restore_taskbar() {
    let file = dir().join("taskbar-original");
    let bars = taskbars();
    let Ok(original) = fs::read_to_string(&file) else { return };
    if bars.is_empty() {
        return;
    }
    autohide(Some(original.trim() == "1"));
    unsafe {
        for h in bars {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !GHOST);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS;
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, flags);
        }
    }
    let _ = fs::remove_file(file);
}

// ---------------------------------------------------------------- vidrio

/// Hasta el primer cero.
pub fn text_of(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

/// Función de una DLL del sistema que puede no estar.
pub fn function(dll: PCWSTR, name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    use windows::Win32::System::LibraryLoader::*;
    unsafe { GetProcAddress(LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?, name) }
}

/// Funciones de una dll de Windows que solo se carga al usarlas: así el dock no lleva encima lo que otra ventana
/// necesita. Devuelven `None` si este Windows no la tiene.
#[macro_export]
macro_rules! from_dll {
    ($dll:literal, $(fn $name:ident($($arg:ident: $t:ty),* $(,)?) -> $r:ty;)*) => {$(
        #[allow(non_snake_case, clippy::too_many_arguments)]
        unsafe fn $name($($arg: $t),*) -> Option<$r> {
            let f = $crate::shell::function(windows::core::w!($dll), windows::core::PCSTR(concat!(stringify!($name), "\0").as_ptr()))?;
            let f: unsafe extern "system" fn($($t),*) -> $r = unsafe { std::mem::transmute(f) };
            Some(unsafe { f($($arg),*) })
        }
    )*};
}

/// Permite que la ventana muestre desenfocado lo que tiene detrás.
pub fn allow_backdrop(h: HWND) -> Result<()> {
    #[repr(C)]
    struct Data(u32, *mut c_void, usize);
    type Set = unsafe extern "system" fn(HWND, *mut Data) -> BOOL;
    // Con los efectos de transparencia apagados en Windows, saldría negro.
    if !personalize(w!("EnableTransparency"), true) {
        return Err(E_NOTIMPL.into());
    }
    unsafe {
        if windows_11() {
            let on = BOOL::from(true);
            return DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast(), 4);
        }
        let f = function(w!("user32.dll"), s!("SetWindowCompositionAttribute")).ok_or(E_NOTIMPL)?;
        // Windows 10: ACCENT_ENABLE_HOSTBACKDROP = 5; WCA_ACCENT_POLICY = 19.
        let mut accent = [5u32, 0, 0, 0];
        std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(f)(h, &mut Data(19, accent.as_mut_ptr().cast(), 16)).ok()
    }
}

pub fn windows_11() -> bool {
    build() >= 22000
}

/// El número de compilación de Windows; 0 si no se sabe.
pub fn build() -> u32 {
    static NUMBER: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *NUMBER.get_or_init(|| {
        let (mut b, mut n) = ([0u16; 16], 32u32);
        let key = w!(r"Software\Microsoft\Windows NT\CurrentVersion");
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
        let build = String::from_utf16_lossy(b.split(|&c| c == 0).next().unwrap_or_default());
        if r == ERROR_SUCCESS { build.parse().unwrap_or(0) } else { 0 }
    })
}

/// Los colores de esa parte de la pantalla, por filas.
pub fn seen(at: POINT, size: SIZE) -> Option<Vec<u32>> {
    unsafe {
        let screen = GetDC(None);
        let made = dib(size.cx, size.cy);
        let shot = made.and_then(|(dc, bmp, px)| {
            let ok = BitBlt(dc, 0, 0, size.cx, size.cy, Some(screen), at.x, at.y, SRCCOPY).is_ok() && GdiFlush().as_bool();
            let px = std::slice::from_raw_parts(px, (size.cx * size.cy) as usize);
            let shot = ok.then(|| px.to_vec());
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            shot
        });
        ReleaseDC(None, screen);
        shot
    }
}

/// Lo que se ve ahora en esa parte de la pantalla.
pub fn photo(at: POINT, size: SIZE, k: i32) -> Option<Photo> {
    seen(at, size).map(|px| Photo::new(&px, size.cx, size.cy, (at.x as f32, at.y as f32), k))
}

/// El fondo de escritorio, sin ventanas.
/// ponytail: el del monitor principal; en otro se ve el borde estirado.
pub fn wallpaper(scr: RECT, k: i32) -> Option<Photo> {
    unsafe {
        let (w, h) = (scr.right - scr.left, scr.bottom - scr.top);
        let (dc, bmp, px) = dib(w, h)?;
        let ok = PaintDesktop(dc).as_bool() && GdiFlush().as_bool();
        let photo = ok.then(|| Photo::new(std::slice::from_raw_parts(px, (w * h) as usize), w, h, (0.0, 0.0), k));
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        photo
    }
}

/// Nombre del usuario y su foto, redonda.
pub fn user(n: i32) -> (String, Option<Img>) {
    let mut b = [0u16; 128];
    let mut len = b.len() as u32;
    let full = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut len) };
    let name = Some(String::from_utf16_lossy(&b[..(len as usize).min(b.len())])).filter(|s| full && !s.trim().is_empty());
    // `SHGetUserPicturePath` no tiene nombre público: es el 261.
    let picture = function(w!("shell32.dll"), PCSTR(std::ptr::without_provenance(261))).and_then(|f| unsafe {
        type Get = unsafe extern "system" fn(PCWSTR, u32, *mut u16, u32) -> HRESULT;
        let mut path = [0u16; 260];
        std::mem::transmute::<unsafe extern "system" fn() -> isize, Get>(f)(PCWSTR::null(), 0x80000000, path.as_mut_ptr(), 260).ok().ok()?;
        let mut s = crate::media::picture(&PCWSTR(path.as_ptr()).to_string().ok()?, (n as u32, n as u32), false).ok().filter(|s| s.w == s.h)?;
        s.round(s.w as f32 / 2.0);
        Some(Img { n: s.w, px: s.px })
    });
    (name.unwrap_or_else(|| std::env::var("USERNAME").unwrap_or_default()), picture)
}

/// Últimos archivos abiertos: nombre, ruta y hace cuántos segundos.
pub fn recent(max: usize) -> Vec<(String, String, i64)> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Recent");
    let mut links: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "lnk"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.0));
    links.into_iter().take(40).filter_map(|(t, l)| {
        let (path, _) = points_to(&l.to_string_lossy())?;
        // En una unidad de red apagada, mirar si existe tarda medio minuto.
        let file = !path.starts_with(r"\\") && Path::new(&path).is_file();
        let name = Path::new(&path).file_name()?.to_string_lossy().into_owned();
        file.then(|| (name, path, t.elapsed().map_or(0, |e| e.as_secs() as i64)))
    }).take(max).collect()
}

/// Bloquear, suspender, reiniciar, apagar o cerrar sesión. Las apps con algo
/// sin guardar pueden preguntar: no se fuerza nada.
pub fn power(what: usize) {
    match what {
        0 => _ = unsafe { LockWorkStation() },
        1 => _ = std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) }),
        n => open("shutdown.exe", ["/r /t 0", "/s /hybrid /t 0", "/l"][n.min(4) - 2]),
    }
}

pub fn dark() -> bool {
    !personalize(w!("AppsUseLightTheme"), true)
}

/// Pone Windows y sus apps en claro u oscuro.
pub fn set_dark(on: bool) {
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        set_dword(PERSONALIZE, name, !on as u32);
    }
    recolor();
}

/// Avisa a todas las ventanas de que cambiaron los colores de Windows.
pub fn recolor() {
    // En otro hilo: el aviso espera a que responda cada ventana, la del dock incluida.
    std::thread::spawn(|| unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    });
}

/// La opción de accesibilidad "Efectos de animación" de Windows.
pub fn animations_enabled() -> bool {
    let mut on = BOOL::from(true);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}
