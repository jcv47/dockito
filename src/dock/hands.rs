//! Control universal: el mismo mouse y teclado para dos PC. Al empujar el mouse contra el borde pasa
//! al otro, y con él lo que se escribe y lo que se copia. Un archivo arrastrado hasta ahí también.
//! El enlace entre los dos está en `link`; aquí, lo que se le pide a Windows.
//!
//! El mouse y el teclado se atienden en su propio hilo, que duerme: nunca esperan por el dock.
//! ponytail: un solo PC al lado; para más habría que guardar varias claves y un mapa de dónde está cada uno.

use super::{liquid::{AIR, Liquid}, settings::*, spot::Typed, top::Pane, tray, *};
use crate::{jobs::{Job, Kind}, link::{self, Got, Link, Msg, News, Plan, Push, Screen, Voice}, live};
use std::{net::{IpAddr, Ipv4Addr}, sync::{Mutex, atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}}};
use windows::Win32::{
    Security::Cryptography::*,
    System::{DataExchange::*, Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL}},
    UI::Input::*,
};

/// El mouse y el teclado están en el otro PC: nadie más debe atender las teclas.
pub static AWAY: AtomicBool = AtomicBool::new(false);
/// El otro PC está manejando este.
static GUEST: AtomicBool = AtomicBool::new(false);
/// Con un juego o algo a pantalla completa no se cruza.
static QUIET: AtomicBool = AtomicBool::new(false);
/// El otro PC queda a la derecha.
static RIGHT: AtomicBool = AtomicBool::new(true);
/// La ventana del hilo del mouse, y lo que tiene por atender.
static GRIP: AtomicIsize = AtomicIsize::new(0);
static INBOX: Mutex<Vec<In>> = Mutex::new(vec![]);
/// Lo que es para el dock.
static MAIL: Mutex<Vec<Msg>> = Mutex::new(vec![]);
/// La clave que salió de un código, y de cuál.
static MADE: Mutex<Option<(String, [u8; 32])>> = Mutex::new(None);

/// Lo que llega con `WM_LINK`.
const STATE: usize = 0;
const LETTER: usize = 1;
const GOT: usize = 2;
const GONE: usize = 3;
const HOME: usize = 4;
const HOST: usize = 5;
const FREE: usize = 6;
const DRAG: usize = 7;
const READY: usize = 8;

/// En las esquinas no se cruza: ahí hay otras cosas.
const CORNER: i32 = 40;
/// Lo copiado que viaja sin preguntar.
const LIGHT: u64 = 200 << 20;
/// Lo que vale un código.
const VALID: Duration = Duration::from_secs(600);
const POKE: u32 = WM_APP + 1;

enum In {
    Voice(Option<Voice>),
    Said(Msg),
    /// Algo cambió: la conexión, o si se puede cruzar.
    Look,
    Home,
}

fn post(dock: isize, what: usize, more: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(dock as *mut _)), WM_LINK, WPARAM(what), LPARAM(more)) };
}

fn poke(what: In) {
    INBOX.lock().unwrap().push(what);
    let h = GRIP.load(Relaxed);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), POKE, WPARAM(0), LPARAM(0)) };
    }
}

/// Reparte lo que dice el enlace. Contesta si el otro está manejando este PC.
fn told(dock: isize, n: News) -> bool {
    match n {
        News::Hands(m @ (Msg::Side(_) | Msg::Gift(_) | Msg::Thanks | Msg::Bye)) => {
            MAIL.lock().unwrap().push(m);
            post(dock, LETTER, 0);
        }
        News::Hands(m) => {
            match m {
                Msg::Enter(_) => GUEST.store(true, Relaxed),
                Msg::Leave => GUEST.store(false, Relaxed),
                _ => {}
            }
            poke(In::Said(m));
        }
        News::State => {
            poke(In::Look);
            post(dock, STATE, 0);
        }
        News::Got => post(dock, GOT, 0),
    }
    GUEST.load(Relaxed)
}

// ---------------------------------------------------------------- el hilo del mouse y el teclado

/// Mientras exista, su hilo atiende el borde de la pantalla.
struct Grip;

impl Grip {
    fn new(dock: HWND) -> Self {
        let dock = dock.0 as isize;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            // Como con Alt + Tab: Windows quita a quien tarda en contestar.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) else { return };
            GRIP.store(h.0 as isize, Relaxed);
            HOLD.set(Some(Hold { h, dock, voice: None, push: Push::default(), raw: false, seen: None, away: None, guest: None }));
            let _ = tx.send(());
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                HOLD.with_borrow_mut(|hold| {
                    let Some(hold) = hold else { return };
                    match msg.message {
                        POKE => std::mem::take(&mut *INBOX.lock().unwrap()).into_iter().for_each(|m| hold.take(m)),
                        WM_INPUT => hold.moved(HRAWINPUT(msg.lParam.0 as *mut _)),
                        WM_TIMER => hold.beat(),
                        _ => {}
                    }
                });
                DispatchMessageW(&msg);
            }
        });
        let _ = rx.recv();
        Self
    }
}

impl Drop for Grip {
    fn drop(&mut self) {
        let h = GRIP.swap(0, Relaxed);
        unsafe {
            let id = GetWindowThreadProcessId(HWND(h as *mut _), None);
            // Primero que todo vuelva a su sitio.
            INBOX.lock().unwrap().push(In::Voice(None));
            let _ = PostMessageW(Some(HWND(h as *mut _)), POKE, WPARAM(0), LPARAM(0));
            let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

thread_local! {
    static HOLD: RefCell<Option<Hold>> = const { RefCell::new(None) };
}

struct Hold {
    h: HWND,
    dock: isize,
    voice: Option<Voice>,
    push: Push,
    raw: bool,
    seen: Option<(Instant, Vec<Screen>)>,
    away: Option<Away>,
    guest: Option<Guest>,
}

/// Manejando el otro PC.
struct Away {
    /// Donde espera el mouse de aquí.
    rest: POINT,
    hooks: [HHOOK; 2],
    keys: Vec<(u16, u16, bool)>,
    since: Instant,
    beats: u32,
}

/// Manejado por el otro PC.
struct Guest {
    at: (i32, i32),
    when: Instant,
    keys: Vec<(u16, u16, bool)>,
    buttons: [bool; 5],
}

fn cursor() -> Option<POINT> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.is_ok().then_some(p)
}

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) < 0 }
}

fn hooks() -> Option<[HHOOK; 2]> {
    unsafe {
        let a = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0).ok()?;
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(typed), None, 0) {
            Ok(b) => Some([a, b]),
            Err(_) => {
                let _ = UnhookWindowsHookEx(a);
                None
            }
        }
    }
}

fn unhook(all: [HHOOK; 2]) {
    all.into_iter().for_each(|h| _ = unsafe { UnhookWindowsHookEx(h) });
}

impl Hold {
    fn say(&self, m: Msg) -> bool {
        self.voice.as_ref().is_some_and(|v| v.say(m))
    }

    fn screens(&mut self) -> &[Screen] {
        // Preguntarlo a cada paso del mouse sería mucho.
        if self.seen.as_ref().is_none_or(|s| s.0.elapsed() > Duration::from_secs(2)) {
            self.seen = Some((Instant::now(), live::monitors().iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect()));
        }
        &self.seen.as_ref().unwrap().1
    }

    /// Solo se mira el mouse si hay a dónde ir.
    fn tune(&mut self) {
        let on = self.voice.as_ref().is_some_and(Voice::on);
        if !on {
            self.home(None);
            self.release();
        }
        let want = on && !QUIET.load(Relaxed);
        if want != self.raw {
            let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if want { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if want { self.h } else { HWND::default() } };
            self.raw = unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) }.is_ok() && want;
        }
    }

    fn take(&mut self, m: In) {
        match m {
            In::Voice(v) => {
                self.voice = v;
                self.tune();
            }
            In::Look => self.tune(),
            In::Home => self.home(None),
            In::Said(m) => self.said(m),
        }
    }

    // -------------------------------------------------------- hacia el otro PC

    /// El mouse se movió, o lo intentó: contra el borde Windows ya no lo mueve, pero aquí sí se sabe.
    fn moved(&mut self, input: HRAWINPUT) {
        if self.away.is_some() || self.guest.is_some() {
            return;
        }
        let (mut raw, mut n) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let got = unsafe { GetRawInputData(input, RID_INPUT, Some(&raw mut raw as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
        if got == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE.0 {
            return;
        }
        let m = unsafe { raw.data.mouse };
        // ponytail: una tableta o una máquina virtual dicen dónde está, no cuánto se movió: con ellas no se cruza.
        if m.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 != 0 || m.lLastX == 0 && m.lLastY == 0 {
            return;
        }
        let (right, Some(p)) = (RIGHT.load(Relaxed), cursor()) else { return };
        let at = link::edge(self.screens(), (p.x, p.y), right, CORNER);
        let by = if right { m.lLastX } else { -m.lLastX };
        if !self.push.feel(at.map(|_| by), Instant::now()) || QUIET.load(Relaxed) {
            return;
        }
        let at = at.unwrap_or(0.5);
        if held(VK_LBUTTON) || held(VK_RBUTTON) || held(VK_MBUTTON) {
            // Un archivo que se arrastra sí tiene a dónde ir; una ventana o una selección, no.
            let file = unsafe { FindWindowW(w!("SysDragImage"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) };
            if file && held(VK_LBUTTON) {
                post(self.dock, DRAG, (at * 65535.0) as isize);
            }
            return;
        }
        self.go(at);
    }

    fn go(&mut self, at: f32) {
        let r = App::screen();
        let rest = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        if !self.say(Msg::Enter(at)) {
            return;
        }
        let Some(hooks) = hooks() else {
            self.say(Msg::Leave);
            return;
        };
        AWAY.store(true, Relaxed);
        unsafe {
            let _ = SetCursorPos(rest.x, rest.y);
            SetTimer(Some(self.h), 1, 1000, None);
        }
        self.away = Some(Away { rest, hooks, keys: vec![], since: Instant::now(), beats: 0 });
        post(self.dock, GONE, 0);
    }

    /// El mouse vuelve a este PC, por donde se fue o a esa altura.
    fn home(&mut self, at: Option<f32>) {
        let Some(a) = self.away.take() else { return };
        unhook(a.hooks);
        AWAY.store(false, Relaxed);
        self.say(Msg::Leave);
        self.push = Push::default();
        let _ = unsafe { KillTimer(Some(self.h), 1) };
        if let Some(at) = at {
            let right = RIGHT.load(Relaxed);
            let (x, y) = link::gate(self.screens(), at, right);
            let _ = unsafe { SetCursorPos(if right { x - 3 } else { x + 3 }, y) };
        }
        post(self.dock, HOME, 0);
    }

    /// Cada segundo, mientras se maneja el otro.
    fn beat(&mut self) {
        let on = self.say(Msg::Ping);
        let quiet = self.voice.as_ref().is_none_or(|v| v.silent() > Duration::from_secs(3));
        let Some(a) = &mut self.away else { return };
        // Con la pantalla bloqueada Windows ya no deja mover el mouse: tampoco se debe quedar allá.
        let here = unsafe { SetCursorPos(a.rest.x, a.rest.y) }.is_ok();
        if !on || !here || quiet && a.since.elapsed() > Duration::from_secs(4) {
            return self.home(None);
        }
        a.beats += 1;
        // Windows los quita sin avisar a quien tarda: se ponen otros cada tanto.
        if a.beats.is_multiple_of(3) && let Some(new) = hooks() {
            unhook(std::mem::replace(&mut a.hooks, new));
        }
    }

    /// Una tecla con el mouse allá. Devuelve si se queda ahí.
    fn key(&mut self, k: &KBDLLHOOKSTRUCT) -> bool {
        let Some(a) = &mut self.away else { return false };
        let id = (k.vkCode as u16, k.scanCode as u16, k.flags.contains(LLKHF_EXTENDED));
        let down = !k.flags.contains(LLKHF_UP);
        if down {
            let on = |keys: [VIRTUAL_KEY; 2]| a.keys.iter().any(|k| keys.contains(&VIRTUAL_KEY(k.0))) || keys.into_iter().any(held);
            if id.0 == VK_ESCAPE.0 && on([VK_LCONTROL, VK_RCONTROL]) && on([VK_LMENU, VK_RMENU]) {
                self.home(None);
                return true;
            }
            if !a.keys.contains(&id) {
                a.keys.push(id);
            }
        } else if let Some(i) = a.keys.iter().position(|k| k.0 == id.0) {
            a.keys.remove(i);
        } else {
            // Se pulsó antes de cruzar: aquí la siguen esperando.
            return false;
        }
        // El Ctrl que Windows inventa para Alt Gr lo inventa también el otro.
        if k.scanCode != 0x21d && !self.say(Msg::Key { vk: id.0, scan: id.1, more: id.2, down }) {
            poke(In::Home);
        }
        true
    }

    /// Lo que hizo el mouse, estando allá.
    fn wheel_or_click(&mut self, what: u32, m: &MSLLHOOKSTRUCT) {
        let more = (m.mouseData >> 16) as i16;
        let msg = match what {
            WM_MOUSEMOVE => {
                let Some(p) = cursor() else { return };
                let by = (m.pt.x - p.x, m.pt.y - p.y);
                if by == (0, 0) {
                    return;
                }
                Msg::Move(by.0, by.1)
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => Msg::Button(0, what == WM_LBUTTONDOWN),
            WM_RBUTTONDOWN | WM_RBUTTONUP => Msg::Button(1, what == WM_RBUTTONDOWN),
            WM_MBUTTONDOWN | WM_MBUTTONUP => Msg::Button(2, what == WM_MBUTTONDOWN),
            WM_XBUTTONDOWN | WM_XBUTTONUP => Msg::Button(if more == 1 { 3 } else { 4 }, what == WM_XBUTTONDOWN),
            WM_MOUSEWHEEL => Msg::Wheel(false, more as i32),
            WM_MOUSEHWHEEL => Msg::Wheel(true, more as i32),
            _ => return,
        };
        if !self.say(msg) {
            poke(In::Home);
        }
    }

    // -------------------------------------------------------- desde el otro PC

    fn said(&mut self, m: Msg) {
        let right = RIGHT.load(Relaxed);
        match m {
            Msg::Back(at) => return self.home(Some(at)),
            Msg::Leave => return self.release(),
            Msg::Enter(at) => {
                let p = link::gate(self.screens(), at, right);
                // Cada uno queriendo manejar al otro, o la pantalla bloqueada: no se puede.
                if self.away.is_some() || unsafe { SetCursorPos(p.0, p.1) }.is_err() {
                    GUEST.store(false, Relaxed);
                    self.say(Msg::Back(at));
                    return;
                }
                self.release();
                GUEST.store(true, Relaxed);
                self.guest = Some(Guest { at: p, when: Instant::now(), keys: vec![], buttons: [false; 5] });
                post(self.dock, HOST, 0);
                return;
            }
            _ => {}
        }
        let screens = self.screens().to_vec();
        let Some(g) = &mut self.guest else { return };
        let mut back = None;
        let done = match m {
            Msg::Move(dx, dy) => {
                // Si alguien movió el de aquí, se sigue desde donde quedó.
                if g.when.elapsed() > Duration::from_millis(200) && let Some(p) = cursor() {
                    g.at = (p.x, p.y);
                }
                let at = link::edge(&screens, g.at, right, CORNER).filter(|_| !g.buttons.contains(&true));
                if self.push.feel(at.map(|_| if right { dx } else { -dx }), Instant::now()) {
                    back = at;
                }
                g.when = Instant::now();
                g.at = link::step(&screens, g.at, (dx, dy));
                put(g.at)
            }
            Msg::Button(n, down) => {
                g.buttons[n as usize] = down;
                click(n, down)
            }
            Msg::Wheel(side, by) => send(MOUSEINPUT { dwFlags: if side { MOUSEEVENTF_HWHEEL } else { MOUSEEVENTF_WHEEL }, mouseData: by as u32, ..Default::default() }),
            Msg::Key { vk, scan, more, down } => {
                let id = (vk, scan, more);
                g.keys.retain(|k| *k != id);
                if down {
                    g.keys.push(id);
                }
                strike(id, down)
            }
            _ => true,
        };
        // Windows ya no deja: se bloqueó, o pide permiso de administrador.
        if !done || back.is_some() {
            self.say(Msg::Back(back.unwrap_or(0.5)));
            self.release();
        }
    }

    /// El otro soltó este PC: nada puede quedar pulsado.
    fn release(&mut self) {
        GUEST.store(false, Relaxed);
        self.push = Push::default();
        let Some(g) = self.guest.take() else { return };
        g.keys.into_iter().for_each(|k| _ = strike(k, false));
        (0..5).filter(|i| g.buttons[*i as usize]).for_each(|i| _ = click(i, false));
        post(self.dock, FREE, 0);
    }
}

fn send(m: MOUSEINPUT) -> bool {
    unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: m } }], size_of::<INPUT>() as i32) == 1 }
}

/// Lleva el mouse a un punto exacto, como si se hubiera movido: así despierta la pantalla y lo ven los programas.
fn put((x, y): (i32, i32)) -> bool {
    let [left, top, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| unsafe { GetSystemMetrics(m) });
    send(MOUSEINPUT { dx: spot(x - left, w), dy: spot(y - top, h), dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, ..Default::default() })
}

/// Windows parte la pantalla en 65536 y luego redondea hacia abajo.
fn spot(v: i32, size: i32) -> i32 {
    let size = size.max(1) as i64;
    ((v as i64 * 65536 + size - 1) / size) as i32
}

fn click(n: u8, down: bool) -> bool {
    let (on, off, data) = match n {
        0 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        n => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, n as u32 - 2),
    };
    send(MOUSEINPUT { dwFlags: if down { on } else { off }, mouseData: data, ..Default::default() })
}

fn strike((vk, scan, more): (u16, u16, bool), down: bool) -> bool {
    let vk = VIRTUAL_KEY(vk);
    let up = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
    // Por su lugar en el teclado: así cada PC usa su propio idioma, y los programas la entienden igual.
    let k = if vk == VK_PACKET {
        KEYBDINPUT { wScan: scan, dwFlags: KEYEVENTF_UNICODE | up, ..Default::default() }
    } else if scan == 0 || [VK_PAUSE, VK_NUMLOCK, VK_CANCEL, VK_SNAPSHOT].contains(&vk) {
        KEYBDINPUT { wVk: vk, dwFlags: up | if more { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() }
    } else {
        // Windows marca el Mayús derecho como si fuera de los extendidos, y no lo es.
        let more = more && vk != VK_RSHIFT;
        KEYBDINPUT { wScan: scan, dwFlags: KEYEVENTF_SCANCODE | up | if more { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() }
    };
    unsafe { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: k } }], size_of::<INPUT>() as i32) == 1 }
}

unsafe extern "system" fn mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let m = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
    // Dockito pide el frente con un movimiento de cero: ese sí pasa.
    let still = wp.0 as u32 == WM_MOUSEMOVE && cursor() == Some(m.pt);
    if code >= 0 && AWAY.load(Relaxed) && !still {
        HOLD.with(|h| h.try_borrow_mut().iter_mut().filter_map(|h| h.as_mut()).for_each(|h| h.wheel_or_click(wp.0 as u32, m)));
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

unsafe extern "system" fn typed(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
    if code >= 0 && AWAY.load(Relaxed) && k.dwExtraInfo != shell::OURS && HOLD.with(|h| h.try_borrow_mut().ok().and_then(|mut h| Some(h.as_mut()?.key(k)))).unwrap_or(false) {
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

// ---------------------------------------------------------------- la clave de los dos

/// El PC al que se está unido.
#[derive(Clone, PartialEq, Debug)]
struct Bond {
    key: [u8; 32],
    host: bool,
    ip: Option<Ipv4Addr>,
    name: String,
}

impl Bond {
    fn pack(&self) -> Vec<u8> {
        [&[self.host as u8][..], &self.ip.unwrap_or(Ipv4Addr::UNSPECIFIED).octets(), &self.key, self.name.as_bytes()].concat()
    }

    fn unpack(b: &[u8]) -> Option<Self> {
        let (host, b) = b.split_first()?;
        let (ip, b) = b.split_first_chunk::<4>()?;
        let (key, name) = b.split_first_chunk::<32>()?;
        Some(Self { key: *key, host: *host == 1, ip: Some(Ipv4Addr::from(*ip)).filter(|ip| !ip.is_unspecified()), name: String::from_utf8_lossy(name).into_owned() })
    }

    fn file() -> PathBuf {
        shell::dir().join("otro-pc.bin")
    }

    fn load() -> Option<Self> {
        Self::unpack(&vault(&fs::read(Self::file()).ok()?, false)?)
    }

    fn save(&self) {
        // Solo este usuario, en este PC, puede leerla.
        if let Some(b) = vault(&self.pack(), true) {
            let _ = fs::write(Self::file(), b);
        }
    }
}

/// La caja fuerte de Windows para este usuario.
fn vault(b: &[u8], close: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if close {
            CryptProtectData(&from, w!("Dockito"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

/// La clave que sale de un código. A propósito cuesta: probar códigos no sale a cuenta.
fn stretch(code: &str) -> Option<[u8; 32]> {
    let mut key = [0; 32];
    unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(code.as_bytes()), Some(b"Dockito control universal"), 600_000, &mut key, 0) }.is_ok().then_some(key)
}

/// Conociéndose con un código.
struct Pair {
    host: bool,
    code: String,
    since: Instant,
    link: Option<Link>,
    /// Lo que se le mandó al otro, a la espera de su acuse.
    gift: Option<[u8; 32]>,
    /// Ya está: solo falta que el otro se entere.
    done: Option<Instant>,
}

#[derive(Default)]
pub struct Hands {
    // En este orden se sueltan.
    link: Option<Link>,
    grip: Option<Grip>,
    pair: Option<Pair>,
    bond: Option<Bond>,
    read: bool,
    card: Option<Card>,
    /// Lo último copiado que ya tienen los dos.
    seq: u32,
    /// La ventana que estaba al frente al irse.
    front: Option<isize>,
}

struct Card {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    drop: bool,
    since: Instant,
    going: bool,
}

/// Lo que muestra la página de ajustes.
pub struct View {
    pub name: Option<String>,
    on: bool,
    taken: bool,
    apart: bool,
    code: Option<String>,
    joining: bool,
    late: bool,
}

impl Hands {
    pub fn view(&self) -> View {
        let (on, taken, apart) = self.link.as_ref().or(self.pair.as_ref().and_then(|p| p.link.as_ref())).map_or((false, false, false), |l| l.state(|s| (s.peer.is_some(), s.taken, s.apart)));
        let p = self.pair.as_ref().filter(|p| p.done.is_none());
        View {
            name: self.bond.as_ref().map(|b| b.name.clone()), on, taken, apart,
            code: p.filter(|p| p.host).map(|p| p.code.clone()), joining: p.is_some_and(|p| !p.host), late: p.is_some_and(|p| p.since.elapsed() > Duration::from_secs(12)),
        }
    }

    /// Nadie está usando el otro PC ni pasando nada: Dockito se puede reiniciar.
    pub fn idle(&self) -> bool {
        !AWAY.load(Relaxed) && !GUEST.load(Relaxed) && self.pair.is_none() && self.link.as_ref().is_none_or(|l| l.state(|s| s.now.is_none()))
    }

    fn peer(&self) -> String {
        self.bond.as_ref().map(|b| b.name.clone()).unwrap_or_default()
    }
}

fn plan(key: [u8; 32], host: bool, ip: Option<Ipv4Addr>) -> Plan {
    let to = crate::find::known_folder(&FOLDERID_Downloads).unwrap_or_else(shell::dir);
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into());
    Plan { key, name, host, ip: ip.map(IpAddr::V4), port: link::PORT, to, paste: std::env::temp_dir().join("Dockito pegar"), chance: shell::chance, home: shell::home_address }
}

impl App {
    fn new_link(&self, key: [u8; 32], host: bool, ip: Option<Ipv4Addr>) -> Link {
        let dock = self.hwnd.0 as isize;
        Link::new(plan(key, host, ip), move |n| told(dock, n))
    }

    /// Al día con los ajustes.
    pub fn keep_hands(&mut self) {
        if !std::mem::replace(&mut self.hands.read, true) {
            self.hands.bond = Bond::load();
            self.hands.seq = unsafe { GetClipboardSequenceNumber() };
        }
        let side = self.cfg.hands_side == "derecha";
        if RIGHT.swap(side, Relaxed) != side && let Some(l) = &self.hands.link {
            l.voice().say(Msg::Side(!side));
        }
        // Mientras se conocen, el puerto es de ellos.
        if self.hands.pair.is_some() {
            return;
        }
        let bond = self.hands.bond.clone().filter(|_| self.cfg.hands);
        if bond.is_some() == self.hands.link.is_some() {
            return;
        }
        (self.hands.link, self.hands.grip, self.hands.card) = (None, None, None);
        if let Some(b) = bond {
            self.hands.grip = Some(Grip::new(self.hwnd));
            let l = self.new_link(b.key, b.host, b.ip);
            poke(In::Voice(Some(l.voice())));
            self.hands.link = Some(l);
        }
    }

    /// Algo de la página «Otro PC».
    pub fn run_hands(&mut self, what: u8) {
        match what {
            0 | 1 => {
                let host = what == 0;
                let code = if host { shell::chance().map(|c| link::code(&c)) } else { self.settings.as_ref().and_then(|s| link::typed(&s.text)) };
                // Si lo escrito no es un código, el botón ya se ve apagado.
                let Some(code) = code else { return };
                self.hands.pair = Some(Pair { host, code: code.clone(), since: Instant::now(), link: None, gift: None, done: None });
                let dock = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    let Some(key) = link::typed(&code).and_then(|c| stretch(&c)) else { return };
                    *MADE.lock().unwrap() = Some((code, key));
                    post(dock, READY, 0);
                });
            }
            2 => {
                self.hands.pair = None;
                self.keep_hands();
            }
            _ => {
                if let Some(l) = self.hands.link.take() {
                    l.voice().say(Msg::Bye);
                    // Que alcance a llegar.
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(500));
                        drop(l);
                    });
                }
                self.unbind();
            }
        }
        self.settings.iter_mut().for_each(|s| { s.clear(); s.dirty = true; });
    }

    fn unbind(&mut self) {
        self.hands.bond = None;
        let _ = fs::remove_file(Bond::file());
        self.keep_hands();
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    fn bind(&mut self, key: [u8; 32], host: bool) {
        let Some((name, ip)) = self.hands.pair.as_ref().and_then(|p| p.link.as_ref()).map(|l| l.state(|s| (s.peer.clone().unwrap_or_default(), s.ip))) else { return };
        let ip = match ip { Some(IpAddr::V4(ip)) => Some(ip), _ => None };
        let b = Bond { key, host, ip, name };
        b.save();
        self.hands.bond = Some(b);
        // Quien mostró el código queda a la izquierda; se cambia con un clic.
        (self.cfg.hands, self.cfg.hands_side) = (true, if host { "derecha" } else { "izquierda" }.into());
        self.save_config();
    }

    /// Los dos ya tienen la clave: se suelta el código y se unen con ella.
    fn paired(&mut self) {
        self.hands.pair = None;
        self.hands.link = None;
        self.keep_hands();
        self.tray.news = Some((say!("Unido con {}", "Linked to {}", self.hands.peer()), Instant::now(), true));
        self.touch_top();
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    pub fn hands_news(&mut self, what: usize, more: isize) {
        match what {
            STATE => self.hands_state(),
            LETTER => {
                for m in std::mem::take(&mut *MAIL.lock().unwrap()) {
                    self.hands_letter(m);
                }
            }
            GOT => self.hands_got(),
            GONE => {
                self.hands.front = Some(unsafe { GetForegroundWindow() }.0 as isize);
                self.hands_card(false, 0.5);
                if let Some(c) = &self.hands.card {
                    // Al frente: con una ventana de administrador delante, Windows no dejaría atender el teclado.
                    shell::focus(c.pane.hwnd);
                }
                self.share_copied();
            }
            HOME => {
                self.hands.card.iter_mut().for_each(|c| c.going = true);
                if let Some(h) = self.hands.front.take().map(|h| HWND(h as *mut _)).filter(|h| unsafe { IsWindow(Some(*h)).as_bool() && !IsIconic(*h).as_bool() }) {
                    shell::focus(h);
                }
            }
            FREE => self.share_copied(),
            DRAG if self.hands.card.is_none() => self.hands_card(true, more as f32 / 65535.0),
            READY => {
                let Some((code, key)) = MADE.lock().unwrap().take() else { return };
                let Some(host) = self.hands.pair.as_ref().filter(|p| p.code == code && p.link.is_none()).map(|p| p.host) else { return };
                // Un solo puerto: mientras se conocen, el enlace de antes espera.
                self.hands.link = None;
                let l = self.new_link(key, host, None);
                if let Some(p) = &mut self.hands.pair {
                    p.link = Some(l);
                }
            }
            _ => {}
        }
    }

    /// Se unieron o se soltaron.
    fn hands_state(&mut self) {
        self.settings.iter_mut().for_each(|s| s.dirty = true);
        if let Some(p) = &mut self.hands.pair {
            let Some(l) = &p.link else { return };
            let on = l.state(|s| s.peer.is_some());
            if on && p.host && p.gift.is_none() && let Some(key) = shell::chance() {
                l.voice().say(Msg::Gift(key.to_vec()));
                p.gift = Some(key);
            }
            if !on && p.done.is_some() {
                self.paired();
            }
            return;
        }
        let Some((on, ip)) = self.hands.link.as_ref().map(|l| l.state(|s| (s.peer.is_some(), s.ip))) else { return };
        let Some(b) = self.hands.bond.as_mut().filter(|_| on) else { return };
        if b.host && let Some(l) = &self.hands.link {
            l.voice().say(Msg::Side(!RIGHT.load(Relaxed)));
        }
        if let Some(IpAddr::V4(ip)) = ip && b.ip != Some(ip) {
            b.ip = Some(ip);
            b.save();
        }
    }

    fn hands_letter(&mut self, m: Msg) {
        let joining = self.hands.pair.as_ref().is_some_and(|p| !p.host && p.done.is_none());
        let gift = self.hands.pair.as_ref().and_then(|p| p.gift);
        match m {
            Msg::Gift(key) if joining => {
                let Ok(key) = key.try_into() else { return };
                self.bind(key, false);
                if let Some(p) = &mut self.hands.pair {
                    p.link.iter().for_each(|l| _ = l.voice().say(Msg::Thanks));
                    p.done = Some(Instant::now());
                }
            }
            Msg::Thanks if let Some(key) = gift => {
                self.bind(key, true);
                self.paired();
            }
            Msg::Side(right) if self.hands.link.is_some() => {
                RIGHT.store(right, Relaxed);
                self.cfg.hands_side = if right { "derecha" } else { "izquierda" }.into();
                self.save_config();
            }
            Msg::Bye if self.hands.link.is_some() => {
                self.tray.news = Some((say!("{} se desunió", "{} unlinked", self.hands.peer()), Instant::now(), false));
                self.touch_top();
                self.unbind();
            }
            _ => {}
        }
    }

    /// Llegó algo copiado allá, o archivos.
    fn hands_got(&mut self) {
        let Some(got) = self.hands.link.as_ref().map(|l| l.state(|s| std::mem::take(&mut s.got))) else { return };
        let peer = self.hands.peer();
        for g in got {
            match g {
                // Solo texto e imágenes: otro formato podría no ser lo que dice.
                Got::Clip(kind @ (tray::TEXT | tray::IMAGE), b) if self.cfg.hands_copy => {
                    tray::put(self.hwnd, kind, &b);
                    self.hands.seq = unsafe { GetClipboardSequenceNumber() };
                }
                Got::Files(files, true) if self.cfg.hands_copy => {
                    tray::put(self.hwnd, tray::FILES, &pile(&files));
                    self.hands.seq = unsafe { GetClipboardSequenceNumber() };
                }
                Got::Files(files, false) => {
                    let what = if files.len() == 1 { files[0].file_name().unwrap_or_default().to_string_lossy().into_owned() } else { say!("{} archivos de {peer}", "{} files from {peer}", files.len()) };
                    self.tray.news = Some((what, Instant::now(), true));
                    self.shelve(files);
                }
                Got::Heavy => self.tray.news = Some((tr("Lo copiado pesa mucho: arrástralo al borde", "Too big to copy: drag it to the edge").into(), Instant::now(), false)),
                _ => {}
            }
        }
        self.touch_top();
    }

    /// Lo copiado viaja con el mouse, si es nuevo.
    fn share_copied(&mut self) {
        let seq = unsafe { GetClipboardSequenceNumber() };
        let Some(voice) = self.hands.link.as_ref().map(Link::voice).filter(|_| self.cfg.hands_copy && seq != self.hands.seq) else { return };
        self.hands.seq = seq;
        match tray::clip(self.hwnd, &[tray::FILES, tray::TEXT, tray::IMAGE], 64 << 20) {
            Some((tray::FILES, b)) => _ = voice.files(unpile(&b), true, LIGHT),
            Some((kind, b)) => voice.clip(kind, b),
            None => {}
        }
    }

    /// Se soltaron archivos en el borde.
    pub fn hands_drop(&mut self, files: Vec<String>) {
        self.hands.card.iter_mut().for_each(|c| c.going = true);
        let sent = self.hands.link.as_ref().is_some_and(|l| l.voice().files(files.into_iter().map(PathBuf::from).collect(), false, u64::MAX));
        if !sent {
            self.tray.news = Some((tr("El otro PC no está", "The other PC is not there").into(), Instant::now(), false));
            self.touch_top();
        }
    }

    /// Una vez por segundo.
    pub fn hands_tick(&mut self) {
        let quiet = self.fullscreen || self.game.is_some();
        if QUIET.swap(quiet, Relaxed) != quiet {
            poke(In::Look);
        }
        let Some(p) = &self.hands.pair else { return };
        if p.done.is_some_and(|d| d.elapsed() > Duration::from_secs(3)) {
            self.paired();
        } else if p.since.elapsed() > VALID {
            self.hands.pair = None;
            self.keep_hands();
        }
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    /// Los archivos que van o vienen, para el notch.
    pub fn hands_job(&self) -> Option<Job> {
        let (m, out) = self.hands.link.as_ref()?.state(|s| s.now.clone())?;
        let peer = self.hands.peer();
        let note = if out { say!("Hacia {peer}", "To {peer}") } else { say!("Desde {peer}", "From {peer}") };
        Some(Job { kind: Kind::Copy, name: m.name, note, part: (m.total > 0).then(|| m.done as f32 / m.total as f32), done: false, window: 0, path: String::new() })
    }

    fn hands_card(&mut self, drop: bool, at: f32) {
        let (scr, d) = (Self::screen(), self.dpi);
        let (w, h) = if drop { BOX } else { PILL };
        let size = SIZE { cx: ((w + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        let at = if drop {
            let all: Vec<Screen> = live::monitors().iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect();
            let right = RIGHT.load(Relaxed);
            let (x, y) = link::gate(&all, at, right);
            POINT { x: if right { x - size.cx } else { x }, y: (y - size.cy / 2).clamp(scr.top, (scr.bottom - size.cy).max(scr.top)) }
        } else {
            POINT { x: (scr.left + scr.right - size.cx) / 2, y: (scr.top + scr.bottom - size.cy) / 2 }
        };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoManos"), size.cx as f32, size.cy as f32) else { return };
        pane.alpha = 0.0;
        unsafe { DragAcceptFiles(pane.hwnd, drop) };
        self.hands.card = Some(Card { pane, liquid, texts: Texts::new(), at, drop, since: Instant::now(), going: false });
        self.draw_hands();
    }

    pub fn step_hands(&mut self, dt: f32) -> bool {
        let Some(c) = &mut self.hands.card else { return false };
        // Se soltó en otra parte.
        c.going |= c.drop && !held(VK_LBUTTON) && c.since.elapsed() > Duration::from_millis(700);
        let to = if c.going { 0.0 } else { 1.0 };
        if c.pane.alpha == to {
            if c.going {
                self.hands.card = None;
            }
            return false;
        }
        c.pane.alpha = (c.pane.alpha + if c.going { -dt } else { dt } / 0.15).clamp(0.0, 1.0);
        c.pane.show(c.at, c.pane.size.cy);
        true
    }

    pub fn draw_hands(&mut self) {
        let Some(mut c) = self.hands.card.take_if(|c| c.pane.dirty) else { return };
        let d = self.dpi;
        let (w, h) = if c.drop { BOX } else { PILL };
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (w * d).round(), h: (h * d).round() };
        let lens = Lens { radius: if c.drop { 26.0 } else { h / 2.0 } * d, ..self.crystal() };
        let (peer, drop, blur, at, liquid) = (self.hands.peer(), c.drop, self.cfg.glass[0] * d, c.at, &mut c.liquid);
        c.pane.paint(&self.cfg, d, &mut c.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            let (x, y) = (AIR, AIR);
            if drop {
                ui.ring(x + 12.0, y + 12.0, w - 24.0, h - 24.0, 16.0, ui.fg, 0.35, 1.5);
                ui.text("\u{e7f4}", x + w / 2.0, y + h / 2.0 - 26.0, 0.5, 34.0, 400, ui.fg);
                ui.text(tr("Suelta para enviar a", "Drop to send to"), x + w / 2.0, y + h / 2.0 + 18.0, 0.5, 13.0, 400, ui.fg);
                ui.fit(&peer, x + w / 2.0, y + h / 2.0 + 38.0, 0.5, 14.0, 600, ui.fg, w - 40.0);
            } else {
                ui.text("\u{e7f4}", x + 36.0, y + h / 2.0, 0.5, 22.0, 400, ui.fg);
                ui.fit(&say!("Estás en {peer}", "You are on {peer}"), x + 64.0, y + h / 2.0 - 10.0, 0.0, 15.0, 600, ui.fg, w - 92.0);
                ui.text(tr("Ctrl + Alt + Esc para volver", "Ctrl + Alt + Esc to come back"), x + 64.0, y + h / 2.0 + 11.0, 0.0, 12.5, 400, ui.dim());
            }
        });
        self.hands.card = Some(c);
    }
}

const PILL: (f32, f32) = (300.0, 68.0);
const BOX: (f32, f32) = (190.0, 200.0);

/// Una lista de archivos como la guarda Windows al copiar.
fn pile(files: &[PathBuf]) -> Vec<u8> {
    let head = [20u32, 0, 0, 0, 1].map(u32::to_le_bytes).concat();
    let names: Vec<u8> = files.iter().flat_map(|f| wide(&f.to_string_lossy())).chain([0]).flat_map(u16::to_le_bytes).collect();
    [head, names].concat()
}

fn unpile(b: &[u8]) -> Vec<PathBuf> {
    let word = |at: usize| b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    // Los programas de hoy la guardan siempre en Unicode.
    let Some(names) = b.get(word(0) as usize..).filter(|_| word(16) != 0) else { return vec![] };
    let names: Vec<u16> = names.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    names.split(|c| *c == 0).take_while(|n| !n.is_empty()).map(|n| String::from_utf16_lossy(n).into()).collect()
}

impl Ui<'_> {
    pub fn other_pc(&mut self, v: &View, text: &str) {
        self.title(tr("Comportamiento", "Behavior"));
        self.parts(&behaviors(), 2);
        let (left, right, dim) = (SIDE + 40.0, W - 40.0, self.dim());
        if let Some(name) = &v.name {
            self.card(4);
            let cy = self.y + ROW / 2.0;
            let live = v.on && self.cfg.hands;
            self.fill(left, cy - 4.0, 8.0, 8.0, 4.0, if live { 0x30d158 } else { self.fg }, if live { 1.0 } else { 0.3 });
            self.fit(name, left + 18.0, cy - 8.0, 0.0, 14.0, 600, self.fg, 300.0);
            let how = if !self.cfg.hands { tr("Apagado", "Off") } else if v.on { tr("Unidos", "Linked") } else if v.apart { tr("Tiene otra versión de Dockito: actualiza los dos", "It has another version of Dockito: update both") } else if v.taken { tr("Otro programa usa el puerto 47820", "Another program is using port 47820") } else { tr("Buscándolo… Tiene que estar encendido y en la misma red", "Looking for it… It has to be on and on the same network") };
            self.text(how, left + 18.0, cy + 10.0, 0.0, 11.5, 400, dim);
            self.button(tr("Olvidar", "Forget"), right - 92.0, cy, 92.0, 0xff453a, Do::Pair(3));
            self.y += ROW;
            self.flag(tr("Control universal", "Universal control"), tr("El mouse pasa al otro PC al empujarlo contra el borde.", "Push the mouse against the edge and it moves to the other PC."), "control_universal");
            self.segments(tr("El otro PC está a la", "The other PC is on the"), "otro_lado", &[(tr("Izquierda", "Left"), "izquierda"), (tr("Derecha", "Right"), "derecha")]);
            self.flag(tr("Copiar en uno y pegar en el otro", "Copy on one, paste on the other"), tr("Textos, imágenes y archivos de hasta 200 MB.", "Texts, images and files of up to 200 MB."), "otro_copia");
            self.y += 14.0;
            for t in [
                tr("Arrastra un archivo hasta el borde para enviarlo: cae en Descargas.", "Drag a file to the edge to send it: it lands in Downloads."),
                tr("Ctrl + Alt + Esc te devuelve a este PC en cualquier momento.", "Ctrl + Alt + Esc brings you back to this PC at any time."),
                tr("En la pantalla de bloqueo y en las ventanas de administrador, Windows no lo permite.", "Windows does not allow it on the lock screen or in administrator windows."),
            ] {
                self.text(t, SIDE + 24.0, self.y + 8.0, 0.0, 12.0, 400, dim);
                self.y += 20.0;
            }
            return;
        }
        self.text(tr("Un solo mouse y teclado para dos PC", "One mouse and keyboard for two PCs"), SIDE + 24.0, self.y + 10.0, 0.0, 16.0, 600, self.fg);
        self.text(tr("Lleva el mouse al borde de la pantalla y pasa al otro PC. Copia en uno y pega en el otro.", "Move the mouse to the edge of the screen and it crosses to the other PC. Copy on one, paste on the other."), SIDE + 24.0, self.y + 34.0, 0.0, 12.0, 400, dim);
        self.text(tr("Los dos con Dockito y en la misma red. Lo que pasa entre ellos va cifrado.", "Both with Dockito and on the same network. Everything between them is encrypted."), SIDE + 24.0, self.y + 52.0, 0.0, 12.0, 400, dim);
        self.y += 74.0;
        self.sheet(if v.code.is_some() { 132.0 } else { 64.0 });
        let cy = self.y + 32.0;
        self.text(tr("En el primer PC", "On the first PC"), left, cy - 8.0, 0.0, 14.0, 400, self.fg);
        if let Some(code) = &v.code {
            self.text(tr("Escribe este código en el otro PC, en esta misma página.", "Type this code on the other PC, on this same page."), left, cy + 10.0, 0.0, 11.5, 400, dim);
            self.button(tr("Cancelar", "Cancel"), right - 92.0, cy, 92.0, self.fg, Do::Pair(2));
            self.text(code, (left + right) / 2.0, self.y + 92.0, 0.5, 30.0, 600, self.fg);
            self.y += 146.0;
        } else {
            self.text(tr("Muestra un código que dura diez minutos.", "Shows a code that lasts ten minutes."), left, cy + 10.0, 0.0, 11.5, 400, dim);
            self.button(tr("Mostrar código", "Show code"), right - 124.0, cy, 124.0, self.fg, Do::Pair(0));
            self.y += 78.0;
        }
        if v.code.is_none() {
            self.sheet(64.0);
            let cy = self.y + 32.0;
            self.text(tr("En el segundo PC", "On the second PC"), left, cy - 8.0, 0.0, 14.0, 400, self.fg);
            if v.joining {
                self.text(tr("Buscando el otro PC…", "Looking for the other PC…"), left, cy + 10.0, 0.0, 11.5, 400, dim);
                self.button(tr("Cancelar", "Cancel"), right - 92.0, cy, 92.0, self.fg, Do::Pair(2));
            } else {
                self.text(tr("Escribe el código del primero.", "Type the code of the first one."), left, cy + 10.0, 0.0, 11.5, 400, dim);
                let (x, w) = (right - 92.0 - 190.0, 180.0);
                self.fill(x, cy - 15.0, w, 30.0, 9.0, self.fg, 0.1);
                let caps = text.to_uppercase();
                let t = Typed { text: &caps, from: &caps, to: &caps, caret: true, note: "" };
                self.typed(x + 12.0, cy, w - 24.0, 14.0, &t, "XXXX-XXXX-XXXX");
                self.button(tr("Unir", "Link"), right - 82.0, cy, 82.0, if link::typed(text).is_some() { accent() } else { self.fg }, Do::Pair(1));
            }
            self.y += 78.0;
        }
        if v.late || v.taken || v.apart {
            let why = if v.apart { tr("El otro tiene otra versión de Dockito: actualiza los dos.", "The other one has another version of Dockito: update both.") } else if v.taken { tr("Otro programa usa el puerto 47820 en este PC.", "Another program is using port 47820 on this PC.") } else { tr("Si no se encuentran, permite Dockito en redes privadas en el PC del código.", "If they do not find each other, allow Dockito on private networks on the PC with the code.") };
            self.text(why, SIDE + 24.0, self.y + 10.0, 0.0, 12.0, 400, dim);
            self.button(tr("Firewall", "Firewall"), SIDE + 24.0, self.y + 40.0, 92.0, self.fg, Do::Firewall);
        }
    }
}

/// Las partes de Comportamiento.
pub fn behaviors() -> [&'static str; 3] {
    [tr("General", "General"), tr("Esquinas", "Corners"), tr("Otro PC", "Other PC")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_spots() {
        // Lo que hace Windows con el punto que se le da: tiene que caer en el mismo píxel.
        for size in [1366, 1920, 2560, 3840, 5760] {
            (0..size).for_each(|v| assert_eq!((spot(v, size) as i64 * size as i64) >> 16, v as i64));
        }
    }

    #[test]
    fn keeps_the_key() {
        let b = Bond { key: [7; 32], host: true, ip: Some(Ipv4Addr::new(192, 168, 1, 9)), name: "Estudio".into() };
        let safe = vault(&b.pack(), true).unwrap();
        assert!(!safe.windows(32).any(|w| w == [7; 32]));
        assert_eq!(Bond::unpack(&vault(&safe, false).unwrap()), Some(b));
        assert_ne!(stretch("ABCDEFGHJKLM"), stretch("ABCDEFGHJKLN"));
    }

    #[test]
    fn files_survive() {
        let files = vec![PathBuf::from(r"C:\Uno\dos.txt"), PathBuf::from(r"D:\año.png")];
        assert_eq!((unpile(&pile(&files)), unpile(&[1, 2])), (files, vec![]));
    }
}
