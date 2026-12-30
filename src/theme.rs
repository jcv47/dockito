//! Windows vestido de Dockito: punteros, color, sonidos y pantalla de bloqueo. Solo se usan
//! ajustes que Windows ofrece a cada usuario; ningún archivo suyo se toca. Antes de cambiar
//! algo se guarda cómo estaba, y al apagarlo o desinstalar vuelve tal cual.

use crate::{config::Config, cursor, find, icons, draw::ink, pc, shell::{self, wide}};
use std::{fs, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}};
use windows::{Foundation::Uri, Storage::StorageFile, System::UserProfile::LockScreen, Win32::{Foundation::*, Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, GetSysColor, SetSysColors, SYS_COLOR_INDEX}, Storage::FileSystem::GetLogicalDrives, System::{Com::{COINIT_MULTITHREADED, CoInitializeEx}, Registry::*, Threading::WaitForSingleObject, WindowsProgramming::{GetPrivateProfileStringW, WritePrivateProfileStringW}}, UI::{HiDpi::GetDpiForSystem, Shell::*, WindowsAndMessaging::*}}, core::*};

const CURSORS: &str = r"Control Panel\Cursors";
const EVENTS: &str = r"AppEvents\Schemes\Apps\.Default";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const CLSIDS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID";
const CLASSES: &str = r"Software\Classes";
const COLORS: &str = r"Control Panel\Colors";

/// Lo que hubo antes: parte, clave, nombre, tipo y datos. Sin tipo, no existía.
struct Old {
    file: PathBuf,
    lines: Vec<[String; 5]>,
}

fn read(path: &str, name: &str) -> Option<(u32, Vec<u8>)> {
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
    let c = c.clone();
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

/// Todo como estaba, al desinstalar.
pub fn undress(dir: &Path) {
    // En otro hilo: el de la bienvenida no puede esperar por WinRT.
    let dir = dir.to_path_buf();
    let _ = std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        wear(&Config::default(), &dir);
        if everywhere() {
            all_folders(false, &dir);
        }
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
    }

    dress_icons(&mut o, c, dir);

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

const PLAIN: [GUID; 6] = [FOLDERID_Contacts, FOLDERID_Links, FOLDERID_SavedGames, FOLDERID_SavedSearches, FOLDERID_Favorites, FOLDERID_Objects3D];

pub fn folder_color(c: &Config) -> u32 {
    match &*c.win_icons { "acento" => c.accent, "oscuro" => 0x4a4d55, _ => 0x4aa8f8 }
}

/// El icono de las carpetas normales es de todo el PC: ponerlo o quitarlo pide permiso de administrador.
const ALL: &str = "carpeta.ico";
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

/// Pide permiso y lo cambia. Lo hace `reg.exe`, para que nada de Dockito corra como administrador.
pub fn all_folders(on: bool, dir: &Path) {
    let before = dir.join("carpetas-antes.txt");
    if on && !everywhere() {
        // Las que hubiera puesto otro programa, para devolverlas.
        let _ = fs::write(&before, [3, 4].map(|i| shell_icon(i).unwrap_or_default()).join("\n"));
    }
    let old = fs::read_to_string(&before).unwrap_or_default();
    let mut old = old.lines();
    let steps = [3, 4].map(|id| {
        let icon = if on { format!("{},0", dir.join(ALL).display()) } else { old.next().unwrap_or_default().to_string() };
        let what = if icon.is_empty() { format!("delete \"HKLM\\{SHELL_ICONS}\" /v {id}") } else { format!("add \"HKLM\\{SHELL_ICONS}\" /v {id} /d \"{icon}\"") };
        format!("%SystemRoot%\\System32\\reg.exe {what} /f")
    });
    let system = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()) + r"\System32";
    let (exe, args, home) = (wide(&format!(r"{system}\cmd.exe")), wide(&format!("/d /s /c \"{}\"", steps.join(" & "))), wide(&system));
    let mut e = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), lpDirectory: PCWSTR(home.as_ptr()), nShow: SW_HIDE.0, ..Default::default()
    };
    unsafe {
        // Falla si se dice que no.
        if ShellExecuteExW(&mut e).is_ok() {
            WaitForSingleObject(e.hProcess, 15000);
            let _ = CloseHandle(e.hProcess);
        }
    }
    if !everywhere() {
        let _ = fs::remove_file(&before);
        if !on {
            let _ = fs::remove_file(dir.join(ALL));
        }
    }
    refresh();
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
    let (path, mut key, mut all) = (wide(EVENTS), HKEY::default(), vec![]);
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
