//! La transformación en un minuto: se elige un estilo viéndolo, dos o tres ajustes, y todo cambia a la vez.
//! Nada cambia hasta «Transformar», y «Volver atrás» deja Dockito y Windows como estaban. Las dos fotos del
//! escritorio viven en memoria y solo se guardan si el usuario toca «Compartir imagen».

use super::{liquid::{AIR, Liquid}, settings::*, styles::Shelf, top::Pane, *};
use crate::{jobs::{self, Job}, reel, style::READY, theme};

const W: f32 = 912.0;
const H: f32 = 520.0;
/// La muestra, y lo que queda a su derecha.
const VIEW: (f32, f32) = (520.0, 323.0);
const SIDE: f32 = 24.0 + VIEW.0 + 24.0;
const REST: f32 = W - SIDE - 24.0;
const TOP: f32 = 84.0;
/// Las apps que se pueden quitar o poner; las demás fijadas quedan como están.
const APPS: usize = 12;
/// Cuándo entra cada parte, y cuándo se da por hecho.
const PARTS: [f32; 3] = [0.7, 2.2, 3.7];
const DONE: f32 = 6.5;

#[derive(Clone, PartialEq, Debug)]
pub enum Go {
    Open,
    Next,
    Back,
    Style(usize),
    App(usize),
    Top(&'static str),
    Windows,
    Share,
    Undo,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Hello,
    Style,
    Few,
    Work,
    End,
}

struct App1 {
    pin: Pin,
    icon: Option<Img>,
    on: bool,
}

/// Cómo estaba todo, para volver.
struct Old {
    cfg: Config,
    styles: styles::Files,
    wall: wall::Old,
}

/// La foto del escritorio y las ventanas que se apartaron para tomarla.
pub struct Before(Photo, Vec<HWND>);

pub struct Change {
    back: Pane,
    pub card: Pane,
    at: POINT,
    scr: RECT,
    s: f32,
    texts: Texts,
    liquid: Liquid,
    step: Step,
    since: Instant,
    shown: f32,
    first: bool,
    before: Before,
    after: Option<Photo>,
    old: Old,
    /// El fondo del usuario, para la muestra.
    raw: Photo,
    shelf: Shelf,
    pick: usize,
    apps: Vec<App1>,
    top: &'static str,
    windows: bool,
    /// Las partes ya puestas.
    done: usize,
    said: String,
}

/// Lo que se ve ahora en la pantalla principal, reducido.
fn sight(r: RECT) -> Option<Photo> {
    let size = SIZE { cx: r.right - r.left, cy: r.bottom - r.top };
    shell::photo(POINT { x: r.left, y: r.top }, size, (size.cx / 900).max(1))
}

/// Espera a que se cumpla, un segundo como mucho.
fn settle(done: impl Fn() -> bool) {
    let since = Instant::now();
    while !done() && since.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn give_back(wins: &[HWND]) {
    // De atrás hacia delante: la que estaba encima vuelve a quedar encima.
    for &h in wins.iter().rev().filter(|h| unsafe { IsIconic(**h) }.as_bool()) {
        let _ = unsafe { ShowWindowAsync(h, SW_RESTORE) };
    }
}

/// Lo fijado después de elegir: lo que no salía en la lista se queda.
fn pinned(now: &[Pin], apps: &[(Pin, bool)]) -> Vec<Pin> {
    let out = |p: &Pin| apps.iter().any(|a| !a.1 && a.0.path == p.path);
    let new = apps.iter().filter(|a| a.1 && !now.iter().any(|p| p.path == a.0.path)).map(|a| a.0.clone());
    now.iter().filter(|p| !out(p)).cloned().chain(new).collect()
}

impl App {
    /// Aparta las ventanas y toma la foto. Al estrenar Dockito va antes de que cambie nada.
    pub fn before(&mut self) -> Option<Before> {
        self.stage_end();
        let wins: Vec<_> = shell::windows().into_iter().filter(|h| !unsafe { IsIconic(*h) }.as_bool()).collect();
        self.last_minimize = Some(Instant::now());
        for &h in &wins {
            let _ = unsafe { ShowWindowAsync(h, SW_SHOWMINNOACTIVE) };
        }
        if !wins.is_empty() {
            // Que se vayan todas, con un tope, y que acabe la animación de la última.
            settle(|| wins.iter().all(|h| unsafe { IsIconic(*h) }.as_bool()));
            std::thread::sleep(Duration::from_millis(450));
        }
        // Que no salgan volando hacia el dock.
        self.last_minimize = Some(Instant::now());
        let _ = unsafe { DwmFlush().and_then(|_| DwmFlush()) };
        match sight(Self::screen()) {
            Some(p) => Some(Before(p, wins)),
            None => {
                give_back(&wins);
                None
            }
        }
    }

    pub fn open_change(&mut self, before: Option<Before>) {
        if self.change.is_some() || self.fullscreen || self.game.is_some() {
            return;
        }
        let first = before.is_some();
        (self.settings, self.bulletin, self.panel, self.cal, self.spot) = (None, None, None, None, None);
        self.fold_top();
        top::vanish();
        let Some(before) = before.or_else(|| self.before()) else { return };
        if self.new_change(before, first).is_none() {
            self.change = None;
        }
    }

    fn new_change(&mut self, before: Before, first: bool) -> Option<()> {
        self.own_wall();
        let scr = Self::screen();
        let (w, h) = ((scr.right - scr.left) as f32, (scr.bottom - scr.top) as f32);
        // En una pantalla chica se encoge.
        let s = self.dpi.min(w / (W + 40.0)).min(h / (H + 40.0));
        let size = SIZE { cx: ((W + 2.0 * AIR) * s) as i32, cy: ((H + 2.0 * AIR) * s) as i32 };
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: (scr.top + scr.bottom - size.cy) / 2 };
        let shelf = Shelf::new(&self.cfg, s);
        let pick = shelf.worn(&self.cfg).filter(|i| *i > 0).unwrap_or(1);
        let mut pins = self.cfg.pins.clone();
        let open = self.items.iter().filter(|i| i.kind == Kind::App && !i.pinned).map(|i| Pin { path: i.path.clone(), icon: None });
        pins.truncate(APPS);
        let have = pins.len();
        pins.extend(open);
        pins.truncate(APPS);
        let n = (40.0 * s) as i32;
        let apps = pins.into_iter().enumerate().map(|(i, pin)| App1 { icon: shell::icon(pin.icon.as_deref().unwrap_or(&pin.path), n, false), pin, on: i < have }).collect();
        let raw = shell::wallpaper(scr, ((w / VIEW.0 / s) as i32).max(1)).unwrap_or_else(|| Photo::plain(self.background()));
        let old = Old { cfg: self.cfg.clone(), styles: styles::files(), wall: wall::old() };
        let soft = before.0.fit(Rect { x: scr.left as f32, y: scr.top as f32, w, h }).blurred(40.0 * h / 1080.0);
        let mut back = Pane::new(w!("DockitoGlass"), w, h)?;
        let mut card = Pane::new(w!("DockitoCambio"), size.cx as f32, size.cy as f32)?;
        // Que Windows no la tome por un juego a pantalla completa.
        stage::polite(back.hwnd);
        (back.alpha, card.alpha) = (0.0, 0.0);
        (card.fades, card.lingers) = (true, true);
        paint_back(&mut back, &self.cfg, scr, &soft);
        let top = match &*self.cfg.top { "notch" => "notch", "no" => "no", _ => "completa" };
        self.change = Some(Change { back, card, at, scr, s, texts: Texts::new(), liquid: Liquid::new(soft), step: Step::Hello, since: Instant::now(), shown: 0.0, first, before, after: None, old, raw, shelf, pick, apps, top, windows: true, done: 0, said: String::new() });
        for (i, k) in mission::KEYS.iter().enumerate().take(4) {
            // Si otra app ya tiene esa tecla, quedan los botones.
            let _ = unsafe { RegisterHotKey(Some(self.hwnd), (mission::MISSION + 1 + i) as i32, HOT_KEY_MODIFIERS(0), k.0 as u32) };
        }
        Some(())
    }

    fn end_change(&mut self) {
        let Some(c) = self.change.take() else { return };
        for i in 0..4 {
            let _ = unsafe { UnregisterHotKey(Some(self.hwnd), (mission::MISSION + 1 + i) as i32) };
        }
        self.last_minimize = Some(Instant::now());
        give_back(&c.before.1);
        self.dirty = true;
        if c.first {
            // Lo siguiente al estrenarlo es el manual, delante: cada ventana se pone al frente al volver, y no enseguida.
            settle(|| !c.before.1.iter().any(|h| unsafe { IsIconic(*h) }.as_bool()));
            self.open_guide(Some(0));
        }
    }

    /// Cambió la pantalla: las medidas ya no sirven. Lo que se haya puesto, queda.
    pub fn moved_change(&mut self) {
        if self.change.as_ref().is_some_and(|c| c.scr != Self::screen()) {
            self.end_change();
        }
    }

    fn change_job(&self) -> Option<Job> {
        let c = self.change.as_ref().filter(|c| c.step == Step::Work)?;
        let t = c.since.elapsed().as_secs_f32();
        let note = [tr("Preparando", "Getting ready"), tr("Estilo y fondo", "Style and wallpaper"), tr("Dock y barra", "Dock and bar"), "Windows"][c.done];
        // Se va antes de la foto, para no salir en ella.
        (t < DONE - 0.9).then(|| Job { kind: jobs::Kind::Change, name: tr("Transformando tu PC", "Transforming your PC").into(), note: note.into(), part: Some((t / (DONE - 1.2)).min(1.0)), done: false, window: 0, path: String::new() })
    }

    /// Lo que va en el notch, junto a las demás actividades.
    pub fn change_deed(&self) -> Option<Job> {
        self.change_job().filter(|_| self.notched())
    }

    fn notched(&self) -> bool {
        self.top.is_some() && self.cfg.jobs
    }

    pub fn step_change(&mut self, dt: f32) -> bool {
        let notched = self.notched();
        let Some(c) = &mut self.change else { return false };
        let work = c.step == Step::Work;
        let was = c.shown;
        c.shown = if work { c.shown - dt / 0.5 } else { c.shown + dt / 0.3 }.clamp(0.0, 1.0);
        if was != c.shown {
            let ease = c.shown * c.shown * (3.0 - 2.0 * c.shown);
            // Sin fondo a la vista sigue recibiendo los clics: a medias, nadie toca nada.
            c.back.alpha = ease.max(0.01);
            c.back.show(POINT { x: c.scr.left, y: c.scr.top }, i32::MAX);
            // Sin notch, la tarjeta se queda como una píldora con el avance.
            c.card.alpha = if work && !notched { 1.0 } else { ease };
            c.card.dirty = true;
        }
        if !work {
            return was != c.shown;
        }
        let (t, done) = (c.since.elapsed().as_secs_f32(), c.done);
        if PARTS.get(done).is_some_and(|at| t > *at) {
            c.done += 1;
            self.put_change(done);
        } else if t > DONE && (!theme::busy() || t > 20.0) {
            self.finish_change();
        }
        self.tray_deed();
        if let Some(c) = &mut self.change {
            c.card.alpha = if c.step == Step::Work && c.shown == 0.0 { if notched || t > DONE - 0.9 { 0.0 } else { 1.0 } } else { c.card.alpha };
            c.card.dirty = true;
        }
        true
    }

    /// Cada parte entra por separado: así se ve cómo cambia.
    fn put_change(&mut self, part: usize) {
        let Some(c) = &self.change else { return };
        match part {
            0 => {
                let (st, whole) = c.shelf.ready(c.pick);
                self.cfg.plain(false);
                return self.wear(|cfg, mine| st.wear(cfg, mine, whole));
            }
            1 => {
                let apps: Vec<_> = c.apps.iter().map(|a| (a.pin.clone(), a.on)).collect();
                (self.cfg.pins, self.cfg.top) = (pinned(&self.cfg.pins, &apps), c.top.into());
            }
            _ if c.windows => {
                (self.cfg.full, self.cfg.lights) = (true, true);
                if self.cfg.toasts == "windows" {
                    self.cfg.toasts = "arriba".into();
                }
            }
            _ => return,
        }
        self.save_config();
        self.apply();
    }

    fn finish_change(&mut self) {
        let cfg = &self.cfg;
        let Some(c) = &mut self.change else { return };
        for h in [c.back.hwnd, c.card.hwnd] {
            let _ = unsafe { ShowWindow(h, SW_HIDE) };
        }
        let _ = unsafe { DwmFlush().and_then(|_| DwmFlush()) };
        c.after = sight(c.scr);
        if let Some(p) = &c.after {
            let r = c.scr;
            let soft = p.fit(Rect { x: r.left as f32, y: r.top as f32, w: (r.right - r.left) as f32, h: (r.bottom - r.top) as f32 }).blurred(40.0 * (r.bottom - r.top) as f32 / 1080.0);
            c.back.alpha = 0.0;
            paint_back(&mut c.back, cfg, r, &soft);
            c.liquid = Liquid::new(soft);
        }
        (c.step, c.shown, c.card.alpha, c.card.dirty) = (Step::End, 0.0, 0.0, true);
        // La barra y el dock se rehicieron encima.
        for h in [c.back.hwnd, c.card.hwnd] {
            let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
    }

    fn undo_change(&mut self) {
        let Some(c) = &self.change else { return };
        self.cfg = c.old.cfg.clone();
        c.old.styles.back();
        self.icons.clear();
        self.save_config();
        self.apply();
        let ours = self.change.as_ref().is_some_and(|c| !c.old.wall.back());
        if ours {
            self.put_wall();
        }
        self.keep_live();
        self.end_change();
    }

    /// La imagen con las dos fotos: se guarda en Capturas y queda copiada. No sale del PC.
    fn share_change(&mut self) {
        let Some(c) = &mut self.change else { return };
        let Some(after) = &c.after else { return };
        let (px, w, h) = both(&self.cfg, &c.before.0, after);
        let copied = reel::copy(self.hwnd, &px, w, h);
        let to = reel::place(reel::Kind::Photo);
        c.said = match reel::png(&to, &px, w, h) {
            Ok(()) if copied => tr("Guardada en Capturas de pantalla y copiada: pégala en un chat.", "Saved in Screenshots and copied: paste it in a chat."),
            Ok(()) => tr("Guardada en Capturas de pantalla.", "Saved in Screenshots."),
            Err(_) => tr("No se pudo guardar la imagen.", "The image could not be saved."),
        }.into();
        c.card.dirty = true;
    }

    pub fn change_key(&mut self, k: VIRTUAL_KEY) {
        let Some(c) = &self.change else { return };
        let (step, pick, n) = (c.step, c.pick, READY.len());
        match k {
            VK_ESCAPE => self.run_change(None),
            VK_RETURN => self.run_change(Some(Go::Next)),
            VK_LEFT if step == Step::Style => self.run_change(Some(Go::Style((pick + n - 1) % n))),
            VK_RIGHT if step == Step::Style => self.run_change(Some(Go::Style((pick + 1) % n))),
            _ => {}
        }
    }

    /// `None`: cerrar.
    pub fn run_change(&mut self, go: Option<Go>) {
        if go == Some(Go::Open) {
            return self.open_change(None);
        }
        let Some(c) = &mut self.change else { return };
        c.card.dirty = true;
        match (go, c.step) {
            // A medio camino no se corta: al terminar se puede volver atrás.
            (_, Step::Work) => {}
            (None, _) | (Some(Go::Next), Step::End) => self.end_change(),
            (Some(Go::Next), Step::Hello) => c.step = Step::Style,
            (Some(Go::Next), Step::Style) => c.step = Step::Few,
            (Some(Go::Next), Step::Few) => (c.step, c.since, c.done) = (Step::Work, Instant::now(), 0),
            (Some(Go::Back), Step::Few) => c.step = Step::Style,
            (Some(Go::Back), _) => c.step = Step::Hello,
            (Some(Go::Style(i)), _) => c.pick = i,
            (Some(Go::App(i)), _) => c.apps[i].on ^= true,
            (Some(Go::Top(t)), _) => c.top = t,
            (Some(Go::Windows), _) => c.windows ^= true,
            (Some(Go::Share), _) => self.share_change(),
            (Some(Go::Undo), _) => self.undo_change(),
            (Some(Go::Open), _) => {}
        }
    }

    pub fn change_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(c) = &mut self.change else { return };
        c.card.dirty = true;
        c.card.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg == WM_LBUTTONUP {
            match c.card.hit().map(|z| z.1) {
                Some(Do::Change(go)) => self.run_change(Some(go)),
                Some(Do::Close) => self.run_change(None),
                _ => {}
            }
        }
    }

    pub fn draw_change(&mut self) {
        let job = self.change_job();
        let Some(mut c) = self.change.take_if(|c| c.card.dirty) else { return };
        let (s, tint, light) = (c.s, self.background(), self.light);
        let l = crate::dock::liquid::crystal(&self.cfg, tint, s);
        let lens = Lens { opacity: l.opacity.max(0.8), ..l };
        let whole = Rect { x: (AIR * s).round(), y: (AIR * s).round(), w: (W * s).round(), h: (H * s).round() };
        let (at, blur) = (c.at, self.cfg.glass[0] * s);
        let Change { card, texts, liquid, step, first, before, after, raw, shelf, pick, apps, top, windows, said, .. } = &mut c;
        card.paint(&self.cfg, s, texts, ink(tint), at, i32::MAX, |ui| {
            if *step == Step::Work {
                if let Some(j) = &job {
                    ui.progress(j, tint);
                }
                return;
            }
            liquid.draw(&mut ui.c, at, vec![whole], blur, lens);
            let (x, y) = (AIR, AIR);
            let hot = ui.zone(x + W - 46.0, y + 20.0, 26.0, 26.0, Do::Close);
            ui.fill(x + W - 46.0, y + 20.0, 26.0, 26.0, 13.0, ui.fg, if hot { 0.22 } else { 0.1 });
            ui.text("\u{e8bb}", x + W - 33.0, y + 33.0, 0.5, 9.0, 400, ui.fg);
            let foot = y + H - 40.0;
            match step {
                Step::Hello => ui.change_hello(&before.0, foot),
                Step::End => ui.change_end(&before.0, after.as_ref(), *first, said, foot),
                _ => {
                    let few = *step == Step::Few;
                    let (title, text) = if few {
                        (tr("Los últimos detalles", "The last details"), tr("Quita o pon lo que quieras. Después se cambia en los ajustes.", "Add or remove what you like. You can change it later in Settings."))
                    } else {
                        (tr("Elige tu estilo", "Choose your style"), tr("Así quedaría tu escritorio. Todavía no ha cambiado nada.", "This is how your desktop would look. Nothing has changed yet."))
                    };
                    ui.change_head(title, text);
                    let (look, photo) = shelf.look(*pick);
                    ui.scene(look, photo.unwrap_or(raw), lens, top, *windows, light);
                    if few {
                        ui.change_few(apps, top, *windows);
                    } else {
                        ui.change_styles(shelf, *pick, raw, lens);
                    }
                    ui.pale(tr("Atrás", "Back"), x + 24.0, foot, 110.0, Do::Change(Go::Back));
                    ui.bold(if few { tr("Transformar", "Transform") } else { tr("Siguiente", "Next") }, x + W - 24.0 - 150.0, foot, 150.0, Do::Change(Go::Next));
                    ui.pale(tr("Ahora no", "Not Now"), x + W - 24.0 - 150.0 - 122.0, foot, 110.0, Do::Close);
                }
            }
        });
        self.change = Some(c);
    }
}

fn paint_back(p: &mut Pane, cfg: &Config, scr: RECT, soft: &Photo) {
    let at = POINT { x: scr.left, y: scr.top };
    let r = Rect { x: 0.0, y: 0.0, w: p.size.cx as f32, h: p.size.cy as f32 };
    let near = soft.fit(r);
    p.paint(cfg, 1.0, &mut Default::default(), 0, at, i32::MAX, |ui| {
        ui.c.placed(r, &near, 0.0);
        ui.c.rrect(r, 0.0, 0x000000, 0.35, 0.0);
    });
}

/// Antes y después en una sola imagen.
fn both(cfg: &Config, before: &Photo, after: &Photo) -> (Vec<u32>, i32, i32) {
    let wide = 744.0;
    let high = (wide * before.tall() / before.wide()).round();
    let (w, h) = (1600, (high + 160.0) as i32);
    let mut px = vec![0u32; (w * h) as usize];
    let full = Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 };
    let mut texts = Texts::new();
    let mut ui = Ui { c: Canvas { w, h, px: &mut px }, s: 1.0, texts: &mut texts, zones: vec![], mouse: (-1.0, -1.0), cfg, fg: 0xffffff, card: 0, veil: 0.0, y: 0.0, a: 1.0, press: None, deep: None };
    ui.c.placed(full, &after.fit(full).blurred(60.0), 0.0);
    ui.c.rrect(full, 0.0, 0x000000, 0.45, 0.0);
    for (i, (p, t)) in [(before, tr("Antes", "Before")), (after, tr("Después", "After"))].into_iter().enumerate() {
        let x = 40.0 + i as f32 * (wide + 32.0);
        ui.text(t, x + 4.0, 44.0, 0.0, 28.0, 600, 0xffffff);
        ui.c.photo(Rect { x, y: 80.0, w: wide, h: high }, p, 16.0);
    }
    ui.text("Dockito · github.com/jcv47/dockito", 800.0, h as f32 - 38.0, 0.5, 20.0, 400, 0xe6e6ea);
    // Sobre las esquinas suaves del vidrio no debe quedar nada transparente.
    px.iter_mut().for_each(|p| *p |= 0xff00_0000);
    (px, w, h)
}

impl Ui<'_> {
    fn change_head(&mut self, title: &str, text: &str) {
        self.text(title, AIR + 24.0, AIR + 33.0, 0.0, 22.0, 600, self.fg);
        self.text(text, AIR + 24.0, AIR + 60.0, 0.0, 13.0, 400, self.dim());
    }

    fn pale(&mut self, t: &str, x: f32, cy: f32, w: f32, act: Do) {
        let hot = self.zone(x, cy - 17.0, w, 34.0, act);
        self.fill(x, cy - 17.0, w, 34.0, 17.0, self.fg, if hot { 0.22 } else { 0.12 });
        self.text(t, x + w / 2.0, cy, 0.5, 13.5, 400, self.fg);
    }

    fn bold(&mut self, t: &str, x: f32, cy: f32, w: f32, act: Do) {
        let hot = self.zone(x, cy - 17.0, w, 34.0, act);
        self.fill(x, cy - 17.0, w, 34.0, 17.0, accent(), if hot { 0.85 } else { 1.0 });
        self.text(t, x + w / 2.0, cy, 0.5, 13.5, 600, 0xffffff);
    }

    fn lines(&mut self, t: &str, x: f32, y: f32, room: f32, size: f32, rgb: u32) -> f32 {
        let (most, me) = (room * self.s, std::cell::RefCell::new(&mut *self));
        let all = toast::wrap(t, most, 4, |t| me.borrow_mut().mask(t, size, 400).w as f32);
        for (i, l) in all.iter().enumerate() {
            self.text(l, x, y + i as f32 * (size + 4.5), 0.0, size, 400, rgb);
        }
        y + all.len() as f32 * (size + 4.5)
    }

    fn change_hello(&mut self, before: &Photo, foot: f32) {
        self.change_head(tr("Transforma tu PC en un minuto", "Transform your PC in a minute"), tr("Dock, fondo, carpetas, punteros, sonidos y ventanas, todo a la vez.", "Dock, wallpaper, folders, pointers, sounds and windows, all at once."));
        let r = self.px(AIR + 24.0, AIR + TOP, VIEW.0, VIEW.1);
        self.c.photo(r, before, 14.0 * self.s);
        self.text(tr("Así se ve ahora", "This is how it looks now"), AIR + 24.0 + VIEW.0 / 2.0, AIR + TOP + VIEW.1 + 16.0, 0.5, 12.0, 400, self.dim());
        let mut y = AIR + TOP + 14.0;
        for (glyph, title, text) in [
            ("\u{e790}", tr("Elige y mira", "Choose and see"), tr("12 estilos listos. Ves cómo queda antes de poner nada.", "12 ready styles. You see the result before anything is applied.")),
            ("\u{e7a7}", tr("Con marcha atrás", "You can go back"), tr("Si no te gusta, un clic deja todo como estaba, también Windows.", "If you don't like it, one click puts everything back, Windows too.")),
            ("\u{e72e}", tr("Se queda en tu PC", "It stays on your PC"), tr("La foto de tu escritorio es para el antes y después. Nadie la recibe.", "The picture of your desktop is for the before and after. Nobody receives it.")),
        ] {
            let x = AIR + SIDE;
            self.fill(x, y, 38.0, 38.0, 10.0, accent(), 1.0);
            self.text(glyph, x + 19.0, y + 19.0, 0.5, 17.0, 400, 0xffffff);
            self.text(title, x + 52.0, y + 8.0, 0.0, 14.5, 600, self.fg);
            self.lines(text, x + 52.0, y + 28.0, REST - 52.0, 12.5, self.dim());
            y += 104.0;
        }
        self.pale(tr("Ahora no", "Not Now"), AIR + 24.0, foot, 110.0, Do::Close);
        self.bold(tr("Empezar", "Start"), AIR + W - 24.0 - 150.0, foot, 150.0, Do::Change(Go::Next));
    }

    /// Cómo quedaría el escritorio: el fondo, la barra, una ventana y el dock.
    fn scene(&mut self, c: &Config, photo: &Photo, lens: Lens, top: &str, windows: bool, light: bool) {
        let (x, y, (w, h)) = (AIR + 24.0, AIR + TOP, VIEW);
        self.view(photo, lens, x, y, w, h);
        let light = c.theme == "claro" || c.theme == "auto" && light;
        let tint = c.color.unwrap_or(if light { 0xf4f4f6 } else { 0x26262a });
        if top == "completa" {
            self.fill(x + 8.0, y + 6.0, w - 16.0, 17.0, 8.5, tint, c.opacity.max(0.35));
            self.text("9:41", x + w - 20.0, y + 14.5, 1.0, 9.5, 600, ink(tint));
        }
        if top != "no" {
            self.fill(x + w / 2.0 - 52.0, y + 6.0, 104.0, 19.0, 9.5, 0x000000, 1.0);
            self.fill(x + w / 2.0 - 42.0, y + 11.0, 9.0, 9.0, 2.5, c.accent, 1.0);
        }
        // Una ventana con carpetas.
        let (wx, wy, ww, wh) = (x + 40.0, y + 52.0, 236.0, 146.0);
        let (page, fg) = if light { (0xffffff, 0x1c1c1e) } else { (0x202024, 0xffffff) };
        self.fill(wx, wy, ww, wh, 10.0, page, 0.96);
        self.fill(wx + 1.0, wy + 26.0, ww - 2.0, 1.0, 0.0, fg, 0.12);
        if windows {
            for (i, rgb) in [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate() {
                self.fill(wx + 11.0 + i as f32 * 14.0, wy + 9.0, 9.0, 9.0, 4.5, rgb, 1.0);
            }
        } else {
            for (i, g) in ["\u{e921}", "\u{e922}", "\u{e8bb}"].into_iter().enumerate() {
                self.text(g, wx + ww - 52.0 + i as f32 * 19.0, wy + 13.5, 0.5, 7.0, 400, fg);
            }
        }
        let folder = if windows { c.accent } else { 0xffca3a };
        for i in 0..3 {
            let (fx, fy) = (wx + 24.0 + i as f32 * 68.0, wy + 48.0);
            self.fill(fx, fy, 22.0, 12.0, 4.0, crate::icons::mix(folder, 0, 0.2), 1.0);
            self.fill(fx, fy + 5.0, 50.0, 34.0, 5.0, folder, 1.0);
            self.fill(fx + 7.0, fy + 50.0, 36.0, 5.0, 2.5, fg, 0.4);
        }
        // El dock y un panel, los mismos de la galería, más grandes.
        let k = w / styles::CELL.0;
        self.s *= k;
        self.little(c, x / k, y / k, light);
        self.s /= k;
    }

    fn change_styles(&mut self, shelf: &Shelf, pick: usize, raw: &Photo, lens: Lens) {
        // Las mismas tarjetas de la galería, un poco más pequeñas.
        let (w, gap) = (100.0, (REST - 300.0) / 2.0);
        let k = w / styles::CELL.0;
        let h = styles::CELL.1 * k;
        for i in 0..READY.len() {
            let (x, y) = (AIR + SIDE + (i % 3) as f32 * (w + gap), AIR + TOP + (i / 3) as f32 * 86.0);
            let hot = self.zone(x, y, w, h + 20.0, Do::Change(Go::Style(i)));
            let (c, photo) = shelf.look(i);
            self.s *= k;
            self.view(photo.unwrap_or(raw), lens, x / k, y / k, styles::CELL.0, styles::CELL.1);
            self.little(c, x / k, y / k, false);
            self.s /= k;
            let on = i == pick;
            if on || hot {
                self.ring(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 12.5, if on { accent() } else { self.fg }, if on { 1.0 } else { 0.5 }, if on { 2.5 } else { 1.5 });
            }
            let name = READY[i];
            self.fit(tr(name.0, name.1), x + w / 2.0, y + h + 11.0, 0.5, 11.5, if on { 600 } else { 400 }, self.fg, w);
        }
    }

    fn change_few(&mut self, apps: &[App1], top: &str, windows: bool) {
        let (x, mut y) = (AIR + SIDE, AIR + TOP);
        self.text(tr("Apps en el dock", "Apps in the dock"), x, y + 6.0, 0.0, 13.5, 600, self.fg);
        y += 24.0;
        for (i, a) in apps.iter().enumerate() {
            let (ax, ay) = (x + (i % 6) as f32 * 54.0, y + (i / 6) as f32 * 56.0);
            let hot = self.zone(ax, ay, 48.0, 50.0, Do::Change(Go::App(i)));
            self.fill(ax, ay, 48.0, 50.0, 11.0, self.fg, if hot { 0.2 } else { 0.08 });
            let at = self.px(ax + 6.0, ay + 7.0, 36.0, 36.0);
            match &a.icon {
                Some(icon) => self.c.image(icon, at, if a.on { 1.0 } else { 0.3 }),
                None => self.text("\u{e737}", ax + 24.0, ay + 25.0, 0.5, 22.0, 400, self.dim()),
            }
            if a.on {
                self.fill(ax + 33.0, ay + 33.0, 16.0, 16.0, 8.0, 0x30b158, 1.0);
                self.text("\u{e73e}", ax + 41.0, ay + 41.0, 0.5, 8.0, 400, 0xffffff);
            }
        }
        y += apps.len().div_ceil(6) as f32 * 56.0 + 18.0;
        self.text(tr("Barra de arriba", "Top bar"), x, y, 0.0, 13.5, 600, self.fg);
        y += 18.0;
        self.fill(x, y, REST, 30.0, 15.0, self.fg, 0.1);
        let w = REST / 3.0;
        for (i, (t, v)) in [(tr("Completa", "Full"), "completa"), (tr("Solo notch", "Notch only"), "notch"), (tr("No", "Off"), "no")].into_iter().enumerate() {
            let x = x + i as f32 * w;
            self.zone(x, y, w, 30.0, Do::Change(Go::Top(v)));
            if top == v {
                self.fill(x + 2.0, y + 2.0, w - 4.0, 26.0, 13.0, accent(), 1.0);
            }
            self.text(t, x + w / 2.0, y + 15.0, 0.5, 12.5, 400, if top == v { 0xffffff } else { self.fg });
        }
        y += 50.0;
        self.zone(x, y - 6.0, REST, 74.0, Do::Change(Go::Windows));
        self.text(tr("También Windows", "Windows too"), x, y + 8.0, 0.0, 13.5, 600, self.fg);
        self.toggle(x + REST - 42.0, y + 8.0, windows);
        self.lines(tr("Carpetas, punteros, colores, sonidos, terminal, pantalla de bloqueo y los botones de las ventanas.", "Folders, pointers, colors, sounds, terminal, lock screen and the window buttons."), x, y + 32.0, REST, 12.0, self.dim());
    }

    fn change_end(&mut self, before: &Photo, after: Option<&Photo>, first: bool, said: &str, foot: f32) {
        self.change_head(tr("Listo, este es tu PC ahora", "Done, this is your PC now"), tr("¿Te gusta? Si no, vuelve atrás y queda como estaba.", "Do you like it? If not, go back and it will be as it was."));
        let w = (W - 24.0 * 3.0) / 2.0;
        let h = (w * before.tall() / before.wide()).min(300.0);
        for (i, (p, t)) in [(Some(before), tr("Antes", "Before")), (after, tr("Después", "After"))].into_iter().enumerate() {
            let x = AIR + 24.0 + i as f32 * (w + 24.0);
            let r = self.px(x, AIR + TOP + 14.0, w, h);
            if let Some(p) = p {
                self.c.photo(r, p, 12.0 * self.s);
            }
            self.text(t, x + w / 2.0, AIR + TOP + h + 32.0, 0.5, 13.5, 600, self.fg);
        }
        if first && said.is_empty() {
            self.fit(tr("Volver atrás deja Windows como estaba y Dockito con su aspecto normal.", "Going back leaves Windows as it was and Dockito with its normal look."), AIR + W / 2.0, foot - 58.0, 0.5, 12.0, 400, self.dim(), W - 48.0);
        }
        let hint = if said.is_empty() { tr("La imagen solo sale de tu PC si tú la mandas. Antes de hacerlo, mira que no muestre nada privado.", "The image only leaves your PC if you send it. Before you do, check it shows nothing private.") } else { said };
        self.fit(hint, AIR + W / 2.0, foot - 38.0, 0.5, 12.0, 400, self.dim(), W - 48.0);
        self.pale(tr("Volver atrás", "Go Back"), AIR + 24.0, foot, 130.0, Do::Change(Go::Undo));
        self.pale(tr("Compartir imagen", "Share Image"), AIR + W - 24.0 - 150.0 - 162.0, foot, 150.0, Do::Change(Go::Share));
        self.bold(tr("Listo", "Done"), AIR + W - 24.0 - 150.0, foot, 150.0, Do::Change(Go::Next));
    }

    /// El avance cuando no hay notch.
    fn progress(&mut self, j: &Job, tint: u32) {
        let (w, h) = (330.0, 74.0);
        let (x, y) = (AIR + (W - w) / 2.0, AIR + (H - h) / 2.0);
        self.fill(x, y, w, h, 24.0, tint, 0.92);
        self.text(&j.name, x + 24.0, y + 24.0, 0.0, 14.0, 600, self.fg);
        self.text(&j.note, x + w - 24.0, y + 24.0, 1.0, 12.0, 400, self.dim());
        self.fill(x + 24.0, y + 46.0, w - 48.0, 6.0, 3.0, self.fg, 0.18);
        self.fill(x + 24.0, y + 46.0, ((w - 48.0) * j.part.unwrap_or(0.0)).max(6.0), 6.0, 3.0, accent(), 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_apps_keeps_the_rest() {
        let p = |s: &str| Pin { path: s.into(), icon: None };
        // «z» no salía en la lista: no se pierde. «c» estaba abierta y se agrega al final.
        let got = pinned(&[p("a"), p("b"), p("z")], &[(p("a"), true), (p("b"), false), (p("c"), true), (p("d"), false)]);
        assert_eq!(got.iter().map(|p| &*p.path).collect::<Vec<_>>(), ["a", "z", "c"]);
    }
}
