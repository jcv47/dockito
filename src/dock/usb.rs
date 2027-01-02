//! Al conectar una memoria o un disco USB, una tarjeta con lo que le queda y el botón para expulsarla.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::query;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE},
    Storage::FileSystem::*,
    System::{IO::DeviceIoControl, Ioctl::*},
};

const W: f32 = 340.0;
const H: f32 = 148.0;

#[derive(Clone)]
pub struct Drive {
    pub letter: char,
    pub name: String,
    free: u64,
    /// 0 si Windows aún no la puede leer: cifrada o sin formato.
    total: u64,
    /// Va por USB; si no, es una tarjeta en un lector del PC.
    usb: bool,
}

/// Lo que cuenta un hilo, hasta que el dock lo recoge.
static NEWS: std::sync::Mutex<Vec<News>> = std::sync::Mutex::new(vec![]);

enum News {
    /// Una memoria, y si acaba de llegar.
    Here(Drive, bool),
    /// Se intentó expulsar esa, y si se pudo.
    Out(char, bool),
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Here,
    Leaving,
    Out,
    /// Algo la está usando.
    Busy,
}

pub struct Card {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    drive: Drive,
    state: State,
    until: Instant,
    shown: f32,
}

fn path(letter: char) -> Vec<u16> {
    std::ffi::OsStr::new(&format!("{letter}:\\")).encode_wide().chain([0]).collect()
}

/// Abre un disco o una partición. Con `access` en 0, solo para preguntarle: eso no necesita ser administrador.
fn handle(name: &str, access: u32) -> Option<HANDLE> {
    unsafe { CreateFileW(&HSTRING::from(name), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()
}

fn ask<T>(h: HANDLE, code: u32, q: Option<&STORAGE_PROPERTY_QUERY>, out: &mut T) -> bool {
    let (input, len) = q.map_or((None, 0), |q| (Some(std::ptr::from_ref(q).cast()), size_of_val(q) as u32));
    let mut n = 0;
    unsafe { DeviceIoControl(h, code, input, len, Some(std::ptr::from_mut(out).cast()), size_of::<T>() as u32, Some(&mut n), None) }.is_ok()
}

fn number(h: HANDLE) -> Option<(u32, u32)> {
    let mut n = STORAGE_DEVICE_NUMBER::default();
    ask(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, &mut n).then_some((n.DeviceType, n.DeviceNumber))
}

/// Qué hay en esa letra, si es algo que se conecta y se quita.
fn look(letter: char) -> Option<Drive> {
    let root = path(letter);
    let root = PCWSTR(root.as_ptr());
    let kind = unsafe { GetDriveTypeW(root) };
    // 2: extraíble. 3: fijo, como un disco externo, o el de siempre.
    if kind != 2 && kind != 3 {
        return None;
    }
    let h = handle(&format!(r"\\.\{letter}:"), 0)?;
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    // La respuesta trae más cosas detrás; aquí solo importa por dónde va conectada.
    let mut raw = [0u64; 128];
    let usb = ask(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q), &mut raw) && unsafe { &*raw.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>() }.BusType == BusTypeUsb;
    let _ = unsafe { CloseHandle(h) };
    if kind == 3 && !usb {
        return None;
    }
    let (mut free, mut total, mut label) = (0, 0, [0u16; 64]);
    let ready = unsafe { GetDiskFreeSpaceExW(root, None, Some(&mut total), Some(&mut free)) }.is_ok();
    let _ = unsafe { GetVolumeInformationW(root, Some(&mut label), None, None, None, None) };
    // Un lector sin tarjeta también tiene letra.
    if !ready && !usb {
        return None;
    }
    let name = shell::text_of(&label);
    let name = if name.trim().is_empty() { tr("Memoria USB", "USB drive").to_string() } else { name };
    Some(Drive { letter, name, free, total, usb })
}

/// Lo que Windows sabe de ese disco, entre todos los conectados.
fn device(want: (u32, u32)) -> Option<u32> {
    unsafe {
        let all = SetupDiGetClassDevsW(Some(&GUID_DEVINTERFACE_DISK), None, None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE).ok()?;
        let mut found = None;
        for i in 0.. {
            let mut one = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(all, None, &GUID_DEVINTERFACE_DISK, i, &mut one).is_err() {
                break;
            }
            // De ocho en ocho, para que quede alineado.
            let mut raw = [0u64; 256];
            let detail = raw.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiGetDeviceInterfaceDetailW(all, &one, Some(detail), size_of_val(&raw) as u32, None, Some(&mut info)).is_err() {
                continue;
            }
            let Some(h) = handle(&PCWSTR((&raw const (*detail).DevicePath).cast()).to_string().unwrap_or_default(), 0) else { continue };
            let n = number(h);
            let _ = CloseHandle(h);
            if n == Some(want) {
                found = Some(info.DevInst);
                break;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(all);
        found
    }
}

/// Como "Quitar hardware de forma segura": termina de escribir y la suelta. Si algo la usa, no la toca.
fn eject(d: &Drive) -> bool {
    let name = format!(r"\\.\{}:", d.letter);
    unsafe {
        if d.usb {
            let Some(h) = handle(&name, 0) else { return false };
            let n = number(h);
            let _ = CloseHandle(h);
            let Some(disk) = n.and_then(device) else { return false };
            // El disco cuelga del aparato, que es el que se expulsa.
            let mut parent = 0;
            if CM_Get_Parent(&mut parent, disk, 0) != CR_SUCCESS {
                return false;
            }
            for i in 0..3 {
                if i > 0 {
                    std::thread::sleep(Duration::from_millis(400));
                }
                // Con dónde escribir el motivo, Windows no saca su propia ventana.
                let (mut veto, mut why) = (PNP_VETO_TYPE(0), [0u16; 260]);
                if CM_Request_Device_EjectW(parent, Some(&mut veto), Some(&mut why), 0) == CR_SUCCESS && veto.0 == 0 {
                    return true;
                }
            }
            return false;
        }
        // Una tarjeta SD: sale ella y el lector se queda.
        let Some(h) = handle(&name, GENERIC_READ.0 | GENERIC_WRITE.0) else { return false };
        let tell = |code| DeviceIoControl(h, code, None, 0, None, 0, Some(&mut 0), None).is_ok();
        // Si se deja apartar es que nadie la usa, y al soltarla queda todo escrito.
        let ok = tell(FSCTL_LOCK_VOLUME) && tell(FSCTL_DISMOUNT_VOLUME);
        if ok {
            tell(IOCTL_STORAGE_EJECT_MEDIA);
        }
        let _ = CloseHandle(h);
        ok
    }
}

/// Lo hace en otro hilo, que una memoria dormida puede tardar, y manda lo que saque.
fn aside(me: HWND, f: impl FnOnce() -> Option<News> + Send + 'static) {
    let me = me.0 as isize;
    std::thread::spawn(move || {
        if let Some(n) = f() {
            NEWS.lock().unwrap().push(n);
            let _ = unsafe { PostMessageW(Some(HWND(me as *mut _)), WM_USB, WPARAM(0), LPARAM(0)) };
        }
    });
}

fn letters(mask: u32) -> impl Iterator<Item = char> {
    (0..26u8).filter(move |i| mask >> i & 1 == 1).map(|i| (b'A' + i) as char)
}

/// De un aviso de Windows: si llegaron o se fueron, y qué letras. Solo de discos.
pub fn heard(wp: WPARAM, lp: LPARAM) -> Option<(bool, u32)> {
    let here = match wp.0 as u32 {
        DBT_DEVICEARRIVAL => true,
        DBT_DEVICEREMOVECOMPLETE => false,
        _ => return None,
    };
    let head = unsafe { (lp.0 as *const DEV_BROADCAST_HDR).as_ref() }.filter(|h| h.dbch_devicetype == DBT_DEVTYP_VOLUME)?;
    let v = unsafe { &*std::ptr::from_ref(head).cast::<DEV_BROADCAST_VOLUME>() };
    // Una carpeta de red con letra no es una memoria.
    (v.dbcv_flags.0 & DBTF_NET.0 == 0).then_some((here, v.dbcv_unitmask))
}

impl App {
    /// Las que ya estaban puestas al abrir Dockito o al encender esto: sin tarjeta, pero se pueden expulsar desde el dock.
    pub fn keep_usb(&mut self) {
        if self.cfg.usb == self.usb_on {
            return;
        }
        self.usb_on = self.cfg.usb;
        (self.usb, self.usbs) = (None, vec![]);
        if self.cfg.usb {
            letters(unsafe { GetLogicalDrives() }).filter(|l| *l > 'B').for_each(|l| aside(self.hwnd, move || Some(News::Here(look(l)?, false))));
        }
    }

    pub fn usb_heard(&mut self, here: bool, mask: u32) {
        if !self.cfg.usb {
            return;
        }
        if here {
            return letters(mask).for_each(|l| aside(self.hwnd, move || Some(News::Here(look(l)?, true))));
        }
        self.usbs.retain(|d| !letters(mask).any(|l| l == d.letter));
        // Si se acaba de expulsar, la tarjeta se queda a decir que ya.
        if self.usb.as_ref().is_some_and(|c| c.state != State::Out && c.state != State::Leaving && letters(mask).any(|l| l == c.drive.letter)) {
            self.usb = None;
        }
    }

    pub fn usb_news(&mut self) {
        let all = std::mem::take(&mut *NEWS.lock().unwrap());
        for n in all {
            self.usb_tells(n);
        }
    }

    fn usb_tells(&mut self, n: News) {
        match n {
            News::Here(d, new) if self.cfg.usb => {
                self.usbs.retain(|o| o.letter != d.letter);
                self.usbs.push(d.clone());
                // Con varias particiones, la tarjeta es de la más grande.
                let bigger = self.usb.as_ref().is_none_or(|c| c.state != State::Here || c.until < Instant::now() + Duration::from_secs(7) || d.total > c.drive.total);
                if new && bigger && !self.fullscreen && self.game.is_none() {
                    self.show_usb(d, State::Here);
                }
            }
            News::Here(..) => {}
            News::Out(letter, ok) => if let Some(c) = self.usb.as_mut().filter(|c| c.drive.letter == letter) {
                (c.state, c.until, c.pane.dirty) = (if ok { State::Out } else { State::Busy }, Instant::now() + Duration::from_secs(if ok { 4 } else { 9 }), true);
            },
        }
    }

    pub fn eject_usb(&mut self, letter: char) {
        let Some(d) = self.usbs.iter().find(|d| d.letter == letter).cloned() else { return };
        match self.usb.as_mut().filter(|c| c.drive.letter == letter) {
            Some(c) => (c.state, c.until, c.pane.dirty) = (State::Leaving, Instant::now() + Duration::from_secs(60), true),
            None => self.show_usb(d.clone(), State::Leaving),
        }
        aside(self.hwnd, move || Some(News::Out(letter, eject(&d))));
    }

    fn show_usb(&mut self, drive: Drive, state: State) {
        self.usb = None;
        let (scr, d) = (Self::screen(), self.dpi);
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
        // En el mismo lugar que la de los audífonos.
        let below = if self.cfg.edge == Edge::Bottom { self.thick() + self.margin() } else { 0.0 };
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: scr.bottom - (below + (88.0 - AIR) * d) as i32 - size.cy };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoMemoria"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.alpha) = (true, 0.0);
        self.usb = Some(Card { pane, liquid, texts: Texts::new(), at, drive, state, until: Instant::now() + Duration::from_secs(if state == State::Here { 9 } else { 60 }), shown: 0.0 });
    }

    pub fn step_usb(&mut self, dt: f32) -> bool {
        let Some(c) = &mut self.usb else { return false };
        // Con el mouse encima espera.
        if Instant::now() < c.until && c.pane.hit().is_some() {
            c.until = c.until.max(Instant::now() + Duration::from_secs(3));
        }
        let go = Instant::now() >= c.until;
        let was = c.shown;
        c.shown = (was + if go { -dt / 0.25 } else { dt / 0.4 }).clamp(0.0, 1.0);
        if go && c.shown == 0.0 {
            self.usb = None;
            return false;
        }
        if was != c.shown {
            c.pane.alpha = c.shown;
            if !c.pane.dirty {
                c.pane.show(c.place(self.dpi), c.pane.size.cy);
            }
        }
        go || c.shown < 1.0
    }

    pub fn draw_usb(&mut self) {
        let Some(mut c) = self.usb.take_if(|c| c.pane.dirty) else { return };
        let d = self.dpi;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let lens = Lens { radius: 30.0 * d, ..self.crystal() };
        let (blur, at, place, drive, state, liquid) = (self.cfg.glass[0] * d, c.at, c.place(d), &c.drive, c.state, &mut c.liquid);
        c.pane.paint(&self.cfg, d, &mut c.texts, ink(self.background()), place, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            ui.usb(drive, state);
        });
        self.usb = Some(c);
    }

    pub fn usb_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(c) = &mut self.usb else { return };
        c.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        c.pane.dirty = true;
        if msg != WM_LBUTTONUP {
            return;
        }
        let letter = c.drive.letter;
        match c.pane.hit().map(|h| h.1) {
            Some(Do::Hit(0)) => {
                c.until = Instant::now();
                shell::open(&format!("{letter}:\\"), "");
            }
            Some(Do::Hit(_)) => self.eject_usb(letter),
            // Un toque en lo demás la recoge.
            Some(_) if c.state != State::Leaving => c.until = Instant::now(),
            _ => {}
        }
    }
}

impl Card {
    /// Entra subiendo desde el dock.
    fn place(&self, d: f32) -> POINT {
        let left = (1.0 - self.shown).powi(3);
        POINT { x: self.at.x, y: self.at.y + (left * 48.0 * d) as i32 }
    }
}

impl Ui<'_> {
    fn usb(&mut self, d: &Drive, state: State) {
        self.zone(AIR, AIR, W, H, Do::Close);
        self.text("\u{e88e}", AIR + 42.0, AIR + 46.0, 0.5, 34.0, 400, self.fg);
        let x = AIR + 78.0;
        self.fit(&format!("{} ({}:)", d.name, d.letter), x, AIR + 32.0, 0.0, 16.0, 600, self.fg, W - 100.0);
        let (free, all) = (query::bytes(d.free), query::bytes(d.total));
        let line = match state {
            State::Here if d.total == 0 => tr("Cifrada o sin formato", "Encrypted or unformatted").to_string(),
            State::Here => say!("{free} libres de {all}", "{free} free of {all}"),
            State::Leaving => tr("Terminando de escribir…", "Finishing writing…").into(),
            State::Out => tr("Ya puedes sacarla.", "You can take it out now.").into(),
            State::Busy => tr("Algo la está usando. Cierra sus archivos y prueba otra vez.", "Something is using it. Close its files and try again.").into(),
        };
        self.fit(&line, x, AIR + 53.0, 0.0, 12.5, 400, if state == State::Busy { self.fg } else { self.dim() }, W - 100.0);
        if d.total > 0 && state == State::Here {
            let used = 1.0 - d.free as f32 / d.total as f32;
            self.fill(x, AIR + 70.0, W - 102.0, 5.0, 2.5, self.fg, 0.2);
            self.fill(x, AIR + 70.0, ((W - 102.0) * used).max(5.0), 5.0, 2.5, if used > 0.92 { 0xff453a } else { accent() }, 1.0);
        }
        if state == State::Here || state == State::Busy {
            let w = (W - 54.0) / 2.0;
            self.button(tr("Abrir", "Open"), AIR + 22.0, AIR + H - 32.0, w, self.fg, Do::Hit(0));
            self.button(tr("Expulsar", "Eject"), AIR + 32.0 + w, AIR + H - 32.0, w, self.fg, Do::Hit(1));
        }
    }
}
