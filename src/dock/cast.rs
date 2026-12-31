//! Una pantalla o una ventana en el celular: fotos seguidas de ida, y los toques de vuelta.
//! La imagen vive en un hilo que se cierra, y suelta todo, a los tres segundos de que nadie mire.

use super::{hands::{click, put, scroll, strike}, *};
use crate::{live, reel};
use std::sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{Sender, channel}};
use windows::Win32::{Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute}, Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow}};

/// Si los ajustes dejan ver y tocar la pantalla.
pub static ALLOWED: AtomicBool = AtomicBool::new(false);
/// Con quién habla el que pide una imagen.
static LINE: Mutex<Option<Sender<(String, Sender<Vec<u8>>)>>> = Mutex::new(None);
/// Si el celular dejó el botón pulsado: si se va a mitad de un arrastre, hay que soltarlo.
static HELD: AtomicBool = AtomicBool::new(false);
/// Cuándo se pidió la última.
static SEEN: Mutex<Option<Instant>> = Mutex::new(None);

const IDLE: Duration = Duration::from_secs(3);
/// Sin cambios se contesta igual, para que el celular sepa que hay alguien.
const STILL: Duration = Duration::from_millis(900);
const EACH: Duration = Duration::from_millis(33);
/// Cada cuánto se mira cuando dejó de moverse. Un cursor que parpadea no cuenta como movimiento.
const CALM: Duration = Duration::from_millis(100);
/// Más que esto pesa mucho para mandarlo seguido.
const MOST: (i32, i32) = (2560, 1600);

/// Si alguien está mirando.
pub fn live() -> bool {
    ALLOWED.load(Relaxed) && SEEN.lock().unwrap().is_some_and(|s| s.elapsed() < IDLE)
}

/// Contesta al celular: `lista`, o `qué ancho alto número` con el número de la última imagen que tiene.
/// Va el número nuevo y el JPEG; nada si no cambió, y un guion si ya no se puede ver.
pub fn look(ask: &str) -> Option<Vec<u8>> {
    if !ALLOWED.load(Relaxed) {
        return None;
    }
    if ask == "lista" {
        let screens = (0..live::monitors().len()).map(|i| format!("m{i}\t{}", if i == 0 { tr("Pantalla", "Screen").into() } else { say!("Pantalla {}", "Screen {}", i + 1) }));
        let windows = shell::windows().into_iter().filter(|h| !unsafe { IsIconic(*h) }.as_bool()).map(|h| format!("w{}\t{}", h.0 as isize, shell::title(h).replace(['\t', '\n'], " ")));
        return Some(screens.chain(windows).collect::<Vec<_>>().join("\n").into_bytes());
    }
    *SEEN.lock().unwrap() = Some(Instant::now());
    let (tx, rx) = channel();
    let mut line = LINE.lock().unwrap();
    // El de antes pudo haberse ido justo ahora.
    if let Err(e) = line.as_ref().map_or(Err((ask.to_string(), tx.clone())), |l| l.send((ask.to_string(), tx)).map_err(|e| e.0)) {
        let (to, asked) = channel::<(String, Sender<Vec<u8>>)>();
        let _ = to.send(e);
        *line = Some(to);
        std::thread::spawn(move || {
            let mut eye = Eye::default();
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                while let Ok((ask, back)) = asked.recv_timeout(IDLE) {
                    let _ = back.send(eye.see(&ask).unwrap_or(b"-".into()));
                }
                drop(eye);
                if HELD.swap(false, Relaxed) {
                    click(0, false);
                }
                CoUninitialize();
            }
        });
    }
    drop(line);
    rx.recv_timeout(Duration::from_secs(4)).ok()
}

/// Lo que se ve: su lugar en la pantalla, y la ventana si es una.
fn area(what: &str) -> Option<(RECT, Option<HWND>)> {
    let (kind, n) = what.split_at_checked(1)?;
    let n = n.parse::<isize>().ok()?;
    if kind == "m" {
        return live::monitors().get(n as usize).map(|r| (*r, None));
    }
    // Solo una de las que salen en la lista: el número viene de afuera.
    let h = shell::windows().into_iter().find(|h| h.0 as isize == n)?;
    let mut r = RECT::default();
    unsafe {
        if IsIconic(h).as_bool() || DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() {
            return None;
        }
    }
    (r.right > r.left && r.bottom > r.top).then_some((r, Some(h)))
}

struct Sheet {
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    size: (i32, i32),
}

impl Sheet {
    fn new(size: (i32, i32)) -> Option<Self> {
        let (dc, bmp, px) = shell::dib(size.0, size.1)?;
        unsafe { SetStretchBltMode(dc, HALFTONE) };
        Some(Self { dc, bmp, px, size })
    }

    fn px(&self) -> &[u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.px, (self.size.0 * self.size.1) as usize)
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

#[derive(Default)]
struct Eye {
    what: String,
    /// Lo que se manda, ya encogido.
    out: Option<Sheet>,
    /// Lo que se ve, a tamaño real: así solo se encoge cuando cambió.
    whole: Option<Sheet>,
    last: Vec<u32>,
    count: u32,
    /// La última vez que se miró, y la última que había cambiado.
    sent: Option<Instant>,
    moved: Option<Instant>,
}

impl Eye {
    fn see(&mut self, ask: &str) -> Option<Vec<u8>> {
        let mut parts = ask.split(' ');
        let what = parts.next()?;
        let mut n = || parts.next()?.parse::<u32>().ok();
        let (w, h, had) = (n()?.clamp(160, 8000) as i32, n()?.clamp(160, 8000) as i32, n()?);
        if self.what != what {
            (self.what, self.whole, self.last) = (what.into(), None, vec![]);
        }
        let until = Instant::now() + STILL;
        loop {
            let each = if self.moved.is_some_and(|m| m.elapsed() > EACH * 5) { CALM } else { EACH };
            if let Some(wait) = self.sent.and_then(|s| each.checked_sub(s.elapsed())) {
                std::thread::sleep(wait);
            }
            let (r, window) = area(what)?;
            let size = reel::fit(r.right - r.left, r.bottom - r.top, (w.min(MOST.0), h.min(MOST.1)));
            if self.out.as_ref().is_none_or(|o| o.size != size) {
                (self.out, self.last) = (Some(Sheet::new(size)?), vec![]);
            }
            self.sent = Some(Instant::now());
            let at = self.shoot(r, window)?;
            let (out, whole) = (self.out.as_ref()?, self.whole.as_ref()?);
            let px = whole.px();
            let moved = self.last != px;
            if moved || had != self.count {
                if moved {
                    self.last.clear();
                    self.last.extend_from_slice(px);
                    self.moved = Some(Instant::now());
                }
                self.count = self.count.wrapping_add(1).max(1);
                let ok = unsafe { StretchBlt(out.dc, 0, 0, size.0, size.1, Some(whole.dc), at.0, at.1, r.right - r.left, r.bottom - r.top, SRCCOPY) }.as_bool();
                let jpeg = reel::jpeg(out.px(), size.0, size.1).ok().filter(|_| ok)?;
                return Some([&self.count.to_le_bytes()[..], &jpeg].concat());
            }
            if Instant::now() >= until {
                return Some(vec![]);
            }
        }
    }

    /// La foto a tamaño real, y dónde empieza lo que se ve: una ventana se pinta con sus bordes invisibles.
    fn shoot(&mut self, r: RECT, window: Option<HWND>) -> Option<(i32, i32)> {
        let mut all = r;
        if let Some(h) = window {
            unsafe { GetWindowRect(h, &mut all) }.ok()?;
        }
        let size = (all.right - all.left, all.bottom - all.top);
        if self.whole.as_ref().is_none_or(|s| s.size != size) {
            self.whole = Some(Sheet::new(size)?);
        }
        let to = self.whole.as_ref()?;
        let ok = unsafe {
            if let Some(h) = window {
                // Aunque otra la tape.
                PrintWindow(h, to.dc, PRINT_WINDOW_FLAGS(2)).as_bool()
            } else {
                let screen = GetDC(None);
                let ok = BitBlt(to.dc, 0, 0, size.0, size.1, Some(screen), r.left, r.top, SRCCOPY).is_ok();
                ReleaseDC(None, screen);
                reel::pointer(to.dc, r, 1.0);
                ok
            }
        };
        ok.then_some((r.left - all.left, r.top - all.top))
    }
}

/// Un toque o una tecla del celular. Devuelve si lo era.
/// `dedo qué cómo x y [cuánto]`, con x e y de 0 a 65535 sobre la imagen; `escribe texto`; `tecla nombre`.
pub fn touch(order: &str) -> bool {
    let Some((verb, rest)) = order.split_once(' ').filter(|o| ["dedo", "escribe", "tecla"].contains(&o.0)) else { return false };
    if !ALLOWED.load(Relaxed) {
        return true;
    }
    match verb {
        "dedo" => _ = finger(rest),
        "tecla" => {
            let vk = match rest { "borra" => VK_BACK, "enter" => VK_RETURN, "esc" => VK_ESCAPE, "tab" => VK_TAB, _ => return true };
            shell::keys(&[vk]);
        }
        _ => rest.encode_utf16().take(500).for_each(|u| [true, false].into_iter().for_each(|down| _ = strike((VK_PACKET.0, u, false), down))),
    }
    true
}

fn finger(rest: &str) -> Option<()> {
    let mut parts = rest.split(' ');
    let (what, how) = (parts.next()?, parts.next()?);
    let mut n = || parts.next()?.parse::<i32>().ok();
    let (x, y) = (n()?.clamp(0, 65535) as i64, n()?.clamp(0, 65535) as i64);
    let (r, window) = area(what)?;
    if let Some(h) = window.filter(|h| how != "mueve" && how != "sube" && *h != unsafe { GetForegroundWindow() }) {
        shell::focus(h);
        std::thread::sleep(Duration::from_millis(80));
    }
    put((r.left + (x * (r.right - r.left - 1) as i64 / 65535) as i32, r.top + (y * (r.bottom - r.top - 1) as i64 / 65535) as i32));
    match how {
        "clic" | "derecho" => {
            let b = (how == "derecho") as u8;
            click(b, true);
            click(b, false);
        }
        "baja" | "sube" => {
            HELD.store(how == "baja", Relaxed);
            click(0, how == "baja");
        }
        "rueda" => _ = scroll(false, n()?.clamp(-2400, 2400)),
        _ => {}
    }
    Some(())
}
