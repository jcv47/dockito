//! Alt + Tab como los espacios del Mac: la pantalla entera se desliza hacia un lado y entra la
//! otra app, con una franja negra en medio. Son dos fotos en una ventana que solo existe
//! mientras dura, y que Windows deja fuera de las fotos: por eso se puede retratar lo que hay debajo.

use super::*;
use windows::Win32::Graphics::Dwm::*;

const LONG: f32 = 0.45;
/// La franja, en partes del ancho.
const GAP: f32 = 0.045;

struct Picture {
    dc: HDC,
    bmp: HBITMAP,
}

// Pasa de un hilo a otro, pero nunca lo usan los dos a la vez.
unsafe impl Send for Picture {}

impl Picture {
    fn new(w: i32, h: i32) -> Option<Self> {
        shell::dib(w, h).map(|(dc, bmp, _)| Self { dc, bmp })
    }

    fn take(&self, r: &RECT) {
        unsafe {
            let screen = GetDC(None);
            let _ = BitBlt(self.dc, 0, 0, r.right - r.left, r.bottom - r.top, Some(screen), r.left, r.top, SRCCOPY);
            ReleaseDC(None, screen);
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

pub struct Slide {
    hwnd: HWND,
    area: RECT,
    from: Picture,
    to: Picture,
    /// La que estaba delante: hasta que cambie, no hay a dónde ir.
    before: HWND,
    /// 1 si la otra entra por la derecha, -1 por la izquierda.
    way: f32,
    /// Lo que se espera a que la otra app se pinte.
    wait: Duration,
    born: Instant,
    start: Option<Instant>,
    /// Otra foto de la que entra, a medio camino: el dock ya se escondió y la app terminó de
    /// pintarse. En otro hilo, para no perder cuadros.
    again: Option<std::thread::JoinHandle<Option<Picture>>>,
    fresh: bool,
}

impl Drop for Slide {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Un resorte que frena sin rebotar, de 0 a 1.
fn spring(t: f32) -> f32 {
    let at = |t: f32| 1.0 - (1.0 + 14.0 * t) * (-14.0 * t).exp();
    (at(t.clamp(0.0, LONG)) / at(LONG)).min(1.0)
}

impl Slide {
    fn draw(&self, k: f32) {
        let (w, h) = (self.area.right - self.area.left, self.area.bottom - self.area.top);
        let gap = (w as f32 * GAP) as i32;
        let gone = ((w + gap) as f32 * k).round() as i32 * self.way as i32;
        let next = gone - (w + gap) * self.way as i32;
        unsafe {
            let dc = GetDC(Some(self.hwnd));
            let _ = BitBlt(dc, -gone, 0, w, h, Some(self.from.dc), 0, 0, SRCCOPY);
            let _ = BitBlt(dc, -next, 0, w, h, Some(self.to.dc), 0, 0, SRCCOPY);
            let _ = PatBlt(dc, if self.way > 0.0 { w - gone } else { -gone - gap }, 0, gap, h, BLACKNESS);
            let _ = GdiFlush();
            depura(dc, w, h, k, self.start);
            ReleaseDC(Some(self.hwnd), dc);
        }
    }
}

impl App {
    /// Lleva a esa ventana deslizando la pantalla. Si no se puede, la enfoca sin más.
    pub fn slide_to(&mut self, h: HWND) {
        if self.stage_bring(h) {
            return;
        }
        self.slide = self.slide_over(h);
        if self.slide.is_some() {
            self.stored.retain(|s| s.hwnd != h);
            shell::focus(h);
        } else {
            self.focus(h);
        }
    }

    fn slide_over(&mut self, h: HWND) -> Option<Slide> {
        let before = unsafe { GetForegroundWindow() };
        if !self.cfg.slide || !shell::animations_enabled() || self.fullscreen || before == h || shell::is_game(h) {
            return None;
        }
        // Como en el Mac, cada app tiene su lugar: se va hacia donde está en el dock.
        let place = |h: HWND| self.items.iter().position(|i| i.wins.contains(&h));
        let way = if place(h) >= place(before) { 1.0 } else { -1.0 };
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) }.ok().ok()?;
        let area = m.rcMonitor;
        let (w, hh) = (area.right - area.left, area.bottom - area.top);
        let (from, to) = (Picture::new(w, hh)?, Picture::new(w, hh)?);
        // La fila de iconos no sale en la foto.
        if self.switch.take().is_some_and(|s| s.seen()) {
            let _ = unsafe { DwmFlush().and_then(|_| DwmFlush()) };
        }
        from.take(&area);
        let hwnd = create_window(w!("DockitoGlass"), WS_EX_TRANSPARENT).ok()?;
        let wait = Duration::from_millis(if unsafe { IsIconic(h) }.as_bool() { 120 } else { 40 });
        let mut s = Slide { hwnd, area, from, to, before, way, wait, born: Instant::now(), start: None, again: None, fresh: false };
        unsafe {
            // Sin esto se retrataría a sí misma. Windows 10 antes de 2020 no lo sabe hacer: ahí no hay deslizamiento.
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).ok()?;
            // Se muestra ya pintada.
            let cloak = |on: bool| { let on = BOOL::from(on); DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&raw const on).cast(), 4) };
            cloak(true).ok()?;
            SetWindowPos(hwnd, Some(HWND_TOPMOST), area.left, area.top, w, hh, SWP_NOACTIVATE | SWP_SHOWWINDOW).ok()?;
            s.draw(0.0);
            let _ = DwmFlush();
            cloak(false).ok()?;
            let _ = DwmFlush();
        }
        s.born = Instant::now();
        Some(s)
    }

    /// Dibuja el cuadro actual. Devuelve si queda alguno.
    pub fn step_slide(&mut self) -> bool {
        let Some(s) = &mut self.slide else { return false };
        let Some(start) = s.start else {
            let moved = unsafe { GetForegroundWindow() } != s.before;
            if moved && s.born.elapsed() >= s.wait {
                s.to.take(&s.area);
                s.start = Some(Instant::now());
            } else if s.born.elapsed() > Duration::from_millis(500) {
                self.slide = None; // Windows no quiso cambiar.
            }
            return self.slide.is_some();
        };
        let t = start.elapsed().as_secs_f32();
        if s.again.is_none() && !s.fresh && t > LONG * 0.35 {
            let r = s.area;
            s.again = Some(std::thread::spawn(move || {
                let p = Picture::new(r.right - r.left, r.bottom - r.top)?;
                p.take(&r);
                Some(p)
            }));
        }
        if s.again.as_ref().is_some_and(|a| a.is_finished()) {
            s.fresh = true;
            if let Some(p) = s.again.take().and_then(|a| a.join().ok()).flatten() {
                s.to = p;
            }
        }
        s.draw(spring(t));
        if t >= LONG {
            self.slide = None;
        }
        self.slide.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_where_it_should() {
        assert_eq!((spring(0.0), spring(LONG), spring(9.0)), (0.0, 1.0, 1.0));
        // Medido en el Mac: a los 117 ms va por el 40 %, y a los 300 por el 92 %.
        assert!((spring(0.117) - 0.45).abs() < 0.08 && (spring(0.3) - 0.92).abs() < 0.04);
    }
}

fn depura(from: HDC, w: i32, h: i32, k: f32, start: Option<Instant>) {
    use std::io::Write;
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = shell::dir();
    let Ok(what) = fs::read_to_string(dir.join("desliza.txt")) else { return };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir.join("cuadros.txt")) { let _ = writeln!(f, "{} {k:.3}", start.map_or(-1, |s| s.elapsed().as_millis() as i32)); }
    if what.trim() != "fotos" { return; }
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n % 3 != 0 { return; }
    if let Some((dc, bmp, px)) = shell::dib(w, h) { unsafe {
        let _ = BitBlt(dc, 0, 0, w, h, Some(from), 0, 0, SRCCOPY); let _ = GdiFlush();
        let _ = fs::write(dir.join(format!("cuadro-{n:03}.bmp")), Photo::new(std::slice::from_raw_parts(px, (w * h) as usize), w, h, (0.0, 0.0), 3).bmp());
        let _ = DeleteDC(dc); let _ = DeleteObject(bmp.into());
    } }
}
