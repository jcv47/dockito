//! El salvapantallas: tu fondo con el reloj de cristal. Windows lo abre con `/s` cuando pasa
//! el rato que se eligió, y se va al mover el mouse o tocar una tecla. Es un cuadro quieto que
//! cambia cada minuto, así que casi no gasta; el reloj se corre un poco para no marcar la pantalla.

use crate::{dock::Idle, draw::{Canvas, Photo, Rect}, live, media, pc, shell};
use std::cell::RefCell;
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*}, core::*};

const WM_NEWS: u32 = WM_APP + 1;

struct Screen {
    hwnd: HWND,
    w: i32,
    h: i32,
    photo: Option<Photo>,
    px: Vec<u32>,
}

#[derive(Default)]
struct Saver {
    all: Vec<Screen>,
    style: String,
    tint: u32,
    time: String,
    turn: usize,
    idle: Option<Idle>,
    /// Dónde estaba el mouse al empezar.
    mouse: Option<(i32, i32)>,
}

thread_local!(static SAVER: RefCell<Saver> = RefCell::default());

/// Lo que Windows le pide a un salvapantallas; `None` si no es eso. La muestra pequeña (`/p`) y
/// los ajustes (`/c`) no se usan: están en Dockito. La ruta con espacios puede llegar partida.
pub fn asked(args: &[String]) -> Option<bool> {
    let n = args.len();
    let is = |i: usize, t: &str| args.get(i).is_some_and(|a| a.to_lowercase().starts_with(t));
    if n > 0 && args[n - 1].eq_ignore_ascii_case("/s") {
        return Some(true);
    }
    (n > 0 && is(n - 1, "/c") || n > 1 && is(n - 2, "/p") || n > 0 && is(n - 1, "/p:")).then_some(false)
}

impl Screen {
    fn draw(&mut self, time: &str, date: &str, style: &str, tint: u32, turn: usize, idle: Option<&mut Idle>) {
        let (w, h) = (self.w as f32, self.h as f32);
        self.px.fill(0xff101014);
        let mut c = Canvas { w: self.w, h: self.h, px: &mut self.px };
        let plain = Photo::plain(0x24262e);
        if let Some(p) = &self.photo {
            c.placed(Rect { x: 0.0, y: 0.0, w, h }, p, 0.0);
        }
        // En una vertical manda el ancho.
        let s = (h / 1080.0).min(w / 1100.0) * 1.7;
        let (dx, dy) = [(0.0, 0.0), (0.03, 0.02), (-0.03, 0.03), (-0.02, -0.02), (0.02, -0.03)][turn % 5];
        let (mid, top) = (w * (0.5 + dx), h * (0.3 + dy));
        let m = shell::text(&[(date, 26.0 * s, 600)]);
        let (x, y) = (mid as i32 - m.w / 2, top as i32);
        c.text(&m, x + 1, y + 1, 0x000000, 0.35);
        c.text(&m, x, y, 0xffffff, 0.92);
        c.clock(time, style, s, mid as i32, top, self.photo.as_ref().unwrap_or(&plain), tint, |t, size, weight| shell::text(&[(t, size, weight)]));
        if let Some(i) = idle {
            i.draw(&mut self.px, (self.w, self.h), s / 1.7 * 1.25, mid, h * (0.76 + dy), self.photo.as_ref().unwrap_or(&plain));
        }
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }
}

impl Saver {
    fn tick(&mut self) {
        let (time, date) = shell::clock();
        if time == self.time {
            return;
        }
        self.time = time;
        self.turn += 1;
        if let (Some(i), Some(s)) = (&mut self.idle, self.all.first()) {
            i.look(s.hwnd, WM_NEWS);
        }
        self.draw(&date);
    }

    fn draw(&mut self, date: &str) {
        let time = &self.time;
        let digits: String = time.chars().filter(|c| c.is_ascii_digit() || ":.".contains(*c)).collect();
        for s in &mut self.all {
            s.draw(digits.trim_matches('.'), date, &self.style, self.tint, self.turn, self.idle.as_mut());
        }
    }
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let leave = || unsafe { PostQuitMessage(0) };
    match msg {
        WM_PAINT => SAVER.with_borrow(|v| unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if let Some(s) = v.all.iter().find(|s| s.hwnd == h) {
                let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.w, biHeight: -s.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                SetDIBitsToDevice(dc, 0, 0, s.w as u32, s.h as u32, 0, 0, 0, s.h as u32, s.px.as_ptr().cast(), &info, DIB_RGB_COLORS);
            }
            let _ = EndPaint(h, &ps);
        }),
        WM_TIMER => SAVER.with_borrow_mut(Saver::tick),
        // Llegó el clima.
        WM_NEWS => SAVER.with_borrow_mut(|v| v.draw(&shell::clock().1)),
        WM_SETCURSOR => {
            unsafe { SetCursor(None) };
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            // Un temblor de la mesa no cuenta.
            if SAVER.with_borrow_mut(|v| { let (x, y) = *v.mouse.get_or_insert((p.x, p.y)); (p.x - x).abs() + (p.y - y).abs() > 12 }) {
                leave();
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_CLOSE => leave(),
        WM_ACTIVATEAPP if wp.0 == 0 => leave(),
        // Que Windows no abra otro encima.
        WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_SCREENSAVE => {}
        WM_ERASEBKGND => return LRESULT(1),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    LRESULT(0)
}

pub fn run() -> Result<()> {
    let cfg = shell::config();
    let wall = pc::current_wallpaper();
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("DockitoSalvapantallas");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, ..Default::default() });
        let mut all = vec![];
        for r in live::monitors() {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, None, WS_POPUP, r.left, r.top, w, h, None, None, Some(inst), None)?;
            let photo = media::picture(&wall, (w as u32, h as u32), true).ok().map(|s| Photo::new(&s.px, s.w, s.h, (0.0, 0.0), 1));
            all.push(Screen { hwnd, w, h, photo, px: vec![0; (w * h) as usize] });
        }
        let windows: Vec<HWND> = all.iter().map(|s| s.hwnd).collect();
        let first = *windows.first().ok_or(E_FAIL)?;
        SAVER.with_borrow_mut(|v| {
            *v = Saver { all, style: cfg.clock_style.clone(), tint: if cfg.board_tint == "cristal" { 0xffffff } else { cfg.accent }, idle: Some(Idle::new(cfg)), ..Default::default() };
            v.tick();
        });
        windows.iter().for_each(|h| _ = ShowWindow(*h, SW_SHOWNA));
        let _ = SetForegroundWindow(first);
        SetTimer(Some(first), 1, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_windows_asks_for() {
        let ask = |t: &str| super::asked(&t.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!((ask("/s"), ask(r"Mar\dockito.exe /S")), (Some(true), Some(true)));
        assert_eq!((ask("/c"), ask("/c:1234"), ask("/p 5678")), (Some(false), Some(false), Some(false)));
        assert_eq!((ask("--inicio"), ask("--video C:/p"), super::asked(&[])), (None, None, None));
    }
}
