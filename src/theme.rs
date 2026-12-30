//! Windows vestido de Dockito: punteros, color, sonidos y pantalla de bloqueo. Solo se usan
//! ajustes que Windows ofrece a cada usuario; ningún archivo suyo se toca. Antes de cambiar
//! algo se guarda cómo estaba, y al apagarlo o desinstalar vuelve tal cual.

use crate::{config::Config, cursor, draw::ink, pc, shell::{self, wide}};
use std::{fs, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}};
use windows::{Foundation::Uri, Storage::StorageFile, System::UserProfile::LockScreen, Win32::{Foundation::*, Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, GetSysColor, SetSysColors, SYS_COLOR_INDEX}, System::{Com::{COINIT_MULTITHREADED, CoInitializeEx}, Registry::*}, UI::{HiDpi::GetDpiForSystem, WindowsAndMessaging::*}}, core::*};

const CURSORS: &str = r"Control Panel\Cursors";
const EVENTS: &str = r"AppEvents\Schemes\Apps\.Default";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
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

    /// Guarda el valor de ahora y pone el nuevo.
    fn put(&mut self, part: &str, path: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) {
        if !self.lines.iter().any(|l| l[0] == part && l[1] == path && l[2] == name) {
            let (kind, data) = read(path, name).map_or(Default::default(), |(k, d)| (k.to_string(), hex(&d)));
            self.lines.push([part.into(), path.into(), name.into(), kind, data]);
            self.save();
        }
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
        self.restore(part);
        self.lines.retain(|l| l[0] != part);
    }

    /// Si esa parte está hoy como antes de Dockito.
    fn same(&self, part: &str) -> bool {
        self.lines.iter().filter(|l| l[0] == part && !l[1].is_empty()).all(|[_, path, name, kind, data]| {
            read(path, name).map_or(kind.is_empty(), |(k, d)| *kind == k.to_string() && *data == hex(&d))
        })
    }

    fn restore(&self, part: &str) {
        for [_, path, name, kind, data] in self.lines.iter().filter(|l| l[0] == part && !l[1].is_empty()) {
            match kind.parse() {
                Ok(kind) => write(path, name, kind, &unhex(data)),
                Err(_) => {
                    let (path, name) = (wide(path), wide(name));
                    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr())) };
                }
            }
        }
    }

    /// Cambia una parte solo si se pidió otra cosa; `want` vacío = la de Windows. Se parte siempre del original.
    fn wear(&mut self, part: &str, want: &str, put: impl FnOnce(&mut Self)) -> bool {
        let now = self.lines.iter().find(|l| l[0] == part && l[1].is_empty()).map_or("", |l| &l[4]);
        if now == want {
            return false;
        }
        self.back(part);
        if !want.is_empty() {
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
        wear(&c, &dir, turn);
    });
}

/// Todo como estaba, al desinstalar.
pub fn undress(dir: &Path) {
    // En otro hilo: el de la bienvenida no puede esperar por WinRT.
    let dir = dir.to_path_buf();
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let _ = std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        wear(&Config::default(), &dir, turn);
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

fn wear(c: &Config, dir: &Path, turn: u32) {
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
    let plain = want.is_empty();
    let was: Vec<_> = o.lines.iter().filter(|l| l[0] == "color" && !l[1].is_empty()).cloned().collect();
    if o.wear("color", &want, |o| {
        let shade = |k: f32| {
            let to = if k > 0.0 { 255.0 } else { 0.0 };
            [16, 8, 0].map(|s| { let v = (c.accent >> s & 255) as f32; (v + (to - v) * k.abs()) as u8 })
        };
        let abgr = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 255]);
        // Tres más claros, el elegido, tres más oscuros y uno de contraste.
        let palette: Vec<u8> = [0.65, 0.45, 0.22, 0.0, -0.25, -0.45, -0.7, 0.0].iter().flat_map(|k| { let [r, g, b] = shade(*k); [r, g, b, 0] }).collect();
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
        if plain {
            // No se olvida todavía: ver el final.
            o.lines.extend(was);
            o.save();
        }
    }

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

    // Al enterarse de que se quitó el color, Windows puede volver a escribir el nuestro: el original
    // se guarda hasta ver que se quedó, y si no, se sigue en el próximo arranque.
    let mut calm = 0;
    for _ in 0..15 {
        if !plain || TURN.load(Relaxed) != turn || !o.lines.iter().any(|l| l[0] == "color") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        calm = if o.same("color") { calm + 1 } else { 0 };
        match calm {
            0 => o.restore("color"),
            4 => {
                o.lines.retain(|l| l[0] != "color");
                o.save();
            }
            _ => {}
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
        assert!(!Old::open(&dir).same("a"));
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
