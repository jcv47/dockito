//! Los avisos que van llegando, en una tarjeta de cristal. Es el mismo aviso de Windows, con otra
//! cara: el suyo se aparta de la pantalla mientras dura, y al tocar la tarjeta se toca el de verdad.
//! Así manda Windows: No molestar, los sonidos, cuánto duran y qué se abre. Si Dockito falla, el
//! siguiente sale donde siempre.

use super::{liquid::{AIR, Liquid}, settings::*, top::{BAR, Pane, Pop}, *};
use std::sync::{Arc, Mutex, atomic::{AtomicU8, Ordering::Relaxed}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}};
use windows::Win32::{Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, System::Com::*, UI::Accessibility::*};

const W: f32 = 360.0;
const GAP: f32 = 10.0;
/// Lo que cabe en la segunda parte de la tarjeta.
const LINES: usize = 3;
/// Donde se responde, y los botones.
const ROW: f32 = 38.0;

/// Cómo salió el último aviso, para poder decirlo en Ajustes.
static LAST: AtomicU8 = AtomicU8::new(0);

pub fn last() -> &'static str {
    match LAST.load(Relaxed) {
        0 => "",
        1 => tr("El último salió en cristal.", "The last one came out on glass."),
        2 => tr("El último salió con el de Windows: había algo a pantalla completa.", "The last one used the Windows style: something was in full screen."),
        3 => tr("El último salió con el de Windows: trae una lista para elegir.", "The last one used the Windows style: it has a list to choose from."),
        4 => tr("El último salió con el de Windows: no dejó escribir desde aquí.", "The last one used the Windows style: it did not allow typing from here."),
        _ => tr("El último salió con el de Windows: no se pudo leer. Código en avisos.txt.", "The last one used the Windows style: it could not be read. Details in avisos.txt."),
    }
}

#[derive(Clone)]
struct Card {
    from: String,
    title: String,
    text: String,
    icon: Option<Arc<Img>>,
    field: Option<Field>,
    /// Lo que dice cada botón, y si ya se puede usar.
    verbs: Vec<(String, bool)>,
}

/// Dónde se responde. Se escribe en el de Windows, aunque no se vea; aquí se copia.
#[derive(Clone, PartialEq)]
struct Field {
    hint: String,
    text: String,
    focus: bool,
}

/// Qué se le hace al aviso de verdad.
enum Act {
    Open,
    Quit,
    Write,
    Verb(usize),
}

impl PartialEq for Card {
    fn eq(&self, o: &Self) -> bool {
        (&self.from, &self.title, &self.text, &self.field, &self.verbs) == (&o.from, &o.title, &o.text, &o.field, &o.verbs)
    }
}

impl Card {
    /// Un solo botón va al lado de donde se responde.
    fn beside(&self) -> bool {
        self.field.is_some() && self.verbs.len() == 1
    }

    fn height(&self, lines: usize) -> f32 {
        let rows = self.field.is_some() as u8 + (!self.verbs.is_empty() && !self.beside()) as u8;
        height(lines) + rows as f32 * ROW + if rows > 0 { 4.0 } else { 0.0 }
    }
}

pub struct Toast {
    window: HWND,
    /// Vacía, el de Windows ya se fue.
    cards: Arc<Mutex<Vec<Card>>>,
    /// Cuál se tocó, y para qué. Al soltarlo, el hilo termina.
    tx: Sender<(usize, Act)>,
    face: Option<Face>,
}

struct Face {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    cards: Vec<(Card, Vec<String>)>,
    shown: f32,
    gone: bool,
}

/// Parte el texto en renglones de `max` de ancho; lo que sobra se corta en el último.
pub fn wrap(text: &str, max: f32, most: usize, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let last = out.last_mut().unwrap();
        let more = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || out.len() == most || width(&more) <= max {
            *out.last_mut().unwrap() = more;
        } else {
            out.push(word.into());
        }
    }
    out.retain(|l| !l.is_empty());
    out
}

fn height(lines: usize) -> f32 {
    (50.0 + lines as f32 * 17.0).max(68.0)
}

fn put(h: HWND, x: i32, y: i32) {
    let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// Fuera de todas las pantallas.
fn away(h: HWND) {
    let (left, top) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) };
    let mut r = RECT::default();
    if unsafe { GetWindowRect(h, &mut r) }.is_ok() && r.right > left {
        put(h, left - 2 * (r.right - r.left) - 100, top);
    }
}

/// A donde Windows la había puesto, contando desde abajo: el alto cambia de un aviso a otro. Si no se
/// alcanzó a ver, a su esquina de siempre.
fn back(h: HWND, home: RECT) {
    let (mut r, mut area) = (RECT::default(), RECT::default());
    unsafe {
        let _ = GetWindowRect(h, &mut r);
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut area).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let at = if MonitorFromRect(&home, MONITOR_DEFAULTTONULL).is_invalid() { area } else { home };
        put(h, at.right - (r.right - r.left), at.bottom - (r.bottom - r.top));
    }
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    let ok = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut v).cast(), 4) };
    ok.is_err() || v != 0
}

struct Eyes {
    auto: IUIAutomation,
    all: IUIAutomationCondition,
}

impl Eyes {
    fn open() -> Result<Self> {
        unsafe {
            let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self { all: auto.CreateTrueCondition()?, auto })
        }
    }

    fn list(&self, from: &IUIAutomationElement) -> Result<Vec<IUIAutomationElement>> {
        let found = unsafe { from.FindAll(TreeScope_Descendants, &self.all) }?;
        Ok((0..unsafe { found.Length() }?).filter_map(|i| unsafe { found.GetElement(i) }.ok()).collect())
    }

    fn toasts(&self, h: HWND) -> Result<Vec<IUIAutomationElement>> {
        // Normal, Flexible o Priority: cambia con la versión de Windows y la clase de aviso.
        let is = |e: &IUIAutomationElement| unsafe { e.CurrentAutomationId() }.is_ok_and(|id| id.to_string().ends_with("ToastView"));
        Ok(self.list(&unsafe { self.auto.ElementFromHandle(h) }?)?.into_iter().filter(is).collect())
    }

    /// Los botones propios del aviso, sin los de Windows ni el de borrar lo escrito.
    fn verb(e: &IUIAutomationElement) -> bool {
        unsafe {
            e.CurrentControlType().is_ok_and(|k| k == UIA_ButtonControlTypeId)
                && !e.CurrentAutomationId().is_ok_and(|i| ["SettingsButton", "DismissButton", "DeleteButton"].contains(&&*i.to_string()))
                && e.CurrentName().is_ok_and(|n| !n.is_empty())
        }
    }

    /// De qué está hecho lo que no se pudo leer: tipos y nombres internos, nunca lo que dice.
    fn note(&self, h: HWND) {
        let all = unsafe { self.auto.ElementFromHandle(h) }.and_then(|e| self.list(&e)).unwrap_or_default();
        let lines: Vec<_> = all.iter().map(|e| unsafe { format!("{} {} {}", e.CurrentControlType().map_or(0, |k| k.0), e.CurrentAutomationId().unwrap_or_default(), e.CurrentClassName().unwrap_or_default().to_string().split_whitespace().next().unwrap_or_default()) }).collect();
        let _ = fs::write(shell::dir().join("avisos.txt"), lines.join("\r\n"));
    }

    /// Lo que dice; nada si trae algo que la tarjeta no sabe mostrar: una lista o dos respuestas.
    fn read(&self, toast: &IUIAutomationElement) -> Result<Option<Card>> {
        let mut card = Card { from: String::new(), title: String::new(), text: String::new(), icon: None, field: None, verbs: vec![] };
        let mut texts = vec![];
        let all = self.list(toast)?;
        // Lo que hay dentro de un botón o de donde se escribe ya se cuenta con ellos.
        let own: Vec<RECT> = all.iter().filter(|e| Self::verb(e) || unsafe { e.CurrentControlType() }.is_ok_and(|k| k == UIA_EditControlTypeId)).filter_map(|e| unsafe { e.CurrentBoundingRectangle() }.ok()).collect();
        let inside = |e: &IUIAutomationElement| unsafe { e.CurrentBoundingRectangle() }.is_ok_and(|r| own.iter().any(|o| r != *o && r.left >= o.left && r.right <= o.right && r.top >= o.top && r.bottom <= o.bottom));
        for e in all.iter() {
            let (kind, id) = unsafe { (e.CurrentControlType()?, e.CurrentAutomationId()?.to_string()) };
            let name = || unsafe { e.CurrentName() }.unwrap_or_default().to_string();
            match &*id {
                "SettingsButton" | "DismissButton" => {}
                "SenderName" => card.from = name(),
                // Windows 10 lo llama TitleText; Windows 11, Title2.
                _ if id.starts_with("Title") && card.title.is_empty() => card.title = name(),
                _ if Self::verb(e) => card.verbs.push((name(), unsafe { e.CurrentIsEnabled() }?.as_bool())),
                _ if kind == UIA_EditControlTypeId => {
                    // Con dos respuestas, mejor la de Windows.
                    if card.field.is_some() { return Ok(None); }
                    let text = unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?.CurrentValue()? }.to_string();
                    card.field = Some(Field { hint: name(), text, focus: unsafe { e.CurrentHasKeyboardFocus() }?.as_bool() });
                }
                _ if inside(e) => {}
                _ if kind == UIA_TextControlTypeId || kind == UIA_HyperlinkControlTypeId => {
                    texts.push(name());
                }
                // ponytail: una foto o un avance no se ven en la tarjeta; están al abrir el aviso.
                _ if kind == UIA_ComboBoxControlTypeId => return Ok(None),
                _ => {}
            }
        }
        // Algunas apps arman el aviso a su manera, sin marcar cuál es el título.
        if card.title.is_empty() && !texts.is_empty() {
            card.title = texts.remove(0);
        }
        card.text = texts.join(" ");
        if card.title.is_empty() {
            card.title = std::mem::take(&mut card.from);
        }
        card.verbs.truncate(5);
        Ok((!card.title.is_empty()).then_some(card))
    }

    fn act(&self, h: HWND, i: usize, act: &Act) -> Result<()> {
        let toasts = self.toasts(h)?;
        let toast = toasts.get(i).ok_or_else(Error::empty)?;
        let find = |is: &dyn Fn(&IUIAutomationElement) -> bool, n: usize| self.list(toast)?.into_iter().filter(|e| is(e)).nth(n).ok_or_else(Error::empty);
        let what = match act {
            Act::Open => toast.clone(),
            Act::Quit => find(&|e| unsafe { e.CurrentAutomationId() }.is_ok_and(|id| id == "DismissButton"), 0)?,
            Act::Verb(n) => find(&Self::verb, *n)?,
            Act::Write => return unsafe { find(&|e| e.CurrentControlType().is_ok_and(|k| k == UIA_EditControlTypeId), 0)?.SetFocus() },
        };
        unsafe { what.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke() }
    }
}

/// Acompaña a los avisos de Windows mientras su ventana está a la vista: pueden salir varios sin que
/// se vaya. `home`: dónde salió. `known`: esa ventana ya mostró otros, así que se le espera más.
fn watch(h: HWND, home: RECT, known: bool, dpi: f32, rx: &Receiver<(usize, Act)>, out: &Mutex<Vec<Card>>, tell: impl Fn()) {
    let show = |cards: Vec<Card>| {
        *out.lock().unwrap_or_else(|e| e.into_inner()) = cards;
        tell();
    };
    let Ok(eyes) = Eyes::open() else { return back(h, home) };
    // `theirs`: el que está a la vista es el de Windows, porque trae más de lo que aquí cabe.
    let (mut seen, mut now, mut theirs, mut next) = (Instant::now(), Vec::<Card>::new(), false, Instant::now());
    // Hasta cuándo se espera a que el de Windows reciba el teclado.
    let mut asked = None::<Instant>;
    while !cloaked(h) {
        if next <= Instant::now() {
            let all = eyes.toasts(h).ok().and_then(|t| t.iter().map(|t| eyes.read(t).ok()).collect::<Option<Vec<_>>>()).unwrap_or_default();
            let mut all = all.into_iter().collect::<Option<Vec<Card>>>();
            let mut why = 3;
            let writing = all.iter().flatten().any(|c| c.field.as_ref().is_some_and(|f| f.focus));
            if writing { asked = None; }
            // No lo recibió: que se responda en el de Windows, a la vista, hasta que se vaya.
            if asked.is_some_and(|t| t < Instant::now()) { (all, why) = (None, 4); }
            match all {
                Some(mut cards) if !cards.is_empty() => {
                    away(h);
                    (seen, theirs) = (Instant::now(), false);
                    LAST.store(1, Relaxed);
                    if cards != now {
                        let old = |c: &Card| now.iter().find(|o| (&o.from, &o.title) == (&c.from, &c.title));
                        let new: Vec<bool> = cards.iter().map(|c| old(c).is_none()).collect();
                        cards.iter_mut().for_each(|c| c.icon = old(c).and_then(|o| o.icon.clone()));
                        show(cards.clone());
                        // El icono tarda más que las letras.
                        cards.iter_mut().zip(&new).filter(|c| *c.1).for_each(|(c, _)| c.icon = crate::quick::icon_of(&c.title, (40.0 * dpi) as i32));
                        if new.contains(&true) { show(cards.clone()); }
                        now = cards;
                    }
                }
                // Entre un aviso y el siguiente pasa un momento sin ninguno.
                Some(_) if theirs || seen.elapsed() < Duration::from_millis(2500) => {}
                // Otra cosa de Windows, no un aviso.
                Some(_) if !known && now.is_empty() => {
                    if LAST.load(Relaxed) == 0 {
                        eyes.note(h);
                    }
                    break;
                }
                gone => {
                    if !theirs {
                        // Ninguno, después de haberlos mostrado: solo se fueron.
                        if gone.is_none() || now.is_empty() {
                            LAST.store(if gone.is_none() { why } else { 5 }, Relaxed);
                            eyes.note(h);
                        }
                        back(h, home);
                        show(vec![]);
                    }
                    (now, theirs) = (vec![], true);
                }
            }
            // Lo escrito cambia poco: con mirarlo dos veces por segundo basta.
            next = Instant::now() + Duration::from_millis(if now.is_empty() && !theirs { 0 } else if writing || asked.is_some() { 50 } else { 450 });
        }
        // Entre un aviso y otro Windows la vuelve a poner en su sitio.
        if !theirs && !now.is_empty() {
            away(h);
        }
        match rx.recv_timeout(Duration::from_millis(if theirs { 120 } else { 30 })) {
            Ok((i, act)) => {
                let _ = eyes.act(h, i, &act);
                if matches!(act, Act::Write) { asked = Some(Instant::now() + Duration::from_millis(700)); }
                next = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
    show(vec![]);
}

impl App {
    /// Salió a la vista una ventana de otra app: puede ser un aviso.
    pub fn toast_seen(&mut self, h: HWND) {
        if self.cfg.toasts == "windows" && !self.calm() || !shell::class_is(h, w!("Windows.UI.Core.CoreWindow")) {
            return;
        }
        if !shell::exe_of(h).is_some_and(|e| e.to_lowercase().ends_with(r"\shellexperiencehost.exe")) {
            return;
        }
        // Un juego abierto detrás de otra cosa no estorba.
        if self.fullscreen || self.game.is_some_and(|g| g == unsafe { GetForegroundWindow() }) {
            if self.toast_window == Some(h) {
                LAST.store(2, Relaxed);
            }
            return;
        }
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(h, &mut r) };
        // Ya se sabe que es la de los avisos: ni alcanza a verse.
        let known = self.toast_window == Some(h);
        if known {
            away(h);
        }
        let ((tx, rx), cards) = (channel(), Arc::new(Mutex::new(vec![])));
        let (list, dpi, window, me) = (cards.clone(), self.dpi, h.0 as isize, self.hwnd.0 as isize);
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            watch(HWND(window as *mut _), r, known, dpi, &rx, &list, || {
                let _ = PostMessageW(Some(HWND(me as *mut _)), WM_TOAST, WPARAM(0), LPARAM(0));
            });
            CoUninitialize();
        });
        self.toast = Some(Toast { window: h, cards, tx, face: None });
    }

    /// Una vez por segundo, por si Windows no avisó que salió.
    pub fn toast_tick(&mut self) {
        // Si alguien lo acompaña, ya decidió qué hacer con él.
        if self.cfg.toasts == "windows" && !self.calm() || self.toast.as_ref().is_some_and(|t| Arc::strong_count(&t.cards) > 1) {
            return;
        }
        let mut h = HWND::default();
        while let Ok(next) = unsafe { FindWindowExW(None, Some(h), w!("Windows.UI.Core.CoreWindow"), None) } {
            h = next;
            let mut r = RECT::default();
            let seen = unsafe { IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() } && !cloaked(h) && !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_invalid();
            // El centro de notificaciones y los demás paneles son más anchos o más altos.
            if seen && ((r.right - r.left) as f32) < 420.0 * self.dpi && ((r.bottom - r.top) as f32) < 640.0 * self.dpi {
                self.toast_seen(h);
            }
        }
    }

    pub fn toast_news(&mut self) {
        let (scr, d) = (Self::screen(), self.dpi);
        let Some(mut t) = self.toast.take() else { return };
        let cards = t.cards.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Con el panel abierto ya sale en su lista, y taparía el botón de borrarlas.
        // Con los avisos en silencio no sale ninguno, salvo los recordatorios propios.
        let cards = if self.calm() { cards.into_iter().filter(|c| c.from.to_lowercase().contains("dockito")).collect() } else { cards };
        let listed = self.cfg.panel_notes && self.panel.as_ref().is_some_and(|p| p.lists());
        if cards.is_empty() || listed {
            // Se guarda: mientras su ventana siga a la vista pueden llegar más.
            t.face.iter_mut().for_each(|f| f.gone = true);
            self.toast = Some(t);
            return self.isle_unpop();
        }
        self.toast_window = Some(t.window);
        // Con la isla, uno sencillo salta en ella. Con respuesta o botones, o varios a la vez, en su tarjeta.
        if let [c] = &cards[..] && c.field.is_none() && c.verbs.is_empty() && self.cfg.isle && self.cfg.isle_pops {
            let text = if c.text.is_empty() { &c.from } else { &c.text };
            if self.isle_pop(Pop::note("\u{ea8f}", accent(), &c.title, text, c.icon.clone(), true)) {
                t.face.iter_mut().for_each(|f| f.gone = true);
                self.toast = Some(t);
                return;
            }
        }
        self.isle_unpop();
        let wide = |s: &str| shell::text(&[(s, 12.5 * d, 400)]).w as f32 / d;
        let cards: Vec<_> = cards.into_iter().map(|c| { let l = wrap(&c.text, W - 92.0, LINES, wide); (c, l) }).collect();
        let h = cards.iter().map(|c| c.0.height(c.1.len()) + GAP).sum::<f32>() - GAP;
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        if let Some(f) = t.face.as_mut().filter(|f| f.pane.size == size) {
            (f.cards, f.pane.dirty, f.gone) = (cards, true, false);
        } else {
            let shown = t.face.take().map_or(0.0, |f| f.shown);
            let below = |e: Edge| if self.cfg.edge == e { self.thick() + self.margin() } else { 0.0 };
            let y = if self.cfg.toasts == "abajo" {
                scr.bottom - ((below(Edge::Bottom) + 14.0 - AIR) * d) as i32 - size.cy
            } else {
                scr.top + ((if self.cfg.top == "completa" { BAR } else { 0.0 } + 12.0 - AIR) * d) as i32
            };
            let at = POINT { x: scr.right - ((below(Edge::Right) + 14.0 - AIR) * d) as i32 - size.cx, y };
            let liquid = self.behind(at, size);
            t.face = Pane::new(w!("DockitoAviso"), size.cx as f32, size.cy as f32).map(|pane| Face { pane, liquid, texts: Texts::new(), at, cards, shown, gone: false });
        }
        self.toast = Some(t);
    }

    /// Abre el aviso de Windows que se ve en la isla.
    pub fn toast_open(&self) {
        if let Some(t) = &self.toast {
            let _ = t.tx.send((0, Act::Open));
        }
    }

    pub fn step_toast(&mut self, dt: f32) -> bool {
        let Some(f) = self.toast.as_mut().and_then(|t| t.face.as_mut()) else { return false };
        let goal = if f.gone { 0.0 } else { 1.0 };
        if f.shown == goal && !f.gone {
            return false;
        }
        f.shown = if f.gone { (f.shown - dt / 0.2).max(0.0) } else { (f.shown + dt / 0.28).min(1.0) };
        if f.gone && f.shown == 0.0 {
            self.toast.iter_mut().for_each(|t| t.face = None);
            return false;
        }
        f.pane.alpha = f.shown;
        if !f.pane.dirty {
            f.show(self.dpi);
        }
        true
    }

    pub fn draw_toast(&mut self) {
        let Some(mut t) = self.toast.take_if(|t| t.face.as_ref().is_some_and(|f| f.pane.dirty)) else { return };
        let Some(f) = &mut t.face else { return };
        let d = self.dpi;
        let mut y = AIR;
        let slots: Vec<Rect> = f.cards.iter().map(|c| { let r = Rect { x: AIR, y, w: W, h: c.0.height(c.1.len()) }; y += r.h + GAP; r }).collect();
        let l = self.crystal();
        // ponytail: la foto de atrás es la del momento en que sale; más opaca, no se nota si cambia.
        let lens = Lens { opacity: l.opacity.max(0.7), ..l };
        let glass = slots.iter().map(|r| Rect { x: (r.x * d).round(), y: (r.y * d).round(), w: (r.w * d).round(), h: (r.h * d).round() }).collect();
        let (blur, at, cards, liquid) = (self.cfg.glass[0] * d, f.at, &f.cards, &mut f.liquid);
        f.pane.alpha = f.shown;
        let place = slide(at, f.shown, d);
        f.pane.paint(&self.cfg, d, &mut f.texts, ink(self.background()), place, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, glass, blur, lens);
            slots.iter().zip(cards).enumerate().for_each(|(i, (r, c))| ui.toast(i, *r, &c.0, &c.1));
        });
        self.toast = Some(t);
    }

    pub fn toast_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(t) = &mut self.toast else { return };
        let Some(f) = t.face.as_mut().filter(|f| !f.gone) else { return };
        f.pane.dirty = true;
        f.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg == WM_LBUTTONUP {
            match f.pane.hit() {
                Some((_, Do::Note(i))) => _ = t.tx.send((i, Act::Open)),
                Some((_, Do::Dismiss(i))) => _ = t.tx.send((i as usize, Act::Quit)),
                Some((_, Do::Answer(i))) => _ = t.tx.send((i, Act::Write)),
                Some((_, Do::Verb(i, n))) => _ = t.tx.send((i, Act::Verb(n))),
                _ => {}
            }
        }
    }
}

/// Entra desde la derecha.
fn slide(at: POINT, shown: f32, d: f32) -> POINT {
    POINT { x: at.x + ((1.0 - shown).powi(3) * 60.0 * d) as i32, y: at.y }
}

impl Face {
    fn show(&self, d: f32) {
        self.pane.show(slide(self.at, self.shown, d), i32::MAX);
    }
}

impl Ui<'_> {
    fn toast(&mut self, i: usize, r: Rect, c: &Card, lines: &[String]) {
        if self.zone(r.x, r.y, r.w, r.h, Do::Note(i)) {
            self.fill(r.x, r.y, r.w, r.h, self.cfg.glass_radius.min(r.h / 2.0), self.fg, 0.06);
        }
        let cy = r.y + height(lines.len()) / 2.0;
        match &c.icon {
            Some(icon) => { let at = self.px(r.x + 14.0, cy - 20.0, 40.0, 40.0); self.c.image(icon, at, 1.0); }
            None => {
                self.fill(r.x + 14.0, cy - 20.0, 40.0, 40.0, 10.0, accent(), 1.0);
                self.text("\u{ea8f}", r.x + 34.0, cy, 0.5, 18.0, 400, ink(accent()));
            }
        }
        let (x, w) = (r.x + 66.0, r.w - 92.0);
        // Todo el bloque, centrado.
        let mut y = cy - (32.0 + lines.len() as f32 * 17.0) / 2.0 + 8.0;
        self.fit(&c.from, x, y, 0.0, 11.5, 400, self.dim(), w - 16.0);
        y += 17.0;
        self.fit(&c.title, x, y, 0.0, 14.0, 600, self.fg, w);
        for l in lines {
            y += 17.0;
            self.fit(l, x, y, 0.0, 12.5, 400, self.fg, w);
        }
        let (bx, by) = (r.x + r.w - 32.0, r.y + 10.0);
        let hot = self.zone(bx, by, 22.0, 22.0, Do::Dismiss(i as u32));
        self.fill(bx, by, 22.0, 22.0, 11.0, self.fg, if hot { 0.24 } else { 0.1 });
        self.text("\u{e8bb}", bx + 11.0, by + 11.0, 0.5, 8.0, 400, self.fg);
        let (x, w, mut y) = (r.x + 14.0, r.w - 28.0, r.y + height(lines.len()) - 4.0);
        if let Some(f) = &c.field {
            let w = if c.beside() { w - 96.0 } else { w };
            let hot = self.zone(x, y, w, ROW - 8.0, Do::Answer(i));
            self.fill(x, y, w, ROW - 8.0, 15.0, self.fg, if hot || f.focus { 0.18 } else { 0.1 });
            self.typed(x + 14.0, y + 15.0, w - 28.0, 12.5, &spot::Typed { text: &f.text, from: &f.text, to: &f.text, caret: f.focus, note: "" }, &f.hint);
            if !c.beside() { y += ROW; }
        }
        let (n, x, w) = if c.beside() { (1.0, x + w - 88.0, 88.0) } else { (c.verbs.len() as f32, x, w) };
        let each = (w - 8.0 * (n - 1.0)) / n;
        for (k, (name, on)) in c.verbs.iter().enumerate() {
            let bx = x + k as f32 * (each + 8.0);
            let hot = *on && self.zone(bx, y, each, ROW - 8.0, Do::Verb(i, k));
            self.fill(bx, y, each, ROW - 8.0, 15.0, self.fg, if hot { 0.24 } else { 0.12 });
            self.fit(name, bx + each / 2.0, y + 15.0, 0.5, 12.5, 600, if *on { self.fg } else { self.dim() }, each - 16.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_wrapped() {
        let w = |t: &str, max: f32| wrap(t, max, 3, |s| s.chars().count() as f32);
        assert_eq!(w("hola que tal estás", 9.0), ["hola que", "tal estás"]);
        assert_eq!(w("a b c d e f g h", 3.0), ["a b", "c d", "e f g h"]);
        assert_eq!(w("larguísima", 3.0), ["larguísima"]);
        assert!(w("  ", 3.0).is_empty());
    }
}
