//! La captura (`--captura foto|video|gif`): la pantalla se queda quieta, se elige una zona, y la foto
//! se marca ahí mismo o empieza la grabación. Vive en su propio proceso: el dock no carga con nada,
//! solo recibe el archivo cuando está listo.

use super::{liquid::crystal, settings::*, *};
use crate::reel::{self, Kind};
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use windows::Win32::{Graphics::Dwm::*, System::DataExchange::COPYDATASTRUCT, UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}};

/// Con esto se reconocen los mensajes de la captura al dock.
const MARK: usize = 0x444b;
const PICKER: PCWSTR = w!("DockitoCaptura");
const RECORDER: PCWSTR = w!("DockitoGrabador");
const WHITE: u32 = 0xf5f5f7;
const GRAY: u32 = 0x98989f;
const RED: u32 = 0xff453a;
const COLORS: [u32; 6] = [0xff3b30, 0xffcc00, 0x34c759, 0x0a84ff, 0xffffff, 0x1c1c1e];
/// Menos que esto el compresor de video no lo acepta.
const LEAST: i32 = 64;
const HIGH: f32 = 52.0;

const MOVE: u8 = 0;
const ARROW: u8 = 1;
const BOX: u8 = 2;
const PEN: u8 = 3;
const TEXT: u8 = 4;
const HIDE: u8 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Tool(u8),
    Color(u8),
    Undo,
    Copy,
    Save,
    Cancel,
    Record,
    Sound,
    Mic,
    /// Desde el notch: qué, y si es la pantalla entera.
    Take(Kind, bool),
    Stop,
}

struct Mark {
    tool: u8,
    rgb: u32,
    pts: Vec<(f32, f32)>,
    text: String,
}

/// Lo que hace el mouse mientras está apretado.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    /// Todavía no se sabe si es un clic o una zona nueva.
    New(i32, i32),
    /// Bordes que se mueven (izquierda, arriba, derecha, abajo) y desde dónde.
    Edge([bool; 4], (i32, i32)),
    Draw,
}

struct Shot {
    hwnd: HWND,
    kind: Kind,
    area: RECT,
    size: (i32, i32),
    base: Vec<u32>,
    /// La misma foto a oscuras: lo que no se captura.
    dark: Vec<u32>,
    /// Cambió algo y falta dibujarlo.
    stale: bool,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    s: f32,
    cfg: Config,
    texts: Texts,
    soft: Photo,
    zones: Vec<(Rect, Do)>,
    mouse: (i32, i32),
    wins: Vec<RECT>,
    sel: Option<RECT>,
    grab: Option<Grab>,
    marks: Vec<Mark>,
    /// El último de `marks` es un texto que se está escribiendo.
    typing: bool,
    tool: u8,
    color: u8,
    sound: bool,
    mic: bool,
}

thread_local! {
    static SHOT: RefCell<Option<Shot>> = const { RefCell::new(None) };
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

impl Drop for Shot {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

fn dock() -> Option<HWND> {
    unsafe { FindWindowW(w!("Dockito"), None) }.ok()
}

pub fn tell(t: &str) {
    let Some(h) = dock() else { return };
    let t = wide(t);
    let d = COPYDATASTRUCT { dwData: MARK, cbData: t.len() as u32 * 2, lpData: t.as_ptr() as *mut _ };
    unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&raw const d as isize), SMTO_ABORTIFHUNG, 2000, None) };
}

/// Lo que la captura le dijo al dock.
pub fn heard(lp: LPARAM) -> Option<String> {
    let d = unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }.filter(|d| d.dwData == MARK && !d.lpData.is_null() && d.cbData < 4096)?;
    let t = unsafe { std::slice::from_raw_parts(d.lpData.cast::<u16>(), d.cbData as usize / 2) };
    Some(String::from_utf16_lossy(t.split(|c| *c == 0).next().unwrap_or_default()))
}

fn dim(p: u32) -> u32 {
    0xff00_0000 | (p >> 1 & 0x7f7f7f)
}

fn tall(r: &RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

/// Un recuadro con dos esquinas cualesquiera, sin salirse.
fn between(a: (i32, i32), b: (i32, i32), (w, h): (i32, i32)) -> RECT {
    RECT { left: a.0.min(b.0).clamp(0, w), top: a.1.min(b.1).clamp(0, h), right: a.0.max(b.0).clamp(0, w), bottom: a.1.max(b.1).clamp(0, h) }
}

fn holds(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Mueve los bordes `e` de `r`; los cuatro juntos lo llevan entero.
fn pull(r: RECT, e: [bool; 4], (mut dx, mut dy): (i32, i32), (w, h): (i32, i32), least: i32) -> RECT {
    if e == [true; 4] {
        (dx, dy) = (dx.clamp(-r.left, w - r.right), dy.clamp(-r.top, h - r.bottom));
        return RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy };
    }
    let mut r = r;
    if e[0] { r.left = (r.left + dx).min(r.right - least).max(0) }
    if e[1] { r.top = (r.top + dy).min(r.bottom - least).max(0) }
    if e[2] { r.right = (r.right + dx).max(r.left + least).min(w) }
    if e[3] { r.bottom = (r.bottom + dy).max(r.top + least).min(h) }
    r
}

/// Al menos de `least`, sin salirse de la pantalla.
fn grown(r: RECT, least: i32, (w, h): (i32, i32)) -> RECT {
    let (rw, rh) = (tall(&r).0.max(least).min(w), tall(&r).1.max(least).min(h));
    let (x, y) = (r.left.min(w - rw).max(0), r.top.min(h - rh).max(0));
    RECT { left: x, top: y, right: x + rw, bottom: y + rh }
}

pub fn run(how: Option<String>, whole: bool) {
    let kind = match how.as_deref() { Some("video") => Kind::Film, Some("gif") => Kind::Gif, _ => Kind::Photo };
    if unsafe { FindWindowW(PICKER, None) }.is_ok() || open(kind, whole).is_none() {
        return;
    }
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn open(kind: Kind, whole: bool) -> Option<()> {
    unsafe {
        // ponytail: solo el monitor donde está el mouse; una zona entre dos no se puede.
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let on = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(on, &mut m).ok().ok()?;
        let (area, size) = (m.rcMonitor, tall(&m.rcMonitor));
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(on, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let s = dx as f32 / 96.0;
        // La foto, antes que nada: lo que se ve ahora es lo que se captura.
        let (dc, bmp, px) = shell::dib(size.0, size.1)?;
        let screen = GetDC(None);
        let _ = BitBlt(dc, 0, 0, size.0, size.1, Some(screen), area.left, area.top, SRCCOPY);
        ReleaseDC(None, screen);
        let _ = GdiFlush();
        let base: Vec<u32> = std::slice::from_raw_parts(px, (size.0 * size.1) as usize).iter().map(|p| p | 0xff00_0000).collect();
        let dark = base.iter().map(|p| dim(*p)).collect();
        let wins = shell::windows().into_iter().filter_map(|h| {
            let mut r = RECT::default();
            if IsIconic(h).as_bool() || DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() {
                return None;
            }
            let r = between((r.left - area.left, r.top - area.top), (r.right - area.left, r.bottom - area.top), size);
            (tall(&r).0 > 20 && tall(&r).1 > 20).then_some(r)
        }).collect();
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: PICKER, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, PICKER, w!("Dockito"), WS_POPUP, area.left, area.top, size.0, size.1, None, None, Some(inst), None).ok()?;
        let cfg = shell::config();
        let soft = Photo::new(&base, size.0, size.1, (0.0, 0.0), 4).blurred(18.0 * s);
        let (sound, mic) = (cfg.rec_sound, cfg.rec_mic);
        let mut shot = Shot { hwnd, kind, area, size, base, dark, stale: true, dc, bmp, px, s, cfg, texts: Texts::new(), soft, zones: vec![], mouse: (p.x - area.left, p.y - area.top), wins, sel: None, grab: None, marks: vec![], typing: false, tool: ARROW, color: 0, sound, mic };
        if kind != Kind::Photo {
            shot.tool = MOVE;
        }
        shot.sel = whole.then_some(RECT { left: 0, top: 0, right: size.0, bottom: size.1 });
        SHOT.set(Some(shot));
        let _ = ShowWindow(hwnd, SW_SHOW);
        shell::focus(hwnd);
        Some(())
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let shot = |f: &mut dyn FnMut(&mut Shot)| SHOT.with(|s| _ = s.try_borrow_mut().ok().as_deref_mut().and_then(Option::as_mut).map(f));
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                // Se dibuja aquí y no con cada movimiento: un mouse rápido manda más de los que alcanzan a
                // dibujarse, y Windows no pide pintar mientras queden mensajes. La pantalla se congelaba.
                shot(&mut |s| if std::mem::take(&mut s.stale) { s.render() });
                shot(&mut |s| _ = BitBlt(dc, 0, 0, s.size.0, s.size.1, Some(s.dc), 0, 0, SRCCOPY));
                let _ = EndPaint(h, &ps);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETCURSOR => shot(&mut |s| _ = SetCursor(LoadCursorW(None, s.cursor()).ok())),
            WM_MOUSEMOVE => shot(&mut |s| s.moved(((lp.0 as i16) as i32, ((lp.0 >> 16) as i16) as i32))),
            WM_LBUTTONDOWN => shot(&mut |s| s.down()),
            WM_LBUTTONUP => {
                let mut act = None;
                shot(&mut |s| act = s.up());
                finish(act);
            }
            WM_RBUTTONUP => finish(Some(Key::Cancel)),
            WM_CHAR => shot(&mut |s| s.typed(char::from_u32(wp.0 as u32).unwrap_or('\0'))),
            WM_KEYDOWN => {
                let mut act = None;
                shot(&mut |s| act = s.key(VIRTUAL_KEY(wp.0 as u16)));
                finish(act);
            }
            // Otra app pasó al frente: nadie quiere una foto quieta tapando la pantalla.
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => finish(Some(Key::Cancel)),
            WM_CLOSE => finish(Some(Key::Cancel)),
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        LRESULT(0)
    }
}

/// Lo que cierra la ventana.
fn finish(act: Option<Key>) {
    let Some(act @ (Key::Copy | Key::Save | Key::Cancel | Key::Record)) = act else { return };
    let Some(mut s) = SHOT.take() else { return };
    let done = match act {
        Key::Copy | Key::Save => {
            let (px, w, h) = s.result();
            let copied = reel::copy(s.hwnd, &px, w, h);
            let _ = unsafe { ShowWindow(s.hwnd, SW_HIDE) };
            if act == Key::Copy {
                if copied { "copiada".into() } else { "mal".into() }
            } else {
                let to = reel::place(Kind::Photo);
                match reel::png(&to, &px, w, h) {
                    Ok(()) => format!("listo\n{}", to.display()),
                    Err(_) => "mal".into(),
                }
            }
        }
        _ => String::new(),
    };
    let _ = unsafe { DestroyWindow(s.hwnd) };
    if act == Key::Record {
        let r = grown(s.sel.unwrap_or_default(), LEAST, s.size);
        let r = RECT { left: r.left + s.area.left, top: r.top + s.area.top, right: r.right + s.area.left, bottom: r.bottom + s.area.top };
        let (kind, ears, whole) = (s.kind, (s.sound, s.mic), tall(&r) == s.size);
        drop(s);
        if record(r, kind, ears, whole).is_some() {
            return;
        }
        tell("mal");
    } else if !done.is_empty() {
        tell(&done);
    }
    unsafe { PostQuitMessage(0) };
}

/// Empieza a grabar; `WM_CLOSE` en su ventana la termina.
fn record(r: RECT, kind: Kind, ears: (bool, bool), whole: bool) -> Option<()> {
    unsafe {
        // Que la foto quieta ya no esté en pantalla.
        let _ = DwmFlush().and_then(|_| DwmFlush());
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recorder), hInstance: inst, lpszClassName: RECORDER, hbrBackground: CreateSolidBrush(COLORREF(0x3a45ff)), ..Default::default() });
        // La ventana es un marco rojo alrededor de la zona, que no sale en el video.
        const T: i32 = 3;
        let (w, h) = (tall(&r).0 + 2 * T, tall(&r).1 + 2 * T);
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, RECORDER, w!("Dockito"), WS_POPUP, r.left - T, r.top - T, w, h, None, None, Some(inst), None).ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let (ring, hole) = (CreateRectRgn(0, 0, w, h), CreateRectRgn(T, T, w - T, h - T));
        CombineRgn(Some(ring), Some(ring), Some(hole), RGN_DIFF);
        let _ = DeleteObject(hole.into());
        SetWindowRgn(hwnd, Some(ring), false);
        if !whole && SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        let stop = Arc::new(AtomicBool::new(false));
        STOP.set(Some(stop.clone()));
        let (to, win) = (reel::place(kind), hwnd.0 as isize);
        std::thread::spawn(move || {
            let end = reel::record(&to, r, kind, ears, &stop);
            tell(&match end {
                Ok(()) => format!("listo\n{}", to.display()),
                Err(e) => {
                    let _ = fs::write(shell::dir().join("error-video.txt"), e.to_string());
                    let _ = fs::remove_file(&to);
                    "mal".into()
                }
            });
            let _ = PostMessageW(Some(HWND(win as *mut _)), WM_APP, WPARAM(0), LPARAM(0));
        });
        tell("graba");
        Some(())
    }
}

unsafe extern "system" fn recorder(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE => STOP.with_borrow(|s| s.iter().for_each(|s| s.store(true, Relaxed))),
            // Se apaga el PC: el video sin cerrar no se podría ver.
            WM_QUERYENDSESSION => {
                STOP.with_borrow(|s| s.iter().for_each(|s| s.store(true, Relaxed)));
                std::thread::sleep(Duration::from_millis(1500));
                return LRESULT(1);
            }
            WM_APP => PostQuitMessage(0),
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        LRESULT(0)
    }
}

impl Shot {
    fn at(&self) -> (f32, f32) {
        (self.mouse.0 as f32, self.mouse.1 as f32)
    }

    fn hit(&self) -> Option<Key> {
        let k = self.zones.iter().rfind(|(r, _)| inside(r, self.at())).map(|z| z.1.clone())?;
        match k { Do::Shot(k) => Some(k), _ => Some(Key::Stop) } // El fondo de la barra: no hace nada.
    }

    /// Qué bordes de la zona están bajo el mouse; los cuatro si está dentro para moverla.
    fn edges(&self) -> Option<[bool; 4]> {
        let r = self.sel?;
        let ((x, y), n) = (self.mouse, (7.0 * self.s) as i32);
        if !holds(&RECT { left: r.left - n, top: r.top - n, right: r.right + n, bottom: r.bottom + n }, (x, y)) {
            return None;
        }
        // Con una herramienta en la mano, pegado al borde por dentro se dibuja.
        let m = if self.tool == MOVE { n } else { 1 };
        let e = [x - r.left <= m, y - r.top <= m, r.right - x <= m, r.bottom - y <= m];
        if e.contains(&true) { Some(e) } else { (self.tool == MOVE).then_some([true; 4]) }
    }

    fn cursor(&self) -> PCWSTR {
        if self.grab.is_none() && self.hit().is_some() {
            return IDC_ARROW;
        }
        let e = match self.grab { Some(Grab::Edge(e, _)) => Some(e), Some(_) => None, None => self.edges() };
        match e {
            Some([true, true, true, true]) => IDC_SIZEALL,
            Some([true, true, ..] | [.., true, true]) => IDC_SIZENWSE,
            Some([true, _, _, true] | [_, true, true, _]) => IDC_SIZENESW,
            Some([true, ..] | [_, _, true, _]) => IDC_SIZEWE,
            Some(_) => IDC_SIZENS,
            None if self.tool == TEXT && self.sel.is_some() => IDC_IBEAM,
            None => IDC_CROSS,
        }
    }

    fn over(&self) -> Option<RECT> {
        self.wins.iter().find(|r| holds(r, self.mouse)).copied()
    }

    fn moved(&mut self, to: (i32, i32)) {
        let (from, hot, was) = (self.mouse, self.hit(), self.over());
        self.mouse = to;
        match self.grab {
            Some(Grab::New(x, y)) => {
                if (to.0 - x).abs().max((to.1 - y).abs()) > 4 || self.sel.is_some() {
                    self.sel = Some(between((x, y), to, self.size));
                }
            }
            Some(Grab::Edge(e, last)) => {
                self.sel = self.sel.map(|r| pull(r, e, (to.0 - last.0, to.1 - last.1), self.size, 12));
                self.grab = Some(Grab::Edge(e, to));
            }
            Some(Grab::Draw) => {
                let at = self.at();
                if let Some(m) = self.marks.last_mut() {
                    if m.tool != PEN && m.pts.len() > 1 {
                        m.pts.pop();
                    }
                    m.pts.push(at);
                }
            }
            None if self.sel.is_none() && self.over() != was || self.hit() != hot => {}
            None => return,
        }
        if from != to {
            self.draw();
        }
    }

    fn down(&mut self) {
        if self.hit().is_some() {
            return;
        }
        self.settle();
        unsafe { SetCapture(self.hwnd) };
        let at = self.at();
        self.grab = Some(match (self.sel, self.edges()) {
            (Some(_), Some(e)) => Grab::Edge(e, self.mouse),
            (Some(r), None) if holds(&r, self.mouse) => {
                self.marks.push(Mark { tool: self.tool, rgb: COLORS[self.color as usize], pts: vec![at], text: String::new() });
                self.typing = self.tool == TEXT;
                Grab::Draw
            }
            // Fuera de la zona se elige otra, si no hay nada dibujado que perder.
            (Some(_), None) if !self.marks.is_empty() => return,
            _ => {
                self.sel = None;
                Grab::New(self.mouse.0, self.mouse.1)
            }
        });
        self.draw();
    }

    fn up(&mut self) -> Option<Key> {
        let _ = unsafe { ReleaseCapture() };
        match self.grab.take() {
            None => {
                let k = self.hit()?;
                self.press(k);
                self.draw();
                return Some(k);
            }
            Some(Grab::New(..)) if self.sel.is_none_or(|r| tall(&r).0 < 5 || tall(&r).1 < 5) => self.sel = self.over().or(Some(RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 })),
            // Un toque sin arrastrar no deja marca, salvo un punto de lápiz.
            Some(Grab::Draw) => {
                self.marks.pop_if(|m| m.pts.len() < 2 && ![TEXT, PEN].contains(&m.tool));
            }
            _ => {}
        }
        self.draw();
        None
    }

    fn press(&mut self, k: Key) {
        match k {
            Key::Tool(t) => {
                self.settle();
                self.tool = t;
            }
            Key::Color(c) => {
                self.color = c;
                if let Some(m) = self.marks.last_mut().filter(|_| self.typing) {
                    m.rgb = COLORS[c as usize];
                }
            }
            Key::Undo => {
                self.typing = false;
                self.marks.pop();
            }
            Key::Sound => {
                self.sound = !self.sound;
                tell(&format!("pon\ngrabar_sonido\n{}", if self.sound { "si" } else { "no" }));
            }
            Key::Mic => {
                self.mic = !self.mic;
                tell(&format!("pon\ngrabar_microfono\n{}", if self.mic { "si" } else { "no" }));
            }
            _ => {}
        }
    }

    /// Da por terminado el texto que se escribía.
    fn settle(&mut self) {
        if std::mem::take(&mut self.typing) {
            self.marks.pop_if(|m| m.text.trim().is_empty());
        }
    }

    fn typed(&mut self, c: char) {
        if let Some(m) = self.marks.last_mut().filter(|_| self.typing) {
            match c {
                '\u{8}' => _ = m.text.pop(),
                c if !c.is_control() && m.text.chars().count() < 100 => m.text.push(c),
                _ => return,
            }
            self.draw();
        }
    }

    fn key(&mut self, k: VIRTUAL_KEY) -> Option<Key> {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let act = match k {
            VK_ESCAPE | VK_RETURN if self.typing => {
                if k == VK_ESCAPE {
                    self.marks.last_mut()?.text.clear();
                }
                self.settle();
                self.draw();
                return None;
            }
            VK_ESCAPE => Key::Cancel,
            VK_RETURN if self.sel.is_none() => {
                self.sel = Some(RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 });
                self.draw();
                return None;
            }
            VK_RETURN if self.kind == Kind::Photo => Key::Save,
            VK_RETURN => Key::Record,
            VK_Z if ctrl => {
                self.press(Key::Undo);
                self.draw();
                return None;
            }
            _ if self.sel.is_none() || self.kind != Kind::Photo => return None,
            VK_C if ctrl => Key::Copy,
            VK_S if ctrl => Key::Save,
            _ => return None,
        };
        Some(act)
    }

    fn paint_marks(&mut self, px: &mut [u32], live: bool) {
        let (w, h) = self.size;
        let (s, n) = (self.s, self.marks.len());
        let mut c = Canvas { w, h, px };
        // Lo tapado va debajo, para que una flecha encima se siga viendo.
        let order = self.marks.iter().enumerate();
        for (i, m) in order.clone().filter(|m| m.1.tool == HIDE).chain(order.filter(|m| m.1.tool != HIDE)) {
            let (a, b) = (m.pts[0], *m.pts.last().unwrap_or(&m.pts[0]));
            let r = Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() };
            match m.tool {
                ARROW => c.arrow(a, b, 5.0 * s, m.rgb),
                BOX => c.rrect(r, 6.0 * s, m.rgb, 1.0, 4.0 * s),
                PEN if m.pts.len() == 1 => c.line(a, a, 4.0 * s, m.rgb),
                PEN => m.pts.windows(2).for_each(|p| c.line(p[0], p[1], 4.0 * s, m.rgb)),
                HIDE => c.blocks(r, (14.0 * s) as i32),
                TEXT => {
                    let size = 24.0 * s;
                    let mask = self.texts.entry((m.text.clone(), size as u32, 700)).or_insert_with(|| Rc::new(shell::text(&[(&m.text, size, 700)]))).clone();
                    let (x, y) = (a.0 as i32, a.1 as i32 - (size * 0.67) as i32);
                    c.text(&mask, x, y, m.rgb, 1.0);
                    if live && self.typing && i + 1 == n {
                        let x = x as f32 + if m.text.is_empty() { 0.0 } else { mask.w as f32 + 2.0 * s };
                        c.line((x, a.1 - size * 0.45), (x, a.1 + size * 0.45), 2.0 * s, m.rgb);
                    }
                }
                _ => {}
            }
        }
    }

    /// La foto recortada, con sus marcas.
    fn result(&mut self) -> (Vec<u32>, i32, i32) {
        self.settle();
        let mut px = std::mem::take(&mut self.base);
        self.paint_marks(&mut px, false);
        let r = self.sel.unwrap_or(RECT { left: 0, top: 0, right: self.size.0, bottom: self.size.1 });
        let (w, h) = tall(&r);
        let part = (r.top..r.bottom).flat_map(|y| &px[(y * self.size.0 + r.left) as usize..(y * self.size.0 + r.right) as usize]).copied().collect();
        (part, w, h)
    }

    fn draw(&mut self) {
        self.stale = true;
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn render(&mut self) {
        let (w, h) = self.size;
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (w * h) as usize) };
        // Lo que no se captura queda a oscuras.
        let lit = self.sel.or_else(|| self.over()).unwrap_or_default();
        let plain = self.marks.is_empty();
        px.copy_from_slice(if plain { &self.dark } else { &self.base });
        self.paint_marks(px, true);
        for (y, row) in px.chunks_mut(w as usize).enumerate() {
            let (a, b) = if (lit.top..lit.bottom).contains(&(y as i32)) { (lit.left as usize, lit.right as usize) } else { (0, 0) };
            if plain {
                row[a..b].copy_from_slice(&self.base[y * w as usize..][a..b]);
                continue;
            }
            row[..a].iter_mut().for_each(|p| *p = dim(*p));
            row[b..].iter_mut().for_each(|p| *p = dim(*p));
        }
        let mouse = if self.grab.is_some() { (-1.0, -1.0) } else { self.at() };
        let (s, sel, kind) = (self.s, self.sel, self.kind);
        let (tool, color, sound, mic, some, busy) = (self.tool, self.color, self.sound, self.mic, !self.marks.is_empty(), matches!(self.grab, Some(Grab::New(..) | Grab::Edge(..))));
        let mut ui = Ui { c: Canvas { w, h, px }, s, texts: &mut self.texts, zones: vec![], mouse, cfg: &self.cfg, fg: WHITE, card: 0, veil: 0.0, y: 0.0, a: 1.0, press: None, deep: None };
        let (sw, sh) = (w as f32 / s, h as f32 / s);
        let plate = |ui: &mut Ui, x: f32, y: f32, pw: f32, ph: f32| {
            let lens = Lens { opacity: 0.55, radius: ph / 2.0 * s, ..crystal(ui.cfg, 0x1c1c1e, s) };
            let r = ui.px(x, y, pw, ph);
            ui.c.glass(r, &self.soft, (0.0, 0.0), &lens);
        };
        match sel {
            None => {
                let hint = match kind {
                    Kind::Photo => tr("Arrastra una zona o toca una ventana.   Enter: toda la pantalla   ·   Esc: salir", "Drag an area or click a window.   Enter: whole screen   ·   Esc: leave"),
                    _ => tr("Elige qué grabar: arrastra una zona o toca una ventana.   Enter: toda la pantalla   ·   Esc: salir", "Choose what to record: drag an area or click a window.   Enter: whole screen   ·   Esc: leave"),
                };
                let pw = ui.mask(hint, 14.0, 600).w as f32 / s + 44.0;
                plate(&mut ui, (sw - pw) / 2.0, 60.0, pw, 42.0);
                ui.text(hint, sw / 2.0, 81.0, 0.5, 14.0, 600, WHITE);
            }
            Some(r) => {
                let f = Rect { x: r.left as f32, y: r.top as f32, w: tall(&r).0 as f32, h: tall(&r).1 as f32 };
                // Cuatro líneas: un marco entero recorrería cada píxel de dentro.
                let t = 1.5 * s;
                for r in [(f.x - t, f.y - t, f.w + 2.0 * t, t), (f.x - t, f.y + f.h, f.w + 2.0 * t, t), (f.x - t, f.y, t, f.h), (f.x + f.w, f.y, t, f.h)] {
                    ui.c.rrect(Rect { x: r.0, y: r.1, w: r.2, h: r.3 }, 0.0, WHITE, 0.9, 0.0);
                }
                for (kx, ky) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)] {
                    let n = 9.0 * s;
                    ui.c.rrect(Rect { x: f.x + f.w * kx - n / 2.0, y: f.y + f.h * ky - n / 2.0, w: n, h: n }, n, WHITE, 1.0, 0.0);
                }
                if busy {
                    let t = format!("{} × {}", tall(&r).0, tall(&r).1);
                    let pw = ui.mask(&t, 13.0, 600).w as f32 / s + 24.0;
                    let (x, y) = ((f.x / s).min(sw - pw - 8.0).max(8.0), if f.y / s > 44.0 { f.y / s - 36.0 } else { f.y / s + 10.0 });
                    ui.fill(x, y, pw, 26.0, 13.0, 0x1c1c1e, 0.85);
                    ui.text(&t, x + pw / 2.0, y + 13.0, 0.5, 13.0, 600, WHITE);
                } else {
                    let pw = if kind == Kind::Photo { 636.0 } else { ui.reel_wide(kind) };
                    let x = ((f.x + f.w / 2.0) / s - pw / 2.0).min(sw - pw - 12.0).max(12.0);
                    let below = (f.y + f.h) / s + 14.0;
                    // Debajo; si no cabe, encima; y si tampoco, dentro.
                    let y = if below + HIGH + 8.0 < sh { below } else if f.y / s > HIGH + 22.0 { f.y / s - HIGH - 14.0 } else { (f.y + f.h) / s - HIGH - 24.0 };
                    plate(&mut ui, x, y, pw, HIGH);
                    ui.zone(x, y, pw, HIGH, Do::Nothing);
                    if kind == Kind::Photo { ui.photo_bar(x, y, pw, tool, color, some) } else { ui.reel_bar(x, y, pw, kind, sound, mic) }
                }
            }
        }
        self.zones = std::mem::take(&mut ui.zones);
    }
}

impl Ui<'_> {
    fn key_at(&mut self, cx: f32, cy: f32, glyph: &str, on: bool, act: Key) -> bool {
        let hot = self.zone(cx - 18.0, cy - 18.0, 36.0, 36.0, Do::Shot(act));
        if on || hot {
            self.fill(cx - 17.0, cy - 17.0, 34.0, 34.0, 17.0, if on { 0x0a84ff } else { 0xffffff }, if on { 1.0 } else { 0.16 });
        }
        self.text(glyph, cx, cy, 0.5, 15.0, 400, WHITE);
        hot
    }

    fn photo_bar(&mut self, x: f32, y: f32, w: f32, tool: u8, color: u8, some: bool) {
        let cy = y + HIGH / 2.0;
        let mut cx = x + 28.0;
        for (t, glyph) in [(MOVE, "\u{e7c2}"), (ARROW, ""), (BOX, ""), (PEN, "\u{e70f}"), (TEXT, "\u{e8d2}"), (HIDE, "")] {
            self.key_at(cx, cy, glyph, t == tool, Key::Tool(t));
            let p = |dx: f32, dy: f32| ((cx + dx) * self.s, (cy + dy) * self.s);
            match t {
                ARROW => self.c.arrow(p(-6.0, 6.0), p(6.5, -6.5), 1.8 * self.s, WHITE),
                BOX => self.ring(cx - 7.5, cy - 6.5, 15.0, 13.0, 3.0, WHITE, 1.0, 1.8),
                HIDE => (0..9).for_each(|i| self.fill(cx - 7.5 + (i % 3) as f32 * 5.0, cy - 7.5 + (i / 3) as f32 * 5.0, 5.0, 5.0, 0.0, WHITE, [0.95, 0.35, 0.7, 0.45, 0.85, 0.3, 0.75, 0.4, 0.9][i])),
                _ => {}
            }
            cx += 38.0;
        }
        self.fill(cx - 13.0, cy - 11.0, 1.0, 22.0, 0.0, WHITE, 0.25);
        cx += 4.0;
        for (i, rgb) in COLORS.into_iter().enumerate() {
            let hot = self.zone(cx - 13.0, cy - 16.0, 26.0, 32.0, Do::Shot(Key::Color(i as u8)));
            let r = if hot { 9.5 } else { 8.5 };
            self.fill(cx - r, cy - r, r * 2.0, r * 2.0, r, rgb, 1.0);
            self.ring(cx - r, cy - r, r * 2.0, r * 2.0, r, WHITE, 0.35, 1.0);
            if i as u8 == color {
                self.ring(cx - r - 3.0, cy - r - 3.0, r * 2.0 + 6.0, r * 2.0 + 6.0, r + 3.0, WHITE, 1.0, 1.8);
            }
            cx += 27.0;
        }
        self.fill(cx - 8.0, cy - 11.0, 1.0, 22.0, 0.0, WHITE, 0.25);
        cx += 14.0;
        if some {
            self.key_at(cx, cy, "\u{e7a7}", false, Key::Undo);
        } else {
            self.text("\u{e7a7}", cx, cy, 0.5, 15.0, 400, 0x6e6e73);
        }
        self.key_at(cx + 38.0, cy, "\u{e8c8}", false, Key::Copy);
        self.key_at(cx + 76.0, cy, "\u{e711}", false, Key::Cancel);
        self.done(x + w - 98.0, cy, 88.0, tr("Guardar", "Save"), 0x0a84ff, Key::Save);
    }

    fn done(&mut self, x: f32, cy: f32, w: f32, t: &str, rgb: u32, act: Key) {
        let hot = self.zone(x, cy - 17.0, w, 34.0, Do::Shot(act));
        self.fill(x, cy - 17.0, w, 34.0, 17.0, if hot { crate::icons::mix(rgb, 0xffffff, 0.15) } else { rgb }, 1.0);
        self.text(t, x + w / 2.0, cy, 0.5, 13.5, 600, WHITE);
    }

    fn reel_words(kind: Kind) -> [&'static str; 2] {
        if kind == Kind::Gif { [tr("GIF sin sonido, hasta 1 minuto", "Silent GIF, up to 1 minute"), ""] } else { [tr("Sonido del PC", "PC sound"), tr("Micrófono", "Microphone")] }
    }

    fn reel_wide(&mut self, kind: Kind) -> f32 {
        let [a, b] = Self::reel_words(kind).map(|t| if t.is_empty() { 0.0 } else { self.mask(t, 13.0, 400).w as f32 / self.s + 44.0 });
        a + b + 184.0
    }

    fn reel_bar(&mut self, x: f32, y: f32, w: f32, kind: Kind, sound: bool, mic: bool) {
        let cy = y + HIGH / 2.0;
        let [a, b] = Self::reel_words(kind);
        if kind == Kind::Gif {
            self.text(a, x + 24.0, cy, 0.0, 13.0, 400, WHITE);
        } else {
            let mut left = x + 12.0;
            for (t, on, act) in [(a, sound, Key::Sound), (b, mic, Key::Mic)] {
                left += self.tick(left, cy, t, on, Do::Shot(act)) + 8.0;
            }
        }
        self.key_at(x + w - 138.0, cy, "\u{e711}", false, Key::Cancel);
        self.done(x + w - 114.0, cy, 104.0, tr("Grabar", "Record"), RED, Key::Record);
    }

    /// Una pastilla que se enciende. Devuelve su ancho.
    fn tick(&mut self, x: f32, cy: f32, t: &str, on: bool, act: Do) -> f32 {
        let w = self.mask(t, 13.0, 400).w as f32 / self.s + 36.0;
        let hot = self.zone(x, cy - 16.0, w, 32.0, act);
        self.fill(x, cy - 16.0, w, 32.0, 16.0, if on { 0x30a14e } else { 0xffffff }, if on { 1.0 } else if hot { 0.24 } else { 0.13 });
        self.text(if on { "\u{e73e}" } else { "\u{e711}" }, x + 15.0, cy, 0.5, 10.0, 400, WHITE);
        self.text(t, x + 26.0, cy, 0.0, 13.0, 400, WHITE);
        w
    }

    /// La pestaña del notch.
    pub fn shot_page(&mut self, left: f32, right: f32, t: &tray::Tray, said: Option<&str>, ready: bool) {
        let mid = (left + right) / 2.0;
        if let Some(from) = t.rec {
            self.text(tr("Grabando", "Recording"), mid, 40.0, 0.5, 15.0, 600, WHITE);
            self.fill(mid - 74.0, 84.0, 14.0, 14.0, 7.0, RED, 1.0);
            self.text(&tray::minutes(from.elapsed()), mid + 8.0, 91.0, 0.5, 38.0, 300, WHITE);
            let hot = ready && self.zone(mid - 80.0, 144.0, 160.0, 38.0, Do::Shot(Key::Stop));
            self.fill(mid - 80.0, 144.0, 160.0, 38.0, 19.0, if hot { 0xff6961 } else { RED }, 1.0);
            return self.text(tr("Detener y guardar", "Stop and save"), mid, 163.0, 0.5, 13.5, 600, WHITE);
        }
        self.text(tr("Captura", "Capture"), left, 31.0, 0.0, 15.0, 600, WHITE);
        let w = (right - left - 24.0) / 4.0;
        for (i, (glyph, name, act)) in [
            ("\u{e7a8}", tr("Zona", "Area"), Key::Take(Kind::Photo, false)), ("\u{e7f4}", tr("Pantalla", "Screen"), Key::Take(Kind::Photo, true)),
            ("\u{e714}", "Video", Key::Take(Kind::Film, false)), ("\u{e8b9}", "GIF", Key::Take(Kind::Gif, false)),
        ].into_iter().enumerate() {
            let x = left + i as f32 * (w + 8.0);
            let hot = ready && self.zone(x, 54.0, w, 80.0, Do::Shot(act));
            self.fill(x, 54.0, w, 80.0, 16.0, 0xffffff, if hot { 0.24 } else { 0.12 });
            self.text(glyph, x + w / 2.0, 84.0, 0.5, 22.0, 400, if i < 2 { 0x64d2ff } else { 0xff6961 });
            self.text(name, x + w / 2.0, 115.0, 0.5, 12.5, 400, WHITE);
        }
        self.text(tr("Al grabar video:", "When recording video:"), left, 158.0, 0.0, 12.0, 400, GRAY);
        let mut x = left;
        for (t, on, act) in [(tr("Sonido del PC", "PC sound"), self.cfg.rec_sound, Key::Sound), (tr("Micrófono", "Microphone"), self.cfg.rec_mic, Key::Mic)] {
            x += self.tick(x, 184.0, t, on, if ready { Do::Shot(act) } else { Do::Nothing }) + 8.0;
        }
        let hint = if self.cfg.snap { tr("También con Windows + Mayús + S", "Also with Windows + Shift + S") } else { "" };
        self.fit(said.unwrap_or(hint), mid, 222.0, 0.5, 12.0, if said.is_some() { 600 } else { 400 }, if said.is_some() { 0xff9f0a } else { GRAY }, right - left);
    }
}

/// Si hay una grabación en curso.
fn recorder_window() -> Option<HWND> {
    unsafe { FindWindowW(RECORDER, None) }.ok()
}

/// La termina y la guarda, si la hay.
pub fn stop() -> bool {
    recorder_window().is_some_and(|h| unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok())
}

impl App {
    /// Abre la captura; si se está grabando, eso es lo que termina.
    pub fn shoot(&mut self, kind: Kind, whole: bool) {
        if stop() || unsafe { FindWindowW(PICKER, None) }.is_ok() {
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let how = match kind { Kind::Photo => "foto", Kind::Film => "video", Kind::Gif => "gif" };
        match std::process::Command::new(exe).args(["--captura", how, if whole { "todo" } else { "" }]).spawn() {
            Ok(c) => _ = unsafe { AllowSetForegroundWindow(c.id()) },
            Err(_) => self.shot_news("mal"),
        }
    }

    pub fn shot_click(&mut self, k: Key) {
        match k {
            Key::Take(kind, whole) => {
                // Que ni el notch abierto ni un panel a medio irse salgan en la foto.
                self.fold_top();
                top::vanish();
                let _ = unsafe { DwmFlush().and_then(|_| DwmFlush()) };
                self.shoot(kind, whole);
            }
            Key::Stop => _ = stop(),
            Key::Sound => self.act(Act::Set("grabar_sonido", if self.cfg.rec_sound { "no" } else { "si" }.into())),
            Key::Mic => self.act(Act::Set("grabar_microfono", if self.cfg.rec_mic { "no" } else { "si" }.into())),
            _ => {}
        }
        self.touch_top();
    }

    /// Lo que cuenta el proceso de la captura.
    pub fn shot_news(&mut self, t: &str) {
        let mut l = t.lines();
        let say = match (l.next(), l.next()) {
            (Some("graba"), _) => {
                self.tray.rec = Some(Instant::now());
                // Al abrir el notch, lo primero es el botón de parar.
                self.tray.page = tray::SHOT;
                self.hotkeys();
                return self.touch_top();
            }
            (Some("pon"), Some(k @ ("grabar_sonido" | "grabar_microfono"))) => {
                let k = if k == "grabar_sonido" { "grabar_sonido" } else { "grabar_microfono" };
                return self.act(Act::Set(k, if l.next() == Some("si") { "si" } else { "no" }.into()));
            }
            (Some("historial"), Some(on)) => return self.act(Act::Set("historial", on.into())),
            (Some("fija"), Some(path)) if is_app(path) => return self.toggle_pin(path),
            (Some("listo"), Some(path)) if std::path::Path::new(path).is_file() => {
                self.tray_drop(vec![path.into()]);
                if self.tray.rec.is_some() || !path.ends_with(".png") { tr("Grabación guardada", "Recording saved") } else { tr("Captura guardada", "Screenshot saved") }
            }
            (Some("copiada"), _) => tr("Copiada: pégala", "Copied: paste it"),
            (Some("mal"), _) => tr("No se pudo guardar", "Could not be saved"),
            _ => return,
        };
        self.tray.news = Some((say.into(), Instant::now(), t != "mal"));
        self.tray.rec = None;
        self.hotkeys();
        self.touch_top();
    }

    /// Cada segundo: el tiempo que lleva, y que no se quede pegado si aquel proceso murió.
    pub fn shot_tick(&mut self) {
        if self.tray.rec.is_some_and(|r| r.elapsed() > Duration::from_secs(2)) && recorder_window().is_none() {
            self.shot_news("mal");
        }
        if self.tray.news.as_ref().is_some_and(|n| n.1.elapsed() > Duration::from_secs(4)) {
            self.tray.news = None;
            if !self.top_open() && [tray::SHELF, tray::SHOT].contains(&self.tray.page) {
                self.tray.page = tray::MUSIC;
            }
            self.touch_top();
        }
        if self.tray.rec.is_some() {
            self.touch_top();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_stays_on_the_screen() {
        let all = (1000, 600);
        let r = between((300, 400), (100, -50), all);
        assert_eq!((r.left, r.top, r.right, r.bottom), (100, 0, 300, 400));
        let m = pull(r, [true; 4], (900, 900), all, 12);
        assert_eq!((m.left, m.top, m.right, m.bottom), (800, 200, 1000, 600), "moverla no la deforma");
        let e = pull(r, [true, false, false, false], (500, 0), all, 12);
        assert_eq!((e.left, e.right), (288, 300), "no se da la vuelta");
        let g = grown(RECT { left: 990, top: 0, right: 995, bottom: 5 }, LEAST, all);
        assert_eq!((g.left, g.top, g.right, g.bottom), (936, 0, 1000, 64));
    }
}
