//! Las ventanas de Dockito que viven en su propio proceso y se dibujan solas: quién usa un archivo, el administrador
//! de tareas, las descargas. Aquí está lo que comparten; cada una pone lo que se ve y lo que hace cada clic.

use super::{finder, settings::*, *};
use std::cell::Cell;
use windows::Win32::{Graphics::Dwm::DwmExtendFrameIntoClientArea, System::DataExchange::COPYDATASTRUCT, UI::Controls::MARGINS};

/// La franja de arriba, con los botones de la ventana.
pub const TOP: f32 = 44.0;
/// Lo que avisa un hilo cuando tiene algo nuevo.
pub const NEWS: u32 = WM_APP + 31;

pub trait Page {
    fn draw(&self, ui: &mut Ui, w: f32, h: f32);
    fn act(&self, act: Do, win: &Win);
    fn key(&self, _key: VIRTUAL_KEY, _win: &Win) -> bool {
        false
    }
    fn typed(&self, _c: char, _win: &Win) {}
    /// Renglones, hacia abajo.
    fn wheel(&self, _n: isize, _win: &Win) {}
    fn news(&self, _win: &Win) {}
    /// Lo que le mandó otro Dockito con `send`.
    fn told(&self, _text: &str, _win: &Win) {}
    fn tick(&self, _win: &Win) {}
    /// Si se puede cerrar ya.
    fn leave(&self, _win: &Win) -> bool {
        true
    }
}

pub struct Win {
    pub hwnd: HWND,
    pub cfg: Config,
    pub light: bool,
    page: Rc<dyn Page>,
    zones: RefCell<Vec<(Rect, Do)>>,
    mouse: Cell<(f32, f32)>,
    press: Cell<Option<Rect>>,
    s: Cell<f32>,
    /// Los textos ya dibujados. Se vacían cuando son muchos: los números cambian cada segundo.
    texts: RefCell<Texts>,
}

thread_local!(static THIS: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) });

fn this() -> Option<Rc<Win>> {
    THIS.with_borrow(Clone::clone)
}

/// La que ya está abierta de esa clase, si hay.
pub fn find(class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowW(class, None) }.ok().filter(|h| !h.is_invalid())
}

/// Le manda un texto a una ventana de estas, que sale al frente. Devuelve si lo recibió.
pub fn send(h: HWND, text: &str) -> bool {
    let t = wide(text);
    let d = COPYDATASTRUCT { dwData: 1, cbData: t.len() as u32 * 2, lpData: t.as_ptr() as *mut _ };
    let (mut pid, mut taken) = (0, 0);
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&raw const d as isize), SMTO_ABORTIFHUNG, 2000, Some(&mut taken));
    }
    taken == 1
}

pub struct Shape {
    pub class: PCWSTR,
    pub title: String,
    pub size: (f32, f32),
    /// Lo mínimo, si se le puede cambiar el tamaño.
    pub min: Option<(f32, f32)>,
}

/// Abre la ventana y no vuelve hasta que se cierra. `tick`: cada cuántos milisegundos se le avisa, o cero.
pub fn run(shape: Shape, tick: u32, page: impl FnOnce(HWND) -> Rc<dyn Page>) {
    if open(shape, tick, page).is_none() {
        return;
    }
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        if msg.message == WM_KEYDOWN && let Some(w) = this().filter(|w| w.hwnd == msg.hwnd) {
            let k = VIRTUAL_KEY(msg.wParam.0 as u16);
            if w.page.clone().key(k, &w) {
                w.redraw();
                continue;
            }
            if k == VK_ESCAPE {
                w.close();
                continue;
            }
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    THIS.set(None);
}

fn open(shape: Shape, tick: u32, page: impl FnOnce(HWND) -> Rc<dyn Page>) -> Option<()> {
    let cfg = shell::config();
    let light = finder::is_light(&cfg);
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: shape.class, hCursor: LoadCursorW(None, IDC_ARROW).ok()?, hIcon: LoadIconW(Some(inst), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        // En medio del monitor donde está el mouse.
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let area = visit::area(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)).rcWork;
        let mut style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        if shape.min.is_some() {
            style |= WS_THICKFRAME | WS_MAXIMIZEBOX;
        }
        MIN.set(shape.min);
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), shape.class, PCWSTR(wide(&shape.title).as_ptr()), style, area.left, area.top, 100, 100, None, None, Some(inst), None).ok()?;
        let s = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let (w, h) = (((shape.size.0 * s) as i32).min(area.right - area.left), ((shape.size.1 * s) as i32).min(area.bottom - area.top));
        let page = page(hwnd);
        THIS.set(Some(Rc::new(Win { hwnd, cfg, light, page, zones: Default::default(), mouse: Cell::new((-1.0, -1.0)), press: Cell::new(None), s: Cell::new(s), texts: Default::default() })));
        let _ = SetWindowPos(hwnd, None, (area.left + area.right - w) / 2, (area.top + area.bottom - h) / 2, w, h, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        shell::focus(hwnd);
        if tick > 0 {
            SetTimer(Some(hwnd), 1, tick, None);
        }
    }
    Some(())
}

thread_local!(static MIN: Cell<Option<(f32, f32)>> = const { Cell::new(None) });

impl Win {
    pub fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    pub fn close(&self) {
        if self.page.clone().leave(self) {
            unsafe { PostQuitMessage(0) };
        }
    }

    /// Una pregunta con el aspecto de Dockito. Devuelve si dijo que sí.
    pub fn sure(&self, text: &str) -> bool {
        ask(Some(self.hwnd), text, MB_OKCANCEL | MB_ICONQUESTION) == IDOK
    }

    pub fn tell(&self, text: &str) {
        ask(Some(self.hwnd), text, MB_OK | MB_ICONWARNING);
    }

    fn hit(&self, p: (f32, f32)) -> Option<(Rect, Do)> {
        self.zones.borrow().iter().rfind(|z| inside(&z.0, p)).cloned()
    }

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let (mut r, s) = (RECT::default(), self.s.get());
            let _ = GetClientRect(self.hwnd, &mut r);
            let (w, h) = (r.right, r.bottom);
            if let Some((from, bmp, px)) = shell::dib(w, h) {
                let px = std::slice::from_raw_parts_mut(px, (w * h) as usize);
                let (paper, card) = if self.light { (0xf2f2f5, 0xffffff) } else { (0x1c1c1f, 0x2a2a2e) };
                px.fill(0xff000000 | paper);
                let mut texts = self.texts.borrow_mut();
                if texts.len() > 1500 {
                    texts.clear();
                }
                let mut ui = Ui { c: Canvas { w, h, px }, s, texts: &mut texts, zones: vec![], mouse: self.mouse.get(), cfg: &self.cfg, fg: ink(paper), card, veil: 1.0, y: 0.0, a: 1.0, press: self.press.get(), deep: None };
                self.page.draw(&mut ui, w as f32 / s, h as f32 / s);
                self.zones.replace(ui.zones);
                let _ = BitBlt(dc, 0, 0, w, h, Some(from), 0, 0, SRCCOPY);
                let _ = DeleteDC(from);
                let _ = DeleteObject(bmp.into());
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn event(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let point = || ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        let page = self.page.clone();
        unsafe {
            match msg {
                WM_PAINT => self.paint(),
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_NCCALCSIZE if wp.0 != 0 => return Some(finder::frame(self.hwnd, wp, lp)),
                WM_NCHITTEST => return Some(finder::grip(self.hwnd, wp, lp, (TOP * self.s.get()) as i32, |p| self.hit(p).is_some())),
                WM_GETMINMAXINFO => {
                    let (Some((w, h)), m) = (MIN.get(), &mut *(lp.0 as *mut MINMAXINFO)) else { return None };
                    let s = self.s.get();
                    m.ptMinTrackSize = POINT { x: (w * s) as i32, y: (h * s) as i32 };
                }
                WM_SIZE => {
                    self.redraw();
                    return None;
                }
                WM_MOUSEMOVE => {
                    track_leave(self.hwnd);
                    let was = self.hit(self.mouse.replace(point())).map(|z| z.0);
                    let now = self.hit(point()).map(|z| z.0);
                    // Solo si cambia lo que está bajo el mouse.
                    if was.map(|r| (r.x, r.y)) != now.map(|r| (r.x, r.y)) {
                        self.redraw();
                    }
                }
                WM_MOUSELEAVE => {
                    self.mouse.set((-1.0, -1.0));
                    self.redraw();
                }
                WM_LBUTTONDOWN => {
                    self.press.set(self.hit(point()).map(|z| z.0));
                    SetCapture(self.hwnd);
                    self.redraw();
                }
                WM_LBUTTONUP => {
                    let _ = ReleaseCapture();
                    let down = self.press.take();
                    self.redraw();
                    // Se suelta donde se pulsó.
                    match self.hit(point()).filter(|z| down.is_some_and(|d| (d.x, d.y) == (z.0.x, z.0.y))) {
                        Some((_, Do::Close)) => self.close(),
                        Some((_, Do::Minimize)) => _ = ShowWindow(self.hwnd, SW_MINIMIZE),
                        Some((_, act)) => {
                            page.act(act, self);
                            self.redraw();
                        }
                        None => {}
                    }
                }
                WM_MOUSEWHEEL => {
                    page.wheel(-((wp.0 >> 16) as i16 as isize) * 3 / 120, self);
                    self.redraw();
                }
                WM_CHAR => {
                    if let Some(c) = char::from_u32(wp.0 as u32) {
                        page.typed(c, self);
                        self.redraw();
                    }
                }
                WM_COPYDATA => {
                    let d = (lp.0 as *const COPYDATASTRUCT).as_ref().filter(|d| d.dwData == 1 && !d.lpData.is_null() && d.cbData < 1 << 16)?;
                    let text = shell::text_of(std::slice::from_raw_parts(d.lpData.cast::<u16>(), d.cbData as usize / 2));
                    page.told(&text, self);
                    let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
                    shell::focus(self.hwnd);
                    self.redraw();
                    return Some(LRESULT(1));
                }
                NEWS => {
                    page.news(self);
                    self.redraw();
                }
                // Minimizada no se dibuja ni se pregunta nada.
                WM_TIMER if !IsIconic(self.hwnd).as_bool() => page.tick(self),
                WM_TIMER => {}
                WM_DPICHANGED => {
                    self.s.set((wp.0 & 0xffff) as f32 / 96.0);
                    self.texts.borrow_mut().clear();
                    let r = &*(lp.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                WM_CLOSE => self.close(),
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let done = this().filter(|w| w.hwnd == h).and_then(|w| w.event(msg, wp, lp));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

impl Ui<'_> {
    /// Los botones de la ventana y su título, en `x` y centrado ahí.
    pub fn crown(&mut self, title: &str, x: f32) {
        let cy = TOP / 2.0;
        for (i, (rgb, act)) in [(0xff5f57, Do::Close), (0xfebc2e, Do::Minimize)].into_iter().enumerate() {
            let at = 18.0 + i as f32 * 20.0;
            let hot = self.zone(at - 4.0, cy - 10.0, 20.0, 20.0, act);
            self.fill(at, cy - 6.0, 12.0, 12.0, 6.0, rgb, 1.0);
            if hot {
                self.text(["\u{e8bb}", "\u{e921}"][i], at + 6.0, cy, 0.5, 7.0, 400, 0x202020);
            }
        }
        self.text(title, x, cy, 0.5, 13.0, 600, self.fg);
    }

    /// Una tarjeta en cualquier sitio.
    pub fn plate(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.fill(x, y, w, h, 14.0, self.card, 1.0);
    }

}
