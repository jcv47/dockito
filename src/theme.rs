//! Windows vestido de Dockito: punteros, color, sonidos, consolas, salvapantallas y pantalla de bloqueo. Solo se usan
//! ajustes que Windows ofrece a cada usuario; ningún archivo suyo se toca. Antes de cambiar
//! algo se guarda cómo estaba, y al apagarlo o desinstalar vuelve tal cual.

use crate::{config::Config, cursor, find, icons, draw::ink, pc, shell::{self, wide}};
use std::{fs, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}};
use windows::{Foundation::Uri, Storage::StorageFile, System::UserProfile::LockScreen, Win32::{Foundation::*, Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, GetSysColor, SetSysColors, SYS_COLOR_INDEX}, Storage::FileSystem::GetLogicalDrives, System::{Com::{COINIT_MULTITHREADED, CoInitializeEx}, Registry::*, WindowsProgramming::{GetPrivateProfileStringW, WritePrivateProfileStringW}}, UI::{HiDpi::GetDpiForSystem, Shell::*, WindowsAndMessaging::*}}, core::*};

const CURSORS: &str = r"Control Panel\Cursors";
const EVENTS: &str = r"AppEvents\Schemes\Apps\.Default";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const CLSIDS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID";
const CLASSES: &str = r"Software\Classes";
const COLORS: &str = r"Control Panel\Colors";
const DESKTOP: &str = r"Control Panel\Desktop";
const NOTICES: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const METRICS: &str = r"Control Panel\Desktop\WindowMetrics";
const NEAR: &str = r"Control Panel\NotifyIconSettings";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

/// Lo que hubo antes: parte, clave, nombre, tipo y datos. Sin tipo, no existía.
struct Old {
    file: PathBuf,
    lines: Vec<[String; 5]>,
}

pub fn read(path: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    let (path, name) = (wide(path), wide(name));
    let (path, name) = (PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()));
    let (mut kind, mut n) = (REG_VALUE_TYPE(0), 0u32);
    unsafe {
        let flags = RRF_RT_ANY | RRF_NOEXPAND;
        RegGetValueW(HKEY_CURRENT_USER, path, name, flags, None, None, Some(&mut n)).ok().ok()?;
        let mut b = vec![0u8; n as usize];
        RegGetValueW(HKEY_CURRENT_USER, path, name, flags, Some(&mut kind), Some(b.as_mut_ptr().cast()), Some(&mut n)).ok().ok()?;
        b.truncate(n as usize);
        Some((kind.0, b))
    }
}

fn write(path: &str, name: &str, kind: u32, data: &[u8]) {
    let (path, name) = (wide(path), wide(name));
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()), kind, Some(data.as_ptr().cast()), data.len() as u32) };
}

/// El icono que una carpeta pide en su `desktop.ini`, si pide alguno.
fn asked(file: &str) -> Option<String> {
    let (file, mut b) = (wide(file), [0u16; 1024]);
    let n = unsafe { GetPrivateProfileStringW(w!(".ShellClassInfo"), w!("IconResource"), None, Some(&mut b), PCWSTR(file.as_ptr())) };
    Some(String::from_utf16_lossy(&b[..n as usize])).filter(|t| !t.is_empty())
}

fn ask(file: &str, icon: &str) {
    let (file, icon) = (wide(file), wide(icon));
    let _ = unsafe { WritePrivateProfileStringW(w!(".ShellClassInfo"), w!("IconResource"), PCWSTR(icon.as_ptr()), PCWSTR(file.as_ptr())) };
}

/// Borra la clave si quedó vacía, y las de arriba que también: una vacía puede tapar la de Windows.
fn sweep(path: &str) {
    let mut path = path;
    loop {
        let (name, mut key) = (wide(path), HKEY::default());
        let (mut keys, mut values) = (1, 1);
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr()), None, KEY_READ, &mut key).is_err() {
                return;
            }
            let _ = RegQueryInfoKeyW(key, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
            let _ = RegCloseKey(key);
            if keys + values > 0 || RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr())).is_err() {
                return;
            }
        }
        match path.rfind('\\') {
            Some(i) => path = &path[..i],
            None => return,
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks(2).filter_map(|c| u8::from_str_radix(str::from_utf8(c).ok()?, 16).ok()).collect()
}

impl Old {
    fn open(dir: &Path) -> Self {
        let file = dir.join("windows-original.txt");
        let lines = fs::read_to_string(&file).unwrap_or_default().lines().filter_map(|l| {
            let mut p = l.split('\t').map(String::from);
            Some([p.next()?, p.next()?, p.next()?, p.next()?, p.next()?])
        }).collect();
        Self { file, lines }
    }

    fn save(&self) {
        let text: Vec<String> = self.lines.iter().map(|l| l.join("\t")).collect();
        let _ = fs::write(&self.file, text.join("\n"));
    }

    /// Guarda el valor de ahora, si no se guardó ya.
    fn keep(&mut self, part: &str, path: &str, name: &str) {
        if !self.lines.iter().any(|l| l[0] == part && l[1] == path && l[2] == name) {
            let (kind, data) = read(path, name).map_or(Default::default(), |(k, d)| (k.to_string(), hex(&d)));
            self.lines.push([part.into(), path.into(), name.into(), kind, data]);
            self.save();
        }
    }

    /// El icono de una carpeta de Windows. Solo cambia esa línea de su `desktop.ini`, y solo si ya la había.
    fn ini(&mut self, folder: Option<PathBuf>, icon: &str) {
        let Some(file) = folder.map(|f| f.join("desktop.ini").to_string_lossy().into_owned()) else { return };
        let Some(old) = asked(&file) else { return };
        if !self.lines.iter().any(|l| l[1] == file) {
            self.lines.push(["iconos".into(), file.clone(), String::new(), "ini".into(), old]);
            self.save();
        }
        ask(&file, icon);
    }

    /// Guarda el valor de ahora y pone el nuevo.
    fn put(&mut self, part: &str, path: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) {
        self.keep(part, path, name);
        write(path, name, kind.0, data);
    }

    fn text(&mut self, part: &str, path: &str, name: &str, v: &str) {
        let b: Vec<u8> = wide(v).iter().flat_map(|c| c.to_le_bytes()).collect();
        self.put(part, path, name, REG_SZ, &b);
    }

    fn number(&mut self, part: &str, path: &str, name: &str, v: u32) {
        self.put(part, path, name, REG_DWORD, &v.to_le_bytes());
    }

    /// Deja esa parte como estaba.
    fn back(&mut self, part: &str) {
        for [_, path, name, kind, data] in self.lines.iter().filter(|l| l[0] == part && !l[1].is_empty()) {
            if kind == "ini" {
                ask(path, data);
                continue;
            }
            match kind.parse() {
                Ok(kind) => write(path, name, kind, &unhex(data)),
                Err(_) => {
                    let (at, name) = (wide(path), wide(name));
                    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(at.as_ptr()), PCWSTR(name.as_ptr())) };
                    sweep(path);
                }
            }
        }
        self.lines.retain(|l| l[0] != part);
    }

    /// Cambia una parte solo si se pidió otra cosa; `want` vacío = la de Windows. Se parte siempre del original.
    fn wear(&mut self, part: &str, want: &str, put: impl FnOnce(&mut Self)) -> bool {
        let now = self.lines.iter().find(|l| l[0] == part && l[1].is_empty()).map_or("", |l| &l[4]);
        if now == want {
            return false;
        }
        let first: Vec<_> = self.lines.iter().filter(|l| l[0] == part && !l[1].is_empty()).cloned().collect();
        self.back(part);
        if !want.is_empty() {
            // De un cambio a otro, el original sigue siendo el primero que se vio.
            self.lines.extend(first);
            put(self);
            self.lines.push([part.into(), String::new(), String::new(), String::new(), want.into()]);
        }
        self.save();
        true
    }
}

static BUSY: Mutex<()> = Mutex::new(());
static TURN: AtomicU32 = AtomicU32::new(0);

/// Pone lo que diga la configuración, en otro hilo: Windows avisa del cambio a cada ventana.
pub fn dress(c: &Config, dir: PathBuf) {
    let c = c.windows();
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || {
        let _one = BUSY.lock();
        // Si ya se pidió otro, este sobra.
        if TURN.load(Relaxed) != turn {
            return;
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        wear(&c, &dir);
    });
}

/// Si aún se está cambiando algo.
pub fn busy() -> bool {
    BUSY.try_lock().is_err()
}

/// Todo como estaba, al desinstalar.
pub fn undress(dir: &Path) {
    // En otro hilo: el de la bienvenida no puede esperar por WinRT.
    let dir = dir.to_path_buf();
    let _ = std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // De fábrica esos iconos se juntan, y aquí vuelven a su sitio.
        wear(&Config { clock_icons: false, ..Config::default() }, &dir);
        shared(everywhere().then_some(false), arrowless().then_some(false), &dir);
        crate::lean::back(crate::ram::remove());
    }).join();
}

/// Los punteros del registro, a otro tamaño. Pedírselo a Windows no basta en todos los PC, y esto
/// dura hasta cerrar sesión: se repite en cada arranque.
fn enlarge(size: f32) {
    // En el orden de `cursor::pointers`.
    const IDS: [u32; 14] = [32512, 32649, 32513, 32514, 32650, 32515, 32648, 32651, 32516, 32644, 32645, 32642, 32643, 32646];
    let n = (size * unsafe { GetDpiForSystem() } as f32 / 96.0) as i32;
    for (p, id) in cursor::pointers().iter().zip(IDS) {
        let (name, mut path) = (wide(p.name), [0u16; 520]);
        let mut long = size_of_val(&path) as u32;
        unsafe {
            let found = RegGetValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Cursors"), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(path.as_mut_ptr().cast()), Some(&mut long));
            // Vacío es el que Windows trae por dentro: ese se queda como está.
            if found.is_ok() && path[0] != 0 && let Ok(h) = LoadImageW(None, PCWSTR(path.as_ptr()), IMAGE_CURSOR, n, n, LR_LOADFROMFILE) {
                let _ = SetSystemCursor(HCURSOR(h.0), SYSTEM_CURSOR_ID(id));
            }
        }
    }
}

fn wear(c: &Config, dir: &Path) {
    static FIRST: AtomicBool = AtomicBool::new(true);
    let mut o = Old::open(dir);
    // Con qué abre Windows las carpetas. Si Dockito está cerrado también sirve: la ventana es su .exe.
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    if o.wear("carpetas", if c.finder && c.finder_direct { &exe } else { "" }, |o| {
        let open = r"Software\Classes\Folder\shell\open\command";
        o.text("carpetas", open, "", &format!("\"{exe}\" --finder \"%1\""));
        // Vacío: que use la orden de arriba, no la de Windows.
        o.text("carpetas", open, "DelegateExecute", "");
    }) {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
    // Los dos juntos: el tamaño y los dibujos se leen a la vez.
    let own = c.cursors != "windows";
    let look = if own || c.cursor_size != 32.0 { format!("{} {} {:06x}", c.cursors, c.cursor_size, if c.cursors == "acento" { c.accent } else { 0 }) } else { String::new() };
    let changed = o.wear("punteros", &look, |o| {
        if own {
            let (fill, edge) = match &*c.cursors { "negro" => (0x101012, 0xffffff), "blanco" => (0xffffff, 0x202024), _ => (c.accent, 0xffffff) };
            let to = dir.join("punteros").join(format!("{fill:06x}"));
            let _ = fs::create_dir_all(&to);
            for p in cursor::pointers() {
                let (name, data) = p.file(fill, edge);
                if fs::write(to.join(&name), data).is_ok() {
                    o.text("punteros", CURSORS, p.name, &to.join(&name).to_string_lossy());
                }
            }
            o.text("punteros", CURSORS, "", "Dockito");
        }
        o.number("punteros", CURSORS, "CursorBaseSize", c.cursor_size as u32);
    });
    if changed {
        // El que usa la Configuración de Windows para el tamaño; no tiene nombre público.
        const SIZE: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x2029);
        let size = read(CURSORS, "CursorBaseSize").and_then(|(_, b)| Some(u32::from_le_bytes(b.try_into().ok()?))).unwrap_or(32);
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
            let _ = SystemParametersInfoW(SIZE, 0, Some(size as usize as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    }

    if (FIRST.swap(false, Relaxed) || changed) && c.cursor_size != 32.0 {
        enlarge(c.cursor_size);
    }

    let want = if c.win_accent { format!("{:06x} {}", c.accent, c.win_borders) } else { String::new() };
    // Selección, su texto y los enlaces, con su nombre en el registro.
    const PARTS: [(SYS_COLOR_INDEX, &str); 3] = [(COLOR_HIGHLIGHT, "Hilight"), (COLOR_HIGHLIGHTTEXT, "HilightText"), (COLOR_HOTLIGHT, "HotTrackingColor")];
    let before = PARTS.map(|p| unsafe { GetSysColor(p.0) });
    let first: Vec<_> = o.lines.iter().filter(|l| l[0] == "color" && l[1] == DWM).cloned().collect();
    if o.wear("color", &want, |o| {
        let shade = |k: f32| {
            let to = if k > 0.0 { 255.0 } else { 0.0 };
            [16, 8, 0].map(|s| { let v = (c.accent >> s & 255) as f32; (v + (to - v) * k.abs()) as u8 })
        };
        let abgr = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 255]);
        // Tres más claros, el elegido, tres más oscuros y uno de contraste.
        let palette: Vec<u8> = [0.65, 0.45, 0.22, 0.0, -0.25, -0.45, -0.7, 0.0].iter().flat_map(|k| { let [r, g, b] = shade(*k); [r, g, b, 0] }).collect();
        // Todos antes de tocar ninguno: al cambiar el primero, Windows ya cambia los demás.
        for name in ["AccentPalette", "AccentColorMenu", "StartColorMenu"] {
            o.keep("color", ACCENT, name);
        }
        for name in ["AccentColor", "ColorizationColor", "ColorizationAfterglow", "ColorPrevalence"] {
            o.keep("color", DWM, name);
        }
        o.put("color", ACCENT, "AccentPalette", REG_BINARY, &palette);
        o.number("color", ACCENT, "AccentColorMenu", abgr(shade(0.0)));
        o.number("color", ACCENT, "StartColorMenu", abgr(shade(-0.25)));
        o.number("color", DWM, "AccentColor", abgr(shade(0.0)));
        o.number("color", DWM, "ColorizationColor", 0xc4000000 | c.accent);
        o.number("color", DWM, "ColorizationAfterglow", 0xc4000000 | c.accent);
        o.number("color", DWM, "ColorPrevalence", c.win_borders as u32);
        // Que Windows no lo cambie por su cuenta según el fondo.
        o.number("color", r"Control Panel\Desktop", "AutoColorization", 0);
        for ((_, name), v) in PARTS.iter().zip([c.accent, ink(c.accent), c.accent]) {
            o.text("color", COLORS, name, &format!("{} {} {}", v >> 16 & 255, v >> 8 & 255, v & 255));
        }
    }) {
        let color = |name: &str, old: u32| {
            let t = read(COLORS, name).map_or(String::new(), |(_, b)| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
            let v: Vec<u32> = t.trim_matches('\0').split(' ').filter_map(|n| n.parse().ok()).collect();
            COLORREF(if let [r, g, b] = v[..] { b << 16 | g << 8 | r } else { old })
        };
        let new: [COLORREF; 3] = std::array::from_fn(|i| color(PARTS[i].1, before[i]));
        let _ = unsafe { SetSysColors(3, PARTS.map(|p| p.0.0).as_ptr(), new.as_ptr()) };
        shell::recolor();
        if want.is_empty() {
            // Windows 11 a veces reescribe estos un momento después, con el color que se acaba de quitar.
            std::thread::sleep(std::time::Duration::from_millis(1200));
            for [_, path, name, kind, data] in &first {
                if let Ok(kind) = kind.parse() {
                    write(path, name, kind, &unhex(data));
                }
            }
        }
    }

    // «Oscuro de noche» manda sobre el estilo.
    let mode = match &*c.theme { "claro" if c.full => "claro", "oscuro" if c.full => "oscuro", _ => "" };
    if !c.night && o.wear("modo", mode, |o| ["AppsUseLightTheme", "SystemUsesLightTheme"].iter().for_each(|n| o.number("modo", PERSONALIZE, n, (mode == "claro") as u32))) {
        shell::recolor();
    }

    dress_font(&mut o, if c.font == "windows" { "" } else { &c.font });
    dress_icons(&mut o, c, dir);
    dress_files(&mut o, c, dir);

    // Los iconos junto al reloj que estaban fijos en la barra pasan con los demás: con ella escondida no se ven.
    // Solo en Windows 11; en el 10 esa lista no está.
    o.wear("iconos-reloj", if c.clock_icons && c.hide_taskbar { "si" } else { "" }, |o| {
        for id in inside(NEAR) {
            let key = format!(r"{NEAR}\{id}");
            if read(&key, "IsPromoted").is_some_and(|(_, b)| b == 1u32.to_le_bytes()) {
                o.number("iconos-reloj", &key, "IsPromoted", 0);
            }
        }
    });
    dress_details(&mut o, c);

    o.wear("sonidos", if c.sounds == "windows" { "" } else { &c.sounds }, |o| {
        let soft = c.sounds == "suave";
        let to = dir.join("sonidos");
        if soft {
            let _ = fs::create_dir_all(&to);
            for (name, notes) in TUNES {
                let _ = fs::write(to.join(name), chime(notes));
            }
        }
        for name in events() {
            let tune = SOUNDS.iter().find(|s| s.0 == name).map(|s| to.join(s.1).to_string_lossy().into_owned());
            // Lo que Dockito no conoce queda como estaba, salvo que se quiera silencio.
            if let Some(v) = if soft { tune } else { Some(String::new()) } {
                o.text("sonidos", &format!(r"{EVENTS}\{name}\.Current"), "", &v);
            }
        }
    });

    let wall = pc::current_wallpaper();
    let made = fs::metadata(&wall).and_then(|m| m.modified()).ok();
    let want = if c.lock_wall && made.is_some() { format!("{wall} {made:?}") } else { String::new() };
    let first = o.lines.iter().find(|l| l[0] == "bloqueo-antes").map(|l| l[4].clone());
    if o.wear("bloqueo", &want, |_| {}) {
        if want.is_empty() {
            let _ = first.map(|f| lock(&f));
            o.lines.retain(|l| l[0] != "bloqueo-antes");
        } else {
            if first.is_none() {
                o.lines.push(["bloqueo-antes".into(), String::new(), String::new(), String::new(), locked().unwrap_or_default()]);
            }
            let _ = lock(&wall);
        }
        o.save();
    }
}

/// La letra de menús, avisos y ventanas clásicas. La de los iconos del escritorio no: los movería.
fn dress_font(o: &mut Old, font: &str) {
    // El nombre empieza en el byte 28 de cada LOGFONTW.
    const PARTS: [&str; 5] = ["CaptionFont", "SmCaptionFont", "MenuFont", "StatusFont", "MessageFont"];
    let set = |faces: [String; 5]| unsafe {
        let mut m = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        if SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, m.cbSize, Some((&raw mut m).cast()), Default::default()).is_ok() {
            for (f, face) in [&mut m.lfCaptionFont, &mut m.lfSmCaptionFont, &mut m.lfMenuFont, &mut m.lfStatusFont, &mut m.lfMessageFont].into_iter().zip(faces) {
                f.lfFaceName = [0; 32];
                face.encode_utf16().take(31).zip(&mut f.lfFaceName).for_each(|(c, to)| *to = c);
            }
            let _ = SystemParametersInfoW(SPI_SETNONCLIENTMETRICS, m.cbSize, Some((&raw mut m).cast()), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
        }
    };
    if o.wear("letra", font, |o| PARTS.iter().for_each(|n| o.keep("letra", METRICS, n))) {
        // Ya quitada, el registro vuelve a tener la de antes.
        set(PARTS.map(|n| {
            let old = || Some(shell::text_of(&read(METRICS, n)?.1.get(28..92)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
            if font.is_empty() { old().filter(|t| !t.is_empty()).unwrap_or("Segoe UI".into()) } else { font.into() }
        }));
    }
}

const PLAIN: [GUID; 6] = [FOLDERID_Contacts, FOLDERID_Links, FOLDERID_SavedGames, FOLDERID_SavedSearches, FOLDERID_Favorites, FOLDERID_Objects3D];

pub fn folder_color(c: &Config) -> u32 {
    match &*c.win_icons { "acento" => c.accent, "oscuro" => 0x4a4d55, _ => 0x4aa8f8 }
}

/// El icono de las carpetas normales es de todo el PC: ponerlo o quitarlo pide permiso de administrador.
const ALL: &str = "carpeta.ico";
const BLANK: &str = "vacio.ico";
/// Con qué número conoce Windows la flecha de los accesos directos.
const ARROW: u32 = 29;
const FOLDERS_BEFORE: &str = "carpetas-antes.txt";
const ARROWS_BEFORE: &str = "flechas-antes.txt";
const SHELL_ICONS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";

/// El que hay puesto para las carpetas cerradas (3) o abiertas (4).
fn shell_icon(id: u32) -> Option<String> {
    let (name, mut b) = (wide(&id.to_string()), [0u16; 1024]);
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(wide(SHELL_ICONS).as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then(|| shell::text_of(&b))
}

fn ours(icon: &str) -> bool {
    icon.to_lowercase().contains(r"\dockito\carpeta.ico")
}

/// Si las carpetas normales ya llevan el de Dockito.
pub fn everywhere() -> bool {
    shell_icon(3).is_some_and(|i| ours(&i))
}

/// Si los accesos directos ya van sin su flecha. También es de todo el PC.
pub fn arrowless() -> bool {
    shell_icon(ARROW).is_some_and(|i| i.to_lowercase().contains(r"\dockito\vacio.ico"))
}

pub fn all_folders(on: bool, dir: &Path) {
    shared(Some(on), None, dir);
}

pub fn arrows(hide: bool, dir: &Path) {
    shared(None, Some(hide), dir);
}

/// Lo que hay que pedirle a `reg.exe`, guardando antes lo que hubiera puesto otro programa.
fn steps(ids: &[u32], on: bool, was: bool, (file, before): (&str, &str), dir: &Path) -> Vec<String> {
    let before = dir.join(before);
    if on && !was {
        let _ = fs::write(&before, ids.iter().map(|i| shell_icon(*i).unwrap_or_default()).collect::<Vec<_>>().join("\n"));
    }
    let old = fs::read_to_string(&before).unwrap_or_default();
    let (mut old, root) = (old.lines(), shell::system32().rsplit_once('\\').map_or(String::new(), |r| r.0.into()));
    ids.iter().map(|id| {
        let icon = if on { format!("{},0", dir.join(file).display()) } else { old.next().unwrap_or_default().replace("%SystemRoot%", &root) };
        // Lo anotado lo puede cambiar cualquier programa, y esto corre con permiso: nada que se salga de las comillas.
        let icon = if !on && icon.contains(['"', '%']) { String::new() } else { icon };
        let what = if icon.is_empty() { format!("delete \"HKLM\\{SHELL_ICONS}\" /v {id}") } else { format!("add \"HKLM\\{SHELL_ICONS}\" /v {id} /d \"{icon}\"") };
        format!("{root}\\System32\\reg.exe {what} /f")
    }).collect()
}

/// Lo que es de todo el PC, con un solo permiso. Lo hace `reg.exe`, para que nada de Dockito
/// corra como administrador.
fn shared(folders: Option<bool>, arrows: Option<bool>, dir: &Path) {
    let mut all = vec![];
    if let Some(on) = folders {
        all.extend(steps(&[3, 4], on, everywhere(), (ALL, FOLDERS_BEFORE), dir));
    }
    if let Some(on) = arrows {
        if on {
            let _ = fs::write(dir.join(BLANK), icons::file("vacio", 0));
        }
        all.extend(steps(&[ARROW], on, arrowless(), (BLANK, ARROWS_BEFORE), dir));
    }
    if all.is_empty() {
        return;
    }
    shell::elevated(&all);
    for (asked, is, file, before) in [(folders, everywhere(), ALL, FOLDERS_BEFORE), (arrows, arrowless(), BLANK, ARROWS_BEFORE)] {
        if let Some(on) = asked && !is {
            let _ = fs::remove_file(dir.join(before));
            if !on || file == BLANK {
                let _ = fs::remove_file(dir.join(file));
            }
        }
    }
    refresh();
}

/// Los detalles: nombres completos, carpetas juntas, cursor de texto, consolas y salvapantallas.
fn dress_details(o: &mut Old, c: &Config) {
    let on = |b: bool| if b { "si" } else { "" };
    // Con un modo sin avisos, tampoco suenan.
    o.wear("avisos", on(c.calm.contains(&c.mode)), |o| o.number("avisos", NOTICES, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", 0));
    let mut folders = o.wear("terminaciones", on(c.endings), |o| o.number("terminaciones", EXPLORER, "HideFileExt", 0));
    folders |= o.wear("compacto", on(c.compact), |o| o.number("compacto", EXPLORER, "UseCompactMode", 1));
    if folders {
        // Las ventanas abiertas se vuelven a dibujar.
        refresh();
    }

    let value = |path: &str, name: &str| read(path, name).map(|(_, b)| b);
    let put = |what, n: u32, p: usize| _ = unsafe { SystemParametersInfoW(what, n, Some(p as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if o.wear("cursor-texto", &if c.caret > 1.0 { c.caret.to_string() } else { String::new() }, |o| o.number("cursor-texto", DESKTOP, "CaretWidth", c.caret as u32)) {
        let n = value(DESKTOP, "CaretWidth").and_then(|b| Some(u32::from_le_bytes(b.try_into().ok()?))).unwrap_or(1);
        put(SPI_SETCARETWIDTH, 0, n as usize);
    }

    if o.wear("terminal", &if c.terminal { format!("{:06x}", c.accent) } else { String::new() }, |o| {
        for (i, rgb) in palette(c.accent).into_iter().enumerate() {
            o.number("terminal", CONSOLE, &format!("ColorTable{i:02}"), bgr(rgb));
        }
        o.number("terminal", CONSOLE, "WindowAlpha", 0xe4);
        // PowerShell trae su propio azul: el de fondo y el de las letras.
        for at in ["System32", "SysWOW64"] {
            let key = format!(r"{CONSOLE}\%SystemRoot%_{at}_WindowsPowerShell_v1.0_powershell.exe");
            o.number("terminal", &key, "ColorTable05", bgr(NIGHT));
            o.number("terminal", &key, "ColorTable06", bgr(PAPER));
            o.number("terminal", &key, "WindowAlpha", 0xe4);
        }
    }) {
        // Terminal de Windows lee de aquí los estilos de otras apps, sin tocar sus ajustes.
        let to = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\Windows Terminal\Fragments\Dockito");
        if c.terminal {
            let _ = fs::create_dir_all(&to);
            let _ = fs::write(to.join("dockito.json"), fragment(c.accent));
        } else {
            let _ = fs::remove_dir_all(&to);
        }
    }

    let exe = Some(crate::install::exe()).filter(|e| e.exists()).or_else(|| std::env::current_exe().ok()).unwrap_or_default();
    if o.wear("salvapantallas", &if c.saver > 0.0 { format!("{} {}", c.saver, exe.display()) } else { String::new() }, |o| {
        o.text("salvapantallas", DESKTOP, "SCRNSAVE.EXE", &exe.to_string_lossy());
        o.text("salvapantallas", DESKTOP, "ScreenSaveActive", "1");
        o.text("salvapantallas", DESKTOP, "ScreenSaveTimeOut", &(c.saver as u32 * 60).to_string());
    }) {
        let number = |name: &str| value(DESKTOP, name).and_then(|b| {
            let t: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            shell::text_of(&t).parse::<u32>().ok()
        });
        let (active, wait) = (number("ScreenSaveActive"), number("ScreenSaveTimeOut"));
        // Sin ninguno puesto, Windows no debe seguir contando los minutos. El registro ya quedó como iba.
        let some = value(DESKTOP, "SCRNSAVE.EXE").is_some_and(|b| b.len() > 2);
        let now = |what, n: u32| _ = unsafe { SystemParametersInfoW(what, n, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        now(SPI_SETSCREENSAVETIMEOUT, wait.filter(|_| some).unwrap_or(0));
        now(SPI_SETSCREENSAVEACTIVE, active.filter(|_| some).unwrap_or(0));
    }
}

const CONSOLE: &str = "Console";
const NIGHT: u32 = 0x14151b;
const PAPER: u32 = 0xe9eaf0;

fn bgr(rgb: u32) -> u32 {
    (rgb & 255) << 16 | rgb & 0xff00 | rgb >> 16
}

/// Los dieciséis colores de una consola, en el orden del registro.
fn palette(accent: u32) -> [u32; 16] {
    [NIGHT, 0x4a7dff, 0x34c06a, 0x35b8c9, 0xf0525c, 0xb576f0, 0xe2a63a, 0xc9cbd6, 0x6b6e7e, accent, 0x5fe08f, 0x6bdcea, 0xff7b83, 0xd3a4ff, 0xffd166, PAPER]
}

/// Un "fragmento" de Terminal de Windows: los colores, y que PowerShell y cmd los usen con vidrio.
fn fragment(accent: u32) -> String {
    const NAMES: [&str; 16] = ["black", "blue", "green", "cyan", "red", "purple", "yellow", "white", "brightBlack", "brightBlue", "brightGreen", "brightCyan", "brightRed", "brightPurple", "brightYellow", "brightWhite"];
    let colors: String = NAMES.iter().zip(palette(accent)).map(|(n, c)| format!(",\"{n}\":\"#{c:06X}\"")).collect();
    let looks = ["61c54bbd-c2c6-5271-96e7-009a87ff44bf", "0caa0dad-35be-5f56-a8ff-afceeeaa6101", "574e775e-4f2a-5b96-ac1e-a2962a402336"]
        .map(|id| format!("{{\"updates\":\"{{{id}}}\",\"colorScheme\":\"Dockito\",\"useAcrylic\":true,\"opacity\":72,\"padding\":\"14\"}}"));
    format!("{{\"profiles\":[{}],\"schemes\":[{{\"name\":\"Dockito\",\"background\":\"#{NIGHT:06X}\",\"foreground\":\"#{PAPER:06X}\",\"cursorColor\":\"#{accent:06X}\",\"selectionBackground\":\"#{accent:06X}\"{colors}}}]}}", looks.join(","))
}

/// Carpetas, Este equipo, papelera, red y discos.
fn dress_icons(o: &mut Old, c: &Config, dir: &Path) {
    let rgb = folder_color(c);
    let on = c.win_icons != "windows";
    let mask = unsafe { GetLogicalDrives() };
    let own = dir.join("iconos");
    if !o.wear("iconos", &if on { format!("{rgb:06x} {mask:x}") } else { String::new() }, |o| {
        // Una carpeta por color: Windows recuerda cada archivo por su nombre.
        let to = own.join(format!("{rgb:06x}"));
        let _ = fs::create_dir_all(&to);
        for name in icons::NAMES {
            let _ = fs::write(to.join(format!("{name}.ico")), icons::file(name, rgb));
        }
        let at = |name: &str| format!("{},0", to.join(format!("{name}.ico")).display());
        for kind in ["Directory", "Folder"] {
            o.text("iconos", &format!(r"{CLASSES}\{kind}\DefaultIcon"), "", &at("carpeta"));
        }
        for (id, name) in [("20D04FE0-3AEA-1069-A2D8-08002B30309D", "equipo"), ("59031a47-3f72-44a7-89c5-5595fe6b30ee", "usuario"), ("F02C1A0D-BE21-4350-88B0-7367FC96EF3C", "red"), ("5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0", "panel"), ("645FF040-5081-101B-9F08-00AA002F954E", "papelera")] {
            let key = format!(r"{CLSIDS}\{{{id}}}\DefaultIcon");
            o.text("iconos", &key, "", &at(name));
            if name == "papelera" {
                o.text("iconos", &key, "empty", &at(name));
                o.text("iconos", &key, "full", &at("papelera-llena"));
            }
        }
        // Las de siempre, en Este equipo y en su sitio. En el orden de `find::folder`.
        const HOMES: [(&str, &str); 6] = [("B4BFCC3A-DB2C-424C-B029-7FE99A87C641", "escritorio"), ("d3162b92-9365-467a-956b-92703aca08af", "documentos"), ("088e3905-0323-4b02-9826-5d99428e115f", "descargas"), ("24ad3ad4-a569-4530-98e1-ab02f9417aa8", "imagenes"), ("3dfdf296-dbec-4fb4-81d1-6a3438bcf4de", "musica"), ("f86fa3ab-70d2-4fc7-9c99-fcbf05467f3a", "videos")];
        for (i, (id, name)) in HOMES.iter().enumerate() {
            o.text("iconos", &format!(r"{CLASSES}\CLSID\{{{id}}}\DefaultIcon"), "", &at(name));
            o.ini(find::folder(i), &at(name));
        }
        // Contactos, vínculos y las demás de la carpeta personal, sin dibujo.
        for id in PLAIN {
            o.ini(find::known_folder(&id), &at("carpeta"));
        }
        for i in (0..26).filter(|i| mask >> i & 1 == 1) {
            o.text("iconos", &format!(r"{CLASSES}\Applications\Explorer.exe\Drives\{}\DefaultIcon", (b'A' + i) as char), "", &at("disco"));
        }
    }) {
        return;
    }
    // El de todas las carpetas siempre está en el mismo sitio: cambiarlo de color no pide permiso otra vez.
    let all = dir.join(ALL);
    if on {
        let _ = fs::write(&all, icons::file("carpeta", rgb));
    } else if !everywhere() {
        let _ = fs::remove_file(&all);
    }
    // Los de otros colores ya no hacen falta.
    for old in fs::read_dir(&own).into_iter().flatten().flatten().filter(|f| !on || f.file_name().to_string_lossy() != format!("{rgb:06x}")) {
        let _ = fs::remove_dir_all(old.path());
    }
    refresh();
}

/// Con qué tipo abre Windows esa terminación, contando lo que haya elegido el usuario.
fn type_of(ext: &str) -> Option<String> {
    let (ext, mut b) = (wide(&format!(".{ext}")), [0u16; 260]);
    let mut n = b.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_PROGID, PCWSTR(ext.as_ptr()), None, Some(PWSTR(b.as_mut_ptr())), &mut n) }.ok().ok()?;
    Some(shell::text_of(&b))
}

/// PDF, Word, ZIP y demás. Solo se cambia el icono de cada tipo, y solo para este usuario: con qué se abren, no.
fn dress_files(o: &mut Old, c: &Config, dir: &Path) {
    let own = dir.join("iconos-archivos");
    let dark = if c.win_icons == "oscuro" { icons::DARK } else { 0 };
    // Con las carpetas del color de acento, las hojas también; si no, cada tipo con el suyo.
    let one = (c.win_icons == "acento").then_some(c.accent);
    let tag = one.map_or(format!("tipos-{}", dark >> 24), |a| format!("{a:06x}"));
    let types = if c.file_icons {
        let found: Vec<(usize, String)> = icons::SHEETS.iter().enumerate().flat_map(|(i, s)| s.2.iter().filter_map(move |e| Some((i, type_of(e)?)))).collect();
        icons::wearable(&found)
    } else {
        vec![]
    };
    // Si otra app pasa a abrir un tipo, en el próximo arranque se cambia el que toca.
    let want = if c.file_icons { types.iter().fold(tag.clone(), |t, (_, id)| t + " " + id) } else { String::new() };
    if !o.wear("archivos", &want, |o| {
        let to = own.join(&tag);
        let _ = fs::create_dir_all(&to);
        for (name, rgb, _) in icons::SHEETS {
            let _ = fs::write(to.join(format!("{name}.ico")), icons::file(name, one.unwrap_or(rgb) | dark));
        }
        for (i, id) in &types {
            o.text("archivos", &format!(r"{CLASSES}\{id}\DefaultIcon"), "", &format!("{},0", to.join(format!("{}.ico", icons::SHEETS[*i].0)).display()));
        }
    }) {
        return;
    }
    for old in fs::read_dir(&own).into_iter().flatten().flatten().filter(|f| !c.file_icons || f.file_name().to_string_lossy() != tag) {
        let _ = fs::remove_dir_all(old.path());
    }
    refresh();
}

/// Avisa a Windows de que los iconos cambiaron.
fn refresh() {
    // Las del escritorio guardan el suyo hasta que se les avisa una por una.
    let desk = find::folder(0).and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir());
    unsafe {
        for id in [SIID_FOLDER, SIID_FOLDEROPEN] {
            let mut i = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
            if SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut i).is_ok() {
                SHUpdateImageW(w!("imageres.dll"), id.0, 0, i.iSysImageIndex);
                SHUpdateImageW(PCWSTR(i.szPath.as_ptr()), i.iIcon, 0, i.iSysImageIndex);
            }
        }
        for f in (0..6).filter_map(find::folder).chain(PLAIN.iter().filter_map(find::known_folder)).chain(desk) {
            let f = wide(&f.to_string_lossy());
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(f.as_ptr().cast()), None);
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSH, None, None);
        if let Ok(h) = FindWindowW(w!("Dockito"), None) {
            let _ = PostMessageW(Some(h), crate::dock::WM_ICONS, WPARAM(0), LPARAM(0));
        }
    }
}

fn lock(path: &str) -> Result<()> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
    LockScreen::SetImageFileAsync(&file)?.join()
}

fn locked() -> Result<String> {
    let path = Uri::UnescapeComponent(&LockScreen::OriginalImageFile()?.Path()?)?.to_string();
    Ok(path.trim_start_matches('/').replace('/', r"\"))
}

/// Los sucesos que Windows puede hacer sonar.
fn events() -> Vec<String> {
    inside(EVENTS)
}

/// Las claves que hay dentro de esa.
fn inside(path: &str) -> Vec<String> {
    let (path, mut key, mut all) = (wide(path), HKEY::default(), vec![]);
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key).is_err() {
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

/// Cada nota: cuándo empieza, su frecuencia y cuánto dura.
type Note = (f32, f32, f32);

const TUNES: [(&str, &[Note]); 5] = [
    ("aviso.wav", &[(0.0, 880.0, 0.5), (0.09, 1318.5, 0.6)]),
    ("toque.wav", &[(0.0, 659.3, 0.35)]),
    ("error.wav", &[(0.0, 392.0, 0.4), (0.12, 311.1, 0.55)]),
    ("conectar.wav", &[(0.0, 523.3, 0.3), (0.1, 784.0, 0.5)]),
    ("desconectar.wav", &[(0.0, 784.0, 0.3), (0.1, 523.3, 0.5)]),
];

const SOUNDS: [(&str, &str); 16] = [
    (".Default", "toque.wav"), ("SystemAsterisk", "toque.wav"), ("SystemExclamation", "toque.wav"), ("SystemQuestion", "toque.wav"),
    ("SystemHand", "error.wav"), ("DeviceFail", "error.wav"), ("LowBatteryAlarm", "error.wav"), ("CriticalBatteryAlarm", "error.wav"),
    ("SystemNotification", "aviso.wav"), ("Notification.Default", "aviso.wav"), ("Notification.IM", "aviso.wav"), ("Notification.Mail", "aviso.wav"), ("Notification.Reminder", "aviso.wav"),
    ("WindowsUAC", "toque.wav"), ("DeviceConnect", "conectar.wav"), ("DeviceDisconnect", "desconectar.wav"),
];

/// Un sonido de cristal: cada nota con dos armónicos que se apagan antes.
fn chime(notes: &[Note]) -> Vec<u8> {
    const RATE: f32 = 44100.0;
    let long = notes.iter().fold(0.0f32, |m, n| m.max(n.0 + n.2));
    let data: Vec<u8> = (0..(long * RATE) as usize).flat_map(|i| {
        let t = i as f32 / RATE;
        let v: f32 = notes.iter().filter(|n| t >= n.0 && t < n.0 + n.2).map(|&(at, hz, long)| {
            let (t, turn) = (t - at, std::f32::consts::TAU * hz * (t - at));
            let fade = (1.0 - t / long) * (t / 0.004).min(1.0);
            fade * [(1.0, 1.0, 7.0), (2.76, 0.28, 14.0), (5.4, 0.1, 24.0)].iter().map(|(k, much, die): &(f32, f32, f32)| much * (turn * k).sin() * (-die * t).exp()).sum::<f32>()
        }).sum();
        ((v * 0.3).clamp(-1.0, 1.0) * 32767.0) as i16
    }.to_le_bytes()).collect();
    let n = data.len() as u32;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    // PCM, un canal, 16 bits.
    [16, 1 << 16 | 1, 44100, 88200, 16 << 16 | 2].iter().for_each(|v: &u32| b.extend(v.to_le_bytes()));
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    b.extend(data);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_goes_back_as_it_was() {
        const KEY: &str = r"Software\DockitoPrueba";
        let dir = std::env::temp_dir().join("dockito-tema");
        let _ = (fs::remove_dir_all(&dir), fs::create_dir_all(&dir));
        write(KEY, "numero", REG_DWORD.0, &7u32.to_le_bytes());
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, w!(r"Software\DockitoPrueba"), w!("nuevo")) };
        let before = read(KEY, "numero");
        let put = |o: &mut Old| { o.number("a", KEY, "numero", 9); o.text("a", KEY, "nuevo", r"C:\ñ"); };
        assert!(Old::open(&dir).wear("a", "x", put));
        assert!(!Old::open(&dir).wear("a", "x", put));
        assert!(read(KEY, "numero") != before && read(KEY, "nuevo").is_some());
        // Cambiar dos veces no olvida el original.
        assert!(Old::open(&dir).wear("a", "y", put));
        assert!(Old::open(&dir).wear("a", "", |_| {}));
        assert_eq!((read(KEY, "numero"), read(KEY, "nuevo")), (before, None));
        assert!(Old::open(&dir).lines.is_empty());
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w!(r"Software\DockitoPrueba")) };
        let w = chime(TUNES[0].1);
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize + 8, w.len());
        assert_eq!(w.len(), 44 + (0.69f32 * 44100.0) as usize * 2);
    }
}
