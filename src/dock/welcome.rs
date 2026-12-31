//! La bienvenida: al entrar a Windows y al desbloquear, tu fondo desenfocado con tu foto y un saludo, que se
//! deshace y deja ver el escritorio. La pantalla de bloqueo sigue siendo la de Windows: esto va después,
//! no recibe clics ni teclas y se quita solo aunque Windows no avise.

use super::{top::Pane, *};
use crate::{media, pc};
use windows::Win32::System::RemoteDesktop::*;

/// Lo que se queda antes de irse, al entrar y al desbloquear, y lo que tarda en irse.
const LOGIN: f32 = 1.5;
const UNLOCK: f32 = 0.55;
const LEAVE: f32 = 0.5;

pub struct Welcome {
    pane: Pane,
    at: POINT,
    /// Cuándo empieza a irse; nada mientras el PC siga bloqueado.
    go: Option<Instant>,
    born: Instant,
}

/// Lo que dice Windows, por si el aviso de desbloqueo no llega.
fn locked() -> bool {
    unsafe {
        let (mut p, mut n) = (PWSTR::null(), 0);
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).is_err() || p.is_null() {
            return false;
        }
        let i = &*p.0.cast::<WTSINFOEXW>();
        let locked = i.Level == 1 && i.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(p.0.cast());
        locked
    }
}

fn greeting(hour: i64) -> &'static str {
    match hour {
        5..12 => tr("Buenos días", "Good morning"),
        12..19 => tr("Buenas tardes", "Good afternoon"),
        _ => tr("Buenas noches", "Good evening"),
    }
}

/// Que Windows avise al bloquear y desbloquear.
pub fn listen(h: HWND) {
    let _ = unsafe { WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION) };
}

impl App {
    /// Al arrancar con Windows. Si ya hay una app delante, llegó tarde: no se le pone encima.
    pub fn welcome_login(&mut self) {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_invalid() || ["Progman", "WorkerW", "Shell_TrayWnd", "Dockito"].iter().any(|c| shell::class_is(fg, PCWSTR(HSTRING::from(*c).as_ptr()))) {
            self.new_welcome(Some(LOGIN));
        }
    }

    /// Windows avisó que se bloqueó o se desbloqueó.
    pub fn session(&mut self, what: u32) {
        match what {
            // Se deja lista mientras no se ve: al volver ya está puesta.
            WTS_SESSION_LOCK => self.new_welcome(None),
            WTS_SESSION_UNLOCK => self.leave_welcome(),
            _ => {}
        }
    }

    fn leave_welcome(&mut self) {
        if let Some(w) = self.welcome.as_mut().filter(|w| w.go.is_none()) {
            w.go = Some(Instant::now() + Duration::from_secs_f32(UNLOCK));
        }
    }

    /// ponytail: solo en la pantalla principal; en las demás se ve el escritorio.
    fn new_welcome(&mut self, stay: Option<f32>) {
        if !self.cfg.welcome || self.fullscreen || self.game.is_some() {
            return;
        }
        let r = Self::screen();
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let Some(mut pane) = Pane::new(w!("DockitoGlass"), w as f32, h as f32) else { return };
        unsafe { SetWindowLongW(pane.hwnd, GWL_EXSTYLE, GetWindowLongW(pane.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as i32) };
        // Que Windows no la tome por un juego a pantalla completa.
        stage::polite(pane.hwnd);
        let full = Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 };
        // Desenfocada no hace falta grande.
        let photo = media::picture(&pc::current_wallpaper(), (w as u32 / 4, h as u32 / 4), true).ok().map(|s| Photo::new(&s.px, s.w, s.h, (0.0, 0.0), 1).fit(full).blurred(40.0 * h as f32 / 1080.0));
        let s = (h as f32 / 1080.0).min(w as f32 / 1100.0);
        let (name, face) = shell::user((132.0 * s) as i32);
        let name = name.split_whitespace().next().unwrap_or_default().to_string();
        let hello = greeting(shell::minute().rem_euclid(1440) / 60);
        let hello = if name.is_empty() { hello.to_string() } else { format!("{hello}, {name}") };
        let date = shell::clock().1;
        let at = POINT { x: r.left, y: r.top };
        pane.paint(&self.cfg, s, &mut Default::default(), 0xffffff, at, i32::MAX, |ui| {
            ui.c.px.fill(0xff16161c);
            if let Some(p) = &photo {
                ui.c.placed(full, p, 0.0);
            }
            ui.c.rrect(full, 0.0, 0x000000, 0.28, 0.0);
            let (mid, y) = (w as f32 / s / 2.0, h as f32 / s * 0.44);
            if let Some(f) = &face {
                ui.c.image(f, Rect { x: (mid - 66.0) * s, y: (y - 150.0) * s, w: 132.0 * s, h: 132.0 * s }, 1.0);
            }
            ui.text(&hello, mid, y + 26.0, 0.5, 44.0, 600, 0xffffff);
            ui.text(&date, mid, y + 72.0, 0.5, 19.0, 400, 0xe6e6ea);
        });
        let go = stay.map(|s| Instant::now() + Duration::from_secs_f32(s));
        self.welcome = Some(Welcome { pane, at, go, born: Instant::now() });
    }

    pub fn step_welcome(&mut self) -> bool {
        let Some(w) = &mut self.welcome else { return false };
        let Some(go) = w.go else { return false };
        let t = Instant::now().saturating_duration_since(go).as_secs_f32() / LEAVE;
        if t >= 1.0 {
            self.welcome = None;
            return false;
        }
        if t > 0.0 {
            w.pane.alpha = 1.0 - t * t * (3.0 - 2.0 * t);
            w.pane.show(w.at, i32::MAX);
        }
        true
    }

    /// Cada segundo: si el PC ya no está bloqueado, no se queda puesta.
    pub fn tick_welcome(&mut self) {
        if self.welcome.as_ref().is_some_and(|w| w.go.is_none() && w.born.elapsed() > Duration::from_secs(3)) && !locked() {
            self.leave_welcome();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_greets_by_the_hour() {
        let g = |h| super::greeting(h);
        assert_eq!((g(5), g(11)), (g(6), g(6)));
        assert_eq!((g(12), g(18)), (g(15), g(15)));
        assert_eq!((g(19), g(4), g(0)), (g(23), g(23), g(23)));
        assert!(g(6) != g(15) && g(15) != g(23));
    }
}
