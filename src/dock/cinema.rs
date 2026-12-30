//! El reproductor de video (`--video archivo`): la imagen llena la ventana y los controles son de
//! cristal, encima, con lo que hay detrás borroso. Descifra el motor de video de Windows, así que
//! lee lo mismo que él. Vive en su propio proceso: el dock no carga con nada.

use super::{settings::*, top::{loud, Pane}, *};
use crate::{film::{Edit, Job, Now}, live::{engine, WM_BAD, WM_READY}};
use windows::Win32::{
    Graphics::{Dwm::DwmExtendFrameIntoClientArea, Gdi::*},
    Media::MediaFoundation::*,
    System::Power::*,
    UI::Controls::MARGINS,
};

pub const TYPES: [&str; 10] = ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "mpg", "mpeg", "3gp"];
const BAR: (f32, f32) = (620.0, 84.0);
const HEAD: (f32, f32) = (460.0, 38.0);
const EDGE: f32 = 16.0;
/// De qué tan lejos se agarra una punta.
const GRIP: f32 = 14.0;
/// Sin mover el mouse este rato, los controles se van.
const REST: Duration = Duration::from_millis(2400);
const SPEEDS: [f64; 6] = [1.0, 1.25, 1.5, 2.0, 0.5, 0.75];
const WHITE: u32 = 0xf5f5f7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cut {
    Menu,
    Mute,
    Turn,
    Cancel,
    Save,
    /// La barrita con las dos puntas.
    Ends,
}

/// Lo que se arrastra.
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Time,
    Volume,
    From,
    To,
}

thread_local! {
    static CINEMA: RefCell<Option<Cinema>> = const { RefCell::new(None) };
    static MAIL: RefCell<Vec<(HWND, u32, WPARAM, LPARAM)>> = const { RefCell::new(vec![]) };
}

struct Cinema {
    hwnd: HWND,
    /// Donde se ve el video. Aparte y a su medida: Windows siempre llena la ventana entera, y lo estiraría.
    screen: HWND,
    film: Option<IMFMediaEngineEx>,
    path: String,
    cfg: Config,
    s: f32,
    texts: Texts,
    /// Los controles de abajo y la pastilla de arriba, cada una con su vidrio.
    bar: Pane,
    head: Pane,
    glass: Vec<Glass>,
    alpha: f32,
    moved: Instant,
    mouse: POINT,
    press: Option<POINT>,
    slide: Option<(Grip, Rect)>,
    edit: Option<Edit>,
    job: Option<Job>,
    /// Lo que se contesta, un momento, en lugar del nombre.
    said: Option<(String, Instant)>,
    speed: usize,
    pinned: bool,
    /// Cómo estaba antes de llenar la pantalla.
    full: Option<WINDOWPLACEMENT>,
    bad: bool,
    shown: bool,
    awake: bool,
}

/// El cuadro del video dentro de la ventana, sin deformarlo.
fn fit((vw, vh): (f32, f32), (w, h): (f32, f32)) -> Rect {
    let k = (w / vw.max(1.0)).min(h / vh.max(1.0));
    let (fw, fh) = (vw * k, vh * k);
    Rect { x: (w - fw) / 2.0, y: (h - fh) / 2.0, w: fw, h: fh }
}

fn clock(s: f64) -> String {
    let s = if s.is_finite() { s.max(0.0) as u64 } else { 0 };
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn at(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

pub fn run(path: Option<String>) {
    let Some(path) = path.or_else(|| shell::pick_file(None, shell::Pick::Video)) else { return };
    if open(path).is_none() {
        return;
    }
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            pump();
        }
    }
    // Soltar el motor puede tardar; el proceso se acaba igual.
    CINEMA.take();
}

fn open(path: String) -> Option<()> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let icon = LoadIconW(Some(inst), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default();
        let class = w!("DockitoVideo");
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, hIcon: icon, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), hCursor: LoadCursorW(None, IDC_ARROW).ok()?, ..Default::default() });
        // Registrada aquí primero: sus mensajes llegan a esta ventana y no a los del dock.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("DockitoMando"), hCursor: LoadCursorW(None, IDC_ARROW).ok()?, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(screen), hInstance: inst, lpszClassName: w!("DockitoPantalla"), ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_ACCEPTFILES, class, w!("Dockito"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 960, 560, None, None, Some(inst), None).ok()?;
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let screen = CreateWindowExW(WINDOW_EX_STYLE(0), w!("DockitoPantalla"), None, WS_CHILD | WS_VISIBLE, 0, 0, 1, 1, Some(hwnd), None, Some(inst), None).ok()?;
        let s = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        let bar = Pane::new(w!("DockitoMando"), BAR.0 * s, BAR.1 * s)?;
        let head = Pane::new(w!("DockitoMando"), HEAD.0 * s, HEAD.1 * s)?;
        let cfg = shell::config();
        // Solo si lo encendió: en algunos equipos ese desenfoque de Windows sale negro.
        let glass: Vec<Glass> = if cfg.blur { (0..2).map_while(|_| Glass::new().ok()).collect() } else { vec![] };
        // De la ventana: siempre encima de ella y se esconden con ella, sin tapar a las demás apps.
        for h in glass.iter().map(|g| g.hwnd).chain([bar.hwnd, head.hwnd]) {
            SetWindowLongPtrW(h, GWLP_HWNDPARENT, hwnd.0 as isize);
            let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let mut c = Cinema {
            hwnd, screen, film: None, path: String::new(), cfg, s, texts: Texts::new(), bar, head, glass, alpha: 0.0, moved: Instant::now(), mouse: POINT::default(), press: None, slide: None, edit: None, job: None, said: None, speed: 0,
            pinned: false, full: None, bad: false, shown: false, awake: false,
        };
        c.play(path);
        CINEMA.set(Some(c));
        SetTimer(Some(hwnd), 1, 16, None);
    }
    Some(())
}

/// Atiende lo que llegó. Llamar a Windows desde ahí puede traer más: espera su turno.
fn pump() {
    loop {
        let mail = MAIL.take();
        if mail.is_empty() {
            return;
        }
        let mut mail = mail.into_iter();
        let done = CINEMA.with(|c| {
            let Ok(mut c) = c.try_borrow_mut() else { return false };
            if let Some(c) = &mut *c {
                mail.by_ref().for_each(|(h, msg, wp, lp)| c.handle(h, msg, wp, lp));
            }
            true
        });
        if !done {
            // Quien lo tiene ocupado los recogerá al terminar.
            return MAIL.with_borrow_mut(|m| { let new = std::mem::take(m); m.extend(mail); m.extend(new); });
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let main = shell::class_is(h, w!("DockitoVideo"));
    let mail = |out: LRESULT| {
        MAIL.with_borrow_mut(|m| m.push((h, msg, wp, lp)));
        // Al mover o estirar, Windows no vuelve al ciclo de `run`.
        pump();
        out
    };
    unsafe {
        match msg {
            WM_NCCALCSIZE if main && wp.0 != 0 => {
                // A pantalla completa no tiene bordes que quitar.
                if GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 { LRESULT(0) } else { finder::frame(h, wp, lp) }
            }
            WM_NCHITTEST if main && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 => finder::grip(h, wp, lp, GetDpiForWindow(h) as i32 / 2, |_| false),
            WM_MOUSEACTIVATE if !main => LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                track_leave(h);
                mail(LRESULT(0))
            }
            WM_SETCURSOR if main && lp.0 as u32 & 0xffff == HTCLIENT && hidden() => {
                SetCursor(None);
                LRESULT(1)
            }
            WM_DROPFILES if main => {
                if let Some(f) = dropped(wp).first() {
                    // El de antes se cierra con su ventana.
                    let _ = std::env::current_exe().and_then(|me| std::process::Command::new(me).arg("--video").arg(f).spawn());
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            WM_CLOSE if main => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_MOVE | WM_SIZE | WM_NCMOUSEMOVE if main => {
                let r = DefWindowProcW(h, msg, wp, lp);
                mail(r)
            }
            WM_TIMER | WM_KEYDOWN | WM_LBUTTONDBLCLK | WM_READY | WM_BAD if main => mail(LRESULT(0)),
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE | WM_CAPTURECHANGED | WM_MOUSEWHEEL => mail(LRESULT(0)),
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

unsafe extern "system" fn screen(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // El mouse es asunto de la ventana.
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_READY | WM_BAD => {
                let _ = GetParent(h).and_then(|p| PostMessageW(Some(p), msg, wp, lp));
                LRESULT(0)
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

fn hidden() -> bool {
    CINEMA.with(|c| c.try_borrow().is_ok_and(|c| c.as_ref().is_some_and(|c| c.alpha == 0.0)))
}

impl Cinema {
    fn play(&mut self, path: String) {
        if let Some(e) = self.film.take() {
            let _ = unsafe { e.Shutdown() };
        }
        self.speed = 0;
        let name = PathBuf::from(&path).file_stem().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(wide(&name).as_ptr()));
            self.film = engine(self.screen, false).and_then(|e| {
                e.SetSource(&BSTR::from(&*path))?;
                e.Play()?;
                Ok(e)
            }).ok();
        }
        self.bad = self.film.is_none();
        self.path = path;
    }

    fn client(&self) -> (f32, f32) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        (r.right as f32, r.bottom as f32)
    }

    fn native(&self) -> (f32, f32) {
        let (mut w, mut h) = (0, 0);
        let _ = self.film.as_ref().map(|e| unsafe { e.GetNativeVideoSize(Some(&mut w), Some(&mut h)) });
        (w as f32, h as f32)
    }

    fn time(&self) -> (f64, f64) {
        let Some(e) = &self.film else { return (0.0, 0.0) };
        let (now, all) = unsafe { (e.GetCurrentTime(), e.GetDuration()) };
        (now, if all.is_finite() { all } else { 0.0 })
    }

    fn paused(&self) -> bool {
        self.film.as_ref().is_none_or(|e| unsafe { e.IsPaused().as_bool() || e.IsEnded().as_bool() })
    }

    /// Del tamaño del video, sin pasarse de la pantalla.
    fn appear(&mut self) {
        if std::mem::replace(&mut self.shown, true) {
            return self.stretch();
        }
        unsafe {
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
            let a = m.rcWork;
            let (aw, ah) = ((a.right - a.left) as f32, (a.bottom - a.top) as f32);
            let (mut w, mut h) = self.native();
            if w < 1.0 || h < 1.0 {
                (w, h) = (640.0 * self.s, 360.0 * self.s);
            }
            let k = (aw * 0.8 / w).min(ah * 0.8 / h).min(1.0).max(460.0 * self.s / w);
            // Dos veces: hasta la primera, Windows aún le cuenta la barra de título.
            for _ in 0..2 {
                let (mut out, mut c) = (RECT::default(), RECT::default());
                let _ = GetWindowRect(self.hwnd, &mut out);
                let _ = GetClientRect(self.hwnd, &mut c);
                // Más los bordes invisibles.
                let (w, h) = ((w * k).round() as i32 + (out.right - out.left) - c.right, (h * k).round() as i32 + (out.bottom - out.top) - c.bottom);
                let _ = SetWindowPos(self.hwnd, None, a.left + (aw as i32 - w) / 2, a.top + (ah as i32 - h) / 2, w, h, SWP_NOZORDER);
            }
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            shell::focus(self.hwnd);
        }
        self.moved = Instant::now();
        self.stretch();
    }

    /// El video y los controles, a la medida de la ventana.
    fn stretch(&mut self) {
        let size = self.client();
        if let Some(e) = &self.film {
            let r = fit(self.native(), size);
            let (w, h) = (r.w.round() as i32, r.h.round() as i32);
            unsafe {
                let _ = SetWindowPos(self.screen, None, r.x as i32, r.y as i32, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = e.UpdateVideoStream(None, Some(&RECT { left: 0, top: 0, right: w, bottom: h }), Some(&MFARGB { rgbAlpha: 255, ..Default::default() }));
            }
        }
        (self.bar.dirty, self.head.dirty) = (true, true);
    }

    fn jump(&mut self, to: f64) {
        let (_, all) = self.time();
        if let Some(e) = &self.film {
            let _ = unsafe { e.SetCurrentTime(to.clamp(0.0, (all - 0.05).max(0.0))) };
        }
        self.wake();
    }

    fn toggle(&mut self) {
        let Some(e) = &self.film else { return };
        let _ = unsafe {
            if e.IsEnded().as_bool() { e.SetCurrentTime(0.0).and_then(|_| e.Play()) } else if e.IsPaused().as_bool() { e.Play() } else { e.Pause() }
        };
        self.wake();
    }

    fn volume(&mut self, v: f64) {
        if let Some(e) = &self.film {
            let _ = unsafe { e.SetMuted(false).and_then(|_| e.SetVolume(v.clamp(0.0, 1.0))) };
        }
        self.wake();
    }

    fn wake(&mut self) {
        self.moved = Instant::now();
        self.bar.dirty = true;
    }

    fn fill_screen(&mut self) {
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            let frame = (WS_CAPTION | WS_THICKFRAME).0 as isize;
            if let Some(p) = self.full.take() {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style | frame);
                let _ = SetWindowPlacement(self.hwnd, &p);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
            } else {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut p);
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
                self.full = Some(p);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style & !frame);
                let r = m.rcMonitor;
                let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_FRAMECHANGED);
            }
        }
        self.wake();
        self.stretch();
    }

    fn click(&mut self, act: Do) {
        match act {
            Do::Media(_) => self.toggle(),
            Do::Month(n) => self.jump(self.time().0 + n as f64),
            Do::Mute => {
                if let Some(e) = &self.film {
                    let _ = unsafe { e.SetMuted(!e.GetMuted().as_bool()) };
                }
            }
            Do::Go => {
                self.speed = (self.speed + 1) % SPEEDS.len();
                if let Some(e) = &self.film {
                    let _ = unsafe { e.SetPlaybackRate(SPEEDS[self.speed]) };
                }
            }
            Do::Keep => {
                self.pinned = !self.pinned;
                let _ = unsafe { SetWindowPos(self.hwnd, Some(if self.pinned { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
            Do::All(_) => self.fill_screen(),
            Do::Close => unsafe { PostQuitMessage(0) },
            Do::Minimize => _ = unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) },
            Do::Files => {
                let path = wide(&self.path);
                let _ = unsafe { SHOpenWithDialog(Some(self.hwnd), &OPENASINFO { pcszFile: PCWSTR(path.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC }) };
            },
            Do::Cut(c) => self.cut(c),
            _ => {}
        }
        self.wake();
    }

    fn say(&mut self, t: String) {
        self.said = Some((t, Instant::now()));
        self.head.dirty = true;
        self.wake();
    }

    fn hush(&self, on: bool) {
        let _ = self.film.as_ref().map(|e| unsafe { e.SetMuted(on) });
    }

    fn cut(&mut self, act: Cut) {
        let (now, all) = self.time();
        match act {
            Cut::Menu => self.menu(),
            Cut::Cancel => {
                // Si está guardando, eso es lo que se cancela.
                if self.job.take().is_none() {
                    self.edit = None;
                    self.hush(false);
                }
            }
            // Mientras se guarda no se cambia nada.
            _ if self.job.is_some() => {}
            Cut::Mute => {
                let on = self.edit.as_mut().is_some_and(|e| { e.mute = !e.mute; e.mute });
                self.hush(on);
            }
            Cut::Turn => _ = self.edit.as_mut().map(|e| e.turn = (e.turn + 1) % 4),
            Cut::Save => match self.edit {
                Some(e) if e.same(all) => self.say(tr("No hay cambios que guardar", "There are no changes to save").into()),
                Some(e) => {
                    let _ = self.film.as_ref().map(|f| unsafe { f.Pause() });
                    self.job = Some(Job::save(self.path.clone(), e));
                }
                None => {}
            },
            Cut::Ends => self.jump(now),
        }
    }

    fn menu(&mut self) {
        let (ready, native, (now, all)) = (self.film.is_some() && !self.bad && self.job.is_none() && self.time().1 > 0.0, self.native(), self.time());
        let speed = SPEEDS[(self.speed + 1) % SPEEDS.len()];
        let list = [
            (ready, tr("Editar video…", "Edit Video…").to_string()), (ready, tr("Guardar este cuadro como foto", "Save This Frame as a Photo").into()), (true, String::new()),
            (ready, say!("Velocidad: {}×", "Speed: {}×", speed)), (true, if self.pinned { tr("No dejar siempre encima", "Don't Keep on Top") } else { tr("Siempre encima", "Keep on Top") }.into()), (true, String::new()),
            (true, tr("Mostrar en su carpeta", "Show in Folder").into()), (true, tr("Abrir con otra app…", "Open with Another App…").into()),
        ];
        let id = unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            for (i, (on, t)) in list.iter().enumerate() {
                let kind = if t.is_empty() { MF_SEPARATOR } else if *on { MF_STRING } else { MF_STRING | MF_GRAYED };
                let _ = AppendMenuW(m, kind, i + 1, PCWSTR(wide(t).as_ptr()));
            }
            let id = pop::track(m, self.hwnd, None);
            let _ = DestroyMenu(m);
            id
        };
        match id {
            1 => self.edit = Some(Edit { to: all, ..Default::default() }),
            2 => self.job = Some(Job::picture(self.path.clone(), now, (native.0 as i32, native.1 as i32))),
            4 => self.click(Do::Go),
            5 => self.click(Do::Keep),
            7 => shell::open("explorer.exe", &format!("/select,\"{}\"", self.path)),
            8 => self.click(Do::Files),
            _ => {}
        }
    }

    /// Cómo va lo que se está guardando, y al llegar al final, de vuelta al principio.
    fn follow(&mut self) {
        match self.job.as_ref().map(|j| j.now()) {
            None => {}
            Some(Now::Working(_)) => return self.wake(),
            Some(end) => {
                self.job = None;
                let name = |p: &str| std::path::Path::new(p).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                match end {
                    Now::Done(p) => {
                        self.say(say!("Guardado: {}", "Saved: {}", name(&p)));
                        // Se queda viendo lo que hizo.
                        if self.edit.take().is_some() {
                            // La ventana, a la medida del nuevo.
                            self.shown = self.full.is_some();
                            self.play(p);
                        }
                    }
                    _ => self.say(tr("Windows no pudo con este video", "Windows could not do it with this video").into()),
                }
            }
        }
        if let (Some(e), None) = (self.edit, self.slide) && !self.paused() && self.time().0 >= e.to - 0.03 {
            let _ = self.film.as_ref().map(|f| unsafe { f.SetCurrentTime(e.from) });
        }
    }

    fn slide_to(&mut self, x: f32) {
        let Some((grip, r)) = self.slide else { return };
        let (k, all) = (((x - r.x) / r.w).clamp(0.0, 1.0) as f64, self.time().1);
        match (grip, &mut self.edit) {
            (Grip::Time, None) => self.jump(k * all),
            (Grip::Time, Some(e)) => { let t = (k * all).clamp(e.from, e.to); self.jump(t) }
            (Grip::Volume, _) => self.volume(k),
            (_, Some(e)) => {
                e.pull(grip == Grip::From, k * all, all);
                // Se ve el cuadro donde va a quedar el corte.
                let t = if grip == Grip::From { e.from } else { e.to - 0.05 };
                self.jump(t);
            }
            _ => {}
        }
    }

    /// De la barrita con dos puntas, la que quedó más cerca del mouse; si ninguna, el tiempo.
    fn nearest(&self, x: f32, r: Rect) -> Grip {
        let (Some(e), all) = (self.edit, self.time().1.max(0.01)) else { return Grip::Time };
        let [a, b] = [e.from, e.to].map(|t| (x - r.x - r.w * (t / all) as f32).abs());
        if a.min(b) > GRIP * self.s { Grip::Time } else if a < b { Grip::From } else { Grip::To }
    }

    fn handle(&mut self, h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
        let main = h == self.hwnd;
        match msg {
            WM_READY => self.appear(),
            WM_BAD => {
                self.bad = true;
                self.appear();
            }
            WM_SIZE => self.stretch(),
            WM_MOVE | WM_NCMOUSEMOVE => {
                self.wake();
                self.draw();
            }
            WM_TIMER => self.step(),
            WM_MOUSEMOVE => {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                // Windows avisa también cuando algo cambia bajo un mouse quieto.
                if p != self.mouse {
                    (self.mouse, self.moved) = (p, Instant::now());
                }
                if main {
                    if self.press.is_some_and(|a| (a.x - p.x).abs() + (a.y - p.y).abs() > 6) && self.full.is_none() {
                        // Desde cualquier parte del video se mueve la ventana.
                        self.press = None;
                        unsafe {
                            let _ = ReleaseCapture();
                            let _ = PostMessageW(Some(h), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(((p.y as isize) << 16) | (p.x as isize & 0xffff)));
                        }
                    }
                    return;
                }
                let pane = if h == self.bar.hwnd { &mut self.bar } else { &mut self.head };
                (pane.mouse, pane.dirty) = (at(lp), true);
                self.slide_to(at(lp).0);
            }
            WM_MOUSELEAVE if !main => {
                let pane = if h == self.bar.hwnd { &mut self.bar } else { &mut self.head };
                (pane.mouse, pane.dirty) = ((-1.0, -1.0), true);
            }
            WM_LBUTTONDOWN if main => self.press = Some(self.mouse),
            WM_LBUTTONUP if main => {
                if self.press.take().is_some() && !self.bad {
                    self.toggle();
                }
            }
            WM_LBUTTONDBLCLK => self.fill_screen(),
            WM_LBUTTONDOWN if h == self.bar.hwnd => {
                let grab = match self.bar.hit() { Some((r, Do::Seek)) => Some((Grip::Time, r)), Some((r, Do::Volume)) => Some((Grip::Volume, r)), Some((r, Do::Cut(Cut::Ends))) if self.job.is_none() => {
                        let r = Rect { x: r.x + GRIP * self.s, w: r.w - 2.0 * GRIP * self.s, ..r };
                        Some((self.nearest(self.bar.mouse.0, r), r))
                    } _ => None };
                if grab.is_some() {
                    self.slide = grab;
                    unsafe { SetCapture(h) };
                    self.slide_to(self.bar.mouse.0);
                }
            }
            WM_CAPTURECHANGED => self.slide = None,
            WM_LBUTTONUP => {
                if self.slide.take().is_some() {
                    let _ = unsafe { ReleaseCapture() };
                } else if let Some((_, act)) = (if h == self.bar.hwnd { &self.bar } else { &self.head }).hit() {
                    self.click(act);
                }
            }
            WM_MOUSEWHEEL => self.louder(if (wp.0 >> 16) as i16 > 0 { 0.05 } else { -0.05 }),
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_SPACE | VK_K => self.toggle(),
                VK_LEFT => self.click(Do::Month(-5)),
                VK_RIGHT => self.click(Do::Month(5)),
                VK_UP => self.louder(0.05),
                VK_DOWN => self.louder(-0.05),
                VK_M => self.click(Do::Mute),
                VK_F | VK_F11 | VK_RETURN => self.fill_screen(),
                VK_ESCAPE if self.edit.is_some() => self.cut(Cut::Cancel),
                VK_ESCAPE if self.full.is_some() => self.fill_screen(),
                VK_ESCAPE => self.click(Do::Close),
                _ => {}
            },
            _ => {}
        }
    }

    fn louder(&mut self, by: f64) {
        let v = self.film.as_ref().map_or(1.0, |e| unsafe { e.GetVolume() });
        self.volume(v + by);
    }

    /// Cada cuadro: los controles aparecen o se van, y el tiempo corre.
    fn step(&mut self) {
        self.follow();
        let paused = self.paused();
        if self.awake == paused {
            self.awake = !paused;
            // Que no se apague la pantalla a mitad de la película.
            unsafe { SetThreadExecutionState(if paused { ES_CONTINUOUS } else { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED }) };
        }
        if !self.shown || unsafe { IsIconic(self.hwnd) }.as_bool() {
            return;
        }
        let over = self.bar.mouse.0 >= 0.0 || self.head.mouse.0 >= 0.0;
        let goal = if paused || over || self.edit.is_some() || self.slide.is_some() || self.bad || self.moved.elapsed() < REST { 1.0 } else { 0.0f32 };
        if self.alpha != goal {
            self.alpha = if goal > self.alpha { (self.alpha + 0.12).min(1.0) } else { (self.alpha - 0.08).max(0.0) };
            for g in &self.glass {
                g.fade(self.alpha);
            }
            if self.alpha == 0.0 {
                for h in self.glass.iter().map(|g| g.hwnd).chain([self.bar.hwnd, self.head.hwnd]) {
                    let _ = unsafe { ShowWindow(h, SW_HIDE) };
                }
                unsafe { SetCursor(None) };
                return;
            }
            (self.bar.dirty, self.head.dirty) = (true, true);
        }
        // El tiempo se mueve despacio: basta con unas veces por segundo.
        self.bar.dirty |= !paused && self.alpha > 0.0 && self.moved.elapsed().as_millis() % 200 < 17;
        if self.bar.dirty || self.head.dirty {
            self.draw();
        }
    }

    fn draw(&mut self) {
        if !self.shown || self.alpha == 0.0 {
            return;
        }
        let (s, size) = (self.s, self.client());
        let mut o = POINT::default();
        let _ = unsafe { ClientToScreen(self.hwnd, &mut o) };
        let w = BAR.0.min(size.0 / s - 2.0 * EDGE);
        let bar = Rect { x: o.x as f32 + (size.0 - w * s) / 2.0, y: o.y as f32 + size.1 - (BAR.1 + EDGE) * s, w: w * s, h: BAR.1 * s };
        let mut buf = [0u16; 200];
        let n = unsafe { GetWindowTextW(self.hwnd, &mut buf) } as usize;
        if self.said.as_ref().is_some_and(|s| s.1.elapsed() > Duration::from_secs(5)) {
            self.said = None;
        }
        let name = self.said.as_ref().map_or_else(|| String::from_utf16_lossy(&buf[..n]), |s| s.0.clone());
        let long = self.texts.entry((name.clone(), (13.0 * s) as u32, 600)).or_insert_with(|| Rc::new(shell::text(&[(&name, 13.0 * s, 600)]))).w as f32 / s;
        let hw = (long + 100.0).min(HEAD.0).min(size.0 / s - 2.0 * EDGE);
        let head = Rect { x: o.x as f32 + EDGE * s, y: o.y as f32 + EDGE * s, w: hw * s, h: HEAD.1 * s };
        let (now, all) = self.time();
        let v = self.film.as_ref().map_or((0.0, true), |e| unsafe { (e.GetVolume() as f32, e.GetMuted().as_bool()) });
        let (paused, speed, pinned, full, bad, film, glazed) = (self.paused(), SPEEDS[self.speed], self.pinned, self.full.is_some(), self.bad, self.film.is_some(), self.glass.len() == 2);
        let work = self.job.as_ref().map(|j| if let Now::Working(p) = j.now() { p } else { 100.0 });
        let edit = self.edit;
        (self.bar.alpha, self.head.alpha) = (self.alpha, self.alpha);
        let place = |r: Rect| POINT { x: r.x.round() as i32, y: r.y.round() as i32 };
        self.bar.paint(&self.cfg, s, &mut self.texts, WHITE, place(bar), i32::MAX, |ui| {
            ui.pane(w, BAR.1, 24.0, glazed);
            if bad {
                ui.fit(tr("Windows no puede leer este video", "Windows cannot read this video"), w / 2.0, 26.0, 0.5, 14.0, 600, WHITE, w - 30.0);
                return ui.button(tr("Abrir con otra app…", "Open with another app…"), w / 2.0 - 90.0, 56.0, 180.0, WHITE, Do::Files);
            }
            if let Some(e) = edit {
                return ui.trim(w, now, all, paused, e, work);
            }
            ui.film(w, now, all, paused, v, speed, pinned, full, film);
        });
        self.head.paint(&self.cfg, s, &mut self.texts, WHITE, place(head), i32::MAX, |ui| {
            ui.pane(hw, HEAD.1, HEAD.1 / 2.0, glazed);
            for (i, (rgb, act)) in [(0xff5f57, Do::Close), (0xfebc2e, Do::Minimize), (0x28c840, Do::All(true))].into_iter().enumerate() {
                let x = 20.0 + i as f32 * 20.0;
                let hot = ui.zone(x - 10.0, 6.0, 20.0, HEAD.1 - 12.0, act);
                ui.fill(x - 6.5, HEAD.1 / 2.0 - 6.5, 13.0, 13.0, 6.5, rgb, 1.0);
                if hot {
                    ui.text(["\u{e8bb}", "\u{e921}", "\u{e740}"][i], x, HEAD.1 / 2.0, 0.5, 7.0, 600, 0x301010);
                }
            }
            ui.fit(&name, 80.0, HEAD.1 / 2.0, 0.0, 13.0, 600, WHITE, hw - 94.0);
        });
        if let [a, b] = &self.glass[..] {
            a.place(self.bar.hwnd, bar, 24.0 * s);
            b.place(self.head.hwnd, head, head.h / 2.0);
        }
    }
}

impl Ui<'_> {
    /// Una pastilla de cristal: la luz le da por arriba.
    fn pane(&mut self, w: f32, h: f32, r: f32, glazed: bool) {
        self.fill(0.0, 0.0, w, h, r, 0x101014, if glazed { 0.3 } else { 0.6 });
        self.ring(0.5, 0.5, w - 1.0, h - 1.0, r, 0xffffff, 0.34, 1.0);
        self.fill(r, 1.0, w - 2.0 * r, 1.0, 0.5, 0xffffff, 0.35);
    }

    fn line(&mut self, x: f32, cy: f32, w: f32, k: f32, act: Do) {
        let hot = self.zone(x, cy - 11.0, w, 22.0, act);
        let t = if hot { 7.0 } else { 5.0 };
        self.fill(x, cy - t / 2.0, w, t, t / 2.0, 0xffffff, 0.24);
        self.fill(x, cy - t / 2.0, (w * k.clamp(0.0, 1.0)).max(t), t, t / 2.0, 0xffffff, 0.95);
        if hot {
            self.fill(x + w * k.clamp(0.0, 1.0) - 7.0, cy - 7.0, 14.0, 14.0, 7.0, 0xffffff, 1.0);
        }
    }

    /// Los controles mientras se edita.
    fn trim(&mut self, w: f32, now: f64, all: f64, paused: bool, e: Edit, work: Option<f64>) {
        let cy = 27.0;
        let hot = self.zone(18.0, cy - 17.0, 34.0, 34.0, Do::Media(crate::media::Cmd::Toggle));
        self.fill(18.0, cy - 17.0, 34.0, 34.0, 17.0, 0xffffff, if hot { 0.3 } else { 0.16 });
        self.text(if paused { "\u{e768}" } else { "\u{e769}" }, 35.0, cy, 0.5, 15.0, 400, WHITE);
        if let Some(p) = work {
            self.text(&say!("Guardando una copia… {} %", "Saving a copy… {}%", p as u32), 66.0, cy, 0.0, 13.0, 600, WHITE);
        } else {
            for (x, wide, glyph, on, act) in [(62.0, 38.0, if e.mute { "\u{e74f}" } else { "\u{e767}" }, e.mute, Cut::Mute), (106.0, if e.turn > 0 { 74.0 } else { 38.0 }, "\u{e7ad}", e.turn > 0, Cut::Turn)] {
                let hot = self.zone(x, cy - 16.0, wide, 32.0, Do::Cut(act));
                self.fill(x, cy - 16.0, wide, 32.0, 16.0, 0xffffff, if on { 0.34 } else if hot { 0.24 } else { 0.12 });
                self.text(glyph, x + 19.0, cy, 0.5, 14.0, 400, WHITE);
                if wide > 40.0 {
                    self.text(&format!("{}°", e.turn * 90), x + 34.0, cy, 0.0, 12.5, 600, WHITE);
                }
            }
            self.button(tr("Guardar copia", "Save Copy"), w - 18.0 - 116.0, cy, 116.0, WHITE, Do::Cut(Cut::Save));
        }
        self.button(tr("Cancelar", "Cancel"), w - if work.is_some() { 18.0 + 90.0 } else { 18.0 + 116.0 + 8.0 + 90.0 }, cy, 90.0, WHITE, Do::Cut(Cut::Cancel));
        let (y, x0, long) = (63.0, 72.0, w - 144.0);
        self.text(&clock(e.from), 22.0, y, 0.0, 11.5, 400, WHITE);
        self.text(&clock(e.to), w - 22.0, y, 1.0, 11.5, 400, WHITE);
        if all <= 0.0 {
            return;
        }
        let at = |t: f64| x0 + long * (t / all).clamp(0.0, 1.0) as f32;
        // Más ancha que la barrita: las puntas sobresalen.
        self.zone(x0 - GRIP, y - 14.0, long + 2.0 * GRIP, 28.0, Do::Cut(Cut::Ends));
        self.fill(x0, y - 9.0, long, 18.0, 5.0, 0xffffff, 0.16);
        let (a, b) = (at(e.from), at(e.to));
        self.fill(a, y - 9.0, b - a, 18.0, 5.0, 0xffd60a, 0.35);
        self.ring(a, y - 9.0, b - a, 18.0, 5.0, 0xffd60a, 1.0, 2.0);
        self.fill(at(now) - 1.0, y - 11.0, 2.0, 22.0, 1.0, 0xffffff, 1.0);
        for x in [a, b] {
            self.fill(x - 5.0, y - 12.0, 10.0, 24.0, 4.0, 0xffd60a, 1.0);
            self.fill(x - 0.75, y - 5.0, 1.5, 10.0, 0.5, 0x3a3000, 0.8);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn film(&mut self, w: f32, now: f64, all: f64, paused: bool, (v, quiet): (f32, bool), speed: f64, pinned: bool, full: bool, film: bool) {
        let (mid, cy) = (w / 2.0, 28.0);
        let key = |ui: &mut Self, x: f32, wide: f32, glyph: &str, size: f32, on: bool, act: Do| {
            let hot = ui.zone(x - wide / 2.0, cy - 17.0, wide, 34.0, act);
            if hot || on {
                ui.fill(x - wide / 2.0, cy - 16.0, wide, 32.0, 16.0, 0xffffff, if on { 0.3 } else { 0.16 });
            }
            ui.text(glyph, x, cy, 0.5, size, 400, WHITE);
        };
        key(self, 34.0, 34.0, loud(v, quiet), 15.0, false, Do::Mute);
        key(self, mid - 58.0, 44.0, "\u{ed3c}", 18.0, false, Do::Month(-10));
        key(self, mid + 58.0, 44.0, "\u{ed3d}", 18.0, false, Do::Month(30));
        key(self, w - 34.0, 34.0, "\u{e712}", 15.0, false, Do::Cut(Cut::Menu));
        key(self, w - 72.0, 34.0, if full { "\u{e73f}" } else { "\u{e740}" }, 14.0, false, Do::All(true));
        // Si no caben, siguen en los tres puntos.
        if w > 560.0 {
            key(self, w - 110.0, 34.0, if pinned { "\u{e842}" } else { "\u{e718}" }, 14.0, pinned, Do::Keep);
            key(self, w - 152.0, 46.0, &format!("{speed}×"), 13.0, speed != 1.0, Do::Go);
        }
        if w > 480.0 {
            self.line(58.0, cy, 84.0, if quiet { 0.0 } else { v }, Do::Volume);
        }
        // Reproducir va aparte: es el que más se usa.
        let hot = self.zone(mid - 23.0, cy - 21.0, 46.0, 42.0, Do::Media(crate::media::Cmd::Toggle));
        self.fill(mid - 20.0, cy - 20.0, 40.0, 40.0, 20.0, 0xffffff, if hot { 0.3 } else { 0.16 });
        self.text(if paused { "\u{e768}" } else { "\u{e769}" }, mid + if paused { 1.0 } else { 0.0 }, cy, 0.5, 18.0, 400, WHITE);
        let y = 64.0;
        self.text(&clock(now), 22.0, y, 0.0, 11.5, 400, WHITE);
        self.text(&format!("-{}", clock(all - now)), w - 22.0, y, 1.0, 11.5, 400, WHITE);
        if film && all > 0.0 {
            self.line(72.0, y, w - 150.0, (now / all) as f32, Do::Seek);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_and_time() {
        let r = fit((1920.0, 1080.0), (1000.0, 1000.0));
        assert!(r.x.abs() < 0.1 && (r.y - 218.75).abs() < 0.1 && (r.w - 1000.0).abs() < 0.1);
        let r = fit((1080.0, 1920.0), (1000.0, 500.0));
        assert!(r.y.abs() < 0.1 && (r.h - 500.0).abs() < 0.1 && r.x > 300.0);
        assert_eq!([clock(0.0), clock(65.9), clock(3725.0), clock(f64::NAN), clock(-1.0)], ["0:00", "1:05", "1:02:05", "0:00", "0:00"]);
    }
}
