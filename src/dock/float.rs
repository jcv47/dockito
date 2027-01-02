//! Ventana flotante: cualquier ventana, en pequeño, viva y siempre encima, como la imagen en imagen del Mac.
//! Es la miniatura de Windows (la misma de `glance`): no se copia nada ni se toca la app, así que gasta lo mismo
//! que una miniatura de la barra de tareas. Se arrastra a donde sea, la rueda la agranda o la achica, el doble clic
//! lleva a la ventana de verdad y el clic derecho la cierra. Si la ventana se cierra, la flotante también.
//! Una ventana minimizada no se ve: Windows no dibuja lo que está minimizado.

use super::*;
use windows::Win32::Graphics::Dwm::*;

/// Ancho con que sale, y lo más chica y lo más grande que se deja.
const WIDE: f32 = 360.0;
const LEAST: f32 = 200.0;
const MOST: f32 = 1000.0;

struct Float {
    me: HWND,
    src: HWND,
    thumb: isize,
    /// Alto entre ancho de la ventana de verdad.
    ratio: f32,
}

thread_local! {
    static ALL: RefCell<Vec<Float>> = const { RefCell::new(vec![]) };
}

/// Lo que mide la ventana de verdad, alto entre ancho.
fn ratio(thumb: isize) -> f32 {
    let s = unsafe { DwmQueryThumbnailSourceSize(thumb) }.unwrap_or_default();
    if s.cx > 0 && s.cy > 0 { (s.cy as f32 / s.cx as f32).clamp(0.2, 4.0) } else { 9.0 / 16.0 }
}

/// Lo que Windows deja libre en la pantalla de esa ventana.
fn work(h: HWND) -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) };
    mi.rcWork
}

/// La miniatura llena la flotante.
fn fill(thumb: isize, me: HWND) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(me, &mut r) };
    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_SOURCECLIENTAREAONLY | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, fSourceClientAreaOnly: true.into(), fVisible: true.into(), opacity: 255, ..Default::default() };
    let _ = unsafe { DwmUpdateThumbnailProperties(thumb, &p) };
}

/// Saca `src` en una flotante, abajo a la derecha de su pantalla. Si ya estaba, solo la trae al frente.
pub fn open(src: HWND, dpi: f32) {
    if let Some(me) = ALL.with_borrow(|a| a.iter().find(|f| f.src == src).map(|f| f.me)) {
        let _ = unsafe { SetWindowPos(me, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        return;
    }
    let Ok(me) = create_window(w!("DockitoFlotante"), WINDOW_EX_STYLE(0)) else { return };
    let Ok(thumb) = (unsafe { DwmRegisterThumbnail(me, src) }) else {
        let _ = unsafe { DestroyWindow(me) };
        return;
    };
    let ratio = ratio(thumb);
    let work = work(src);
    let (w, h) = ((WIDE * dpi) as i32, (WIDE * dpi * ratio) as i32);
    // Sobre el dock, que no es parte de lo que Windows deja libre.
    let (x, y) = (work.right - w - (24.0 * dpi) as i32, work.bottom - h - (110.0 * dpi) as i32);
    unsafe {
        // En Windows 11, con las esquinas redondas de las demás ventanas.
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(me, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        let _ = SetWindowPos(me, Some(HWND_TOPMOST), x, y.max(work.top), w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        SetTimer(Some(me), 1, 1000, None);
    }
    fill(thumb, me);
    ALL.with_borrow_mut(|a| a.push(Float { me, src, thumb, ratio }));
}

/// Los mensajes de una flotante. Nada de esto pasa por el dock.
pub fn event(me: HWND, msg: u32, wp: WPARAM) -> Option<LRESULT> {
    let found = ALL.with_borrow(|a| a.iter().find(|f| f.me == me).map(|f| (f.src, f.thumb, f.ratio)));
    match msg {
        // Se agarra de cualquier parte.
        WM_NCHITTEST => Some(LRESULT(HTCAPTION as isize)),
        WM_NCLBUTTONDBLCLK => {
            if let Some((src, ..)) = found {
                shell::focus(src);
            }
            Some(LRESULT(0))
        }
        WM_NCRBUTTONUP => {
            let _ = unsafe { DestroyWindow(me) };
            Some(LRESULT(0))
        }
        WM_MOUSEWHEEL => {
            let (_, thumb, ratio) = found?;
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(me, &mut r) };
            let dpi = unsafe { GetDpiForWindow(me) } as f32 / 96.0;
            let k = if (wp.0 >> 16) as i16 > 0 { 1.1 } else { 1.0 / 1.1 };
            let w = ((r.right - r.left) as f32 * k).clamp(LEAST * dpi, MOST * dpi);
            let h = w * ratio;
            // Crece desde la esquina de abajo a la derecha hacia arriba y a la izquierda, que es donde suele haber sitio,
            // sin pasarse del borde de la pantalla.
            let work = work(me);
            let _ = unsafe { SetWindowPos(me, None, (r.right - w as i32).max(work.left), (r.bottom - h as i32).max(work.top), w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE) };
            fill(thumb, me);
            Some(LRESULT(0))
        }
        WM_TIMER => {
            let (src, thumb, old) = found?;
            if !unsafe { IsWindow(Some(src)) }.as_bool() {
                let _ = unsafe { DestroyWindow(me) };
                return Some(LRESULT(0));
            }
            // La ventana de verdad cambió de forma: la flotante también, con el mismo ancho.
            let now = ratio(thumb);
            if (now - old).abs() > 0.01 {
                ALL.with_borrow_mut(|a| a.iter_mut().filter(|f| f.me == me).for_each(|f| f.ratio = now));
                let mut r = RECT::default();
                let _ = unsafe { GetWindowRect(me, &mut r) };
                let h = ((r.right - r.left) as f32 * now) as i32;
                let _ = unsafe { SetWindowPos(me, None, r.left, r.bottom - h, r.right - r.left, h, SWP_NOZORDER | SWP_NOACTIVATE) };
                fill(thumb, me);
            }
            Some(LRESULT(0))
        }
        // Lo que la miniatura no tapa, negro.
        WM_PAINT => unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(me, &mut ps);
            FillRect(dc, &ps.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            let _ = EndPaint(me, &ps);
            Some(LRESULT(0))
        },
        WM_DESTROY => {
            if let Some((_, thumb, _)) = found {
                let _ = unsafe { DwmUnregisterThumbnail(thumb) };
            }
            ALL.with_borrow_mut(|a| a.retain(|f| f.me != me));
            None
        }
        _ => None,
    }
}
