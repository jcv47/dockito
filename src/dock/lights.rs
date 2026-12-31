//! El semáforo del Mac en las ventanas de las demás apps. Nada se mete en ellas ni se les cambia: es un
//! parche del color de su barra, dibujado justo encima de los tres botones de Windows, y los clics lo
//! atraviesan. Quien los recibe es el botón de siempre: por eso van en su mismo sitio y orden.

use super::{settings::*, top::Pane, *};
use windows::Win32::{Graphics::Dwm::*, UI::Accessibility::*};

const DOT: f32 = 13.0;
/// Lo que tarda una ventana en pintarse como la de delante, o como una de atrás.
const SETTLE: Duration = Duration::from_millis(140);

struct Light {
    win: HWND,
    pane: Pane,
    at: RECT,
    /// Lo que contestó la ventana, y para qué medidas suyas vale.
    known: Option<Known>,
    /// Una columna de su barra, al lado de los botones: así el parche sigue sus rayas y degradados.
    strip: Vec<u32>,
    front: bool,
    drawn: bool,
}

#[derive(Default)]
pub struct Lights {
    all: Vec<Light>,
    /// Los avisos de que se mueve la de delante, y de qué hilo.
    hook: Option<(HWINEVENTHOOK, u32)>,
    check: Option<Instant>,
    looked: Option<Instant>,
    /// Acaba de cambiar: hay apps que tardan en pintarse, así que se mira otra vez pronto.
    soon: bool,
    /// Mientras se mueve, lo que hay en la pantalla va un paso atrás: no se mira.
    moved: Option<Instant>,
}

impl Drop for Lights {
    fn drop(&mut self) {
        self.unhook();
    }
}

impl Lights {
    fn unhook(&mut self) {
        if let Some((h, _)) = self.hook.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
}

/// Los lados son distancias a la esquina de arriba a la derecha de la ventana: al estirarla no cambian.
#[derive(Clone, Copy)]
struct Known {
    of: (RECT, bool),
    real: RECT,
}

/// Dónde tiene los tres botones esa ventana, en la pantalla. Si no contesta dónde, los dibuja a su
/// manera, como Steam, que tiene cuatro y más angostos: encima de ellos el semáforo engañaría.
fn buttons(h: HWND, known: &mut Option<Known>) -> Option<RECT> {
    let (mut b, mut w) = (RECT::default(), RECT::default());
    unsafe {
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        // Con uno de los dos, Windows dibuja los tres y apaga el otro; sin ninguno, solo cerrar.
        if IsIconic(h).as_bool() || [WS_CAPTION, WS_SYSMENU].iter().any(|s| style & s.0 != s.0) || style & (WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0 == 0 {
            return None;
        }
        DwmGetWindowAttribute(h, DWMWA_CAPTION_BUTTON_BOUNDS, (&raw mut b).cast(), size_of::<RECT>() as u32).ok()?;
        GetWindowRect(h, &mut w).ok()?;
    }
    let r = RECT { left: w.left + b.left, top: w.top + b.top, right: w.left + b.right, bottom: w.top + b.bottom };
    if !sane(&r, &w) {
        return None;
    }
    // Eso es lo que Windows supone. Los navegadores dibujan los suyos, y maximizados los ponen más abajo y más altos.
    let shift = |r: &RECT, x: i32, y: i32| RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y };
    let of = (shift(&r, -w.right, -w.top), unsafe { IsZoomed(h) }.as_bool());
    let k = match known.filter(|k| k.of == of) {
        Some(k) => k,
        None => {
            let mut r = RECT { top: r.top.max(ceiling(h, of.1)), ..r };
            let explorer = shell::windows_11() && shell::class_is(h, w!("CabinetWClass"));
            if explorer {
                // ponytail: el Explorador de Windows 11 no contesta, y sus botones miden 36 y no 30. Medido a 100, 125 y 150 %.
                r.bottom += 6 * unsafe { GetDpiForWindow(h) } as i32 / 96;
            }
            // Con la barra que pone Windows no hay nada que preguntar.
            let mut inner = POINT::default();
            let usual = unsafe { ClientToScreen(h, &mut inner) }.as_bool() && inner.y >= r.bottom - 2;
            Known { of, real: shift(&if usual { r } else { asked(h, &r).or(explorer.then_some(r))? }, -w.right, -w.top) }
        }
    };
    *known = Some(k);
    Some(shift(&k.real, w.right, w.top))
}

/// Maximizada, la ventana se sale un poco de la pantalla por arriba: desde dónde se ve.
fn ceiling(h: HWND, zoomed: bool) -> i32 {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if zoomed && unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool() { mi.rcWork.top } else { i32::MIN }
}

/// Le pregunta a la ventana qué hay en cada punto, como hace Windows con el mouse.
fn asked(h: HWND, b: &RECT) -> Option<RECT> {
    let hit = |h: HWND, x: i32, y: i32| {
        let mut r = 0;
        let at = LPARAM(((y & 0xffff) << 16 | (x & 0xffff)) as isize);
        // ponytail: 30 ms por pregunta; a una ventana ocupada se le vuelve a preguntar en la próxima vuelta.
        let ok = unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), at, SMTO_ABORTIFHUNG | SMTO_BLOCK, 30, Some(&mut r)) }.0 != 0;
        ok && [HTMINBUTTON, HTMAXBUTTON, HTCLOSE].contains(&(r as u32))
    };
    let (bw, bh) = (b.right - b.left, b.bottom - b.top);
    let (x, y) = (b.right - bw / 6, b.top + bh / 2);
    // Algunas apps nuevas de Windows 11 tienen los tres en una ventanita suya.
    let mut own = RECT::default();
    let child = unsafe { WindowFromPoint(POINT { x, y }) };
    if child != h && unsafe { GetAncestor(child, GA_ROOT) == h && GetWindowRect(child, &mut own).is_ok() } {
        let (cw, ch) = (own.right - own.left, own.bottom - own.top);
        if cw * 4 >= bw * 3 && cw * 2 <= bw * 3 && ch >= bh / 2 && ch <= bh * 2 {
            return Some(RECT { top: own.top.max(b.top), ..own });
        }
    }
    // En la Terminal contesta una ventana de adentro, la que recibe el mouse.
    let to = if unsafe { GetAncestor(child, GA_ROOT) } == h { child } else { h };
    let to = [h, to].into_iter().find(|t| hit(*t, x, y))?;
    let hit = |x: i32, y: i32| hit(to, x, y);
    let left = reach(x, b.left - bw / 3, |x| hit(x, y));
    let r = RECT { left, top: b.top, right: reach(x, b.right + bh, |x| hit(x, y)) + 1, bottom: reach(y, y + 2 * bh, |y| hit(x, y)) + 1 };
    ((r.right - r.left) * 4 >= bw * 3 && r.bottom - r.top >= 16).then_some(r)
}

/// Lo más lejos que llega `ok` yendo de `from`, donde sí, hacia `to`.
fn reach(from: i32, to: i32, ok: impl Fn(i32) -> bool) -> i32 {
    let (mut yes, mut no) = (from, to);
    while (no - yes).abs() > 1 {
        let mid = (yes + no) / 2;
        if ok(mid) { yes = mid } else { no = mid }
    }
    yes
}

/// Tres botones de tamaño normal, arriba y a la derecha.
fn sane(b: &RECT, w: &RECT) -> bool {
    let (bw, bh) = (b.right - b.left, b.bottom - b.top);
    bh >= 16 && bh <= 120 && bw >= bh * 2 && bw <= bh * 8 && b.left > w.left && b.right <= w.right && w.right - b.right < bw && b.top - w.top < bh
}

/// La columna más pareja de las que se miraron: la que no tiene un trozo del título ni de otro botón.
fn plain(px: &[u32], w: usize, h: usize) -> Vec<u32> {
    let column = |x: usize| (0..h).map(move |y| px[y * w + x] | 0xff000000);
    let far = |a: u32, b: u32| [16, 8, 0].iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).sum::<u32>();
    let jumps = |x: usize| column(x).zip(column(x).skip(1)).map(|(a, b)| far(a, b)).sum::<u32>();
    (0..w).min_by_key(|&x| jumps(x)).map(|x| column(x).collect()).unwrap_or_default()
}

/// Se mueve o cambia de tamaño: su semáforo va con ella, sin esperar al resto del dock.
unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && child == 0 {
        QUEUE.with_borrow_mut(|q| if !q.iter().any(|e| matches!(e, Ev::Moved(w) if *w == h)) { q.push(Ev::Moved(h)) });
        let _ = unsafe { PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)) };
    }
}

impl App {
    /// Cambiaron las ventanas o cuál está delante.
    pub fn sync_lights(&mut self) {
        let on = self.cfg.lights && !self.fullscreen && self.game.is_none();
        if !on {
            self.lights = Lights::default();
            return;
        }
        let front = unsafe { GetForegroundWindow() };
        let mut changed = false;
        let wins: Vec<HWND> = shell::windows().into_iter().filter(|&h| !self.dull(h)).collect();
        self.lights.all.retain(|l| wins.contains(&l.win));
        for win in wins {
            let mut known = self.lights.all.iter().find(|l| l.win == win).and_then(|l| l.known);
            let Some(at) = buttons(win, &mut known) else {
                self.lights.all.retain(|l| l.win != win);
                continue;
            };
            let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
            match self.lights.all.iter_mut().find(|l| l.win == win && size(&l.at) == size(&at)) {
                Some(l) => {
                    l.known = known;
                    if l.front != (win == front) || !l.drawn {
                        (l.front, l.drawn, changed) = (win == front, false, true);
                    }
                }
                None => {
                    self.lights.all.retain(|l| l.win != win);
                    let Some(pane) = Pane::new(w!("DockitoGlass"), size(&at).0 as f32, size(&at).1 as f32) else { continue };
                    // Los clics la atraviesan.
                    unsafe { SetWindowLongW(pane.hwnd, GWL_EXSTYLE, GetWindowLongW(pane.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as i32) };
                    changed = true;
                    self.lights.all.push(Light { win, pane, at, known, strip: vec![], front: win == front, drawn: false });
                }
            }
            self.follow(win);
        }
        if changed {
            self.lights.check = Some(Instant::now());
        } else if self.lights.check.is_none() && self.lights.looked.is_none_or(|t| t.elapsed().as_secs() >= if self.lights.soon { 1 } else { 4 }) && self.lights.moved.is_none_or(|t| t.elapsed() > SETTLE) {
            self.look_lights();
        }
        // Solo la de delante se arrastra: escuchar a todas despertaría al dock sin parar.
        let thread = unsafe { GetWindowThreadProcessId(front, None) };
        if self.lights.hook.map(|h| h.1) != Some(thread) {
            self.lights.unhook();
            if thread != 0 && self.lights.all.iter().any(|l| l.win == front) {
                let h = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), 0, thread, WINEVENT_OUTOFCONTEXT) };
                self.lights.hook = Some((h, thread));
            }
        }
    }

    /// Las apps que se dejaron con sus botones.
    fn dull(&self, h: HWND) -> bool {
        // Finder ya trae el suyo.
        shell::class_is(h, w!("DockitoFinder")) || shell::class_is(h, w!("DockitoAjustes")) || self.app_path(h).is_some_and(|p| self.cfg.unlit.iter().any(|u| u.eq_ignore_ascii_case(p)))
    }

    pub fn app_path(&self, h: HWND) -> Option<&str> {
        self.owners.get(&(h.0 as isize))?.as_deref()
    }

    /// Pone el semáforo donde está ahora su ventana, y justo por encima de ella.
    pub fn follow(&mut self, h: HWND) {
        let Some(l) = self.lights.all.iter_mut().find(|l| l.win == h) else { return };
        let Some(at) = buttons(h, &mut l.known) else {
            let _ = unsafe { ShowWindow(l.pane.hwnd, SW_HIDE) };
            return;
        };
        if (at.right - at.left, at.bottom - at.top) != (l.at.right - l.at.left, l.at.bottom - l.at.top) {
            return self.sync_lights();
        }
        if at != l.at {
            let now = Instant::now();
            self.lights.moved = Some(now);
            self.lights.check = self.lights.check.map(|_| now);
        }
        l.at = at;
        unsafe {
            let over = GetWindow(h, GW_HWNDPREV).unwrap_or_default();
            if over != l.pane.hwnd {
                let top = |h: HWND| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                let after = if top(h) { HWND_TOPMOST } else if over.is_invalid() || top(over) { HWND_NOTOPMOST } else { over };
                let _ = SetWindowPos(l.pane.hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            let _ = SetWindowPos(l.pane.hwnd, None, at.left, at.top, 0, 0, SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE | if l.strip.is_empty() { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW });
        }
    }

    /// Mira el color de la barra cuando la ventana ya se pintó, y dibuja.
    pub fn step_lights(&mut self) -> bool {
        let Some(since) = self.lights.check else { return false };
        if since.elapsed() < SETTLE {
            return true;
        }
        self.lights.check = None;
        self.look_lights();
        self.lights.soon = true;
        false
    }

    /// Con un pequeño cambio de color de la app, el parche cambia con ella.
    pub fn look_lights(&mut self) {
        let d = self.dpi;
        self.lights.looked = Some(Instant::now());
        self.lights.soon = false;
        for l in &mut self.lights.all {
            // Las de atrás no cambian de color solas.
            if l.drawn && !l.front {
                continue;
            }
            let (w, h) = (l.at.right - l.at.left, l.at.bottom - l.at.top);
            // Tapada por otra, se vería el color de esa otra.
            let mid = POINT { x: l.at.left - 3, y: l.at.top + h / 2 };
            if unsafe { GetAncestor(WindowFromPoint(mid), GA_ROOT) } != l.win {
                continue;
            }
            let Some(px) = shell::seen(POINT { x: l.at.left - 6, y: l.at.top }, SIZE { cx: 5, cy: h }) else { continue };
            let strip = plain(&px, 5, h as usize);
            if l.drawn && strip == l.strip {
                continue;
            }
            (l.strip, l.drawn) = (strip, true);
            let (strip, front, zoomed) = (&l.strip, l.front, unsafe { IsZoomed(l.win) }.as_bool());
            let style = unsafe { GetWindowLongW(l.win, GWL_STYLE) } as u32;
            let can = [style & WS_MINIMIZEBOX.0 != 0, style & WS_MAXIMIZEBOX.0 != 0, true];
            l.pane.paint(&self.cfg, d, &mut self.light_texts, 0, POINT { x: l.at.left, y: l.at.top }, i32::MAX, |ui| patch(ui, (w, h), strip, front, zoomed, can));
        }
    }
}

fn patch(ui: &mut Ui, (w, h): (i32, i32), strip: &[u32], front: bool, zoomed: bool, can: [bool; 3]) {
    // La esquina redonda de Windows 11: fuera de ella no hay ventana.
    let round = if zoomed || !shell::windows_11() { 0.0 } else { 9.0 * ui.s };
    // Su borde de un píxel se queda a la vista.
    let edge = !zoomed as i32;
    for y in edge..h {
        for x in 0..w - edge {
            let (dx, dy) = ((x as f32 + 0.5 - ((w - edge) as f32 - round)).max(0.0), (round + (edge - y) as f32 - 0.5).max(0.0));
            let a = (round + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let a = if dx > 0.0 && dy > 0.0 { a } else { 1.0 };
            let c = strip[y as usize];
            ui.c.px[(y * w + x) as usize] = ((a * 255.0) as u32) << 24 | [16, 8, 0].iter().map(|s| (((c >> s & 255) as f32 * a) as u32) << s).sum::<u32>();
        }
    }
    let (w, h) = (w as f32 / ui.s, h as f32 / ui.s);
    let dark = strip[strip.len() / 2] & 0xff00 < 0x8000;
    for (i, (rgb, sign)) in [(0xfebc2e, "\u{e921}"), (0x28c840, if zoomed { "\u{e923}" } else { "\u{e922}" }), (0xff5f57, "\u{e8bb}")].into_iter().enumerate() {
        let (x, y) = (w * (i as f32 + 0.5) / 3.0, h / 2.0);
        let front = front && can[i];
        let rgb = if front { rgb } else if dark { 0x5a5a5e } else { 0xc8c8cc };
        ui.fill(x - DOT / 2.0, y - DOT / 2.0, DOT, DOT, DOT / 2.0, rgb, 1.0);
        if front {
            ui.text(sign, x, y, 0.5, 6.5, 700, mixed(rgb, 0x000000, 0.55));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_normal_buttons() {
        let w = RECT { left: 100, top: 100, right: 900, bottom: 700 };
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert!(sane(&r(754, 101, 892, 131), &w));
        assert!(!sane(&r(100, 100, 100, 100), &w));
        assert!(!sane(&r(754, 400, 892, 430), &w));
        assert!(!sane(&r(100, 100, 900, 131), &w));
    }

    #[test]
    fn reaches_the_last_that_says_yes() {
        assert_eq!(reach(10, 90, |v| v < 48), 47);
        assert_eq!(reach(100, 20, |v| v >= 55), 55);
        assert_eq!(reach(10, 11, |_| true), 10);
    }

    #[test]
    fn the_plain_column_wins() {
        let (w, h) = (3, 4);
        let mut px = vec![0xfff0f0f0; w * h];
        px[4] = 0xff000000;
        px[w + 2] = 0xff202020;
        assert_eq!(plain(&px, w, h), vec![0xfff0f0f0; h]);
    }
}
