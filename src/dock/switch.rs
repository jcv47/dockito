//! Cambio de app con Alt + Tab, como el de macOS: una fila con un icono por
//! app, y al soltar Alt se pasa a la elegida.

use super::{settings::*, top::Pane, *};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

const PAD: f32 = 18.0;
/// Aire entre un icono y el borde de su celda.
const EDGE: f32 = 12.0;
const NAME: f32 = 26.0;
/// Alrededor, para la sombra.
const AIR: f32 = 26.0;

// Números de atajo; el 1 es el de la búsqueda.
const NEXT: usize = 2;
const PREV: usize = 3;
const SAME: usize = 4;
const CANCEL: usize = 5;
pub const START: usize = 6;
pub const LOOK: usize = 7;
const CONTROL: usize = 8;
/// Silenciar, bajar y subir el volumen, en el orden de sus teclas.
const MUTE: usize = 9;
const NOTICES: usize = 12;
pub const SNAP: usize = 13;
pub const FILES: usize = 14;
const CAPS: usize = 15;
// Del 16 al 26 son de `deskmenu` y `mission`.
/// Windows + P: qué pantalla usar.
const SCREENS: usize = 30;
/// Windows + Z: dónde poner la ventana de delante.
const PLACES: usize = 31;
/// Windows + V: lo copiado.
const CLIPS: usize = 32;
/// Windows + punto: los emojis.
const EMOJIS: usize = 33;
/// Control + Mayús + Escape: el Administrador de tareas.
pub const TASKS: usize = 34;

/// Windows no cede Alt + Tab como atajo normal: hay que tomar la tecla antes de
/// que le llegue. Va en su propio hilo, que duerme: así escribir nunca espera
/// por el dock. Solo mira combinaciones con Alt y la tecla Windows sola; el
/// resto pasa de largo.
#[derive(Default)]
pub struct Keys(Option<u32>);

static DOCK: AtomicIsize = AtomicIsize::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
/// Qué teclas se atienden: Alt + Tab, la tecla Windows y Espacio sobre un archivo.
static TABS: AtomicBool = AtomicBool::new(false);
static WIN: AtomicBool = AtomicBool::new(false);
static LOOKS: AtomicBool = AtomicBool::new(false);
static VOLUME: AtomicBool = AtomicBool::new(false);
static HINTS: AtomicBool = AtomicBool::new(false);
static WIN_I: AtomicBool = AtomicBool::new(false);
/// Windows + N y Windows + A: los dos paneles que reemplaza el de Dockito.
static WIN_N: AtomicBool = AtomicBool::new(false);
/// Windows + Mayús + S: la captura.
static WIN_S: AtomicBool = AtomicBool::new(false);
/// Windows + E: el Finder, sin que el Explorador llegue a abrirse.
static WIN_E: AtomicBool = AtomicBool::new(false);
/// Windows + Tab: todas las ventanas a la vez.
static WIN_TAB: AtomicBool = AtomicBool::new(false);
static WIN_P: AtomicBool = AtomicBool::new(false);
static WIN_Z: AtomicBool = AtomicBool::new(false);
static WIN_V: AtomicBool = AtomicBool::new(false);
static WIN_DOT: AtomicBool = AtomicBool::new(false);
static TASK_KEY: AtomicBool = AtomicBool::new(false);
/// Cuándo se escribió la última letra.
static WROTE: AtomicU32 = AtomicU32::new(0);
/// Espacio sigue pulsado: repetirse no cuenta.
static SPACE: AtomicBool = AtomicBool::new(false);
/// La tecla Windows está pulsada, y ninguna otra desde entonces.
static ALONE: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);

/// Control + Escape sigue pulsado.
static CTRL_ESC: AtomicBool = AtomicBool::new(false);

/// Milisegundos.
const RENEW: u32 = 3000;

impl Keys {
    fn set(&mut self, dock: HWND, on: bool) {
        if on == self.0.is_some() {
            return;
        }
        if let Some(id) = self.0.take() {
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            return;
        }
        DOCK.store(dock.0 as isize, Relaxed);
        self.0 = listen(WH_KEYBOARD_LL, pressed, || {
            // Lo que se soltó mientras no había nadie.
            let up = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) >= 0 };
            if up(VK_LWIN) && up(VK_RWIN) {
                HELD.store(false, Relaxed);
            }
            if up(VK_SPACE) {
                SPACE.store(false, Relaxed);
            }
        });
    }
}

type Heard = unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT;

/// Un gancho en su propio hilo, que termina al mandarle `WM_QUIT`.
pub fn listen(what: WINDOWS_HOOK_ID, heard: Heard, again: fn()) -> Option<u32> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        // Con el PC ocupado, Windows quita sin avisar a quien tarda en contestar.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let hook = SetWindowsHookExW(what, Some(heard), None, 0);
        let _ = tx.send(hook.is_ok().then(|| GetCurrentThreadId()));
        let Ok(mut hook) = hook else { return };
        // No hay forma de saber si ya lo quitó: se pone otro cada tanto.
        SetTimer(None, 0, RENEW, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && let Ok(new) = SetWindowsHookExW(what, Some(heard), None, 0) {
                let _ = UnhookWindowsHookEx(std::mem::replace(&mut hook, new));
                again();
            }
        }
        let _ = UnhookWindowsHookEx(hook);
    });
    rx.recv().ok().flatten()
}

unsafe extern "system" fn pressed(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // Con el mouse en el otro PC, las teclas también son para él.
        if super::hands::AWAY.load(Relaxed) {
            return CallNextHookEx(None, code, wp, lp);
        }
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        let down = [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(wp.0 as u32));
        if code >= 0 && WIN.load(Relaxed) && k.dwExtraInfo != shell::OURS {
            let win = VIRTUAL_KEY(k.vkCode as u16);
            if win != VK_LWIN && win != VK_RWIN {
                if down {
                    ALONE.store(false, Relaxed);
                }
            } else if down {
                if !HELD.swap(true, Relaxed) {
                    ALONE.store(true, Relaxed);
                }
            } else {
                HELD.store(false, Relaxed);
                if ALONE.swap(false, Relaxed) {
                    let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(START), LPARAM(0));
                    // Con otra tecla de por medio, al soltarla no se abre el menú de Windows.
                    let key = |vk, flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, dwExtraInfo: shell::OURS, ..Default::default() } } };
                    let none = VIRTUAL_KEY(0xe8);
                    SendInput(&[key(none, KEYBD_EVENT_FLAGS(0)), key(none, KEYEVENTF_KEYUP), key(win, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)], size_of::<INPUT>() as i32);
                    return LRESULT(1);
                }
            }
        }
        // Lo mismo que la tecla Windows, para los teclados que no la tienen.
        if code >= 0 && WIN.load(Relaxed) && k.dwExtraInfo != shell::OURS && k.vkCode == VK_ESCAPE.0 as u32 {
            let held = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            if !down {
                CTRL_ESC.store(false, Relaxed);
            } else if held(VK_CONTROL) && ![VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(held) {
                if !CTRL_ESC.swap(true, Relaxed) {
                    let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(START), LPARAM(0));
                }
                return LRESULT(1);
            }
        }
        if code >= 0 && down && TASK_KEY.load(Relaxed) && k.vkCode == VK_ESCAPE.0 as u32 && k.dwExtraInfo != shell::OURS {
            let held = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            if held(VK_CONTROL) && held(VK_SHIFT) && !held(VK_MENU) {
                let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(TASKS), LPARAM(0));
                return LRESULT(1);
            }
        }
        if code >= 0 && VOLUME.load(Relaxed) && k.dwExtraInfo != shell::OURS && (VK_VOLUME_MUTE.0..=VK_VOLUME_UP.0).contains(&(k.vkCode as u16)) {
            if down {
                let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(MUTE + (k.vkCode as u16 - VK_VOLUME_MUTE.0) as usize), LPARAM(0));
            }
            return LRESULT(1);
        }
        // Se cuenta al soltarla: entonces Windows ya la cambió.
        if code >= 0 && !down && k.vkCode == VK_CAPITAL.0 as u32 && HINTS.load(Relaxed) {
            let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(CAPS), LPARAM(0));
        }
        // Con todas las ventanas a la vista, estas teclas son para elegir.
        if code >= 0 && mission::OPEN.load(Relaxed) && k.dwExtraInfo != shell::OURS && let Some(i) = mission::KEYS.iter().position(|v| v.0 as u32 == k.vkCode) {
            if down {
                let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(mission::MISSION + 1 + i), LPARAM(0));
            }
            return LRESULT(1);
        }
        let own = match VIRTUAL_KEY(k.vkCode as u16) {
            VK_I if WIN_I.load(Relaxed) => CONTROL,
            VK_N | VK_A if WIN_N.load(Relaxed) => NOTICES,
            VK_S if WIN_S.load(Relaxed) => SNAP,
            VK_E if WIN_E.load(Relaxed) => FILES,
            VK_TAB if WIN_TAB.load(Relaxed) => mission::MISSION,
            VK_P if WIN_P.load(Relaxed) => SCREENS,
            VK_Z if WIN_Z.load(Relaxed) => PLACES,
            VK_V if WIN_V.load(Relaxed) => CLIPS,
            VK_OEM_PERIOD if WIN_DOT.load(Relaxed) => EMOJIS,
            _ => 0,
        };
        if code >= 0 && down && own != 0 && k.dwExtraInfo != shell::OURS {
            let held = |keys: &[VIRTUAL_KEY]| keys.iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
            if held(&[VK_LWIN, VK_RWIN]) && !held(&[VK_CONTROL, VK_MENU]) && held(&[VK_SHIFT]) == (own == SNAP) {
                let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(own), LPARAM(0));
                return LRESULT(1);
            }
        }
        let held = code >= 0 && k.vkCode == VK_SPACE.0 as u32 && SPACE.swap(down, Relaxed);
        if code >= 0 && down && !held && LOOKS.load(Relaxed) {
            if (VK_0.0 as u32..=VK_Z.0 as u32).contains(&k.vkCode) {
                WROTE.store(k.time, Relaxed);
            } else if k.vkCode == VK_SPACE.0 as u32 && k.time.wrapping_sub(WROTE.load(Relaxed)) > 900 && on_files() {
                // La tecla sigue su camino: ahí no hace nada más.
                let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(LOOK), LPARAM(0));
            }
        }
        if code >= 0 && TABS.load(Relaxed) && k.flags.contains(LLKHF_ALTDOWN) {
            let held = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
            let id = match VIRTUAL_KEY(k.vkCode as u16) {
                VK_TAB if held(VK_SHIFT) => PREV,
                VK_TAB => NEXT,
                VK_ESCAPE if OPEN.load(Relaxed) => CANCEL,
                VK_LEFT if OPEN.load(Relaxed) => PREV,
                VK_RIGHT if OPEN.load(Relaxed) => NEXT,
                // La tecla que está encima de Tab, sea cual sea el idioma del teclado.
                _ if k.scanCode == 0x29 => SAME,
                _ => 0,
            };
            // Con Control es otro atajo de Windows, o AltGr.
            if id != 0 && !held(VK_CONTROL) {
                if down {
                    let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(id), LPARAM(0));
                }
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}

pub struct Switch {
    pub pane: Pane,
    glass: Option<Glass>,
    texts: Texts,
    apps: Vec<(String, Option<Rc<Img>>, HWND)>,
    sel: usize,
    /// Por dónde va el recuadro que marca la elegida.
    at: f32,
    icon: f32,
    /// 0 invisible, 1 del todo a la vista.
    shown: f32,
    born: Instant,
    leaving: bool,
    cursor: POINT,
}

impl Switch {
    /// Si ya se ve en pantalla.
    pub fn seen(&self) -> bool {
        self.shown > 0.0
    }
}

impl App {
    /// En un juego o a pantalla completa Alt + Tab vuelve a ser el de Windows:
    /// el panel no puede dibujarse encima, y ahí no se toca el teclado.
    pub fn hotkeys(&mut self) {
        let free = !self.fullscreen && self.game.is_none();
        let (tabs, win, look) = (free && self.cfg.switch, free && self.cfg.menu_key && (self.cfg.menu || self.cfg.auto_hide && self.cfg.win_key == "dock"), free && self.cfg.look);
        let control = free && self.cfg.control;
        let volume = free && self.cfg.volume;
        let notices = free && self.cfg.panel;
        // Grabando un juego sigue siendo la forma de parar.
        let snap = self.cfg.snap && free || self.tray.rec.is_some();
        WIN_S.store(snap, Relaxed);
        let files = free && self.cfg.finder;
        WIN_E.store(files, Relaxed);
        let mission = free && self.cfg.mission;
        WIN_TAB.store(mission, Relaxed);
        let project = free && self.cfg.project;
        WIN_P.store(project, Relaxed);
        let arrange = free && self.cfg.arrange;
        WIN_Z.store(arrange, Relaxed);
        // Sin notch no hay dónde abrirlo: queda el de Windows.
        let clips = free && self.cfg.clips && self.cfg.clips_key && self.cfg.top != "no";
        WIN_V.store(clips, Relaxed);
        let emojis = free && self.cfg.emojis;
        WIN_DOT.store(emojis, Relaxed);
        // En un juego queda el de Windows, que sabe ponerse encima.
        let tasks = free && self.cfg.tasks;
        TASK_KEY.store(tasks, Relaxed);
        WIN_N.store(notices, Relaxed);
        VOLUME.store(volume, Relaxed);
        let hints = free && self.cfg.hints;
        HINTS.store(hints, Relaxed);
        self.clicks.set(self.hwnd, free && !self.filled && self.cfg.desk_menu);
        WIN_I.store(control, Relaxed);
        LOOKS.store(look, Relaxed);
        TABS.store(tabs, Relaxed);
        WIN.store(win, Relaxed);
        self.keys.set(self.hwnd, tabs || win || look || control || volume || notices || snap || files || hints || mission || project || arrange || clips || emojis || tasks);
    }

    pub fn hotkey(&mut self, id: usize) {
        if (MUTE..MUTE + 3).contains(&id) {
            return self.volume_key([0, -1, 1][id - MUTE]);
        }
        if id == CAPS {
            return self.caps_key();
        }
        // Sin otra tecla de por medio, soltar Alt abriría el menú de la app de delante.
        shell::keys(&[VIRTUAL_KEY(0xe8)]);
        match id {
            NEXT => self.switch_apps(1),
            PREV => self.switch_apps(-1),
            SAME => {
                let fg = unsafe { GetForegroundWindow() };
                if let Some(&[_, .., last]) = self.items.iter().map(|i| i.wins.as_slice()).find(|w| w.contains(&fg)) {
                    self.slide_to(last);
                }
            }
            CONTROL => self.open_control(),
            NOTICES => self.act(Act::Notices),
            SCREENS => self.toggle_pick(true),
            PLACES => self.toggle_pick(false),
            CLIPS => self.toggle_clips(),
            EMOJIS => self.toggle_emojis(),
            _ => self.leave_switch(false),
        }
    }

    fn switch_apps(&mut self, step: isize) {
        if let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) {
            s.sel = (s.sel as isize + step).rem_euclid(s.apps.len() as isize) as usize;
            s.pane.dirty = true;
            return;
        }
        self.refresh();
        // La lista del dock tiene su propio orden; aquí manda la última que se usó.
        let recent = shell::windows();
        let place = |i: &Item| recent.iter().position(|w| i.wins.contains(w)).unwrap_or(usize::MAX);
        let mut order: Vec<usize> = (0..self.items.len()).filter(|&i| !self.items[i].wins.is_empty()).collect();
        order.sort_by_key(|&i| place(&self.items[i]));
        if order.is_empty() {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        let here = self.items[order[0]].wins.contains(&fg);
        let n = order.len();
        // Desde el escritorio, la primera ya es otra app.
        let sel = if here || step < 0 { step.rem_euclid(n as isize) as usize } else { 0 };
        let apps: Vec<_> = order.into_iter().map(|i| (self.name_of(i), self.icon_of(i), self.items[i].wins[0])).collect();
        let (scr, dpi) = (Self::screen(), self.dpi);
        let wide = (scr.right - scr.left) as f32 / dpi * 0.92 - 2.0 * PAD;
        // Los iconos son los del dock, ya cargados: más grandes se verían borrosos.
        let icon = (self.icon_px as f32 / dpi).clamp(56.0, 96.0).min(wide / n as f32 - 2.0 * EDGE).max(16.0);
        let cell = icon + 2.0 * EDGE;
        let size = (n as f32 * cell + 2.0 * (PAD + AIR), cell + NAME + 2.0 * (PAD + AIR));
        let Some(pane) = Pane::new(w!("DockitoCambiar"), size.0 * dpi, size.1 * dpi) else { return };
        let mut cursor = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut cursor);
        }
        let glass = if self.cfg.blur { Glass::new().ok() } else { None };
        OPEN.store(true, Relaxed);
        self.switch = Some(Switch { pane, glass, texts: Texts::new(), apps, sel, at: sel as f32, icon, shown: 0.0, born: Instant::now(), leaving: false, cursor });
    }

    fn leave_switch(&mut self, go: bool) {
        let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) else { return };
        s.leaving = true;
        let h = s.apps[s.sel].2;
        OPEN.store(false, Relaxed);
        if go {
            self.slide_to(h);
        }
    }

    pub fn step_switch(&mut self, dt: f32) -> bool {
        if self.switch.as_ref().is_some_and(|s| !s.leaving) && unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 {
            self.leave_switch(true);
        }
        let Some(s) = &mut self.switch else { return false };
        // Un toque rápido cambia de app sin que el panel llegue a verse.
        if !s.leaving && s.born.elapsed() < Duration::from_millis(110) {
            return true;
        }
        let before = (s.shown, s.at);
        s.shown = (s.shown + if s.leaving { -dt / 0.16 } else { dt / 0.09 }).clamp(0.0, 1.0);
        let far = s.sel as f32 - s.at;
        // Al dar la vuelta de la última a la primera cruzaría todo el panel: ahí salta.
        s.at = if far.abs() < 0.004 || far.abs() > 2.5 { s.sel as f32 } else { s.at + far * (1.0 - (-dt * 26.0).exp()) };
        s.pane.dirty |= before != (s.shown, s.at);
        if s.leaving && s.shown == 0.0 {
            self.switch = None;
        }
        self.switch.is_some()
    }

    pub fn draw_switch(&mut self) {
        let Some(mut s) = self.switch.take_if(|s| s.pane.dirty && s.shown > 0.0) else { return };
        let (scr, dpi, bg) = (Self::screen(), self.dpi, self.background());
        let size = s.pane.size;
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: (scr.top + scr.bottom - size.cy) / 2 };
        let alpha = if s.glass.is_some() { self.cfg.opacity.min(0.75) } else { 0.94 };
        let look = Look { bg, alpha, shown: s.shown, at: s.at, sel: s.sel, icon: s.icon, w: size.cx as f32 / dpi, h: size.cy as f32 / dpi };
        s.pane.paint(&self.cfg, self.dpi, &mut s.texts, ink(bg), at, size.cy, |ui| ui.switcher(&s.apps, &look));
        if s.leaving {
            s.glass = None; // El vidrio no sabe desvanecerse.
        } else if let Some(g) = &s.glass {
            let r = Rect { x: at.x as f32 + AIR * dpi, y: at.y as f32 + AIR * dpi, w: size.cx as f32 - 2.0 * AIR * dpi, h: size.cy as f32 - 2.0 * AIR * dpi };
            g.place(s.pane.hwnd, r, 24.0 * dpi);
        }
        self.switch = Some(s);
    }

    pub fn switch_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(s) = self.switch.as_mut().filter(|s| !s.leaving) else { return };
        s.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        // Que el panel aparezca debajo del mouse no cuenta como moverlo.
        let moved = p != std::mem::replace(&mut s.cursor, p);
        if let Some((_, Do::Hit(i))) = s.pane.hit().filter(|_| moved || msg == WM_LBUTTONUP) {
            s.pane.dirty |= s.sel != i;
            s.sel = i;
            if msg == WM_LBUTTONUP {
                self.leave_switch(true);
            }
        }
    }
}

struct Look {
    bg: u32,
    alpha: f32,
    shown: f32,
    at: f32,
    sel: usize,
    icon: f32,
    w: f32,
    h: f32,
}

impl Ui<'_> {
    fn switcher(&mut self, apps: &[(String, Option<Rc<Img>>, HWND)], l: &Look) {
        let (x, y, w, h) = (AIR, AIR, l.w - 2.0 * AIR, l.h - 2.0 * AIR);
        self.a = l.shown;
        for i in 0..11 {
            let e = 2.0 * i as f32 + 1.0;
            self.fill(x - e, y - e + 5.0, w + 2.0 * e, h + 2.0 * e - 5.0, 24.0 + e, 0x000000, 0.022);
        }
        self.fill(x, y, w, h, 24.0, l.bg, l.alpha);
        self.ring(x, y, w, h, 24.0, self.fg, 0.16, 1.0);
        let cell = l.icon + 2.0 * EDGE;
        let (left, top) = (x + PAD, y + PAD);
        // Sin redondear a píxeles: al deslizarse daría saltos.
        let s = self.s;
        let r = Rect { x: (left + l.at * cell) * s, y: top * s, w: cell * s, h: cell * s };
        self.c.rrect(r, 16.0 * s, self.fg, 0.16 * self.a, 0.0);
        for (i, (name, icon, _)) in apps.iter().enumerate() {
            let cx = left + i as f32 * cell;
            self.zone(cx, top, cell, cell, Do::Hit(i));
            let r = self.px(cx + EDGE, top + EDGE, l.icon, l.icon);
            match icon {
                Some(img) => self.c.image(img, r, self.a),
                None => self.c.rrect(r, l.icon * 0.22 * s, self.fg, 0.3 * self.a, 0.0),
            }
            if i == l.sel {
                // El nombre puede ser más ancho que su celda, pero no salirse del panel.
                let half = (self.mask(name, 14.0, 500).w as f32 / s / 2.0).min(w / 2.0 - 12.0);
                let mid = (cx + cell / 2.0).clamp(x + 12.0 + half, x + w - 12.0 - half);
                self.fit(name, mid, top + cell + NAME / 2.0 + 4.0, 0.5, 14.0, 500, self.fg, w - 24.0);
            }
        }
    }
}

/// Si el teclado está en los iconos del escritorio o en la lista de una
/// ventana del Explorador, y no escribiendo un nombre.
fn on_files() -> bool {
    let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    let top = unsafe { GetForegroundWindow() };
    if held || ![w!("Progman"), w!("WorkerW"), w!("CabinetWClass")].iter().any(|c| shell::class_is(top, *c)) {
        return false;
    }
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let ok = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(top, None), &mut g) }.is_ok();
    ok && (shell::class_is(g.hwndFocus, w!("SysListView32")) || shell::class_is(g.hwndFocus, w!("DirectUIHWND")))
}
