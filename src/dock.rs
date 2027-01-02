//! El dock: estado, entrada, animación y menús.

use panel::Part;
use crate::{config::{Config, Edge, Pin}, desk, draw::*, glass::Glass, install, lang::{self, tr}, shell::{self, wide}, update};
mod change;
mod community;
mod control;
mod emojis;
pub mod deskmenu;
pub mod finder;
mod guide;
mod lights;
mod liquid;
mod look;
mod modes;
mod motion;
pub mod orders;
mod panel;
pub mod pop;
mod buds;
pub mod hands;
mod cast;
mod phone;
mod tips;
mod piles;
mod calendar;
mod cinema;
pub use cinema::TYPES as VIDEOS;
mod beat;
mod float;
mod gadget;
mod glance;
pub mod wall;
mod welcome;
pub use gadget::Idle;
mod bulletin;
mod toast;
mod pets;
mod pick;
mod props;
mod own;
mod held;
mod tasks;
mod unzip;
pub mod desktop;
mod downloads;
mod settings;
mod notice;
pub use notice::ask;
pub mod shot;
mod slide;
mod spot;
mod start;
mod mission;
mod near;
mod stage;
mod styles;
mod switch;
mod top;
mod tray;
mod usb;
mod visit;
mod volume;

pub use top::words;

use std::{cell::RefCell, collections::HashMap, fs, mem::size_of, path::PathBuf, rc::Rc, time::{Duration, Instant, SystemTime}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification}, Threading::CreateMutexW},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// El brillo que eligió el usuario; el atenuado antes de apagar la pantalla no pasa por aquí.
const LIGHT: GUID = windows::Win32::System::SystemServices::GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS;
const WM_APPBAR: u32 = WM_APP + 1;
const WM_SETTINGS: u32 = WM_APP + 2;
const WM_UPDATE: u32 = WM_APP + 3;
const WM_MEDIA: u32 = WM_APP + 4;
const WM_FOUND: u32 = WM_APP + 5;
const WM_QUICK: u32 = WM_APP + 6;
/// Llegaron eventos, el clima o un clic en un aviso.
const WM_NEWS: u32 = WM_APP + 7;
/// El aviso a la vista cambió o se fue.
const WM_TOAST: u32 = WM_APP + 9;
/// Llegó el historial de Windows + V (ver `tray`).
const WM_CLIPS: u32 = WM_APP + 10;
/// Noticias de la salida de sonido (ver `pods`).
const WM_PODS: u32 = WM_APP + 11;
/// Un gesto en el panel táctil.
const WM_SWIPE: u32 = WM_APP + 12;
/// Noticias del otro PC (ver `hands`).
const WM_LINK: u32 = WM_APP + 13;
/// Algo del celular (ver `phone`).
const WM_PHONE: u32 = WM_APP + 14;
/// Cambiaron los iconos de Windows.
pub const WM_ICONS: u32 = WM_APP + 8;
/// Del icono junto al reloj, en el "Windows base"; con `wParam` en `FREED`, que ya se liberó la memoria.
const WM_TRAY: u32 = WM_APP + 15;
const FREED: usize = 1 << 16;
/// Noticias de una memoria USB (ver `usb`).
const WM_USB: u32 = WM_APP + 16;

enum Ev {
    Move(i32, i32),
    Leave,
    Down,
    Up,
    Middle,
    Menu,
    Drop(Vec<String>),
    Windows,
    Opened(HWND),
    /// Una ventana pide atención: Windows haría brillar su botón.
    Called(HWND),
    Tick,
    /// Alguien copió algo, o soltó archivos en el notch.
    Copied,
    Clips,
    /// Algo de la captura de pantalla (ver `shot`).
    Shot(String),
    Shelf(Vec<String>),
    Fullscreen(bool),
    Relayout,
    /// Windows cambió de claro a oscuro o de color.
    Theme,
    /// Windows tiene otros iconos.
    Icons,
    /// Los de Dockito, o con `true` la Configuración del PC.
    OpenSettings(bool),
    /// Suceso en la ventana de otra app.
    Notice(u32, HWND),
    Corner(u32),
    /// Mensaje de la barra superior o su notch, tal cual.
    Top(HWND, u32, WPARAM, LPARAM),
    /// Atajo de teclado, por su número.
    Hotkey(usize),
    /// Un clic en el icono junto al reloj, o cero si se acabó de liberar la memoria.
    Tray(u32),
    /// Mensaje del panel de Alt + Tab.
    Switch(u32, LPARAM),
    Stage(HWND, u32, LPARAM),
    Mission(HWND, u32, LPARAM),
    /// La ventana de delante se movió (ver `lights`).
    Moved(HWND),
    /// El PC se bloqueó o se desbloqueó.
    Session(u32),
    /// Mensaje de la ventana de búsqueda, tal cual.
    Spot(u32, WPARAM, LPARAM),
    /// Mensaje del panel de notificaciones, tal cual.
    Panel(u32, WPARAM, LPARAM),
    /// Mensaje del calendario, tal cual.
    Calendar(u32, WPARAM, LPARAM),
    Bulletin(u32, LPARAM),
    Change(u32, LPARAM),
    Glance(u32, LPARAM),
    /// Mensaje de la tarjeta de los audífonos, tal cual, y lo que se sabe de ellos.
    Buds(u32, LPARAM),
    /// Llegaron (o se fueron) discos con esas letras; lo que ya se sabe de ellos; y mensaje de su tarjeta (ver `usb`).
    Plugged(bool, u32),
    Usb,
    UsbCard(u32, LPARAM),
    /// Mensaje de la tarjeta para elegir pantalla o lugar, tal cual (ver `pick`).
    Pick(u32, WPARAM, LPARAM),
    /// Mensaje del panel de emojis, tal cual.
    Emojis(u32, WPARAM, LPARAM),
    Pods(usize, isize),
    /// Lo que pasa con el otro PC, y archivos soltados en el borde.
    Hands(usize, isize),
    Phone,
    HandsDrop(Vec<String>),
    /// Mensaje de una esquina activa, y un gesto de tres dedos.
    Tip(HWND, u32),
    /// El mouse en el borde de otro monitor (ver `visit`).
    Bridge(HWND, u32),
    Swipe(usize),
    /// Mensaje de una pila abierta, tal cual.
    Pile(u32, WPARAM, LPARAM),
    /// Mensaje de la tarjeta de un aviso, tal cual.
    Toast(u32, LPARAM),
    ToastNews,
    /// La píldora del volumen ya sabe cuánto hay.
    Volume,
    /// Un cuadro del latido con la música.
    Beat,
    /// Cambió el brillo de la pantalla.
    Light(u32),
    /// Un paso de las mascotas.
    Pets,
    /// El disco del escritorio gira un poco.
    Spin,
    /// Mensaje de un widget del escritorio, tal cual.
    Desktop(HWND, u32, LPARAM),
    /// Llegó algo de internet; con `true`, se pulsó un aviso.
    News(bool),
    /// La búsqueda de actualizaciones terminó.
    Updated,
    /// Mensaje de la ventana de ajustes, tal cual.
    Settings(u32, WPARAM, LPARAM),
}

// La ventana solo encola; el bucle principal procesa. Así un mensaje que llega
// mientras hay un menú abierto o dentro de otra llamada nunca reentra en App.
thread_local!(static QUEUE: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) });

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Start,
    App,
    Sep,
    Trash,
    /// Su `path` dice cuál (ver `gadget`).
    Widget,
    Clock,
    /// Un enlace que llegó del celular (ver `phone`).
    Link,
}

struct Item {
    kind: Kind,
    path: String,
    pinned: bool,
    wins: Vec<HWND>,
}

enum Act {
    Focus(HWND),
    /// Sacar esa ventana en una flotante.
    Float(HWND),
    /// Expulsar la memoria con esa letra.
    Eject(char),
    /// Los iconos junto al reloj.
    ClockIcons,
    /// Poner esa ventana en una parte de la pantalla (ver `tile::PLACES`).
    Place(HWND, usize),
    Launch(String),
    Close(Vec<HWND>),
    Pin(String),
    Unpin(String),
    /// Fijar o quitar del menú Inicio.
    PinMenu(String, bool),
    /// El menú de Windows para esa app, abierto desde esa ventana.
    More(HWND, String),
    Power(usize),
    Set(&'static str, String),
    EmptyTrash,
    Link(phone::Take),
    Notices,
    Quick,
    Calendar,
    Widgets,
    Background,
    Mode(usize),
    /// Entrar a un modo y cerrar estas apps.
    Enter(usize, Vec<String>),
    Modes,
    /// Liberar la memoria, y ver en qué se va.
    Free,
    Tune,
    /// Qué hace una esquina o un gesto (ver `tips`).
    Move(usize, usize),
    Settings,
    Guide,
    Quit,
}

/// Cuánto les falta a la barra y a cada elemento; `None`, los que acaban de llegar.
struct Glide {
    from: Instant,
    bar: (f32, f32),
    each: Vec<Option<f32>>,
}

/// Lo que espera el dock que sacó una tecla a que llegue el mouse.
const CALLED: Duration = Duration::from_secs(5);
const GLIDE: f32 = 0.28;
/// Un salto del icono, y cuánto salta el de una app que llama: cuatro saltos.
const JUMP: f32 = 0.6;
const CALL: f32 = 4.0 * JUMP;
/// Si la app sigue llamando pasado este rato, salta otra vez.
const AGAIN: Duration = Duration::from_secs(20);

struct App {
    hwnd: HWND,
    glass: Option<Glass>,
    /// Botón de mostrar escritorio, y si tiene el mouse encima.
    corner: Option<HWND>,
    corner_hot: bool,
    cfg: Config,
    cfg_file: PathBuf,
    cfg_time: Option<SystemTime>,
    items: Vec<Item>,
    icons: HashMap<String, Option<Rc<Img>>>,
    /// Con qué estilo se cargaron, y el color del fondo de escritorio.
    dressed: (Skin, bool),
    /// El color que domina en el fondo, y el promedio.
    wall_tint: std::cell::Cell<Option<(u32, u32)>>,
    icon_px: i32,
    names: HashMap<String, String>,
    targets: HashMap<String, String>,
    owners: HashMap<isize, Option<String>>,
    active: HWND,
    clock_text: (String, String),
    clock_mask: Mask,
    label: (String, Mask),
    // Medidas en px físicos.
    dpi: f32,
    icon: f32,
    pad: f32,
    room: f32,
    win: RECT,
    pos: POINT,
    size: SIZE,
    surface: Option<(HDC, HBITMAP, *mut u32)>,
    // Animación.
    mouse: f32,
    hover: bool,
    grow: f32,
    hide: f32,
    left_at: Instant,
    /// Hasta cuándo se queda a la vista el dock escondido que sacó una tecla.
    called: Option<Instant>,
    fullscreen: bool,
    /// Una ventana maximizada delante, en un PC de una sola pantalla.
    filled: bool,
    /// Los bordes de los demás monitores, y en cuál está el dock de visita.
    bridges: Vec<(HWND, RECT)>,
    visit: Option<RECT>,
    clicks: deskmenu::Clicks,
    /// Si estaba enchufado y cuánto brillo había, la última vez que Windows lo contó.
    lit: Option<(u8, u32)>,
    /// Lo que dice Windows sobre pantalla completa; no se entera de todos los juegos,
    /// ni avisa siempre cuando se acaba: vale mientras siga la ventana de la que habló.
    told_full: Option<HWND>,
    /// Juego abierto: sin barra superior hasta que se cierre o se minimice.
    game: Option<HWND>,
    /// El último juego al que se le dejó libre la memoria.
    fed: HWND,
    /// Si el dock ya se quitó por el "Windows base".
    plain: bool,
    /// Ventana en la que se busca un juego, y cuántas veces se miró.
    probe: (HWND, u32),
    bounce: Vec<(String, Instant)>,
    /// Las ventanas que piden atención, y desde cuándo saltan.
    calls: Vec<(HWND, Instant)>,
    /// Los iconos que cambiaron de sitio van deslizándose hasta el nuevo.
    glide: Option<Glide>,
    /// Icono hundido bajo el clic y cuánto, y cuánto se ve la etiqueta.
    push: (usize, f32),
    tag: f32,
    press: Option<(usize, f32)>,
    dragging: bool,
    dirty: bool,
    light: bool,
    flights: Vec<motion::Flight>,
    closing: Option<motion::Closing>,
    stored: Vec<motion::Stored>,
    /// Dónde estaba cada ventana, y si maximizada.
    rects: HashMap<isize, (RECT, bool)>,
    top: Option<top::Top>,
    /// Con qué se creó `top`: rehacerla mueve las ventanas maximizadas.
    top_made: Option<(String, bool, bool, f32, RECT)>,
    spot: Option<spot::Spot>,
    panel: Option<panel::Panel>,
    book: calendar::Book,
    cal: Option<calendar::Cal>,
    bulletin: Option<bulletin::Bulletin>,
    glance: Option<glance::Glance>,
    buds: Option<buds::Card>,
    usb: Option<usb::Card>,
    /// Las memorias conectadas, y si se están mirando.
    usbs: Vec<usb::Drive>,
    usb_on: bool,
    pick: Option<pick::Pick>,
    emojis: Option<emojis::Emojis>,
    /// Dónde estaba cada ventana antes de acomodarla, si maximizada, y dónde quedó.
    placed: HashMap<isize, (RECT, bool, RECT)>,
    hands: hands::Hands,
    phones: phone::Phones,
    /// La caja negra, si está encendida.
    recorder: Option<crate::history::Recorder>,
    /// Avisa cuando cambia la salida de sonido.
    ears: Option<crate::pods::Listener>,
    /// Los últimos audífonos que saludó, y cuándo.
    met: Option<(String, Instant)>,
    /// Las esquinas activas, la que ya respondió y los gestos.
    tips: [Option<HWND>; 4],
    tipped: Option<usize>,
    /// Las pilas del escritorio, y la que está abierta.
    desktop_piles: piles::Piles,
    fan: Option<piles::Fan>,
    touch: Option<crate::touch::Listener>,
    /// Sobre qué app descansa el mouse y desde cuándo; sin hora, ya no hay que mostrar nada.
    dwell: (String, Option<Instant>),
    toast: Option<toast::Toast>,
    /// La ventana donde Windows muestra los avisos, desde que se conoce.
    toast_window: Option<HWND>,
    slide: Option<slide::Slide>,
    volume: Option<volume::Volume>,
    /// Si ya se puso el modo de la noche o el del día.
    night: Option<bool>,
    pets: pets::Pets,
    desktop: desktop::Desktop,
    gadgets: gadget::Gadgets,
    tray: tray::Tray,
    /// Último minuto en que se miró la agenda.
    minute: i64,
    /// El latido con la música, mientras suena, y dónde está el dock en la pantalla, con su redondeo.
    beat: Option<beat::Beat>,
    plate: (Rect, f32),
    /// La tarjeta de la semana recién guardada, y cuándo: tocar su aviso la abre.
    week_card: Option<(PathBuf, Instant)>,
    /// Los modos automáticos, y cuándo se miró por última vez.
    auto: (crate::config::Auto, Option<Instant>),
    switch: Option<switch::Switch>,
    stage: Option<stage::Stage>,
    mission: Option<mission::Mission>,
    lights: lights::Lights,
    welcome: Option<welcome::Welcome>,
    change: Option<change::Change>,
    light_texts: settings::Texts,
    keys: switch::Keys,
    /// Aviso de Windows cuando el Explorador abre una carpeta.
    folders: finder::Watch,
    /// Se crea la primera vez que se busca y queda dormido.
    finder: Option<crate::find::Finder>,
    calmed: bool,
    last_minimize: Option<Instant>,
    next_check: Instant,
    /// Buscó el usuario: al terminar se reinicia sin esperar.
    asked_update: bool,
    settings: Option<settings::Settings>,
    /// Ajuste que se está arrastrando ahora mismo.
    sliding: Option<&'static str>,
    /// Lo último que se le pidió a Windows como barra (ver `appbar`).
    docked: Option<(Edge, bool, bool, i32)>,
    /// El fondo en movimiento.
    live: wall::Live,
    /// La letra de la canción como fondo.
    words: wall::Live,
    booster: crate::boost::Booster,
}

impl App {
    fn vertical(&self) -> bool {
        self.cfg.edge != Edge::Bottom
    }

    fn thick(&self) -> f32 {
        self.icon + 2.0 * self.pad
    }

    fn margin(&self) -> f32 {
        self.cfg.margin * self.dpi
    }

    fn gap(&self) -> f32 {
        self.cfg.spacing * self.dpi * self.icon / (self.cfg.size * self.dpi)
    }

    fn lens(&self) -> Vec<(f32, bool)> {
        let clock = if self.vertical() { self.clock_mask.h } else { self.clock_mask.w } as f32;
        self.items
            .iter()
            .map(|i| match i.kind {
                Kind::Sep => (self.dpi.max(1.0), false),
                Kind::Clock => (clock.max(1.0), false),
                Kind::Widget => (self.gadget_len(&i.path), false),
                _ => (self.icon, true),
            })
            .collect()
    }

    fn rest_len(&self) -> f32 {
        layout(&self.lens(), self.pad, self.gap(), 0.0, 0.0).1
    }

    /// Inicio de la barra, largo y elementos en este instante, en coordenadas de la ventana.
    fn place(&self) -> (f32, f32, Vec<(f32, f32)>) {
        let ease = self.grow * self.grow * (3.0 - 2.0 * self.grow);
        let amount = (self.cfg.zoom - 1.0) * ease;
        let (s, len, mut v) = layout(&self.lens(), self.pad, self.gap(), self.mouse - self.room, amount);
        v.iter_mut().for_each(|p| p.0 += self.room);
        let (mut s, mut len) = (s + self.room, len);
        if let Some(g) = self.glide.as_ref().filter(|g| g.each.len() == v.len()) {
            let left = (1.0 - g.from.elapsed().as_secs_f32() / GLIDE).max(0.0).powi(3);
            (s, len) = (s + g.bar.0 * left, len + g.bar.1 * left);
            for (p, off) in v.iter_mut().zip(&g.each) {
                match off {
                    Some(o) => p.0 += o * left,
                    None => *p = (p.0 + p.1 * left / 2.0, p.1 * (1.0 - left)),
                }
            }
        }
        (s, len, v)
    }

    /// Dónde está ahora cada cosa, contado desde el centro: al cambiar el largo cambia la ventana.
    fn stand(&self) -> (f32, f32, Vec<((Kind, String), f32)>) {
        let mid = if self.vertical() { self.size.cy } else { self.size.cx } as f32 / 2.0;
        let (s, len, v) = self.place();
        (s - mid, len, self.items.iter().zip(v).map(|(i, p)| ((i.kind, i.path.clone()), p.0 - mid)).collect())
    }

    /// Desde donde estaba todo hasta donde quedó.
    fn glide(&mut self, old: (f32, f32, Vec<((Kind, String), f32)>)) {
        self.glide = None;
        // Recién abierto no hay de dónde venir.
        if old.2.is_empty() || self.surface.is_none() {
            return;
        }
        let new = self.stand();
        let each = new.2.iter().map(|(k, p)| old.2.iter().find(|o| o.0 == *k).map(|o| o.1 - p)).collect();
        self.glide = Some(Glide { from: Instant::now(), bar: (old.0 - new.0, old.1 - new.1), each });
        self.dirty = true;
    }

    /// Cuánto se ha escondido la barra hacia el borde.
    fn slide(&self) -> f32 {
        self.hide * self.hide * (self.thick() + self.margin() + 2.0)
    }

    /// (eje principal, distancia al borde) -> coordenadas de la ventana.
    fn map(&self, p: f32, plen: f32, q: f32, qlen: f32) -> Rect {
        let q = q - self.slide();
        match self.cfg.edge {
            Edge::Bottom => Rect { x: p, y: self.size.cy as f32 - q - qlen, w: plen, h: qlen },
            Edge::Left => Rect { x: q, y: p, w: qlen, h: plen },
            Edge::Right => Rect { x: self.size.cx as f32 - q - qlen, y: p, w: qlen, h: plen },
        }
    }

    fn background(&self) -> u32 {
        self.cfg.color.unwrap_or(if self.light { 0xf4f4f6 } else { 0x26262a })
    }

    fn hit(&self) -> Option<usize> {
        let half = self.gap() / 2.0;
        self.place().2.iter().position(|&(p, l)| self.mouse >= p - half && self.mouse < p + l + half)
    }

    // ------------------------------------------------------------ contenido

    fn load_config(&mut self) {
        self.icons.clear();
        self.cfg_time = fs::metadata(&self.cfg_file).and_then(|m| m.modified()).ok();
        match fs::read(&self.cfg_file) {
            Ok(b) => {
                self.cfg = Config::parse(&String::from_utf8_lossy(&b));
                // El archivo ya trae los lugares para su tamaño.
                self.desktop.scale = None;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.cfg.pins = shell::taskbar_pins().into_iter().map(|path| Pin { path, icon: None }).collect();
                self.save_config();
            }
            Err(_) => {} // Archivo ocupado: se conserva lo que había.
        }
    }

    fn save_config(&mut self) {
        let _ = fs::write(&self.cfg_file, self.cfg.dump());
        self.cfg_time = fs::metadata(&self.cfg_file).and_then(|m| m.modified()).ok();
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    /// Aplica una configuración nueva desde cero.
    fn apply(&mut self) {
        shell::speak(&self.cfg);
        crate::theme::dress(&self.cfg, shell::dir());
        self.dusk();
        if let Some(s) = &self.settings {
            let _ = unsafe { SetWindowTextW(s.hwnd, &HSTRING::from(tr("Ajustes de Dockito", "Dockito Settings"))) };
        }
        self.light = match self.cfg.theme.as_str() {
            "claro" => true,
            "oscuro" => false,
            _ => shell::light_theme(),
        };
        let now = (self.skin_like(&self.cfg.skin), self.cfg.plate);
        if std::mem::replace(&mut self.dressed, now) != now {
            self.icons.clear();
        }
        self.keep_buds();
        self.keep_usb();
        if self.cfg.history != self.recorder.is_some() {
            self.recorder = self.cfg.history.then(crate::history::Recorder::new);
        }
        if self.docked.is_none_or(|d| d.2 != self.cfg.hide_taskbar) {
            desk::hold();
        }
        if self.cfg.hide_taskbar { shell::hide_taskbar(self.cfg.monitors != "windows") } else { shell::restore_taskbar() }
        if self.cfg.blur != self.glass.is_some() {
            self.glass = if self.cfg.blur { Glass::new().ok() } else { None };
        }
        if self.cfg.desktop != self.corner.is_some() {
            if let Some(h) = self.corner.take() {
                let _ = unsafe { DestroyWindow(h) };
            }
            if self.cfg.desktop {
                self.corner = create_window(w!("DockitoEsquina"), WS_EX_LAYERED).ok();
            }
        }
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
            if self.cfg.search_key {
                // Si otra app ya usa ese atajo, se queda ella con él.
                let _ = RegisterHotKey(Some(self.hwnd), 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32);
            }
        }
        if std::mem::replace(&mut self.plain, self.cfg.base) != self.cfg.base {
            self.show_dock();
        }
        shell::tray(self.hwnd, WM_TRAY, self.cfg.base, None);
        self.hotkeys();
        self.folders.set(self.cfg.finder);
        finder::prepare(self.cfg.finder && self.cfg.finder_ready);
        self.clock_text = Default::default();
        self.refresh();
        self.relayout();
        self.appbar();
        self.relayout();
        self.apply_top();
        self.keep_tips();
        self.keep_bridges();
        self.keep_hands();
        self.keep_phones();
    }

    /// El dock se ve o no: se quita con algo a pantalla completa, y en el "Windows base".
    fn show_dock(&self) {
        // De visita en otro monitor no tapa lo que hay a pantalla completa.
        let off = self.fullscreen && !self.visiting() || self.cfg.base;
        for h in [Some(self.hwnd), self.glass.as_ref().map(|g| g.hwnd)].into_iter().flatten() {
            let _ = unsafe { ShowWindow(h, if off { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
        }
    }

    /// Reconstruye la lista de elementos a partir de lo fijado y las ventanas abiertas.
    fn refresh(&mut self) {
        let fg = unsafe { GetForegroundWindow() };
        let before = self.lens();
        self.stock_gadgets();
        let wins = shell::windows();
        self.track(&wins);
        self.owners.retain(|h, _| wins.iter().any(|w| w.0 as isize == *h));
        let mut items = vec![];
        let simple = |kind, path: &str| Item { kind, path: path.into(), pinned: false, wins: vec![] };
        if self.cfg.start {
            items.push(simple(Kind::Start, ""));
        }
        let first = items.len();
        for p in &self.cfg.pins {
            items.push(Item { pinned: true, ..simple(Kind::App, &p.path) });
        }
        let pinned = items.len();
        for h in wins {
            let Some(path) = self.owners.entry(h.0 as isize).or_insert_with(|| shell::app_of(h)).clone() else { continue };
            let targets = &mut self.targets;
            let mut mine = |i: &Item| match i.pinned {
                true => owns(targets.entry(i.path.clone()).or_insert_with(|| shell::target(&i.path)), &path),
                false => i.path.eq_ignore_ascii_case(&path),
            };
            match items[first..].iter_mut().find(|i| mine(i)) {
                Some(i) => i.wins.push(h),
                None => items.push(Item { wins: vec![h], ..simple(Kind::App, &path) }),
            }
        }
        // Las no fijadas conservan el lugar que ya tenían; las nuevas van al final.
        let old = &self.items;
        items[pinned..].sort_by_key(|i| old.iter().position(|o| o.path.eq_ignore_ascii_case(&i.path)).unwrap_or(usize::MAX));
        if items.len() > pinned && pinned > first {
            items.insert(pinned, simple(Kind::Sep, ""));
        }
        if self.cfg.trash || self.cfg.clock || self.phones.link.is_some() || !self.gadgets.faces.is_empty() {
            items.push(simple(Kind::Sep, ""));
        }
        items.extend(self.phones.link.iter().map(|l| simple(Kind::Link, &format!("{}{}", phone::LINK, l.1))));
        items.extend(self.gadgets.faces.iter().map(|f| simple(Kind::Widget, f.id())));
        if self.cfg.trash {
            items.push(simple(Kind::Trash, shell::TRASH));
        }
        if self.cfg.clock {
            items.push(simple(Kind::Clock, ""));
        }
        if self.cfg.clock {
            self.update_clock();
        }
        let same = items.len() == self.items.len()
            && items.iter().zip(&self.items).all(|(a, b)| a.kind == b.kind && a.path == b.path && a.wins.len() == b.wins.len());
        // `active` = última ventana ajena al dock que tuvo el foco.
        let ours = self.spot.as_ref().map(|s| s.pane.hwnd).or(self.panel.as_ref().map(|p| p.pane.hwnd)).or(self.cal.as_ref().map(|c| c.pane.hwnd)).or(self.tray.edit.and_then(|e| unsafe { GetParent(e) }.ok()));
        if fg != self.hwnd && fg != self.active && ours != Some(fg) {
            // Quien sale del escritorio pudo mover iconos.
            if shell::class_is(self.active, w!("Progman")) || shell::class_is(self.active, w!("WorkerW")) {
                desk::look();
            }
            self.active = fg;
            self.dirty = true;
        }
        self.bounce.retain(|b| {
            let opened = items.iter().any(|i| i.path == b.0 && !i.wins.is_empty());
            !opened && b.1.elapsed() < Duration::from_secs(5)
        });
        // Ir a la ventana es contestarle. Minimizada sigue llamando; cerrada, no.
        let calls = self.calls.len();
        self.calls.retain(|c| c.0 != fg && items.iter().any(|i| i.wins.contains(&c.0)));
        self.dirty |= calls != self.calls.len();
        let moved = items.len() != self.items.len() || items.iter().zip(&self.items).any(|(a, b)| a.kind != b.kind || a.path != b.path);
        let stood = moved.then(|| self.stand());
        self.items = items;
        if !same {
            self.dirty = true;
            self.settings.iter_mut().for_each(|s| s.dirty = true);
            self.press = None;
            let live: Vec<String> = self.items.iter().map(|i| i.path.to_lowercase()).collect();
            self.icons.retain(|k, _| live.contains(k));
        }
        if self.lens() != before {
            self.relayout();
        }
        if let Some(stood) = stood {
            self.glide(stood);
        }
        self.check_top();
        self.stage_sync();
        self.check_full();
        self.sync_lights();
    }

    fn update_clock(&mut self) {
        let now = shell::clock();
        if now == self.clock_text {
            return;
        }
        let make = |s: f32| shell::text(&[(&now.0, s * 0.31, 600), (&now.1, s * 0.23, 400)]);
        self.clock_mask = make(self.icon);
        // De lado, el ancho de la barra manda sobre el tamaño del texto.
        let fit = (self.icon + self.pad) / self.clock_mask.w.max(1) as f32;
        if self.vertical() && fit < 1.0 {
            self.clock_mask = make(self.icon * fit);
        }
        self.clock_text = now;
        self.dirty = true;
    }

    fn wall_tones(&self) -> (u32, u32) {
        let c = self.wall_tint.get().or_else(|| shell::wallpaper(Self::screen(), 16).map(|p| (p.tint(), p.mean()))).unwrap_or((self.cfg.accent, self.background()));
        self.wall_tint.set(Some(c));
        c
    }

    /// El color que domina en el fondo de pantalla.
    fn wall_color(&self) -> u32 {
        self.wall_tones().0
    }

    /// Color de la letra sobre el dock y la barra. Si casi no tienen color, manda lo que hay detrás.
    fn letters(&self) -> u32 {
        let bg = self.background();
        ink(if self.cfg.bar(bg) < 0.5 { mixed(self.wall_tones().1, bg, self.cfg.bar(bg)) } else { bg })
    }

    /// El estilo de iconos con ese nombre, con los colores de ahora.
    fn skin_like(&self, name: &str) -> Skin {
        match name {
            "oscuro" => Skin::Dark,
            "transparente" => Skin::Clear(ink(self.background())),
            "tenido" => Skin::Tinted(match &*self.cfg.skin_tint {
                "acento" => self.cfg.accent,
                "fondo" => self.wall_color(),
                c => crate::config::color(c).unwrap_or(self.cfg.accent),
            }),
            _ => Skin::Plain,
        }
    }

    fn icon_of(&mut self, i: usize) -> Option<Rc<Img>> {
        let it = &self.items[i];
        let first = it.kind == Kind::Start;
        // El de inicio cambia con sus ajustes, así que van en la clave.
        let key = if first { format!("inicio|{:?}", self.cfg.start_look()) } else { it.path.to_lowercase() };
        if let Some(img) = self.icons.get(&key) {
            return img.clone();
        }
        let n = self.icon_px;
        let path = it.path.strip_prefix(phone::LINK).unwrap_or(&it.path);
        let custom = self.cfg.pins.iter().find(|p| p.path == it.path).and_then(|p| p.icon.clone());
        let img = if first {
            self.icons.retain(|k, _| !k.starts_with("inicio|"));
            Some(self.cfg.start_look().icon(n))
        } else if self.cfg.finder && custom.is_none() && is_explorer(&it.path) {
            Some(finder::icon(n))
        } else {
            custom
                .and_then(|c| shell::icon(&c, n, true))
                .or_else(|| shell::icon(path, n, false))
                .or_else(|| shell::exe_icon(&shell::target(path), n))
                .or_else(|| shell::window_icon(*it.wins.first()?, n))
        };
        // Con un color elegido, manda ese.
        let img = img.map(|i| Rc::new(if self.dressed == (Skin::Plain, false) || first && self.cfg.start_color != "normal" { i } else { i.dressed(self.dressed.0, self.dressed.1) }));
        self.icons.insert(key, img.clone());
        img
    }

    fn name_of(&mut self, i: usize) -> String {
        match self.items[i].kind {
            Kind::Start => tr("Inicio", "Start").into(),
            Kind::Trash => tr("Papelera", "Recycle Bin").into(),
            Kind::Widget => self.gadget_name(&self.items[i].path),
            Kind::Link => self.phones.link.as_ref().map(|l| say!("{}, de {}", "{}, from {}", phone::site(&l.0), l.2)).unwrap_or_default(),
            Kind::App => {
                let path = self.items[i].path.clone();
                self.name_at(&path)
            }
            _ => String::new(),
        }
    }

    fn name_at(&mut self, path: &str) -> String {
        if self.cfg.finder && is_explorer(path) {
            return "Finder".into();
        }
        self.names.entry(path.into()).or_insert_with(|| shell::name(path)).clone()
    }

    // ------------------------------------------------------------ ventana

    fn screen() -> RECT {
        visit::area(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }).rcMonitor
    }

    /// El monitor donde cae el centro de eso.
    fn monitor(at: POINT, size: SIZE) -> RECT {
        let mid = POINT { x: at.x + size.cx / 2, y: at.y + size.cy / 2 };
        visit::area(unsafe { MonitorFromPoint(mid, MONITOR_DEFAULTTOPRIMARY) }).rcMonitor
    }

    /// Avisa a Windows que somos una barra: respeta otras barras, reserva
    /// espacio si se pidió, y nos dice cuándo hay algo en pantalla completa.
    /// Deja en `win` el borde útil.
    fn appbar(&mut self) {
        // El tamaño elegido y no el encogido: abrir o cerrar apps no cambia lo que se reserva.
        let full = self.cfg.size * self.dpi;
        let t = (full + 2.0 * (full * 0.17).round() + self.margin() * 1.5) as i32;
        let reserve = self.cfg.reserve && !self.cfg.auto_hide && !self.cfg.base;
        // Repetirlo sin necesidad hace parpadear las ventanas maximizadas.
        let docked = Some((self.cfg.edge, reserve, self.cfg.hide_taskbar, t));
        if self.docked == docked {
            return;
        }
        self.docked = docked;
        desk::hold();
        let mut d = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: WM_APPBAR,
            uEdge: match self.cfg.edge {
                Edge::Bottom => ABE_BOTTOM,
                Edge::Left => ABE_LEFT,
                Edge::Right => ABE_RIGHT,
            },
            rc: Self::screen(),
            ..Default::default()
        };
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut d);
            SHAppBarMessage(ABM_NEW, &mut d);
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            self.win = d.rc;
            if reserve {
                match self.cfg.edge {
                    Edge::Bottom => d.rc.top = d.rc.bottom - t,
                    Edge::Left => d.rc.right = d.rc.left + t,
                    Edge::Right => d.rc.left = d.rc.right - t,
                }
                SHAppBarMessage(ABM_SETPOS, &mut d);
            }
        }
    }

    /// Recalcula tamaños y posición. La ventana es más grande que la barra: deja
    /// sitio para el zoom y la etiqueta, y lo transparente deja pasar los clics.
    fn relayout(&mut self) {
        let scr = self.home();
        self.dpi = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let screen_len = if self.vertical() { scr.bottom - scr.top } else { scr.right - scr.left } as f32;
        let before = self.icon;
        // Si no caben, los iconos se encogen (mínimo 16 px).
        self.icon = self.cfg.size * self.dpi;
        loop {
            self.pad = (self.icon * 0.17).round();
            if self.rest_len() <= screen_len * 0.96 || self.icon <= 16.0 {
                break;
            }
            self.icon -= 1.0;
        }
        let n = (self.icon * self.cfg.zoom).ceil() as i32;
        if n != self.icon_px && self.sliding.is_none() {
            self.icons.clear();
            self.icon_px = n;
        }
        if before != self.icon {
            self.clock_text = Default::default();
            self.update_clock();
        }
        self.room = (self.icon * (self.cfg.zoom - 1.0) * (REACH + 1.0)).max(110.0 * self.dpi).ceil();
        let main = (self.rest_len() + 2.0 * self.room).ceil() as i32;
        let beyond = if self.vertical() { 240.0 } else { 40.0 } * self.dpi;
        let cross = (self.margin() + self.pad + self.icon * self.cfg.zoom + beyond.max(self.icon * 0.5)).ceil() as i32;
        // El borde útil lo deja `appbar`; el centro es el de la pantalla.
        let e = if self.visiting() { scr } else { self.win };
        let (cx, cy) = ((scr.left + scr.right) / 2, (scr.top + scr.bottom) / 2);
        let (x, y, w, h) = match self.cfg.edge {
            Edge::Bottom => (cx - main / 2, e.bottom - cross, main, cross),
            Edge::Left => (e.left, cy - main / 2, cross, main),
            Edge::Right => (e.right - cross, cy - main / 2, cross, main),
        };
        self.free_surface();
        self.surface = shell::dib(w, h);
        self.pos = POINT { x, y };
        self.size = SIZE { cx: w, cy: h };
        self.dirty = true;
    }

    fn free_surface(&mut self) {
        if let Some((dc, bmp, _)) = self.surface.take() {
            unsafe {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bmp.into());
            }
        }
    }

    // ------------------------------------------------------------ animación y dibujo

    /// Lo sacó el teclado, o está abierto el menú Inicio, que va con él.
    fn called(&self) -> bool {
        self.called.is_some_and(|t| t > Instant::now()) || self.spot.as_ref().is_some_and(|s| s.home.is_some())
    }

    /// La tecla Windows, sola, o Control + Escape.
    fn win_key(&mut self) {
        if !(self.cfg.auto_hide && self.cfg.win_key == "dock") {
            return self.toggle_start(false);
        }
        self.called = if self.called() { None } else { Some(Instant::now() + CALLED) };
    }

    /// Algún icono salta ahora mismo porque su app llama.
    fn ringing(&self) -> bool {
        self.calls.iter().any(|c| c.1.elapsed().as_secs_f32() < CALL)
    }

    fn hidden_goal(&self) -> bool {
        if self.visiting() {
            return self.visit_over();
        }
        self.cfg.auto_hide && !self.ringing() && self.change.is_none() && !self.hover && !self.called() && !self.glancing() && self.press.is_none() && self.sliding.is_none()
    }

    /// Avanza la animación. Devuelve si hay que seguir dibujando cuadros.
    fn step(&mut self, dt: f32) -> bool {
        let toward = |v: &mut f32, goal: f32, secs: f32| {
            let old = *v;
            *v = if *v < goal { (*v + dt / secs).min(goal) } else { (*v - dt / secs).max(goal) };
            *v != old
        };
        // Al ajustar el zoom, el dock lo muestra como si el mouse estuviera encima.
        let demo = self.sliding == Some("zoom");
        if demo {
            self.mouse = if self.vertical() { self.size.cy } else { self.size.cx } as f32 / 2.0;
        }
        let mut busy = toward(&mut self.grow, if self.hover || demo { 1.0 } else { 0.0 }, 0.13);
        // Un respiro antes de esconderse, por si el mouse solo se salió un momento.
        let waiting = self.hidden_goal() && self.left_at.elapsed() < Duration::from_millis(150);
        if !waiting {
            let goal = if self.hidden_goal() { 1.0 } else { 0.0 };
            busy |= toward(&mut self.hide, goal, 0.15);
        }
        busy |= self.step_visit();
        // Se hunde enseguida y vuelve más despacio.
        let pushed = self.press.filter(|_| !self.dragging).map(|p| p.0);
        if let Some(i) = pushed {
            self.push.0 = i;
        }
        busy |= toward(&mut self.push.1, if pushed.is_some() { 1.0 } else { 0.0 }, if pushed.is_some() { 0.06 } else { 0.16 });
        let named = self.hover && self.cfg.labels && !self.dragging && !self.glancing() && self.hit().is_some();
        busy |= toward(&mut self.tag, if named { 1.0 } else { 0.0 }, if named { 0.12 } else { 0.001 });
        if self.glide.as_ref().is_some_and(|g| g.from.elapsed().as_secs_f32() > GLIDE) {
            (self.glide, busy) = (None, true);
        }
        busy |= self.glide.is_some();
        let jumps = !self.bounce.is_empty() || self.ringing();
        self.dirty |= busy || jumps;
        busy || jumps || (waiting && self.hide < 1.0)
    }

    fn render(&mut self) {
        self.dirty = false;
        if self.fullscreen && !self.visiting() || self.cfg.base {
            return;
        }
        // Lo que habla con el shell va antes de tocar el lienzo.
        let icons: Vec<_> = (0..self.items.len())
            .map(|i| if matches!(self.items[i].kind, Kind::Sep | Kind::Clock | Kind::Widget) { None } else { self.icon_of(i) })
            .collect();
        let hovered = if self.hover && self.cfg.labels && !self.dragging && !self.glancing() { self.hit() } else { None };
        if let Some(i) = hovered {
            let name = self.name_of(i);
            if self.label.0 != name {
                self.label = (name.clone(), shell::text(&[(&name, 13.0 * self.dpi, 400)]));
            }
        }
        let Some((dc, _, px)) = self.surface else { return };
        let (w, h) = (self.size.cx, self.size.cy);
        let px = unsafe { std::slice::from_raw_parts_mut(px, (w * h) as usize) };
        px.fill(0);
        let mut c = Canvas { w, h, px };

        let (start, len, spots) = self.place();
        let (thick, margin, dpi) = (self.thick(), self.margin(), self.dpi);
        let slide = self.slide();
        let mut texts = std::mem::take(&mut self.gadgets.texts);
        let map = |p, plen, q, qlen| self.map(p, plen, q, qlen);
        // Detrás puede haber cualquier ventana: la letra va con el color del dock, y si este casi no se
        // ve, los widgets y el reloj llevan su propio fondo.
        let (bg, fg) = (self.background(), ink(self.background()));
        let back = plate(self.cfg.opacity);

        // Franja casi invisible hasta el borde: tirar el mouse contra el borde
        // cuenta como estar sobre el dock, y lo hace aparecer si está escondido.
        // Escondido, solo la última fila: más alto estorbaría a la app de debajo.
        let edge = if self.hide > 0.0 { 2.0 } else { margin.max(2.0) };
        c.rrect(map(start, len, slide, edge), 0.0, 0, 0.005, 0.0);
        let bar = map(start, len, margin, thick);
        let radius = self.cfg.radius * dpi;
        c.rrect(bar, radius, bg, self.cfg.bar(bg), 0.0);
        match self.cfg.glass[4] {
            0.0 => c.rrect(bar, radius, if fg < 0x808080 { 0xffffff } else { 0xb0b0b8 }, 0.35, dpi.max(1.0)),
            line => c.rim(bar, radius, line * dpi, 1.0),
        }

        let base = margin + self.pad;
        for (i, it) in self.items.iter().enumerate() {
            let (p, l) = spots[i];
            match it.kind {
                Kind::Sep => c.rrect(map(p, l, base + self.icon * 0.12, self.icon * 0.76), 0.0, fg, 0.25, 0.0),
                Kind::Clock => {
                    let m = &self.clock_mask;
                    let q = if self.vertical() { m.w } else { m.h } as f32;
                    let r = map(p, l, margin + (thick - q) / 2.0, q);
                    if back > 0.0 {
                        let g = (self.pad * 0.6).min(6.0 * dpi);
                        c.rrect(Rect { x: r.x - g, y: r.y - g / 2.0, w: r.w + 2.0 * g, h: r.h + g }, 10.0 * dpi, bg, back, 0.0);
                    }
                    c.text(m, r.x.round() as i32, r.y.round() as i32, fg, 1.0);
                }
                Kind::Widget => {
                    let r = map(p, l, base, self.icon);
                    if back > 0.0 {
                        c.rrect(r, self.icon * 0.25, bg, back, 0.0);
                    }
                    self.draw_gadget(&mut c, &mut texts, r, &it.path, fg);
                }
                _ => {
                    let call = self.calls.iter().find(|c| it.wins.contains(&c.0)).map(|c| c.1);
                    let since = self.bounce.iter().find(|b| b.0 == it.path).map(|b| b.1).or(call.filter(|c| c.elapsed().as_secs_f32() < CALL));
                    let jump = since.map_or(0.0, |t| (t.elapsed().as_secs_f32() / JUMP * std::f32::consts::PI).sin().abs() * self.icon * 0.45);
                    let r = map(p, l, base + jump, l);
                    let down = if i == self.push.0 { self.push.1 } else { 0.0 };
                    let in_ = l * 0.045 * down;
                    let r = Rect { x: r.x + in_, y: r.y + in_, w: r.w - 2.0 * in_, h: r.h - 2.0 * in_ };
                    match &icons[i] {
                        Some(img) => c.image(img, r, 1.0 - 0.28 * down),
                        None => c.rrect(r, l * 0.22, fg, 0.3, 0.0),
                    }
                    if it.kind == Kind::Link {
                        // De dónde vino: un celular en la esquina.
                        let d = l * 0.42;
                        let b = Rect { x: r.x + r.w - d * 0.86, y: r.y + r.h - d * 0.86, w: d, h: d };
                        c.rrect(b, d / 2.0, self.cfg.accent, 1.0, 0.0);
                        c.rrect(b, d / 2.0, 0xffffff, 0.9, dpi.max(1.0));
                        c.rrect(Rect { x: b.x + d * 0.34, y: b.y + d * 0.23, w: d * 0.32, h: d * 0.54 }, d * 0.08, 0xffffff, 1.0, 0.0);
                    }
                    if !it.wins.is_empty() {
                        let d = 4.0 * dpi;
                        let wide = if it.wins.contains(&self.active) { d * 2.5 } else { d };
                        let r = map(p + (l - wide) / 2.0, wide, margin + (self.pad - d) / 2.0, d);
                        if back > 0.0 {
                            c.rrect(Rect { x: r.x - dpi, y: r.y - dpi, w: r.w + 2.0 * dpi, h: r.h + 2.0 * dpi }, d, bg, back, 0.0);
                        }
                        // Queda en rojo hasta que se vaya a la ventana.
                        c.rrect(r, d, if call.is_some() { 0xff453a } else { fg }, if call.is_some() { 1.0 } else { 0.85 }, 0.0);
                    }
                }
            }
        }

        if let Some(i) = hovered.filter(|_| !self.label.0.is_empty() && self.hide == 0.0) {
            let m = &self.label.1;
            let (p, l) = spots[i];
            let (bw, bh) = (m.w as f32 + 20.0 * dpi, m.h as f32 + 8.0 * dpi);
            let (plen, qlen) = if self.vertical() { (bh, bw) } else { (bw, bh) };
            let r = map(p + (l - plen) / 2.0, plen, base + l + 8.0 * dpi, qlen);
            c.rrect(r, 8.0 * dpi, bg, 0.95 * self.tag, 0.0);
            c.text(m, (r.x + 10.0 * dpi) as i32, (r.y + 4.0 * dpi) as i32, fg, self.tag);
        }

        self.gadgets.texts = texts;
        self.plate = (Rect { x: bar.x + self.pos.x as f32, y: bar.y + self.pos.y as f32, ..bar }, radius);
        update_layered(self.hwnd, self.pos, self.size, dc, 1.0);
        if let Some(g) = &self.glass {
            g.place(self.hwnd, Rect { x: bar.x + self.pos.x as f32, y: bar.y + self.pos.y as f32, ..bar }, radius);
        }
        if let Some(h) = self.corner {
            self.draw_corner(h, bg, fg);
        }
    }

    /// Botón de mostrar escritorio. Llega hasta la esquina misma de la
    /// pantalla, para acertarle sin apuntar.
    fn draw_corner(&self, hwnd: HWND, bg: u32, fg: u32) {
        let (d, scr) = (self.dpi, Self::screen());
        // En la franja reservada al dock se ve entero. Si no, taparía las
        // ventanas: queda una marca pequeña hasta que llega el mouse.
        let roomy = self.cfg.edge == Edge::Bottom && self.cfg.reserve && !self.cfg.auto_hide;
        let (w, h) = (22.0 * d, if roomy { self.margin() + self.thick() } else { 44.0 * d });
        let bottom = if self.cfg.edge == Edge::Bottom { self.win.bottom } else { scr.bottom };
        let size = SIZE { cx: w as i32, cy: h as i32 };
        let Some((dc, bmp, px)) = shell::dib(size.cx, size.cy) else { return };
        let px = unsafe { std::slice::from_raw_parts_mut(px, (size.cx * size.cy) as usize) };
        let mut c = Canvas { w: size.cx, h: size.cy, px };
        // Con el dock escondido no se ve ni tapa nada: solo responde el borde.
        let away = self.cfg.auto_hide && !self.corner_hot;
        let x = if away { w - 3.0 } else { 0.0 };
        c.rrect(Rect { x, y: 0.0, w: w - x, h }, 0.0, 0, 0.005, 0.0);
        if roomy || self.corner_hot {
            let r = Rect { x: 4.0 * d, y: 0.0, w: 14.0 * d, h: h - if roomy { self.margin() } else { 6.0 * d } };
            c.rrect(r, 7.0 * d, if self.corner_hot { 0x0a84ff } else { bg }, self.cfg.opacity.max(if self.corner_hot { 0.9 } else { plate(self.cfg.opacity) }), 0.0);
            c.rrect(r, 7.0 * d, if fg < 0x808080 { 0xffffff } else { 0xb0b0b8 }, 0.35, d.max(1.0));
            c.rrect(Rect { x: 10.0 * d, y: r.h * 0.3, w: 2.0 * d, h: r.h * 0.4 }, d, if self.corner_hot { 0xffffff } else { fg }, 0.8, 0.0);
        } else if !away {
            c.rrect(Rect { x: w - 4.0 * d, y: h - 24.0 * d, w: 2.0 * d, h: 18.0 * d }, d, 0x909096, 0.7, 0.0);
        }
        update_layered(hwnd, POINT { x: scr.right - size.cx, y: bottom - size.cy }, size, dc, 1.0);
        unsafe {
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }

    // ------------------------------------------------------------ entrada

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Move(x, y) => {
                let (main, cross) = match self.cfg.edge {
                    Edge::Bottom => (x, self.size.cy - y),
                    Edge::Left => (y, x),
                    Edge::Right => (y, self.size.cx - x),
                };
                // La etiqueta también recibe el mouse, pero no cuenta como dock.
                if cross as f32 > self.margin() + self.pad + self.icon * self.cfg.zoom {
                    return self.handle(Ev::Leave);
                }
                self.mouse = main as f32;
                self.hover = true;
                self.dirty = true;
                self.drag();
            }
            Ev::Leave if self.hover => {
                self.hover = false;
                self.left_at = Instant::now();
                self.called = None;
                self.dirty = true;
            }
            Ev::Leave => {}
            Ev::Down => {
                self.press = self.hit().map(|i| (i, self.mouse));
                self.hide_glance();
                unsafe { SetCapture(self.hwnd) };
            }
            Ev::Up => {
                let _ = unsafe { ReleaseCapture() };
                let press = self.press.take();
                if std::mem::take(&mut self.dragging) {
                    self.dirty = true;
                    self.save_config();
                } else if let Some(i) = self.hit().filter(|&i| press.is_some_and(|p| p.0 == i)) {
                    self.click(i);
                }
            }
            Ev::Middle => {
                if let Some(i) = self.hit().filter(|&i| self.items[i].kind == Kind::App) {
                    self.act(Act::Launch(self.items[i].path.clone()));
                }
            }
            Ev::Menu => {
                self.hide_glance();
                self.menu();
                self.check_hover();
            }
            Ev::Drop(files) => {
                for f in files {
                    self.act(Act::Pin(shell::resolve(&f)));
                }
            }
            Ev::Windows => self.refresh(),
            Ev::Copied => self.tray_copied(),
            Ev::Clips => self.tray_history(),
            Ev::Shot(t) => self.shot_news(&t),
            Ev::Shelf(files) => self.tray_drop(files),
            Ev::Opened(h) if self.cfg.finder => finder::take(h),
            Ev::Opened(_) => {}
            Ev::Called(h) => self.called_by(h),
            // A mitad de un arrastre no se relee nada: pisaría el valor en curso.
            Ev::Tick if self.sliding.is_some() => {}
            Ev::Tick => {
                self.check_hover();
                self.tray_tick();
                self.isle_tick();
                self.tick_tips();
                self.hands_tick();
                self.auto_mode();
                self.beat_tick();
                self.phone_tick();
                self.toast_tick();
                self.settings.iter_mut().filter(|s| s.watching()).for_each(|s| s.dirty = true);
                self.panel.iter_mut().for_each(|p| p.pane.dirty = true);
                if self.cfg.update && Instant::now() >= self.next_check {
                    self.next_check = Instant::now() + Duration::from_secs(6 * 3600);
                    update::check(self.hwnd, WM_UPDATE);
                }
                // La versión nueva entra cuando nadie está usando el dock.
                let idle = !self.hover && self.settings.is_none() && self.change.is_none() && self.spot.is_none() && self.panel.is_none() && self.cal.is_none() && self.flights.is_empty() && !self.tray.busy() && self.hands.idle();
                if idle && matches!(update::state(), update::State::Ready(_)) {
                    self.restart_updated(false);
                }
                if self.cfg.hide_taskbar {
                    shell::hide_taskbar(self.cfg.monitors != "windows");
                }
                self.turn_wall();
                self.keep_live();
                self.tick_bulletin();
                self.tick_glance();
                self.tick_mission();
                self.sync_lights();
                self.tick_welcome();
                self.tick_pets();
                self.each_minute();
                self.tick_gadgets();
                self.tick_desktop();
                let time = fs::metadata(&self.cfg_file).and_then(|m| m.modified()).ok();
                if time.is_some() && time != self.cfg_time {
                    self.load_config();
                    self.apply();
                } else {
                    self.refresh();
                }
            }
            Ev::Fullscreen(on) => {
                self.told_full = on.then(|| unsafe { GetForegroundWindow() });
                self.check_full();
            }
            Ev::Theme => {
                self.wall_tint.set(None);
                self.new_wall();
                self.apply();
                self.settings_photo();
                self.touch_top();
            }
            Ev::Relayout => {
                // Pudo irse el monitor donde estaba.
                self.visit = None;
                self.wall_tint.set(None);
                self.docked = None;
                self.top_made = None;
                self.bulletin = None;
                self.moved_change();
                self.apply();
                self.settings_photo();
            }
            Ev::Icons => {
                self.icons.clear();
                self.dirty = true;
                self.settings.iter_mut().for_each(|s| s.dirty = true);
            }
            Ev::OpenSettings(false) => self.open_settings(None),
            Ev::OpenSettings(true) => self.open_control(),
            Ev::Notice(event, h) => self.notice(event, h),
            Ev::Corner(msg) => {
                self.corner_hot = msg != WM_MOUSELEAVE;
                self.dirty = true;
                if msg == WM_LBUTTONUP {
                    self.last_minimize = Some(Instant::now()); // Se irán todas de golpe: sin animar.
                    shell::keys(&[VK_LWIN, VK_D]);
                }
            }
            Ev::Updated => {
                self.settings.iter_mut().for_each(|s| s.dirty = true);
                if self.asked_update && matches!(update::state(), update::State::Ready(_)) {
                    self.restart_updated(true);
                }
                self.asked_update = false;
            }
            // En un juego o un video a pantalla completa no debe saltar encima.
            Ev::Hotkey(1) if self.fullscreen => {}
            Ev::Hotkey(1) => self.toggle_search(),
            Ev::Hotkey(switch::LOOK) => _ = finder::spawn(&["--vista", &(unsafe { GetForegroundWindow() }.0 as isize).to_string()]),
            Ev::Hotkey(switch::SNAP) => self.shoot(crate::reel::Kind::Photo, false),
            Ev::Hotkey(switch::FILES) => _ = finder::spawn(&[]),
            Ev::Hotkey(switch::TASKS) => tasks::show(),
            Ev::Hotkey(switch::START) => self.win_key(),
            Ev::Hotkey(deskmenu::DESK) => self.desk_menu(),
            Ev::Hotkey(mission::MISSION) => self.toggle_mission(),
            Ev::Hotkey(id) if (mission::MISSION + 1..=mission::MISSION + mission::KEYS.len()).contains(&id) => self.mission_key(id - mission::MISSION - 1),
            Ev::Hotkey(id) => self.hotkey(id),
            Ev::Tray(0) => {
                let last = crate::ram::LAST.lock().unwrap().1;
                if let Some(t) = last.filter(|_| self.cfg.base).map(control::freed) {
                    shell::tray(self.hwnd, WM_TRAY, true, Some((tr("Memoria liberada", "Memory freed"), &t)));
                }
            }
            Ev::Tray(WM_RBUTTONUP) => self.tray_menu(),
            Ev::Tray(_) => self.open_settings(None),
            Ev::Switch(msg, lp) => self.switch_event(msg, lp),
            Ev::Stage(h, msg, lp) => self.stage_event(h, msg, lp),
            Ev::Moved(h) => self.follow(h),
            Ev::Session(what) => self.session(what),
            Ev::Mission(h, msg, lp) => self.mission_event(h, msg, lp),
            Ev::Spot(msg, wp, lp) => self.spot_event(msg, wp, lp),
            Ev::Panel(msg, wp, lp) => self.panel_event(msg, wp, lp),
            Ev::Pets => if self.pets_welcome() { self.step_pets() } else { self.tick_pets() },
            Ev::Spin => self.spin_board(),
            Ev::Desktop(h, msg, lp) => self.board_event(h, msg, lp),
            Ev::Toast(msg, lp) => self.toast_event(msg, lp),
            Ev::ToastNews => self.toast_news(),
            Ev::Bulletin(msg, lp) => self.bulletin_event(msg, lp),
            Ev::Change(msg, lp) => self.change_event(msg, lp),
            Ev::Glance(msg, lp) => self.glance_event(msg, lp),
            Ev::Buds(msg, lp) => self.buds_event(msg, lp),
            Ev::Plugged(here, mask) => self.usb_heard(here, mask),
            Ev::Usb => self.usb_news(),
            Ev::UsbCard(msg, lp) => self.usb_event(msg, lp),
            Ev::Pick(msg, wp, lp) => self.pick_event(msg, wp, lp),
            Ev::Emojis(msg, wp, lp) => self.emojis_event(msg, wp, lp),
            Ev::Pods(what, more) => self.buds_news(what, more),
            Ev::Hands(what, more) => self.hands_news(what, more),
            Ev::Phone => self.phone_news(),
            Ev::HandsDrop(files) => self.hands_drop(files),
            Ev::Tip(h, msg) => self.tip_event(h, msg),
            Ev::Bridge(h, msg) => self.bridge_event(h, msg),
            Ev::Swipe(i) => self.swiped(i),
            Ev::Pile(msg, wp, lp) => self.pile_event(msg, wp, lp),
            Ev::Volume => self.volume_news(),
            Ev::Beat => self.beat_step(),
            Ev::Light(v) => self.light_news(v),
            Ev::Calendar(msg, wp, lp) => self.calendar_event(msg, wp, lp),
            Ev::News(true) => {
                shell::untoast(self.hwnd);
                if !self.open_week() && self.cal.is_none() {
                    self.toggle_calendar(None);
                }
            }
            Ev::News(_) => self.news(),
            Ev::Top(h, msg, wp, lp) => self.top_event(h, msg, wp, lp),
            Ev::Settings(msg, wp, lp) => self.settings_event(msg, wp, lp),
        }
    }

    /// Windows avisa en cada parpadeo de su botón: solo cuenta el primero, y otra vez si insiste mucho.
    fn called_by(&mut self, h: HWND) {
        if !self.cfg.attention || h == unsafe { GetForegroundWindow() } {
            return;
        }
        match self.calls.iter_mut().find(|c| c.0 == h) {
            Some(c) if c.1.elapsed() > AGAIN => c.1 = Instant::now(),
            Some(_) => return,
            None => self.calls.push((h, Instant::now())),
        }
        self.dirty = true;
    }

    /// Con algo a pantalla completa delante se quita todo; con un juego
    /// abierto, además, la barra superior devuelve el espacio que reservaba.
    fn check_full(&mut self) {
        let fg = unsafe { GetForegroundWindow() };
        let gone = |h: HWND| unsafe { !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() };
        let before = self.game;
        self.game.take_if(|h| gone(*h));
        if self.probe.0 != fg {
            self.probe = (fg, 0);
        }
        // Windows tarda unos segundos en reconocer un juego recién abierto.
        if self.game.is_none() && self.probe.1 < 15 && !gone(fg) {
            self.probe.1 += 1;
            self.game = Some(fg).filter(|&h| shell::is_game(h));
        }
        if self.game != before {
            self.hotkeys();
            self.apply_top();
            self.keep_live();
            self.recorder.iter().for_each(|r| r.game(self.game.is_some()));
            // Una vez por juego: al volver a él tras mirar otra cosa no se repite.
            if let Some(h) = self.game.filter(|&h| self.cfg.ram_games && std::mem::replace(&mut self.fed, h) != h) {
                crate::ram::free(self.gaming(), h, None);
            }
        }
        let filled = unsafe { IsZoomed(fg).as_bool() && GetSystemMetrics(SM_CMONITORS) == 1 };
        if filled != self.filled {
            self.filled = filled;
            self.hotkeys();
        }
        let desk = shell::class_is(fg, w!("Progman")) || shell::class_is(fg, w!("WorkerW"));
        self.told_full.take_if(|h| desk || gone(*h));
        let on = self.told_full.is_some() || shell::covers(fg, Self::screen());
        if on != self.fullscreen {
            self.fullscreen = on;
            self.pick = None;
            self.emojis = None;
            self.toast = None;
            self.buds = None;
            self.usb = None;
            self.bulletin = None;
            self.dirty = true;
            self.hotkeys();
            self.touch_top();
            self.stage_sync();
            self.show_dock();
            for h in [self.corner].into_iter().chain(self.tips).flatten().chain(self.top_windows()) {
                let _ = unsafe { ShowWindow(h, if on { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
            }
        }
    }

    /// Windows no siempre avisa de que el mouse se fue (con un menú abierto,
    /// por ejemplo), y el dock se quedaría a la vista.
    fn check_hover(&mut self) {
        if self.hover && self.press.is_none() && !shell::under_mouse(self.hwnd) {
            self.handle(Ev::Leave);
        }
    }

    /// Las teclas de la búsqueda pasan por aquí: unas mueven la selección y el
    /// resto llega al campo de texto, que luego se vuelve a dibujar.
    fn dispatch(&self, msg: &MSG) {
        let spot = self.spot.as_ref().is_some_and(|s| s.edit == msg.hwnd);
        let cal = self.cal.as_ref().is_some_and(|c| c.edit == msg.hwnd);
        let tray = self.tray.edit == Some(msg.hwnd);
        let emojis = self.emojis.as_ref().is_some_and(|e| e.edit == msg.hwnd);
        if tray && msg.message == WM_KEYDOWN && let Ok(h) = unsafe { GetParent(msg.hwnd) } {
            QUEUE.with_borrow_mut(|q| q.push(Ev::Top(h, msg.message, msg.wParam, msg.lParam)));
        }
        if msg.message == WM_KEYDOWN && (spot || cal || tray || emojis || self.panel.as_ref().is_some_and(|p| p.typing(msg.hwnd))) {
            let ev = if spot { Ev::Spot } else if cal { Ev::Calendar } else if emojis { Ev::Emojis } else { Ev::Panel };
            if !tray {
                QUEUE.with_borrow_mut(|q| q.push(ev(msg.message, msg.wParam, msg.lParam)));
            }
            // El campo no trae Ctrl+A.
            if VIRTUAL_KEY(msg.wParam.0 as u16) == VK_A && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 {
                unsafe { SendMessageW(msg.hwnd, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
                return;
            }
            if [VK_UP, VK_DOWN, VK_TAB, VK_RETURN, VK_ESCAPE].contains(&VIRTUAL_KEY(msg.wParam.0 as u16)) {
                return;
            }
            // En la cuadrícula del menú Inicio, con nada escrito, eligen la app de al lado; en los emojis, siempre.
            if [VK_LEFT, VK_RIGHT].contains(&VIRTUAL_KEY(msg.wParam.0 as u16)) && (emojis || self.spot.as_ref().is_some_and(|s| s.home.is_some() && s.text().is_empty())) {
                return;
            }
        }
        unsafe {
            let _ = TranslateMessage(msg);
            DispatchMessageW(msg);
        }
    }

    /// Oscuro desde las 7 de la noche hasta las 7 de la mañana. Solo al cambiar: si entretanto se elige otro, se respeta.
    fn dusk(&mut self) {
        let dark = self.cfg.night.then(|| !(7 * 60..19 * 60).contains(&shell::minute().rem_euclid(1440)));
        if std::mem::replace(&mut self.night, dark) != dark && dark.is_some_and(|d| d != shell::dark()) {
            shell::set_dark(dark == Some(true));
        }
    }

    fn each_minute(&mut self) {
        let now = shell::minute();
        if now == std::mem::replace(&mut self.minute, now) {
            return;
        }
        self.remind();
        self.dusk();
        self.weekly();
        if self.game.is_none() {
            self.book.sync(&self.cfg.feeds, self.hwnd, false);
        }
        self.news();
    }

    fn news(&mut self) {
        self.calendar_news();
        self.city_found();
        self.refresh();
    }

    fn restart_updated(&mut self, show_settings: bool) {
        update::restart(show_settings);
        self.act(Act::Quit);
    }

    /// Reordenar lo fijado arrastrando.
    fn drag(&mut self) {
        let Some((from, at)) = self.press else { return };
        if !self.items[from].pinned || (!self.dragging && (self.mouse - at).abs() < 6.0 * self.dpi) {
            return;
        }
        self.dragging = true;
        if let Some(to) = self.hit().filter(|&t| t != from && self.items[t].pinned) {
            let first = self.items.iter().position(|i| i.pinned).unwrap_or(0);
            let stood = self.stand();
            let item = self.items.remove(from);
            self.items.insert(to, item);
            self.glide(stood);
            let pin = self.cfg.pins.remove(from - first);
            self.cfg.pins.insert(to - first, pin);
            self.press = Some((to, at));
        }
    }

    fn click(&mut self, i: usize) {
        let it = &self.items[i];
        match it.kind {
            Kind::Start => self.toggle_start(false),
            Kind::Trash => {
                if !(self.cfg.finder && finder::spawn(&[shell::TRASH])) {
                    shell::open(shell::TRASH, "");
                }
            }
            Kind::Clock => self.act(Act::Notices),
            Kind::Widget => {
                let id = it.path.clone();
                self.gadget_click(&id);
            }
            Kind::Sep => {}
            Kind::Link => self.use_link(phone::Take::Open),
            Kind::App => {
                let fg = unsafe { GetForegroundWindow() };
                match it.wins.as_slice() {
                    [] => self.act(Act::Launch(it.path.clone())),
                    &[one] if one == fg => self.minimize(one),
                    // Con varias ventanas, cada clic pasa a la que lleva más tiempo atrás.
                    &[.., last] if it.wins.contains(&fg) => self.focus(last),
                    &[recent, ..] => self.focus(recent),
                }
            }
        }
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Focus(h) => self.focus(h),
            Act::Float(h) => float::open(h, self.dpi),
            Act::Eject(l) => self.eject_usb(l),
            Act::ClockIcons => {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                self.clock_icons(p);
            }
            Act::Place(h, i) => self.place_window(h, i),
            Act::Launch(path) => {
                if !(self.cfg.finder && is_explorer(&shell::target(&path)) && finder::spawn(&[])) {
                    shell::open(&path, "");
                }
                if self.items.iter().any(|i| i.path == path && i.wins.is_empty()) {
                    self.bounce.push((path, Instant::now()));
                }
            }
            Act::Close(wins) => {
                // Solo la de delante se ve entera: es la única que se puede fotografiar.
                if wins.contains(&self.active) {
                    top::vanish();
                    let _ = unsafe { DwmFlush() }; // Que el menú ya no salga en la foto.
                    self.arm_close(self.active);
                }
                for h in wins {
                    let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
            Act::Pin(path) => {
                if !self.cfg.pins.iter().any(|p| p.path.eq_ignore_ascii_case(&path)) {
                    self.cfg.pins.push(Pin { path, icon: None });
                    self.pins_changed();
                }
            }
            Act::Unpin(path) => {
                self.cfg.pins.retain(|p| p.path != path);
                self.pins_changed();
            }
            Act::Set(key, value) => {
                if key == "windows_base" { self.cfg.plain(value == "si") } else { self.cfg.set(key, &value) }
                if key == "finder" {
                    self.icons.clear();
                }
                self.save_config();
                if key.starts_with("finder_fondo") {
                    finder::redress();
                }
                self.apply();
                if key == "windows_base" {
                    if self.cfg.base {
                        shell::tray(self.hwnd, WM_TRAY, true, Some((tr("Dockito sigue aquí", "Dockito is still here"), tr("Clic en este icono para los ajustes, y clic derecho para lo demás.", "Click this icon for settings, and right-click for the rest."))));
                    }
                    self.keep_folders(self.settings.as_ref().map(|s| s.hwnd));
                }
                if key.starts_with("fondo") && key != "fondo_carpeta" {
                    self.put_wall();
                }
                self.keep_live();
            }
            Act::Link(how) => self.use_link(how),
            Act::EmptyTrash => {
                // Windows pide confirmación.
                let _ = unsafe { SHEmptyRecycleBinW(Some(self.hwnd), None, 0) };
                self.icons.remove(&shell::TRASH.to_lowercase());
                self.dirty = true;
            }
            Act::PinMenu(path, on) => self.pin_menu(&path, on),
            Act::More(owner, path) => {
                if shell::file_menu(owner, self.hwnd, &path) {
                    self.close_search(false);
                }
            }
            Act::Power(n) => {
                self.close_search(false);
                shell::power(n);
            }
            Act::Notices | Act::Quick if self.cfg.panel => self.toggle_panel(),
            Act::Notices => shell::notifications(),
            Act::Quick => shell::quick_settings(),
            Act::Calendar => self.toggle_calendar(None),
            Act::Widgets => self.open_settings(Some(settings::GADGETS)),
            Act::Background => {
                self.open_settings(Some(settings::BACK));
            }
            Act::Mode(i) => self.enter_mode(i),
            Act::Enter(i, close) => self.go_mode(i, close),
            Act::Move(i, n) => self.set_move(i, n),
            Act::Modes => self.open_settings(Some(settings::MODE)),
            Act::Free => crate::ram::free(self.gaming(), unsafe { GetForegroundWindow() }, self.cfg.base.then_some((self.hwnd, WM_TRAY, FREED))),
            Act::Tune => {
                self.open_settings(Some(control::TUNE));
                self.settings.iter_mut().for_each(|s| s.page = Some(control::RAM));
            }
            Act::Settings => self.open_settings(None),
            Act::Guide => self.open_guide(None),
            Act::Quit => unsafe { PostQuitMessage(0) },
        }
    }

    /// Abre la carpeta de un archivo con él elegido.
    fn reveal(&self, path: &str) {
        if !(self.cfg.finder && finder::spawn(&["--ver", path])) {
            shell::open("explorer.exe", &format!("/select,\"{path}\""));
        }
    }

    /// Fija esa app en el dock, o la quita si ya estaba.
    fn toggle_pin(&mut self, path: &str) {
        self.act(match pin_of(&self.cfg.pins, path) {
            Some(p) => Act::Unpin(p),
            None => Act::Pin(shell::resolve(path)),
        });
    }

    fn pins_changed(&mut self) {
        self.save_config();
        self.refresh();
        self.relayout();
    }

    fn menu(&mut self) {
        let hit = self.hit();
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        if let Some(i) = hit.filter(|&i| self.items[i].kind == Kind::App) {
            let it = &self.items[i];
            for &h in &it.wins {
                m.add(root, &shell::title(h), h == self.active, Act::Focus(h));
            }
            if let Some(&h) = it.wins.iter().find(|h| **h == self.active).or(it.wins.first()).filter(|_| self.cfg.float) {
                m.add(root, tr("Ventana flotante", "Floating Window"), false, Act::Float(h));
            }
            if let Some(&h) = it.wins.iter().find(|h| **h == self.active).or(it.wins.first()).filter(|_| self.cfg.arrange) {
                let places = m.new();
                for (i, name) in pick::places().into_iter().enumerate() {
                    m.add(places, name, false, Act::Place(h, i));
                }
                m.sub(root, tr("Acomodar", "Arrange"), places);
            }
            if !it.wins.is_empty() {
                m.sep(root);
            }
            m.add(root, if it.wins.is_empty() { tr("Abrir", "Open") } else { tr("Nueva ventana", "New Window") }, false, Act::Launch(it.path.clone()));
            if it.pinned {
                m.add(root, tr("Quitar del dock", "Remove from Dock"), false, Act::Unpin(it.path.clone()));
            } else {
                m.add(root, tr("Fijar al dock", "Pin to Dock"), false, Act::Pin(it.path.clone()));
            }
            if !it.wins.is_empty() {
                m.add(root, if it.wins.len() > 1 { tr("Cerrar todas", "Close All") } else { tr("Cerrar", "Close") }, false, Act::Close(it.wins.clone()));
                if let Some(path) = self.app_path(it.wins[0]).filter(|_| self.cfg.lights) {
                    let mut no = self.cfg.unlit.clone();
                    let had = no.len();
                    no.retain(|p| !p.eq_ignore_ascii_case(path));
                    let on = no.len() == had;
                    if on {
                        no.push(path.into());
                    }
                    m.add(root, tr("Semáforo en sus ventanas", "Traffic lights on its windows"), on, Act::Set("semaforo_no", no.join("|")));
                }
            }
            m.sep(root);
        } else if hit.is_some_and(|i| self.items[i].kind == Kind::Link) {
            m.add(root, tr("Abrir enlace", "Open Link"), false, Act::Link(phone::Take::Open));
            m.add(root, tr("Copiar enlace", "Copy Link"), false, Act::Link(phone::Take::Copy));
            m.add(root, tr("Quitar del dock", "Remove from Dock"), false, Act::Link(phone::Take::Drop));
            m.sep(root);
        } else if hit.is_some_and(|i| self.items[i].kind == Kind::Trash) {
            m.add(root, tr("Vaciar papelera", "Empty Recycle Bin"), false, Act::EmptyTrash);
            m.sep(root);
        } else if let Some(i) = hit.filter(|&i| self.items[i].kind == Kind::Widget) {
            let id = &self.items[i].path;
            let rest: Vec<_> = self.cfg.widgets.iter().filter(|w| *w != id).cloned().collect();
            m.add(root, tr("Quitar widget", "Remove Widget"), false, Act::Set("widgets", rest.join(",")));
            m.add(root, tr("Personalizar widgets…", "Customize Widgets…"), false, Act::Widgets);
            m.sep(root);
        }
        for d in &self.usbs {
            m.add(root, &say!("Expulsar {} ({}:)", "Eject {} ({}:)", d.name, d.letter), false, Act::Eject(d.letter));
        }
        if !self.usbs.is_empty() {
            m.sep(root);
        }
        let more = m.new();
        self.list_modes(&mut m, more);
        m.sub(root, tr("Modo", "Mode"), more);
        m.add(root, tr("Wi-Fi, volumen y batería", "Wi-Fi, Volume and Battery"), false, Act::Quick);
        m.add(root, tr("Notificaciones", "Notifications"), false, Act::Notices);
        m.add(root, tr("Calendario", "Calendar"), false, Act::Calendar);
        m.add(root, tr("Apps en segundo plano…", "Background Apps…"), false, Act::Background);
        if self.cfg.clock_icons && self.cfg.hide_taskbar {
            m.add(root, tr("Iconos junto al reloj", "Icons next to the clock"), false, Act::ClockIcons);
        }
        m.sep(root);

        m.add(root, tr("Ajustes…", "Settings…"), false, Act::Settings);
        m.add(root, tr("Manual de uso", "User Guide"), false, Act::Guide);
        m.add(root, tr("Salir de Dockito", "Quit Dockito"), false, Act::Quit);

        // Encima del dock y no sobre él, como en el Mac.
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let (w, out) = (self.win, (self.margin() + self.pad + self.icon * self.cfg.zoom + 8.0 * self.dpi) as i32);
        let spot = match self.cfg.edge {
            Edge::Bottom => (POINT { y: w.bottom - out, ..p }, 0.5, 1.0),
            Edge::Left => (POINT { x: w.left + out, ..p }, 0.0, 0.5),
            Edge::Right => (POINT { x: w.right - out, ..p }, 1.0, 0.5),
        };
        self.choose(m, root, self.hwnd, Some(spot));
    }

    /// Las apps elegidas para cerrarse al jugar.
    fn gaming(&self) -> Vec<String> {
        self.cfg.shut.iter().filter(|s| s.0 == "juego").map(|s| s.1.clone()).collect()
    }

    /// El del icono junto al reloj: lo que hace falta cuando no hay dock.
    fn tray_menu(&mut self) {
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        m.add(root, tr("Potenciador de sonido", "Sound Booster"), self.cfg.boost, Act::Set("potenciador", if self.cfg.boost { "no" } else { "si" }.into()));
        m.add(root, tr("Liberar memoria", "Free Up Memory"), false, Act::Free);
        m.add(root, tr("Memoria para juegos…", "Memory for Games…"), false, Act::Tune);
        let more = m.new();
        self.list_modes(&mut m, more);
        m.sub(root, tr("Modo", "Mode"), more);
        m.sep(root);
        m.add(root, tr("Volver al estilo Dockito", "Back to the Dockito Look"), false, Act::Set("windows_base", "no".into()));
        m.add(root, tr("Ajustes…", "Settings…"), false, Act::Settings);
        m.add(root, tr("Salir de Dockito", "Quit Dockito"), false, Act::Quit);
        self.choose(m, root, self.hwnd, None);
    }

    /// Muestra el menú junto al mouse y hace lo que se elija.
    fn choose(&mut self, mut m: Menu, root: HMENU, owner: HWND, spot: Option<pop::Spot>) {
        let chosen = unsafe {
            let previous = GetForegroundWindow();
            // Con la cara de Windows, el menú también es el suyo.
            let id = if self.cfg.base {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = SetForegroundWindow(owner);
                TrackPopupMenu(root, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, owner, None).0 as u32
            } else {
                pop::track(root, owner, spot)
            };
            let _ = SetForegroundWindow(previous);
            let _ = DestroyMenu(root);
            id
        };
        if chosen > 0 {
            self.act(m.acts.swap_remove(chosen as usize - 1));
        }
    }
}

/// Con qué nombre está fijado eso: un acceso directo y su programa son lo mismo.
fn pin_of(pins: &[Pin], path: &str) -> Option<String> {
    let real = shell::resolve(path);
    pins.iter().find(|p| p.path.eq_ignore_ascii_case(path) || shell::resolve(&p.path).eq_ignore_ascii_case(&real)).map(|p| p.path.clone())
}

fn is_app(path: &str) -> bool {
    let p = path.to_lowercase();
    p.starts_with(r"shell:appsfolder\") || [".exe", ".lnk", ".url", ".appref-ms"].iter().any(|e| p.ends_with(e))
}

/// Lo que dice el clic derecho de un archivo, si es una app y hay dock donde ponerla.
pub fn pin_word(path: &str) -> Option<&'static str> {
    let cfg = is_app(path).then(shell::config).filter(|c| !c.base)?;
    Some(if pin_of(&cfg.pins, path).is_some() { tr("Quitar del dock", "Remove from Dock") } else { tr("Fijar al dock", "Pin to Dock") })
}

/// Se lo pide al dock, que puede ser otro proceso: Finder vive en el suyo.
pub fn ask_pin(path: &str) -> bool {
    shot::tell(&format!("fija\n{path}"));
    true
}

struct Menu {
    acts: Vec<Act>,
}

impl Menu {
    fn new(&self) -> HMENU {
        unsafe { CreatePopupMenu() }.unwrap_or_default()
    }

    fn add(&mut self, m: HMENU, text: &str, checked: bool, act: Act) {
        self.acts.push(act);
        // Un `&` en el título de una ventana no es un atajo de teclado.
        let text = wide(&text.replace('&', "&&"));
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        let _ = unsafe { AppendMenuW(m, flags, self.acts.len(), PCWSTR(text.as_ptr())) };
    }

    /// Una línea que solo se lee.
    fn note(&self, m: HMENU, text: &str) {
        let _ = unsafe { AppendMenuW(m, MF_STRING | MF_GRAYED, 0, &HSTRING::from(text.replace('&', "&&"))) };
    }

    fn sub(&self, m: HMENU, text: &str, inside: HMENU) {
        let _ = unsafe { AppendMenuW(m, MF_POPUP, inside.0 as usize, &HSTRING::from(text)) };
    }

    fn sep(&self, m: HMENU) {
        let _ = unsafe { AppendMenuW(m, MF_SEPARATOR, 0, None) };
    }
}

fn is_explorer(path: &str) -> bool {
    path.to_lowercase().ends_with(r"\explorer.exe")
}

fn update_layered(hwnd: HWND, pos: POINT, size: SIZE, dc: HDC, alpha: f32) {
    update_part(hwnd, pos, size, dc, 0, alpha);
}

/// Solo un pedazo del lienzo, desde la fila `from`.
fn update_part(hwnd: HWND, pos: POINT, size: SIZE, dc: HDC, from: i32, alpha: f32) {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (alpha * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let _ = unsafe { UpdateLayeredWindow(hwnd, None, Some(&pos), Some(&size), Some(dc), Some(&POINT { x: 0, y: from }), COLORREF(0), Some(&blend), ULW_ALPHA) };
}

pub fn create_window(class: PCWSTR, extra: WINDOW_EX_STYLE) -> Result<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        RegisterClassW(&wc); // Falla sin consecuencias si ya estaba registrada.
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | extra, class, w!("Dockito"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)
    }
}

fn track_leave(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    let _ = unsafe { TrackMouseEvent(&mut t) };
}

fn dropped(wp: WPARAM) -> Vec<String> {
    let d = HDROP(wp.0 as *mut _);
    let files = names(d);
    unsafe { DragFinish(d) };
    files
}

/// Los archivos que se arrastran o se copiaron.
fn names(d: HDROP) -> Vec<String> {
    unsafe {
        (0..DragQueryFileW(d, u32::MAX, None)).map(|i| {
            let mut buf = vec![0u16; DragQueryFileW(d, i, None) as usize + 1];
            let n = DragQueryFileW(d, i, Some(&mut buf)) as usize;
            String::from_utf16_lossy(&buf[..n])
        }).collect()
    }
}

extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let push = |e| QUEUE.with_borrow_mut(|q| q.push(e));
    unsafe {
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class) as usize;
        if class[..n] == *w!("DockitoAjustes").as_wide() {
            match msg {
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let from = HDC(GetWindowLongPtrW(h, GWLP_USERDATA) as *mut _);
                    let r = ps.rcPaint;
                    let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(from), r.left, r.top, SRCCOPY);
                    let _ = EndPaint(h, &ps);
                    return LRESULT(0);
                }
                WM_ERASEBKGND => return LRESULT(1),
                WM_NCCALCSIZE if wp.0 != 0 => return LRESULT(0), // Sin título: se dibuja aquí.
                WM_MOUSEMOVE => track_leave(h),
                WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
                WM_MOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR | WM_QUICK | WM_CLOSE => {}
                WM_DROPFILES => {
                    push(Ev::Drop(dropped(wp)));
                    return LRESULT(0);
                }
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Settings(msg, wp, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoMensaje").as_wide() {
            // Los demás los atiende `notice`. Cerrarlo de otra forma es como Escape.
            if msg == WM_CLOSE {
                let _ = PostMessageW(Some(h), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
                return LRESULT(0);
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
        if class[..n] == *w!("DockitoMenu").as_wide() {
            // Sus mensajes los atiende `pop` antes de que lleguen aquí.
            return if msg == WM_MOUSEACTIVATE { LRESULT(MA_NOACTIVATE as isize) } else { DefWindowProcW(h, msg, wp, lp) };
        }
        if class[..n] == *w!("DockitoEsquina").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Corner(msg));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoPila").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | WM_ACTIVATE | WM_NEWS => {}
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Pile(msg, wp, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoManos").as_wide() {
            match msg {
                // El mouse está en el otro PC: aquí no se ve.
                WM_SETCURSOR if hands::AWAY.load(std::sync::atomic::Ordering::Relaxed) => {
                    SetCursor(None);
                    return LRESULT(1);
                }
                WM_DROPFILES => push(Ev::HandsDrop(dropped(wp))),
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            return LRESULT(0);
        }
        let bridge = class[..n] == *w!("DockitoPuente").as_wide();
        if bridge || class[..n] == *w!("DockitoPunta").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP | WM_TIMER => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(if bridge { Ev::Bridge(h, msg) } else { Ev::Tip(h, msg) });
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoBarra").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_MOUSEWHEEL | WM_MEDIA | WM_QUICK | WM_ACTIVATE | WM_TIMER | WM_COMMAND | WM_KEYDOWN => {}
                WM_DROPFILES => {
                    push(Ev::Shelf(dropped(wp)));
                    return LRESULT(0);
                }
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Top(h, msg, wp, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoCambiar").as_wide() {
            match msg {
                WM_MOUSEMOVE | WM_LBUTTONUP => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Switch(msg, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoCalendario").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | WM_ACTIVATE | WM_TIMER | WM_COMMAND => {}
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Calendar(msg, wp, lp));
            return LRESULT(0);
        }
        let toast = class[..n] == *w!("DockitoAviso").as_wide();
        let glance = class[..n] == *w!("DockitoVistas").as_wide();
        let buds = class[..n] == *w!("DockitoAudifonos").as_wide();
        let change = class[..n] == *w!("DockitoCambio").as_wide();
        let usb = class[..n] == *w!("DockitoMemoria").as_wide();
        if toast || glance || buds || change || usb || class[..n] == *w!("DockitoNovedades").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(if toast { Ev::Toast(msg, lp) } else if glance { Ev::Glance(msg, lp) } else if buds { Ev::Buds(msg, lp) } else if change { Ev::Change(msg, lp) } else if usb { Ev::UsbCard(msg, lp) } else { Ev::Bulletin(msg, lp) });
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoFlotante").as_wide() {
            return float::event(h, msg, wp).unwrap_or_else(|| DefWindowProcW(h, msg, wp, lp));
        }
        if class[..n] == *w!("DockitoLatido").as_wide() {
            if msg == WM_TIMER {
                push(Ev::Beat);
                return LRESULT(0);
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
        if class[..n] == *w!("DockitoVolumen").as_wide() {
            if msg == WM_QUICK {
                push(Ev::Volume);
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
        let mission = class[..n] == *w!("DockitoMision").as_wide();
        if mission || class[..n] == *w!("DockitoEscena").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(if mission { Ev::Mission(h, msg, lp) } else { Ev::Stage(h, msg, lp) });
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoEscritorio").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_CAPTURECHANGED => {}
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Desktop(h, msg, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoElegir").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONUP | WM_KEYDOWN | WM_ACTIVATE => {}
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Pick(msg, wp, lp));
            return LRESULT(0);
        }
        if class[..n] == *w!("DockitoPanel").as_wide() {
            match msg {
                WM_MOUSEMOVE => track_leave(h),
                WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | WM_ACTIVATE | WM_QUICK | WM_MEDIA | WM_TIMER | WM_COMMAND => {}
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(Ev::Panel(msg, wp, lp));
            return LRESULT(0);
        }
        let emojis = class[..n] == *w!("DockitoEmojis").as_wide();
        if emojis || class[..n] == *w!("DockitoBuscar").as_wide() {
            match msg {
                WM_MOUSELEAVE if emojis => {}
                WM_MOUSEMOVE => track_leave(h),
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_TIMER | WM_COMMAND | WM_ACTIVATE => {}
                WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM if shell::menu_message(msg, wp, lp) => return LRESULT(0),
                WM_SETFOCUS => {
                    let _ = GetWindow(h, GW_CHILD).and_then(|edit| SetFocus(Some(edit)));
                    return LRESULT(0);
                }
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            push(if emojis { Ev::Emojis(msg, wp, lp) } else { Ev::Spot(msg, wp, lp) });
            return LRESULT(0);
        }
        if class[..n] != *w!("Dockito").as_wide() {
            return DefWindowProcW(h, msg, wp, lp); // La ventana de vidrio no hace nada.
        }
        match msg {
            WM_MOUSEMOVE => {
                track_leave(h);
                push(Ev::Move(lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32));
            }
            WM_MOUSELEAVE => push(Ev::Leave),
            WM_LBUTTONDOWN => push(Ev::Down),
            WM_LBUTTONUP => push(Ev::Up),
            WM_MBUTTONUP => push(Ev::Middle),
            WM_RBUTTONUP => push(Ev::Menu),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_DROPFILES => {
                push(Ev::Drop(dropped(wp)));
            }
            WM_TIMER => push(match wp.0 { 2 => Ev::Pets, 3 => Ev::Spin, _ => Ev::Tick }),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                desk::shake();
                push(Ev::Relayout);
            }
            WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => desk::shake(),
            WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETDESKWALLPAPER.0 => push(Ev::Theme),
            // Solo el cambio de tema: reservar espacio también dispara este mensaje.
            WM_SETTINGCHANGE if lp.0 != 0 && PCWSTR(lp.0 as *const u16).as_wide() == w!("ImmersiveColorSet").as_wide() => push(Ev::Theme),
            WM_SETTINGS => push(Ev::OpenSettings(wp.0 == 1)),
            WM_ICONS => push(Ev::Icons),
            WM_UPDATE => push(Ev::Updated),
            WM_HOTKEY => push(Ev::Hotkey(wp.0)),
            WM_WTSSESSION_CHANGE => push(Ev::Session(wp.0 as u32)),
            WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 => {
                let s = &*(lp.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == LIGHT && s.DataLength == 4 {
                    push(Ev::Light(s.Data.as_ptr().cast::<u32>().read_unaligned()));
                }
                return LRESULT(1);
            }
            WM_TOAST => push(Ev::ToastNews),
            WM_FOUND => push(Ev::Spot(msg, wp, lp)),
            WM_CLIPBOARDUPDATE => push(Ev::Copied),
            WM_CLIPS => push(Ev::Clips),
            WM_PODS => push(Ev::Pods(wp.0, lp.0)),
            WM_LINK => push(Ev::Hands(wp.0, lp.0)),
            WM_PHONE => push(Ev::Phone),
            WM_USB => push(Ev::Usb),
            WM_DEVICECHANGE => {
                if let Some((here, mask)) = usb::heard(wp, lp) {
                    push(Ev::Plugged(here, mask));
                }
                return LRESULT(1);
            }
            WM_SWIPE => push(Ev::Swipe(wp.0)),
            WM_TRAY if wp.0 == FREED => push(Ev::Tray(0)),
            WM_TRAY if [WM_LBUTTONUP, WM_RBUTTONUP, NIN_BALLOONUSERCLICK].contains(&(lp.0 as u32 & 0xffff)) => push(Ev::Tray(lp.0 as u32 & 0xffff)),
            WM_COPYDATA => match shot::heard(lp) {
                Some(t) => {
                    push(Ev::Shot(t));
                    return LRESULT(1);
                }
                None => return DefWindowProcW(h, msg, wp, lp),
            },
            WM_NEWS => push(Ev::News([NIN_BALLOONUSERCLICK, WM_LBUTTONUP].contains(&(lp.0 as u32 & 0xffff)))),
            WM_APPBAR if wp.0 as u32 == ABN_FULLSCREENAPP => push(Ev::Fullscreen(lp.0 != 0)),
            // Al apagar no hay más bucle de mensajes: se restaura aquí mismo.
            WM_QUERYENDSESSION => {
                desk::hold();
                return LRESULT(1);
            }
            WM_ENDSESSION if wp.0 != 0 => {
                shell::restore_taskbar();
                shell::desktop_icons(true);
            }
            WM_DESTROY => PostQuitMessage(0),
            // Registrados con nombre, sin número fijo.
            _ if msg >= 0xC000 && msg == RegisterWindowMessageW(w!("SHELLHOOK")) => {
                if wp.0 as u32 == HSHELL_WINDOWCREATED {
                    push(Ev::Opened(HWND(lp.0 as *mut _)));
                }
                // HSHELL_FLASH: la ventana pidió atención (`FlashWindowEx`).
                if wp.0 as u32 == HSHELL_REDRAW | HSHELL_HIGHBIT {
                    push(Ev::Called(HWND(lp.0 as *mut _)));
                }
                push(Ev::Windows);
            }
            // Explorer se reinició: hay que ocultar su barra nueva y registrarse otra vez.
            _ if msg >= 0xC000 && msg == RegisterWindowMessageW(w!("TaskbarCreated")) => {
                desk::shake();
                push(Ev::Relayout);
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        LRESULT(0)
    }
}

pub fn run() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        shell::speak(&shell::config());
        if let Some(show) = crate::saver::asked(&std::env::args().skip(1).collect::<Vec<_>>()) {
            if show {
                let _ = crate::saver::run();
            }
            return;
        }
        // Antes de que se anote la nueva: dice qué novedades faltan por contar.
        let before = install::installed_version();
        match std::env::args().nth(1).as_deref() {
            Some("--finder") => return finder::run(),
            Some("--video") => return cinema::run(std::env::args().nth(2)),
            Some("--captura") => return shot::run(std::env::args().nth(2), std::env::args().nth(3).as_deref() == Some("todo")),
            Some("--manual") => {
                if let (Some(name), Some(title)) = (std::env::args().nth(2), std::env::args().nth(3)) {
                    guide::watch(&name, &title);
                }
                return;
            }
            Some("--escenas") => {
                let _ = crate::live::shots(&std::env::args().skip(2).collect::<Vec<_>>());
                return;
            }
            Some("--fondo") => return crate::live::run(std::env::args().nth(2).as_deref()),
            Some("--letras") => return crate::verse::run(std::env::args().nth(2).as_deref()),
            Some("--tareas") => return tasks::run(std::env::args().nth(2).as_deref()),
            Some("--descargas") => return downloads::run(std::env::args().nth(2).as_deref()),
            Some("--sonido") => std::process::exit(crate::boost::run()),
            Some("--restaurar") => {
                shell::desktop_icons(true);
                return shell::restore_taskbar();
            }
            Some("--desinstalar") => return install::uninstall(),
            Some("--inicio") => {}
            Some("--actualizado") => {
                install::finish_update();
                // Que Windows termine de acomodar el escritorio al irse la versión anterior.
                std::thread::sleep(Duration::from_millis(1200));
                let start = Instant::now();
                while FindWindowW(w!("Dockito"), None).is_ok() && start.elapsed() < Duration::from_secs(8) {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            _ if install::offer() => return,
            _ => {}
        }
        let start = Instant::now();
        let mut mutex = CreateMutexW(None, true, w!("Local\\Dockito"));
        while GetLastError() == ERROR_ALREADY_EXISTS {
            // Ya está abierto: volver a ejecutarlo abre los ajustes.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            if let Ok(h) = FindWindowW(w!("Dockito"), None) {
                let _ = PostMessageW(Some(h), WM_SETTINGS, WPARAM(0), LPARAM(0));
                return;
            }
            // Sin ventana, se está cerrando: se le espera.
            if start.elapsed() > Duration::from_secs(8) {
                return;
            }
            let _ = mutex.map(|m| CloseHandle(m));
            std::thread::sleep(Duration::from_millis(100));
            mutex = CreateMutexW(None, true, w!("Local\\Dockito"));
        }
        let _ = fs::create_dir_all(shell::dir());
        // Si algo falla, lo último que hace el proceso es devolver la barra de Windows.
        std::panic::set_hook(Box::new(|info| {
            shell::restore_taskbar();
            shell::desktop_icons(true);
            let _ = fs::write(shell::dir().join("error.txt"), info.to_string());
        }));

        let hwnd = create_window(w!("Dockito"), WS_EX_LAYERED).expect("crear la ventana");
        let now = Instant::now();
        let mut app = App {
            hwnd, usb: None, usbs: vec![], usb_on: false, buds: None, pick: None, emojis: None, placed: HashMap::new(), hands: Default::default(), phones: Default::default(), recorder: None, ears: None, met: None, tips: [None; 4], tipped: None, desktop_piles: Default::default(), fan: None, touch: None, glass: None, corner: None, corner_hot: false, flights: vec![], closing: None, stored: vec![], rects: HashMap::new(), top: None, top_made: None, spot: None, panel: None, book: calendar::Book::new(), cal: None, bulletin: None, glance: None, dwell: Default::default(), toast: None, toast_window: None, volume: None, slide: None, night: None, pets: Default::default(), desktop: Default::default(), gadgets: Default::default(), tray: tray::Tray::load(), minute: 0, week_card: None, auto: Default::default(), beat: None, plate: (Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, 0.0), switch: None, stage: None, mission: None, lights: Default::default(), welcome: None, change: None, light_texts: Default::default(), keys: Default::default(), folders: Default::default(), finder: None,
            calmed: false, last_minimize: None, next_check: now + Duration::from_secs(30), asked_update: false, cfg: Config::default(), cfg_file: shell::dir().join("config.ini"), cfg_time: None,
            items: vec![], icons: HashMap::new(), dressed: (Skin::Plain, false), wall_tint: Default::default(), icon_px: 0, names: HashMap::new(), targets: HashMap::new(), owners: HashMap::new(), active: HWND::default(),
            clock_text: Default::default(), clock_mask: Mask::default(), label: Default::default(),
            dpi: 1.0, icon: 48.0, pad: 8.0, room: 0.0, win: App::screen(), pos: POINT::default(), size: SIZE::default(), surface: None,
            mouse: 0.0, hover: false, grow: 0.0, hide: 0.0, left_at: now, called: None, fullscreen: false, filled: false, bridges: vec![], visit: None, clicks: Default::default(), lit: None, told_full: None, game: None, fed: HWND::default(), plain: false, probe: (HWND::default(), 0), bounce: vec![], calls: vec![], glide: None, push: (0, 0.0), tag: 0.0,
            live: Default::default(), words: Default::default(), booster: Default::default(), press: None, dragging: false, dirty: true, light: false, settings: None, sliding: None, docked: None,
        };
        // Quien lo estrena empieza por el manual.
        let new = !app.cfg_file.exists();
        app.load_config();
        if app.cfg.news.is_empty() {
            // Quien lo estrena no necesita un boletín: tiene el manual.
            app.cfg.news = if new { update::VERSION } else { bulletin::from(&before) }.into();
            app.save_config();
        }
        // La foto del antes, con la barra de Windows todavía en su sitio.
        let before = if new { app.before() } else { None };
        app.apply();
        app.render();
        app.show_dock();
        DragAcceptFiles(hwnd, true);
        let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd);
        let _ = RegisterShellHookWindow(hwnd);
        let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &LIGHT, DEVICE_NOTIFY_WINDOW_HANDLE);
        SetTimer(Some(hwnd), 1, 1000, None);
        motion::listen();
        welcome::listen(hwnd);
        if std::env::args().nth(1).as_deref() == Some("--inicio") {
            app.welcome_login();
        }
        if std::env::args().nth(2).as_deref() == Some("ajustes") {
            app.open_settings(Some(settings::UPDATES));
        } else if new {
            app.open_change(before);
            if app.change.is_none() {
                app.open_guide(Some(0));
            }
        }

        // En reposo el proceso duerme en GetMessage; solo da cuadros si algo se mueve.
        let mut msg = MSG::default();
        let mut busy = true;
        let mut last = Instant::now();
        'main: loop {
            if !busy {
                if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    break;
                }
                app.dispatch(&msg);
                last = Instant::now();
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                app.dispatch(&msg);
            }
            for ev in QUEUE.take() {
                app.handle(ev);
            }
            let dt = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            busy = app.step(dt) | app.fly() | app.step_top(dt) | app.step_spot(dt) | app.step_panel(dt) | app.step_calendar(dt) | app.step_bulletin(dt) | app.step_glance(dt) | app.step_toast(dt) | app.step_volume(dt) | app.step_buds(dt) | app.step_hands(dt) | app.step_pile(dt) | app.step_switch(dt) | app.step_slide() | app.step_stage(dt) | app.step_mission(dt) | app.step_lights() | app.step_welcome() | app.step_change(dt) | app.step_pick(dt) | app.step_usb(dt) | app.step_emojis(dt);
            app.draw_top();
            app.draw_spot();
            app.draw_panel();
            app.draw_calendar();
            app.draw_bulletin();
            app.draw_glance();
            app.draw_toast();
            app.draw_volume();
            app.draw_buds();
            app.draw_hands();
            app.draw_pile();
            app.draw_boards();
            app.draw_switch();
            app.draw_stage();
            app.draw_mission();
            app.draw_change();
            app.draw_pick();
            app.draw_usb();
            app.draw_emojis();
            if app.dirty {
                app.render();
            }
            if app.settings.as_ref().is_some_and(|s| s.dirty) {
                app.draw_settings();
            }
            busy |= app.step_fades();
            if busy {
                let t = Instant::now();
                let _ = DwmFlush(); // Espera al refresco del monitor.
                if t.elapsed() < Duration::from_millis(2) {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }

        finder::rest();
        shot::stop();
        app.stage_end();
        app.uncalm();
        app.gadgets.save();
        app.live = Default::default();
        app.words = Default::default();
        shell::untoast(hwnd);
        shell::tray(hwnd, WM_TRAY, false, None);
        desk::hold();
        app.top = None;
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() };
        SHAppBarMessage(ABM_REMOVE, &mut d);
        shell::restore_taskbar();
        // La versión que llega los vuelve a esconder: que no aparezcan un instante.
        if !update::leaving() {
            shell::desktop_icons(true);
        }
        // Que nadie le hable a una ventana que ya se va: así se sabe que hay que esperar.
        let _ = DestroyWindow(hwnd);
        // Al actualizarse, los acomoda la versión que llega.
        if !update::leaving() {
            desk::leave();
        }
    }
}
