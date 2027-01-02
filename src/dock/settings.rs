//! Ventana de ajustes. Se dibuja entera en cada cambio: al dibujar un control
//! se anota su zona, y el mouse y el teclado actúan sobre esas zonas.

use super::{wall::{self, Wall}, control::{self, PC, Pc, SECTIONS}, liquid::Liquid, *};
use crate::config::TILES;
use windows::Win32::{Graphics::Dwm::DwmExtendFrameIntoClientArea, UI::Controls::MARGINS};

pub const W: f32 = 760.0;
pub const H: f32 = 620.0;
pub const SIDE: f32 = 200.0;
pub const ROW: f32 = 48.0;
/// Pestañas que se abren desde otras partes.
pub const ICONS: usize = 1;
pub const WALL: usize = 2;
pub const GADGETS: usize = 3;
pub const PETS: usize = 4;
pub const GLASS: usize = 5;
pub const START: usize = 6;
pub const PANEL: usize = 7;
pub const BEHAVIOR: usize = 8;
pub const MODE: usize = 9;
pub const ITEMS: usize = 10;
pub const APPS: usize = 11;
pub const BACK: usize = 12;
pub const DEVICES: usize = 13;
/// La parte «Celular» de esa pestaña.
pub const PHONES: usize = 113;
pub const UPDATES: usize = 14;
pub const GUIDE: usize = 15;
pub const COMMUNITY: usize = 16;
pub const TABS: [([&str; 2], &str, u32); 17] = [
    (["Apariencia", "Appearance"], "\u{e790}", 0x0a84ff),
    (["Iconos", "Icons"], "\u{ecaa}", 0xff2d92),
    (["Fondo de pantalla", "Wallpaper"], "\u{e91b}", 0x30b0c7),
    (["Widgets", "Widgets"], "\u{f246}", 0xffb340),
    (["Mascotas", "Pets"], "\u{e76e}", 0xffa94d),
    (["Liquid glass", "Liquid Glass"], "\u{eb42}", 0x64d2ff),
    (["Menú Inicio", "Start Menu"], "\u{e71d}", 0x5e5ce6),
    (["Notificaciones", "Notifications"], "\u{e7e7}", 0xff453a),
    (["Comportamiento", "Behavior"], "\u{e713}", 0x8e8e93),
    (["Modos", "Modes"], "\u{e708}", 0x7d7aff),
    (["Elementos", "Items"], "\u{e8a9}", 0xff9f0a),
    (["Apps fijadas", "Pinned Apps"], "\u{e718}", 0x30b158),
    (["Segundo plano", "Background"], "\u{e9d9}", 0x32ade6),
    (["Otros aparatos", "Devices"], "\u{e7f4}", 0x30d158),
    (["Actualizaciones", "Updates"], "\u{e895}", 0xbf5af2),
    (["Manual", "Guide"], "\u{e897}", 0xff375f),
    (["Comunidad", "Community"], "\u{ed15}", 0x34c759),
];
const COLORS: [u32; 8] = [0x000000, 0x1e1e2e, 0x0b2545, 0x12372a, 0x4a1d5c, 0x6b1a2a, 0xf5e6d3, 0xffffff];
/// Rojo, naranja, amarillo, verde, turquesa, azul, morado y rosa.
const LOGO: [u32; 8] = [0xe81a1a, 0xf07a10, 0xf0d010, 0x18d828, 0x18d8d0, 0x1478f0, 0x9020e8, 0xf0209a];
const ACCENTS: [u32; 8] = [0x0a84ff, 0x5e5ce6, 0xbf5af2, 0xff375f, 0xff453a, 0xe8730c, 0x28a745, 0x8e8e93];
/// Filas de apps que caben a la vez.
const VISIBLE: usize = 8;

#[derive(Clone)]
pub enum Do {
    Nothing,
    /// Lo propio de la isla (ver `top`): el aviso que salta, el punto de la cámara, y silenciarse o ir a la llamada.
    Isle(u8),
    /// Botones de la barra superior (ver `top`).
    Media(crate::media::Cmd),
    Seek,
    /// Editar el video (ver `cinema`).
    Cut(super::cinema::Cut),
    /// Menú Inicio.
    Start,
    Notices,
    /// Volumen, brillo y batería.
    Quick,
    Search,
    /// Redes Wi-Fi.
    Network,
    /// Los iconos junto al reloj (ver `near`).
    Near,
    /// Una de ellas: abrirla para escribir la contraseña, y entrar o salir.
    Net(String),
    Join,
    Leave,
    /// Ver u ocultar la contraseña.
    Eye,
    /// Resultado de la búsqueda (ver `spot`).
    Hit(usize),
    /// Del menú Inicio (ver `start`): una app, un archivo reciente y cambiar de vista.
    Home(usize),
    Recent(usize),
    All(bool),
    Power,
    /// Carpeta o página de Configuración de Windows.
    Open(&'static str),
    /// Del panel de notificaciones (ver `panel`).
    Tile(usize),
    Volume,
    Mute,
    /// El volumen de una app en el notch, y callarla.
    Voice(usize),
    Hush(usize),
    /// Abre la tarjeta de sonido, y elige una de sus salidas.
    Sound,
    Output(usize),
    Light,
    Month(i64),
    Note(usize),
    Dismiss(u32),
    /// Un escritorio de Windows, crear otro o cerrar el de ahora (ver `mission`).
    Desk(usize),
    /// En un aviso: escribir la respuesta, o uno de sus botones.
    Answer(usize),
    Verb(usize, usize),
    Clear,
    /// Elige una imagen para el fondo de escritorio.
    Wallpaper,
    /// Del calendario (ver `calendar`): un día, un evento propio y sus botones.
    Day(i64),
    Event(usize),
    Erase(usize),
    Enter,
    Sync,
    /// Una videollamada.
    Link(String),
    Feeds,
    FeedColor(usize),
    Erased(usize),
    /// Busca la ciudad escrita, borra el tiempo en pantalla y abre el Administrador de tareas.
    City,
    /// Escribir en el campo de la ciudad.
    TypeCity,
    Forget,
    Tasks,
    /// Pone o quita un widget del escritorio.
    Board(usize),
    /// Un toque en la foto para corregir el recorte; `Side`: qué hacen los toques; `Uncut`: el automático.
    Touch,
    Side(bool),
    Uncut,
    /// Guarda el orden de los iconos del escritorio, o vuelve al guardado.
    Keep,
    PutBack,
    /// Una pila del escritorio (ver `piles`).
    Pile(usize),
    /// Elegir qué hace una esquina o un gesto.
    Corner(usize),
    /// Elegir la letra de Windows.
    Font,
    /// Pone este fondo: una imagen o unos colores.
    Wall(String),
    WallColor,
    WallDir,
    /// La foto de Finder.
    FinderWall,
    /// Para qué monitor se elige el estilo de la letra.
    Screen(usize),
    /// Uno en movimiento, o un video por elegir.
    Live(String),
    LiveVideo,
    /// De Optimizar: borra los temporales (y con `true` pone lo recomendado), vacía la papelera
    /// y decide si una app abre con Windows.
    Sweep(bool),
    /// Pone o quita el icono de Dockito en las carpetas normales.
    Folders(bool),
    /// Los accesos directos sin flecha, o con ella.
    Arrows(bool),
    /// Mostrar el código QR con ese archivo de la bandeja, o con todos.
    Beam(Option<usize>),
    BeamOff,
    /// Los permisos del firewall de Windows.
    Firewall,
    /// Unirse a otro PC (ver `hands`).
    Pair(u8),
    /// Unir un celular o quitarlo (ver `phone`).
    Phone(usize),
    /// Ver el salvapantallas ya.
    Saver,
    Bin,
    Boot(usize),
    /// Apagar o encender lo que Windows trae de más.
    Lean(crate::lean::Go),
    /// Vuelve a mostrar las novedades.
    Bulletin,
    Undress,
    /// Quita los retoques.
    WallPlain,
    /// De las ventanas con proceso propio (ver `own`): qué, y cuál.
    Own(u8, usize),
    /// Botones de la ventana de archivos.
    Finder(super::finder::Cmd),
    Tab(usize),
    /// Cambiar de modo, sus avisos y lo que cierra; `Modes`: el menú (ver `modes`).
    Mode(usize),
    /// De la galería de estilos (ver `styles`).
    Wear(super::styles::Wear),
    Calm,
    Shut(String),
    /// Liberar la memoria que las apps no están usando.
    Free,
    Deep,
    Modes,
    /// Los ajustes de Dockito, donde se dejaron.
    Settings,
    /// Del escáner de espacio (ver `control`).
    Space(super::control::Clean),
    /// Copia todo lo de Dockito-Z.
    Report,
    /// Contar un error o una idea.
    Say(super::community::Say),
    /// La transformación en un minuto.
    Change(super::change::Go),
    Flip(&'static str),
    Pick(&'static str, String),
    Slide(&'static str, f32, f32, f32), // clave, mínimo, máximo, paso
    MoreColors(&'static str),
    /// Pone o quita un acceso rápido del panel.
    Shortcut(usize),
    Close,
    Minimize,
    Autostart,
    Move(usize, usize),
    Remove(usize),
    Icon(usize),
    Add,
    Reset,
    Update,
    /// Tema del manual; `None` es la lista.
    Guide(Option<usize>),
    /// El video de una función: cómo se llama y su título.
    Watch(String, String),
    Files,
    /// Cierra una app de fondo: ruta y nombre.
    Quit(String, String),
    /// Del notch (ver `tray`): cambiar de pestaña, escribir, y el temporizador: ponerlo, pausarlo y quitarlo.
    Page(usize),
    /// De la captura (ver `shot`).
    Shot(super::shot::Key),
    Write,
    Minutes(u32),
    Go,
    Quiet,
}

/// Una app de fondo ya lista para dibujarse.
#[derive(Clone)]
pub struct Back {
    pub path: String,
    pub name: String,
    pub icon: Option<Rc<Img>>,
    pub mem: u64,
    pub open: bool,
    pub shown: bool,
}

pub struct Settings {
    /// Las que se están cerrando, y desde cuándo.
    closing: Vec<(String, Instant)>,
    pub hwnd: HWND,
    pub dirty: bool,
    pub s: f32,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    size: (i32, i32),
    pub tab: usize,
    pub scroll: usize,
    /// Lo escrito en la búsqueda de "Mi PC".
    pub text: String,
    pub shelf: Option<styles::Shelf>,
    /// El cursor está en el campo de la ciudad.
    caret: bool,
    pub pc: Option<Pc>,
    pub page: Option<usize>,
    back: Vec<Back>,
    /// Iconos sin vestir, para la muestra de estilos.
    samples: Vec<Img>,
    pub wall: Option<Wall>,
    /// Cuándo se miraron por última vez las apps de fondo.
    looked: Option<Instant>,
    zones: Vec<(Rect, Do)>,
    mouse: (f32, f32),
    press: Option<usize>,
    /// Control con el foco del teclado; solo se ve al usar Tab.
    focus: Option<usize>,
    texts: Texts,
    /// El cristal, sobre una foto del fondo de escritorio.
    liquid: Liquid,
    /// Desde dónde se agarró la ventana para moverla.
    grab: Option<POINT>,
    fade: top::Fade,
}

impl Settings {
    pub fn ease(&mut self) -> bool {
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (self.size.0 * self.size.1) as usize) };
        let busy = self.fade.step(px);
        if busy {
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
        busy
    }

    pub fn zones(&self) -> &[(Rect, Do)] {
        &self.zones
    }

    pub fn mouse(&self) -> (f32, f32) {
        self.mouse
    }

    /// La página de estilos: lo que se escribe es el nombre.
    fn styling(&self) -> bool {
        self.tab == 0 && self.page == Some(1)
    }

    /// La de unirse a otro PC: lo que se escribe es el código.
    fn linking(&self) -> bool {
        self.tab == DEVICES && self.page.is_none()
    }

    /// Si está a la vista la lista de apps de fondo, que cambia sola.
    pub fn watching(&self) -> bool {
        ([BACK, MODE].contains(&self.tab) || self.users()) && !unsafe { IsIconic(self.hwnd) }.as_bool()
    }

    /// La parte de Optimizar con la memoria de cada app.
    pub fn users(&self) -> bool {
        self.tab == control::TUNE && self.page == Some(control::RAM)
    }

    /// Borra lo escrito.
    pub fn clear(&mut self) {
        self.caret = false;
        self.text.clear();
    }

    fn show(&mut self, tab: usize) {
        let phones = tab == PHONES;
        (self.tab, self.scroll, self.page, self.dirty) = (if phones { DEVICES } else { tab }, 0, phones.then_some(1), true);
        self.back.clear();
        self.clear();
    }
}

pub type Texts = HashMap<(String, u32, i32), Rc<Mask>>;

impl Drop for Settings {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

pub fn inside(r: &Rect, (x, y): (f32, f32)) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// Pincel en unidades independientes de la escala de pantalla.
pub struct Ui<'a> {
    pub c: Canvas<'a>,
    pub s: f32,
    pub texts: &'a mut Texts,
    pub zones: Vec<(Rect, Do)>,
    pub mouse: (f32, f32),
    pub cfg: &'a Config,
    pub fg: u32,
    pub card: u32,
    /// Cuánto tapan las tarjetas; con cristal, dejan ver lo de atrás.
    pub veil: f32,
    pub y: f32,
    /// Opacidad de todo lo que se dibuje.
    pub a: f32,
    /// Lo que el mouse tiene pulsado, y si es lo último que se declaró: se hunde.
    pub press: Option<Rect>,
    pub deep: Option<Rect>,
}

impl Ui<'_> {
    pub fn px(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let s = self.s;
        Rect { x: (x * s).round(), y: (y * s).round(), w: (w * s).round(), h: (h * s).round() }
    }

    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32) {
        let at = self.px(x, y, w, h);
        // Solo el fondo del botón, no lo que lleve encima.
        let pushed = self.deep.take().is_some_and(|z| at.w * at.h > z.w * z.h * 0.55 && inside(&z, (at.x + at.w / 2.0, at.y + at.h / 2.0)));
        let (rgb, a) = match pushed {
            true if a > 0.9 => (crate::icons::mix(rgb, 0, 0.2), a),
            true => (rgb, a * 1.6),
            _ => (rgb, a),
        };
        self.c.rrect(at, r * self.s, rgb, a.min(1.0) * self.a, 0.0);
    }

    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32, t: f32) {
        self.c.rrect(self.px(x, y, w, h), r * self.s, rgb, a * self.a, t * self.s);
    }

    /// El contorno fino de los botones y campos, si el cristal lleva borde.
    pub fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let a = 0.3 * self.cfg.glass[4].min(1.0);
        if a > 0.0 {
            self.ring(x, y, w, h, r, self.fg, a, 1.0);
        }
    }

    /// Texto centrado en vertical sobre `cy`. `align`: 0 izquierda, 0.5 centro, 1 derecha.
    pub fn text(&mut self, t: &str, x: f32, cy: f32, align: f32, size: f32, weight: i32, rgb: u32) {
        let m = self.mask(t, size, weight);
        let (px, py) = (x * self.s - m.w as f32 * align, cy * self.s - m.h as f32 / 2.0);
        self.c.text(&m, px.round() as i32, py.round() as i32, rgb, self.a);
    }

    pub fn mask(&mut self, t: &str, size: f32, weight: i32) -> Rc<Mask> {
        let size = size * self.s;
        self.texts.entry((t.into(), size as u32, weight)).or_insert_with(|| Rc::new(shell::text(&[(t, size, weight)]))).clone()
    }

    pub fn zone(&mut self, x: f32, y: f32, w: f32, h: f32, act: Do) -> bool {
        let r = self.px(x, y, w, h);
        self.zones.push((r, act));
        self.deep = self.press.filter(|p| (p.x, p.y, p.w, p.h) == (r.x, r.y, r.w, r.h));
        inside(&r, self.mouse)
    }

    pub fn title(&mut self, t: &str) {
        self.text(t, SIDE + 24.0, 38.0, 0.0, 22.0, 600, self.fg);
        self.y = 68.0;
    }

    /// Fondo de una tarjeta de ese alto.
    pub fn sheet(&mut self, h: f32) {
        self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, h, 14.0, self.card, self.veil);
        if self.veil < 1.0 {
            self.ring(SIDE + 24.0, self.y, W - SIDE - 48.0, h, 14.0, 0xffffff, 0.16, 1.0);
        }
    }

    pub fn card(&mut self, rows: usize) {
        self.sheet(rows as f32 * ROW);
        for i in 1..rows {
            self.fill(SIDE + 40.0, self.y + i as f32 * ROW, W - SIDE - 80.0, 1.0 / self.s, 0.0, self.fg, 0.1);
        }
    }

    /// Nombre de la fila; devuelve su centro vertical y avanza.
    pub fn row(&mut self, label: &str) -> f32 {
        let cy = self.y + ROW / 2.0;
        self.text(label, SIDE + 40.0, cy, 0.0, 14.0, 400, self.fg);
        self.y += ROW;
        cy
    }

    pub fn switch(&mut self, label: &str, hint: &str, on: bool, act: Do) {
        let cy = self.y + ROW / 2.0;
        if hint.is_empty() {
            self.row(label);
        } else {
            self.text(label, SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(hint, SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.y += ROW;
        }
        let x = W - 40.0 - 42.0;
        // Toda la fila responde al clic, no solo el interruptor.
        self.zone(SIDE + 24.0, cy - ROW / 2.0, W - SIDE - 48.0, ROW, act);
        self.toggle(x, cy, on);
    }

    pub fn toggle(&mut self, x: f32, cy: f32, on: bool) {
        self.fill(x, cy - 12.0, 42.0, 24.0, 12.0, if on { 0x30b158 } else { self.fg }, if on { 1.0 } else { 0.2 });
        self.fill(if on { x + 20.0 } else { x + 2.0 }, cy - 10.0, 20.0, 20.0, 10.0, 0xffffff, 1.0);
    }

    pub fn flag(&mut self, label: &str, hint: &str, key: &'static str) {
        let on = self.cfg.get(key) == "si";
        self.switch(label, hint, on, Do::Flip(key));
    }

    pub fn slider(&mut self, label: &str, key: &'static str, range: (f32, f32, f32), show: impl Fn(f32) -> String) {
        self.track(label, self.cfg.get(key).parse().unwrap_or(range.0), key, range, show);
    }

    pub fn track(&mut self, label: &str, v: f32, key: &'static str, (min, max, step): (f32, f32, f32), show: impl Fn(f32) -> String) {
        let cy = self.row(label);
        let (x, w) = (W - 330.0, 220.0);
        self.zone(x, cy - 14.0, w, 28.0, Do::Slide(key, min, max, step));
        let at = ((v - min) / (max - min)).clamp(0.0, 1.0) * (w - 18.0);
        self.fill(x, cy - 2.0, w, 4.0, 2.0, self.fg, 0.18);
        self.fill(x, cy - 2.0, at + 9.0, 4.0, 2.0, accent(), 1.0);
        self.fill(x + at - 0.5, cy - 9.5, 19.0, 19.0, 9.5, 0x000000, 0.25);
        self.fill(x + at, cy - 9.0, 18.0, 18.0, 9.0, 0xffffff, 1.0);
        self.text(&show(v), W - 40.0, cy, 1.0, 13.0, 400, self.dim());
    }

    pub fn segments(&mut self, label: &str, key: &'static str, options: &[(&str, &str)]) {
        let cy = self.row(label);
        let w = 88.0;
        let all = options.len() as f32 * w;
        let x0 = W - 40.0 - all;
        let now = self.cfg.get(key);
        self.fill(x0, cy - 14.0, all, 28.0, 14.0, self.fg, 0.1);
        for (i, &(t, v)) in options.iter().enumerate() {
            let x = x0 + i as f32 * w;
            self.zone(x, cy - 14.0, w, 28.0, Do::Pick(key, v.into()));
            let on = now == v;
            if on {
                self.fill(x + 2.0, cy - 12.0, w - 4.0, 24.0, 12.0, accent(), 1.0);
            }
            self.text(t, x + w / 2.0, cy, 0.5, 12.5, 400, if on { 0xffffff } else { self.fg });
        }
    }

    pub fn button(&mut self, t: &str, x: f32, cy: f32, w: f32, rgb: u32, act: Do) {
        let hot = self.zone(x, cy - 14.0, w, 28.0, act);
        self.fill(x, cy - 14.0, w, 28.0, 14.0, self.fg, if hot { 0.2 } else { 0.1 });
        // Sobre cristal, un texto de color se pierde.
        self.text(t, x + w / 2.0, cy, 0.5, 12.5, 400, if self.veil < 1.0 { self.fg } else { rgb });
    }

    pub fn dim(&self) -> u32 {
        match (self.fg > 0x808080, self.veil < 1.0) {
            // Sobre cristal hace falta más contraste.
            (true, true) => 0xcacad0,
            (true, _) => 0xa0a0a6,
            (_, true) => 0x46464c,
            _ => 0x66666c,
        }
    }

    fn sidebar(&mut self, tab: usize, text: &str) {
        self.fill(0.0, 0.0, SIDE, H, 0.0, self.fg, 0.05);
        for (i, (rgb, act)) in [(0xff5f57, Do::Close), (0xfebc2e, Do::Minimize)].into_iter().enumerate() {
            let x = 20.0 + i as f32 * 20.0;
            let hot = self.zone(x - 3.0, 15.0, 18.0, 18.0, act);
            self.fill(x, 18.0, 12.0, 12.0, 6.0, rgb, 1.0);
            if hot {
                self.text(["\u{e8bb}", "\u{e921}"][i], x + 6.0, 24.0, 0.5, 7.0, 400, 0x3a2a10);
            }
        }
        let mine = tab >= PC;
        self.fill(12.0, 42.0, SIDE - 24.0, 28.0, 14.0, self.fg, 0.1);
        for (i, (name, to)) in [(tr("Mi PC", "My PC"), PC), ("Dockito", 0)].into_iter().enumerate() {
            let (x, w) = (12.0 + i as f32 * (SIDE - 24.0) / 2.0, (SIDE - 24.0) / 2.0);
            self.zone(x, 42.0, w, 28.0, Do::Tab(to));
            let on = mine == (to == PC);
            if on {
                self.fill(x + 2.0, 44.0, w - 4.0, 24.0, 12.0, accent(), 1.0);
            }
            self.text(name, x + w / 2.0, 56.0, 0.5, 12.5, 400, if on { 0xffffff } else { self.fg });
        }
        if mine {
            // Se escribe sin hacer clic en ninguna parte.
            self.fill(12.0, 78.0, SIDE - 24.0, 28.0, 9.0, self.fg, 0.1);
            self.text("\u{e721}", 27.0, 92.0, 0.5, 11.5, 400, self.dim());
            let (t, rgb) = if text.is_empty() { (tr("Escribe para buscar", "Type to search").into(), self.dim()) } else { (format!("{text}|"), self.fg) };
            // Si no cabe, se ve el final.
            let n = t.chars().count();
            self.text(&t.chars().skip(n.saturating_sub(20)).collect::<String>(), 40.0, 92.0, 0.0, 12.5, 400, rgb);
        }
        let (list, first, top, step) = if mine { (&SECTIONS[..], PC, 109.0, 28.2f32) } else { (&TABS[..], 0, 76.0, 29.0) };
        let tab = if mine && !text.trim().is_empty() { usize::MAX } else { tab };
        let h = step.min(34.0);
        for (i, &(name, glyph, rgb)) in list.iter().enumerate() {
            let (i, y) = (i + first, top + i as f32 * step);
            let hot = self.zone(12.0, y, SIDE - 24.0, h, Do::Tab(i));
            if i == tab || hot {
                self.fill(12.0, y, SIDE - 24.0, h, 11.0, if i == tab { accent() } else { self.fg }, if i == tab { 1.0 } else { 0.08 });
            }
            self.fill(22.0, y + h / 2.0 - 11.0, 22.0, 22.0, 6.5, if i == tab { 0xffffff } else { rgb }, if i == tab { 0.25 } else { 1.0 });
            self.text(glyph, 33.0, y + h / 2.0, 0.5, 12.5, 400, 0xffffff);
            self.text(name[lang::en() as usize], 54.0, y + h / 2.0, 0.0, 14.0, 400, if i == tab { 0xffffff } else { self.fg });
        }
        if !mine {
            self.button(tr("Restablecer ajustes", "Reset Settings"), 20.0, H - 34.0, SIDE - 40.0, self.fg, Do::Reset);
        }
    }

    /// Fila de colores, el botón para elegir otro y, si `auto`, el automático.
    fn colors(&mut self, label: &str, key: &'static str, list: [u32; 8], now: Option<u32>, auto: bool) {
        let cy = self.row(label);
        let hex = |c: u32| Do::Pick(key, format!("#{c:06x}"));
        let own = now.filter(|c| !list.contains(c));
        let first = auto.then(|| (None, Do::Pick(key, String::new()), now.is_none()));
        let all: Vec<_> = first.into_iter().chain(list.map(|c| (Some(c), hex(c), now == Some(c)))).chain([(own, Do::MoreColors(key), own.is_some())]).collect();
        let n = all.len();
        for (i, (rgb, act, on)) in all.into_iter().enumerate() {
            let x = W - 40.0 - (n - i) as f32 * 30.0 + 6.0;
            self.zone(x - 3.0, cy - 15.0, 30.0, 30.0, act);
            if on {
                self.ring(x - 3.0, cy - 15.0, 30.0, 30.0, 15.0, accent(), 1.0, 2.0);
            }
            self.fill(x, cy - 12.0, 24.0, 24.0, 12.0, rgb.unwrap_or(self.fg), if rgb.is_some() { 1.0 } else { 0.12 });
            self.ring(x, cy - 12.0, 24.0, 24.0, 12.0, self.fg, 0.35, 1.0);
            if i == n - 1 {
                let ink = rgb.map_or(self.fg, ink);
                self.fill(x + 7.0, cy - 0.75, 10.0, 1.5, 0.0, ink, 1.0);
                self.fill(x + 11.25, cy - 5.0, 1.5, 10.0, 0.0, ink, 1.0);
            } else if rgb.is_none() {
                self.text("A", x + 12.0, cy, 0.5, 12.0, 600, self.fg);
            }
        }
    }

    fn appearance(&mut self) {
        self.title(tr("Apariencia", "Appearance"));
        self.halves([tr("A tu gusto", "Customize"), tr("Estilos", "Styles")], false);
        self.card(6);
        self.segments(tr("Tema", "Theme"), "tema", &[(tr("Automático", "Automatic"), "auto"), (tr("Claro", "Light"), "claro"), (tr("Oscuro", "Dark"), "oscuro")]);

        self.colors("Color", "color", COLORS, self.cfg.color, true);
        self.slider(tr("Opacidad", "Opacity"), "opacidad", (0.05, 1.0, 0.05), percent);
        self.slider(tr("Esquinas redondeadas", "Rounded corners"), "redondeo", (0.0, 40.0, 1.0), |v| format!("{v:.0} px"));
        self.slider(tr("Distancia al borde", "Distance from the edge"), "margen", (0.0, 60.0, 1.0), |v| format!("{v:.0} px"));
        self.flag(tr("Efecto vidrio", "Glass effect"), tr("Desenfoca el fondo. Se nota más con poca opacidad.", "Blurs what is behind. Easier to see with low opacity."), "desenfoque");
        self.y += 16.0;
        self.card(3);
        self.flag(tr("Windows base", "Plain Windows"), tr("Sin dock ni estilo Mac, con todo lo útil de Dockito. Al apagarlo, todo vuelve igual.", "No dock or Mac look, with the useful parts of Dockito. Turn it off to go back."), "windows_base");
        let cy = self.y + ROW / 2.0;
        self.text(tr("Transformación en un minuto", "One-minute transformation"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(tr("Elige un estilo y cambia todo a la vez. Se puede volver atrás.", "Choose a style and change everything at once. You can go back."), SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
        self.button(tr("Empezar", "Start"), W - 40.0 - 110.0, cy, 110.0, self.fg, Do::Change(super::change::Go::Open));
        self.y += ROW;
        self.segments(tr("Idioma", "Language"), "idioma", &[(tr("Automático", "Automatic"), "auto"), ("Español", "es"), ("English", "en")]);
    }

    /// `skins`: cómo queda cada estilo, para elegir viéndolo.
    fn icons(&mut self, raw: &[Img], skins: [Skin; 4]) {
        self.title(tr("Iconos", "Icons"));
        self.sheet(158.0);
        self.text(tr("Estilo", "Style"), SIDE + 40.0, self.y + 22.0, 0.0, 14.0, 400, self.fg);
        let w = (W - SIDE - 48.0 - 32.0) / 4.0;
        let names = [(tr("Normal", "Default"), "normal"), (tr("Oscuro", "Dark"), "oscuro"), (tr("Transparente", "Clear"), "transparente"), (tr("Teñido", "Tinted"), "tenido")];
        for (i, (name, key)) in names.into_iter().enumerate() {
            let (x, y) = (SIDE + 40.0 + i as f32 * w, self.y + 40.0);
            let on = self.cfg.skin == key;
            let hot = self.zone(x + 4.0, y, w - 8.0, 106.0, Do::Pick("iconos", key.into()));
            self.fill(x + 4.0, y, w - 8.0, 80.0, 14.0, self.fg, if hot { 0.16 } else { 0.08 });
            if on {
                self.ring(x + 4.0, y, w - 8.0, 80.0, 14.0, accent(), 1.0, 2.5);
            }
            let step = 46.0;
            let from = x + w / 2.0 - raw.len() as f32 * step / 2.0;
            for (k, img) in raw.iter().enumerate() {
                let r = self.px(from + k as f32 * step + 3.0, y + 20.0, 40.0, 40.0);
                self.c.image(&img.dressed(skins[i], self.cfg.plate), r, 1.0);
            }
            self.text(name, x + w / 2.0, y + 94.0, 0.5, 12.5, if on { 600 } else { 400 }, self.fg);
        }
        self.y += 174.0;
        self.card(2);
        let own = crate::config::color(&self.cfg.skin_tint);
        let cy = self.row(tr("Color al teñir", "Tint color"));
        for (i, (t, v, on)) in [(tr("Acento", "Accent"), "acento", self.cfg.skin_tint == "acento"), (tr("Del fondo", "Wallpaper"), "fondo", self.cfg.skin_tint == "fondo"), (tr("Otro…", "Other…"), "", own.is_some())].into_iter().enumerate() {
            let (x, w) = (W - 40.0 - 264.0 + i as f32 * 88.0, 88.0);
            let act = if v.is_empty() { Do::MoreColors("iconos_tinte") } else { Do::Pick("iconos_tinte", v.into()) };
            let hot = self.zone(x, cy - 14.0, w, 28.0, act);
            let rgb = own.filter(|_| i == 2).unwrap_or(accent());
            self.fill(x + 2.0, cy - 12.0, w - 4.0, 24.0, 12.0, if on { rgb } else { self.fg }, if on { 1.0 } else if hot { 0.18 } else { 0.1 });
            self.text(t, x + w / 2.0, cy, 0.5, 12.5, 400, if on { ink(rgb) } else { self.fg });
        }
        self.flag(tr("Todos sobre una placa", "All on a plate"), tr("Un cuadrado redondeado detrás de los que no lo traen.", "A rounded square behind the ones that have none."), "iconos_placa");
        self.y += 16.0;
        self.card(3);
        self.slider(tr("Tamaño de los iconos", "Icon size"), "tamano", (24.0, 96.0, 2.0), |v| format!("{v:.0} px"));
        self.slider(tr("Zoom al pasar el mouse", "Zoom on hover"), "zoom", (1.0, 2.0, 0.05), |v| if v <= 1.0 { tr("No", "Off").into() } else { percent(v) });
        self.slider(tr("Espacio entre iconos", "Space between icons"), "espaciado", (0.0, 40.0, 1.0), |v| format!("{v:.0} px"));
        self.text(tr("También cambia los del menú Inicio y los de Alt + Tab.", "It also changes the ones in the Start menu and in Alt + Tab."), SIDE + 24.0, H - 34.0, 0.0, 11.5, 400, self.dim());
    }

    /// El fondo de escritorio en pequeño.
    pub fn view(&mut self, raw: &Photo, lens: Lens, x: f32, y: f32, w: f32, h: f32) -> Photo {
        let r = self.px(x, y, w, h);
        let photo = raw.fit(r);
        self.c.glass(r, &photo, (0.0, 0.0), &Lens { opacity: 0.0, bend: 0.0, shine: 0.0, line: 0.0, radius: 14.0 * self.s, air: 0.0, ..lens });
        photo
    }

    /// El cristal elegido, sobre el fondo de escritorio y en tamaño real.
    fn sample(&mut self, raw: &Photo, lens: Lens) {
        let (x, y, w, h) = (SIDE + 24.0, self.y, W - SIDE - 48.0, 92.0);
        let s = self.s;
        let soft = self.view(raw, lens, x, y, w, h).blurred(self.cfg.glass[0] * s);
        let (fg, dim) = (self.fg, ink(lens.tint));
        self.fg = dim;
        for (i, (x, w)) in [(x + 60.0, 250.0), (x + 330.0, 122.0)].into_iter().enumerate() {
            let r = self.px(x, y + 8.0, w, 76.0);
            let l = Lens { air: 16.0 * s, radius: self.cfg.glass_radius * s, ..lens };
            self.c.glass(r, &soft, (0.0, 0.0), &Lens { opacity: soft.enough(r, &l), ..l });
            if i == 0 {
                self.text(tr("Así se ven tus paneles", "This is how your panels look"), x + w / 2.0, y + 36.0, 0.5, 14.0, 600, self.fg);
                self.text(tr("Menú Inicio, búsqueda y avisos", "Start menu, search and notifications"), x + w / 2.0, y + 57.0, 0.5, 12.0, 400, self.dim());
            } else {
                self.fill(x + 20.0, y + 28.0, 36.0, 36.0, 18.0, accent(), 1.0);
                self.text("\u{e701}", x + 38.0, y + 46.0, 0.5, 16.0, 400, 0xffffff);
                self.fill(x + 66.0, y + 28.0, 36.0, 36.0, 18.0, self.fg, 0.14);
                self.text("\u{e702}", x + 84.0, y + 46.0, 0.5, 16.0, 400, self.fg);
            }
        }
        self.fg = fg;
        self.y += h + 8.0;
    }

    fn glass(&mut self, raw: &Photo, lens: Lens) {
        self.title("Liquid glass");
        self.sample(raw, lens);
        self.card(9);
        self.segments(tr("Estilo", "Style"), "cristal", &[(tr("Nítido", "Clear"), "nitido"), (tr("Líquido", "Liquid"), "liquido"), (tr("Esmerilado", "Frosted"), "esmerilado"), (tr("Sólido", "Solid"), "solido")]);
        self.slider(tr("Desenfoque", "Blur"), "cristal_desenfoque", (0.0, 60.0, 1.0), |v| format!("{v:.0} px"));
        self.slider(tr("Color del cristal", "Glass color"), "cristal_color", (0.0, 1.0, 0.05), percent);
        self.slider(tr("Refracción del borde", "Edge refraction"), "cristal_refraccion", (0.0, 60.0, 1.0), |v| format!("{v:.0} px"));
        self.slider(tr("Brillo", "Shine"), "cristal_brillo", (0.0, 1.0, 0.05), percent);
        self.slider(tr("Línea del borde", "Edge line"), "cristal_borde", (0.0, 3.0, 0.5), |v| if v == 0.0 { tr("No", "Off").into() } else { format!("{v:.1} px") });
        self.slider(tr("Esquinas redondeadas", "Rounded corners"), "cristal_redondeo", (0.0, 40.0, 1.0), |v| format!("{v:.0} px"));
        self.colors(tr("Color de acento", "Accent color"), "acento", ACCENTS, Some(self.cfg.accent), false);
        self.flag(tr("Cristal en esta ventana", "Glass in this window"), tr("Los ajustes también dejan ver tu fondo de escritorio.", "Settings also let your wallpaper show through."), "cristal_ajustes");
    }

    /// Botón arriba a la derecha para verlo ya mismo.
    fn try_it(&mut self, act: Do) {
        self.button(tr("Probar", "Try It"), W - 24.0 - 90.0, 38.0, 90.0, accent(), act);
    }

    pub fn own_menu(&mut self) {
        self.flag(tr("Menú Inicio de Dockito", "Dockito Start menu"), tr("Apagado, se abre el de Windows.", "When off, the Windows one opens."), "menu");
    }

    fn start(&mut self) {
        self.title(tr("Menú Inicio", "Start Menu"));
        self.halves([tr("Menú", "Menu"), tr("Botón", "Button")], false);
        self.button(tr("Probar", "Try It"), W - 24.0 - 90.0, H - 34.0, 90.0, accent(), Do::Start);
        self.card(10);
        self.own_menu();
        self.flag(tr("Abrir con la tecla Windows", "Open with the Windows key"), tr("Win + otra tecla sigue igual. En los juegos no se usa.", "Win + another key works as always. Not used in games."), "menu_tecla");
        self.segments(tr("Con el dock escondido, saca", "With the dock hidden, show"), "tecla_saca", &[(tr("Menú y dock", "Menu and dock"), "menu"), (tr("Solo el dock", "Dock only"), "dock")]);
        self.segments(tr("Diseño", "Layout"), "menu_diseno", &[(tr("Mosaico", "Mosaic"), "mosaico"), ("Panel", "panel"), (tr("Tarjetas", "Cards"), "tarjetas"), ("Apps", "apps")]);
        self.segments(tr("Lugar", "Place"), "menu_lugar", &[(tr("Junto al dock", "By the dock"), "dock"), (tr("Centro", "Center"), "centro"), (tr("Esquina", "Corner"), "esquina")]);
        let design = self.cfg.menu_design.clone();
        self.slider(tr("Columnas", "Columns"), "menu_columnas", (4.0, 9.0, 1.0), |v| start::size(&design, v as usize, 1).0.to_string());
        self.slider(tr("Filas", "Rows"), "menu_filas", (1.0, 5.0, 1.0), |v| start::size(&design, 6, v as usize).1.to_string());
        self.slider(tr("Tamaño de los iconos", "Icon size"), "menu_iconos", (28.0, 72.0, 2.0), |v| format!("{v:.0} px"));
        self.flag(tr("Iconos sobre fichas", "Icons on tiles"), tr("Un cuadro redondeado detrás de cada icono.", "A rounded square behind every icon."), "menu_fichas");
        self.flag(tr("Archivos recientes", "Recent files"), tr("Lo último que abriste. Solo en Panel y Tarjetas.", "What you opened last. Only in Panel and Cards."), "menu_recientes");
        self.text(tr("Clic derecho en una app del menú para fijarla o quitarla.", "Right-click an app in the menu to pin or unpin it."), SIDE + 24.0, H - 34.0, 0.0, 11.5, 400, self.dim());
    }

    fn start_button(&mut self) {
        self.title(tr("Botón de Inicio", "Start Button"));
        self.halves([tr("Menú", "Menu"), tr("Botón", "Button")], true);
        self.sheet(104.0);
        let look = self.cfg.start_look();
        let r = self.px((SIDE + W) / 2.0 - 40.0, self.y + 12.0, 80.0, 80.0);
        let img = look.icon(r.w as i32);
        self.c.image(&img, r, 1.0);
        self.y += 118.0;
        self.card(8);
        self.segments(tr("Dibujo", "Picture"), "inicio_dibujo", &[(tr("Cuadrícula", "Grid"), "cuadricula"), ("Windows", "windows"), ("Dockito", "dockito")]);
        self.segments("Color", "inicio_color", &[("Original", "normal"), (tr("Acento", "Accent"), "acento")]);
        self.colors(tr("O uno de estos", "Or one of these"), "inicio_color", LOGO, crate::config::color(&self.cfg.start_color), false);
        self.slider(tr("Tono", "Hue"), "inicio_tono", (-180.0, 180.0, 5.0), |v| format!("{v:.0}°"));
        self.slider(tr("Saturación", "Saturation"), "inicio_saturacion", (0.0, 2.0, 0.05), percent);
        self.slider(tr("Brillo", "Brightness"), "inicio_brillo", (0.3, 1.7, 0.05), percent);
        self.slider(tr("Opacidad", "Opacity"), "inicio_opacidad", (0.2, 1.0, 0.05), percent);
        self.slider(tr("Tamaño", "Size"), "inicio_tamano", (0.5, 1.1, 0.05), percent);
    }

    fn notices(&mut self) {
        self.title(tr("Notificaciones", "Notifications"));
        self.try_it(Do::Notices);
        self.card(7);
        self.segments(tr("Avisos que llegan", "Incoming notifications"), "avisos", &[(tr("Arriba", "Top"), "arriba"), (tr("Abajo", "Bottom"), "abajo"), ("Windows", "windows")]);
        self.flag(tr("Panel de Dockito", "Dockito panel"), tr("Se abre con la hora. Apagado, se abre el de Windows.", "Opens from the clock. When off, the Windows one opens."), "panel");
        self.segments(tr("Columnas", "Columns"), "panel_columnas", &[(tr("Una", "One"), "1"), (tr("Dos", "Two"), "2")]);
        self.flag(tr("Música", "Music"), tr("Aparece cuando algo está sonando.", "Shows up when something is playing."), "panel_musica");
        self.flag(tr("Accesos rápidos", "Quick settings"), tr("Botones, volumen y brillo.", "Buttons, volume and brightness."), "panel_accesos");
        self.flag(tr("Notificaciones", "Notifications"), tr("Las de tus apps, si Windows da permiso.", "The ones from your apps, if Windows allows it."), "panel_notificaciones");
        self.flag(tr("Calendario", "Calendar"), "", "panel_calendario");
        self.y += 16.0;
        self.sheet(156.0);
        self.text(tr("Botones del panel", "Panel buttons"), SIDE + 40.0, self.y + 22.0, 0.0, 14.0, 400, self.fg);
        let w = (W - SIDE - 48.0 - 24.0) / 5.0;
        for (i, (name, glyph)) in panel::INFO.iter().enumerate() {
            let (x, y) = (SIDE + 36.0 + (i % 5) as f32 * w, self.y + 42.0 + (i / 5) as f32 * 36.0);
            let on = self.cfg.tiles.iter().any(|t| t == TILES[i]);
            let hot = self.zone(x + 2.0, y, w - 4.0, 30.0, Do::Shortcut(i));
            self.fill(x + 2.0, y, w - 4.0, 30.0, 15.0, if on { accent() } else { self.fg }, if on { 1.0 } else if hot { 0.18 } else { 0.1 });
            let rgb = if on { 0xffffff } else { self.fg };
            self.text(glyph, x + 16.0, y + 15.0, 0.5, 11.5, 400, rgb);
            self.fit(name[lang::en() as usize], x + 27.0, y + 15.0, 0.0, 11.0, 400, rgb, w - 33.0);
        }
        let last = toast::last();
        self.text(if last.is_empty() { tr("Si en una columna no cabe todo en tu pantalla, se reparte en dos.", "If one column does not fit your screen, it is split in two.") } else { last }, SIDE + 24.0, H - 34.0, 0.0, 11.5, 400, self.dim());
    }

    fn behavior(&mut self) {
        self.title(tr("Comportamiento", "Behavior"));
        self.halves([tr("General", "General"), tr("Esquinas", "Corners")], false);
        self.sheet(134.0);
        self.text(tr("Posición en la pantalla", "Position on screen"), SIDE + 40.0, self.y + 20.0, 0.0, 14.0, 400, self.fg);
        for (i, (t, v, e)) in [(tr("Izquierda", "Left"), "izquierda", Edge::Left), (tr("Abajo", "Bottom"), "abajo", Edge::Bottom), (tr("Derecha", "Right"), "derecha", Edge::Right)].into_iter().enumerate() {
            let (x, y) = (SIDE + 24.0 + 26.0 + i as f32 * 162.0, self.y + 38.0);
            let on = self.cfg.edge == e;
            let hot = self.zone(x, y, 136.0, 88.0, Do::Pick("posicion", v.into()));
            let (x, w, h) = (x + 18.0, 100.0, 60.0);
            self.fill(x, y, w, h, 7.0, if on { accent() } else { self.fg }, if on { 0.25 } else if hot { 0.16 } else { 0.1 });
            if on {
                self.ring(x, y, w, h, 7.0, accent(), 1.0, 2.0);
            }
            let (dx, dy, dw, dh) = match e {
                Edge::Left => (5.0, 12.0, 7.0, 36.0),
                Edge::Bottom => (25.0, h - 12.0, 50.0, 7.0),
                Edge::Right => (w - 12.0, 12.0, 7.0, 36.0),
            };
            self.fill(x + dx, y + dy, dw, dh, 3.0, if on { accent() } else { self.fg }, if on { 1.0 } else { 0.6 });
            self.text(t, x + w / 2.0, y + h + 14.0, 0.5, 12.5, 400, self.fg);
        }
        self.y += 146.0;
        self.card(8);
        self.segments(tr("Animación al minimizar", "Minimize animation"), "animacion", &[("Genie", "genie"), (tr("Escala", "Scale"), "escala"), (tr("Ninguna", "None"), "no")]);
        self.flag(tr("Deslizar al cambiar de app", "Slide when switching apps"), tr("Con Alt + Tab, la pantalla se corre como en el Mac.", "With Alt + Tab, the screen slides like on a Mac."), "deslizar_apps");
        self.flag(tr("Organizador de apps", "Stage Manager"), tr("La que usas, sola; las demás esperan en pequeño a un lado.", "The one you use, alone; the rest wait small at the side."), "organizador");
        self.flag(tr("Ocultar automáticamente", "Hide automatically"), tr("Aparece al llevar el mouse al borde de la pantalla.", "It shows up when the mouse reaches the edge of the screen."), "auto_ocultar");
        self.flag(tr("Reservar espacio", "Reserve space"), tr("Las ventanas maximizadas no quedan debajo del dock.", "Maximized windows do not go under the dock."), "reservar_espacio");
        self.flag(tr("Ocultar la barra de Windows", "Hide the Windows taskbar"), tr("Vuelve sola al salir de Dockito.", "It comes back when you quit Dockito."), "ocultar_barra_windows");
        self.switch(tr("Abrir al iniciar Windows", "Open when Windows starts"), "", shell::autostart(), Do::Autostart);
        let cy = self.y + ROW / 2.0;
        self.text(tr("Orden del escritorio", "Desktop layout"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(tr("Dockito lo cuida solo. Esto es por si acaso.", "Dockito looks after it. This is just in case."), SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
        let mut x = W - 40.0 - 92.0;
        if crate::desk::saved() {
            self.button(tr("Restaurar", "Restore"), x, cy, 92.0, self.fg, Do::PutBack);
            x -= 100.0;
        }
        self.button(tr("Guardar", "Save"), x, cy, 92.0, self.fg, Do::Keep);
        self.y += ROW;
    }

    pub fn top_bar(&mut self) {
        self.segments(tr("Barra superior", "Top bar"), "barra_superior", &[(tr("Completa", "Full"), "completa"), (tr("Solo notch", "Notch only"), "notch"), (tr("No", "Off"), "no")]);
    }

    fn elements(&mut self, part: usize) {
        self.title(tr("Elementos", "Items"));
        self.pills(&[(tr("Dock y notch", "Dock & Notch"), 88.0), (tr("Notch e isla", "Notch & Island"), 94.0), ("Windows", 66.0), ("Finder", 54.0), (tr("Atajos", "Shortcuts"), 66.0)], if part == 5 { 3 } else { part });
        if part == 1 {
            self.card(6);
            let beat = match beat::why() {
                1 => tr("Encendido. Ninguna app dice que esté sonando música.", "On. No app says it is playing music."),
                2 => tr("Hay música, pero Windows no marca sonido en ninguna salida.", "There is music, but Windows shows no sound on any output."),
                _ => tr("El borde del dock y del notch brilla con cada golpe. En los juegos, no.", "The dock and notch edges glow with every beat, in the cover's color. Off in games."),
            };
            self.flag(tr("Late con la música", "Pulse with the music"), beat, "latido");
            self.flag(tr("Letras de la canción", "Song lyrics"), tr("El verso del momento. Las da LRCLIB, que solo recibe título y artista.", "The current line. From LRCLIB, which only gets the title and artist."), "isla_letras");
            self.flag(tr("Cámara y micrófono", "Camera and microphone"), tr("Un punto verde o naranja mientras una app los usa. Con el mouse encima, dice cuál.", "A green or orange dot while an app uses them. Hover it to see which one."), "isla_camara");
            self.flag(tr("Llamadas", "Calls"), tr("Discord, Teams o WhatsApp: el tiempo, y un botón para silenciarte.", "Discord, Teams or WhatsApp: the time, and a button to mute yourself."), "isla_llamadas");
            self.flag(tr("Carga", "Charging"), tr("Al conectar el cargador se estira un momento con el rayo y el porcentaje.", "When the charger connects, it stretches to show the percentage."), "isla_carga");
            self.flag(tr("Avisos en la isla", "Notifications on the island"), tr("Los avisos, las descargas listas y el temporizador saltan en ella.", "Notifications, finished downloads and the timer pop out of it."), "isla_avisos");
        } else if part == 3 {
            self.card(10);
            self.flag("Finder", tr("Las carpetas se abren en una ventana estilo macOS.", "Folders open in a macOS-style window."), "finder");
            self.flag(tr("Siempre listo", "Always ready"), tr("Una ventana espera de fondo. Usa unos 17 MB de RAM.", "A window waits in the background. It uses about 17 MB of RAM."), "finder_listo");
            self.flag(tr("Sin pasar por el Explorador", "Skip File Explorer"), tr("Las carpetas del escritorio abren directo. Al apagarlo, todo como estaba.", "Desktop folders open straight away. Turn it off and it all goes back."), "finder_directo");
            self.flag(tr("Barra de ruta", "Path bar"), tr("La ruta completa, arriba. Clic en una carpeta para ir a ella.", "The full path, at the top. Click a folder to go to it."), "finder_ruta");
            self.flag(tr("Copia rápida", "Fast copy"), tr("Al pegar 100 archivos o más, copia varios a la vez.", "When pasting 100 files or more, copies several at once."), "finder_copia");
            self.flag(tr("Búsqueda rápida", "Fast search"), tr("Recorre las carpetas al momento, sin el índice de Windows.", "Goes through the folders right away, without the Windows index."), "finder_busca");
            self.segments(tr("Fondo", "Background"), "finder_fondo", &[(tr("Ninguno", "None"), ""), (tr("Escritorio", "Desktop"), "escritorio")]);
            let own = !["", "escritorio"].contains(&&*self.cfg.finder_wall);
            self.button(tr("Elegir foto…", "Choose Photo…"), W - 40.0 - 176.0 - 122.0, self.y - ROW / 2.0, 112.0, if own { accent() } else { self.fg }, Do::FinderWall);
            self.slider(tr("Cuánto se ve", "Visibility"), "finder_fondo_fuerza", (0.1, 0.8, 0.05), percent);
            self.slider(tr("Desenfoque del fondo", "Background blur"), "finder_fondo_desenfoque", (0.0, 60.0, 1.0), |v| if v < 1.0 { tr("No", "Off").into() } else { format!("{v:.0} px") });
            let cy = self.row(tr("Más de Finder", "More about Finder"));
            self.button(tr("Ver…", "See…"), W - 40.0 - 80.0, cy, 80.0, self.fg, Do::Guide(Some(5)));
        } else if part == 5 {
            self.card(6);
            self.flag(tr("Dos carpetas a la vez", "Two folders at once"), tr("Un botón arriba, o Ctrl + Mayús + D, parte la ventana. F6 cambia de lado.", "A button at the top, or Ctrl + Shift + D, splits the window. F6 switches sides."), "finder_doble");
            self.flag(tr("RAR y 7z como carpetas", "RAR and 7z as folders"), tr("Se abren con doble clic, sin otro programa. Con lo que trae Windows.", "They open with a double click, no other program. With what Windows has."), "finder_comprimidos");
            self.flag(tr("Copias pequeñas aquí", "Small copies here"), tr("Con su avance en la ventana y un botón para deshacer, en vez de Ctrl + Z.", "With their progress in the window and an undo button, instead of Ctrl + Z."), "finder_copia_chica");
            self.flag(tr("Propiedades propias", "Own Properties window"), tr("Clic derecho o Alt + Enter. Las de Windows quedan a un botón.", "Right-click or Alt + Enter. The Windows ones are one button away."), "finder_propiedades");
            self.flag(tr("Quién usa un archivo", "What is using a file"), tr("En el clic derecho. Cuando no te deja borrarlo ni moverlo.", "On right-click. For when it cannot be deleted or moved."), "finder_quien");
            let cy = self.row(tr("Lo demás de Finder", "The rest of Finder"));
            self.button(tr("Volver", "Back"), W - 40.0 - 80.0, cy, 80.0, self.fg, Do::Guide(Some(3)));
        } else if part == 2 {
            self.card(9);
            self.flag(tr("Configuración propia", "Own Settings"), tr("Mi PC, en esta ventana, se abre en vez de la de Windows.", "My PC, in this window, opens instead of the Windows one."), "configuracion");
            self.flag(tr("Ventana flotante", "Floating window"), tr("Clic derecho en una app del dock: su ventana en pequeño, viva y siempre encima.", "Right-click an app in the dock: its window, small, live and always on top."), "ventana_flotante");
            self.flag(tr("Tu semana en Dockito", "Your week in Dockito"), tr("Los domingos, una tarjeta con tu tiempo en pantalla y tus apps. No sale del PC.", "On Sundays, a card to share with your screen time and apps. It stays on this PC."), "resumen_semanal");
            self.flag(tr("Historial del PC", "PC history"), tr("30 días de lo que gastó el PC y qué app fue. Se ve en el Administrador de tareas.", "30 days of what the PC used and which app it was. See it in the Task Manager."), "historial");
            self.flag(tr("Descargas", "Downloads"), tr("Pega un enlace en la búsqueda: se baja en varias partes, con pausa.", "Paste a link in the search: it downloads in several parts, with pause."), "descargas");
            self.flag(tr("Apps que te llaman", "Apps that need you"), tr("Su icono salta en el dock, y el punto queda rojo hasta que vayas.", "Their icon jumps in the dock, and the dot stays red until you go."), "atencion");
            self.segments(tr("En los demás monitores", "On the other monitors"), "monitores", &[("Dock", "seguir"), ("Windows", "windows"), (tr("Nada", "Nothing"), "no")]);
            self.flag(tr("Memorias USB", "USB drives"), tr("Al conectar una, lo que le queda y el botón para expulsarla.", "When you plug one in, its free space and a button to eject it."), "memorias");
            self.flag(tr("Iconos junto al reloj", "Icons next to the clock"), tr("Los de Steam, OneDrive y demás, con sus menús, en la barra superior.", "Steam, OneDrive and the rest, with their menus, on the top bar."), "iconos_reloj");
        } else if part == 4 {
            self.card(9);
            self.flag(tr("Tareas con Ctrl + Mayús + Esc", "Tasks with Ctrl + Shift + Esc"), tr("El Administrador de tareas de Dockito, con la salud del PC. Apagado, el de Windows.", "The Dockito Task Manager, with PC health. When off, the Windows one."), "tareas");
            self.flag(tr("Capturar con Windows + Mayús + S", "Capture with Windows + Shift + S"), tr("Abre la captura de Dockito. Apagado, la de Windows.", "Opens the Dockito capture. When off, the Windows one."), "captura");
            self.flag(tr("Buscar con Alt + Espacio", "Search with Alt + Space"), tr("Abre la búsqueda desde cualquier app, sin usar la lupa.", "Opens the search from any app, without the magnifying glass."), "atajo_buscar");
            self.flag(tr("Cambiar de app como en Mac", "Switch apps like on a Mac"), tr("Alt + Tab muestra una fila con el icono de cada app.", "Alt + Tab shows a row with the icon of each app."), "cambiar_apps");
            self.flag(tr("Pantallas con Windows + P", "Displays with Windows + P"), tr("Duplicar, extender o usar solo una, en un panel de cristal.", "Duplicate, extend or use only one, on a glass panel."), "proyectar");
            self.flag(tr("Acomodar con Windows + Z", "Arrange with Windows + Z"), tr("La ventana de delante en mitades o cuartos, o dos y cuatro a la vez.", "The front window in halves or quarters, or two and four at once."), "acomodar");
            self.flag(tr("Lo copiado con Windows + V", "Clipboard with Windows + V"), tr("Abre el notch en lo que has copiado, también imágenes. Elige y se pega.", "Opens the notch on what you have copied, images too. Pick one to paste it."), "portapapeles_tecla");
            self.flag(tr("Emojis con Windows + punto", "Emoji with Windows + period"), tr("Búscalos por su nombre, en español o en inglés. Apagado, los de Windows.", "Search them by name, in Spanish or English. Off, the Windows ones."), "emojis");
            self.flag(tr("Vista previa con Espacio", "Preview with Space"), tr("Muestra el archivo elegido sin abrirlo, también en el escritorio.", "Shows the selected file without opening it, on the desktop too."), "vista_previa");
        } else {
            self.card(11);
            self.top_bar();
            self.segments(tr("Forma del notch", "Notch shape"), "isla", &[("Notch", "no"), (tr("Isla", "Island"), "si")]);
            self.flag(tr("Esconder la barra superior", "Hide the top bar"), tr("Sale al llevar el mouse arriba. El notch flota sobre tus ventanas.", "It shows when the mouse goes to the top. The notch floats over windows."), "barra_oculta");
            self.flag(tr("Botón de inicio", "Start button"), tr("Abre el menú Inicio.", "Opens the Start menu."), "inicio");
            self.flag(tr("Papelera", "Recycle Bin"), tr("Clic derecho para vaciarla.", "Right-click to empty it."), "papelera");
            self.flag(tr("Reloj", "Clock"), tr("Hora y fecha. Al hacer clic abre las notificaciones.", "Time and date. Click it to open your notifications."), "reloj");
            self.flag(tr("Nombres", "Names"), tr("Muestra el nombre de la app al pasar el mouse.", "Shows the name of the app on hover."), "etiquetas");
            self.flag(tr("Botón de escritorio", "Desktop button"), tr("En la esquina inferior derecha. Muestra el escritorio y vuelve.", "In the bottom right corner. Shows the desktop and comes back."), "escritorio");
            self.flag(tr("Ventanas al pasar el mouse", "Windows on hover"), tr("Si una app tiene varias, se ven sobre su icono.", "When an app has several, they show above its icon."), "vistas");
            self.flag(tr("Actividades en vivo", "Live activities"), tr("Copias, descargas e instalaciones, en el notch.", "Copies, downloads and installs, on the notch."), "actividades");
            self.flag(tr("Tarjeta de audífonos", "Headphones card"), tr("Al conectar unos Bluetooth, su nombre y su batería.", "When Bluetooth ones connect, their name and battery."), "audifonos");
        }
    }

    fn updates(&mut self) {
        use update::State::*;
        self.title(tr("Actualizaciones", "Updates"));
        self.card(3);
        let cy = self.y + ROW / 2.0;
        let state = match update::state() {
            _ if install::packaged() => tr("La Microsoft Store la actualiza sola.", "The Microsoft Store updates it automatically.").into(),
            _ if update::REPO.is_none() => tr("Esta copia no está conectada a las actualizaciones.", "This copy is not connected to updates.").into(),
            _ if !install::is_installed() => tr("Instala Dockito para recibir actualizaciones.", "Install Dockito to get updates.").into(),
            Idle => tr("Se buscan solas cada 6 horas.", "Checked automatically every 6 hours.").into(),
            Busy => tr("Buscando…", "Checking…").into(),
            Latest => tr("Tienes la última versión.", "You have the latest version.").into(),
            Ready(v) => say!("Versión {v} lista. Se aplicará al cerrar esta ventana.", "Version {v} is ready. It will be applied when you close this window."),
            Failed(e) => say!("No se pudo actualizar: {e}.", "Could not update: {e}."),
        };
        self.text(&format!("Dockito {}", update::VERSION), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 600, self.fg);
        self.text(&state, SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
        if update::available() {
            self.button(tr("Buscar ahora", "Check Now"), W - 40.0 - 110.0, cy, 110.0, self.fg, Do::Update);
        }
        self.y += ROW;
        if install::packaged() {
            // La Store la quita sin avisarle: esto deja Windows limpio antes.
            let cy = self.row(tr("Antes de desinstalar: deja Windows como estaba y cierra", "Before uninstalling: puts Windows back as it was and closes"));
            self.button(tr("Restaurar", "Restore"), W - 40.0 - 110.0, cy, 110.0, self.fg, Do::Undress);
        } else {
            self.flag(tr("Actualizar automáticamente", "Update automatically"), tr("Descarga e instala las versiones nuevas sin preguntar.", "Downloads and installs new versions without asking."), "actualizar");
        }
        let cy = self.row(tr("Novedades de esta versión", "What's new in this version"));
        self.button(tr("Ver", "Show"), W - 40.0 - 110.0, cy, 110.0, self.fg, Do::Bulletin);
    }

    pub fn icon(&mut self, icon: Option<&Img>, cy: f32) {
        match icon {
            Some(img) => self.c.image(img, self.px(SIDE + 38.0, cy - 15.0, 30.0, 30.0), 1.0),
            None => self.fill(SIDE + 38.0, cy - 15.0, 30.0, 30.0, 7.0, self.fg, 0.2),
        }
    }

    pub fn scrollbar(&mut self, top: f32, h: f32, first: usize, total: usize, seen: usize) {
        if total > seen {
            self.fill(W - 18.0, top + h * first as f32 / total as f32, 4.0, h * seen as f32 / total as f32, 2.0, self.fg, 0.35);
        }
    }

    fn background(&mut self, first: usize, all: &[Back], closing: &[(String, Instant)]) {
        self.title(tr("En segundo plano", "Running in the Background"));
        if all.is_empty() {
            self.card(1);
            self.row(tr("No hay apps en segundo plano.", "There are no apps in the background."));
        } else {
            self.card(all.len().min(VISIBLE));
        }
        let top = self.y;
        for b in all.iter().skip(first).take(VISIBLE) {
            let cy = self.y + ROW / 2.0;
            self.icon(b.icon.as_deref(), cy);
            self.fit(&b.name, SIDE + 80.0, cy - 8.0, 0.0, 14.0, 400, self.fg, 300.0);
            self.text(&megas(b.mem), SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            if closing.iter().any(|c| c.0 == b.path) {
                self.text(tr("Cerrando…", "Closing…"), W - 80.0, cy, 0.5, 12.5, 400, self.dim());
            } else {
                self.button(tr("Cerrar", "Close"), W - 40.0 - 80.0, cy, 80.0, 0xff453a, Do::Quit(b.path.clone(), b.name.clone()));
            }
            self.y += ROW;
        }
        self.scrollbar(top, VISIBLE as f32 * ROW, first, all.len(), VISIBLE);
        let sum = match all.len() {
            0 => String::new(),
            1 => format!("1 app, {}.", megas(all[0].mem)),
            n => say!("{n} apps, {} en total.", "{n} apps, {} in total.", megas(all.iter().map(|b| b.mem).sum())),
        };
        self.text(&sum, SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
        self.text(tr("Siguen abiertas aunque no veas su ventana. Las que sí tienen ventana están en el dock.", "Still open even though you see no window. Apps with a window are in the dock."), SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim());
    }

    fn apps(&mut self, first: usize, rows: &[(String, Option<Rc<Img>>)]) {
        self.title(tr("Apps fijadas", "Pinned Apps"));
        self.button(tr("Agregar app…", "Add App…"), W - 24.0 - 120.0, 38.0, 120.0, self.fg, Do::Add);
        let total = self.cfg.pins.len();
        if total == 0 {
            self.card(1);
            self.row(tr("No hay apps fijadas.", "There are no pinned apps."));
        } else {
            self.card(rows.len());
        }
        let top = self.y;
        for (n, (name, icon)) in rows.iter().enumerate() {
            let i = first + n;
            let cy = self.y + ROW / 2.0;
            self.icon(icon.as_deref(), cy);
            let mut name: String = name.chars().take(27).collect();
            if name.chars().count() == 27 {
                name.push('…');
            }
            self.text(&name, SIDE + 80.0, cy, 0.0, 14.0, 400, self.fg);
            let own = self.cfg.pins[i].icon.is_some();
            self.button(if own { tr("Icono original", "Original Icon") } else { tr("Cambiar icono", "Change Icon") }, W - 262.0, cy, 104.0, self.fg, Do::Icon(i));
            for (k, act) in [(0.0, Do::Move(i, i.saturating_sub(1))), (1.0, Do::Move(i, (i + 1).min(total - 1))), (2.0, Do::Remove(i))] {
                let x = W - 150.0 + k * 34.0;
                self.button(["↑", "↓", "×"][k as usize], x, cy, 30.0, if k == 2.0 { 0xff453a } else { self.fg }, act);
            }
            self.y += ROW;
        }
        self.scrollbar(top, VISIBLE as f32 * ROW, first, total, VISIBLE);
        self.text(tr("También puedes soltar apps o archivos en el dock, y arrastrar sus iconos para ordenarlos.", "You can also drop apps or files on the dock, and drag their icons to rearrange them."), SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
        self.text(tr("Para una app de la Store: ábrela, clic derecho en su icono y “Fijar al dock”.", "For a Store app: open it, right-click its icon and choose “Pin to Dock”."), SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim());
    }
}

impl App {
    /// Sin `tab`, la pestaña de Dockito en la que se quedó.
    pub fn open_settings(&mut self, tab: Option<usize>) {
        if self.settings.is_none() {
            self.settings = self.create_settings(if tab == Some(PHONES) { DEVICES } else { tab.unwrap_or(0) }).ok();
            self.refresh();
        }
        if let Some(s) = &mut self.settings {
            s.show(tab.unwrap_or(if s.tab < PC { s.tab } else { 0 }));
        }
        if let Some(s) = &self.settings {
            shell::focus(s.hwnd);
        }
    }

    fn create_settings(&self, tab: usize) -> Result<Settings> {
        unsafe {
            let inst = GetModuleHandleW(None)?;
            // El icono 1 lo incrusta build.rs.
            let icon = LoadIconW(Some(inst.into()), PCWSTR(std::ptr::without_provenance(1)))?;
            let class = w!("DockitoAjustes");
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() };
            RegisterClassW(&wc); // Falla sin consecuencias si ya estaba registrada.
            // ponytail: usa la escala del monitor principal; en otro monitor Windows no la reajusta.
            // Se encoge si no cabe junto al dock (portátiles con pantalla baja).
            let scr = App::screen();
            let s = self.dpi.min((scr.bottom - scr.top) as f32 * 0.8 / H).min((scr.right - scr.left) as f32 * 0.85 / W);
            let (w, h) = ((W * s) as i32, (H * s) as i32);
            let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let (dc, bmp, px) = shell::dib(w, h).ok_or_else(Error::from_thread)?;
            let (x, y) = ((scr.left + scr.right - w) / 2, ((scr.top + scr.bottom - h) / 2 - (30.0 * s) as i32).max(scr.top));
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(tr("Ajustes de Dockito", "Dockito Settings")), style, x, y, w, h, None, None, Some(inst.into()), None)?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dc.0 as isize);
            DragAcceptFiles(hwnd, true);
            // Sin esto, al quitar el título se pierde la sombra.
            let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
            // Que Windows vuelva a medir el marco, ahora sin título.
            SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
            let mut s = Settings {
                hwnd, dirty: true, s, dc, bmp, px, size: (w, h), tab, scroll: 0, text: String::new(), caret: false, closing: vec![], pc: None, page: None, back: vec![], samples: vec![], wall: None, shelf: None, looked: None, zones: vec![], mouse: (-1.0, -1.0),
                press: None, focus: None, texts: HashMap::new(), liquid: self.wallpaper(), grab: None, fade: Default::default(),
            };
            // Pintada antes de mostrarse: nunca aparece vacía.
            self.stock(&mut s);
            self.paint(&mut s, vec![]);
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            Ok(s)
        }
    }

    fn wallpaper(&self) -> Liquid {
        Liquid::new(shell::wallpaper(Self::screen(), 4).unwrap_or_else(|| Photo::plain(self.background())))
    }

    /// Cambió el fondo de escritorio o la pantalla.
    pub fn settings_photo(&mut self) {
        if self.settings.is_some() {
            let new = self.wallpaper();
            self.settings.iter_mut().for_each(|s| s.liquid = Liquid::new(new.raw.blurred(0.0)));
        }
    }

    pub fn draw_settings(&mut self) {
        let Some(mut s) = self.settings.take() else { return };
        if s.watching() && s.looked.is_none_or(|t| t.elapsed() > Duration::from_millis(900)) {
            self.look_back(&mut s);
        }
        self.stock(&mut s);
        if s.tab == ICONS && s.samples.is_empty() {
            let n = (44.0 * s.s) as i32;
            s.samples = std::iter::once(self.cfg.start_look().icon(n)).chain(self.cfg.pins.iter().rev().find_map(|p| shell::icon(&p.path, n, false))).collect();
        }
        if s.tab == WALL {
            self.stock_wall(&mut s);
        } else {
            s.wall = None;
        }
        if !s.styling() {
            s.shelf = None;
        } else if s.shelf.is_none() {
            s.shelf = Some(styles::Shelf::new(&self.cfg, s.s));
        }
        let total = match (&s.pc, s.tab) {
            (_, 0) => s.shelf.as_ref().map_or(0, |f| f.rows() + VISIBLE - styles::SEEN),
            (_, WALL) => wall::rows(&s, &self.cfg) + 4,
            (Some(p), _) => p.list(s.tab, s.page.unwrap_or(0)).0,
            (_, BACK) => s.back.len(),
            (_, MODE) => (s.back.len() + VISIBLE).saturating_sub(modes::SEEN),
            _ => self.cfg.pins.len(),
        };
        let total = if s.users() { s.back.len().saturating_sub(control::USERS) + s.pc.as_ref().map_or(VISIBLE, |p| p.list(s.tab, s.page.unwrap_or(0)).1) } else { total };
        s.scroll = s.scroll.min(total.saturating_sub(s.pc.as_ref().map_or(VISIBLE, |p| p.list(s.tab, s.page.unwrap_or(0)).1)));
        let mut rows = vec![];
        if s.tab == APPS {
            // Los fijados están en `items` en el mismo orden que en la configuración.
            let first = self.items.iter().position(|i| i.pinned).unwrap_or(0);
            for i in s.scroll..self.cfg.pins.len().min(s.scroll + VISIBLE) {
                if self.items.get(first + i).is_some_and(|it| it.pinned) {
                    rows.push((self.name_of(first + i), self.icon_of(first + i)));
                }
            }
        }
        self.paint(&mut s, rows);
        self.settings = Some(s);
    }

    fn look_back(&mut self, s: &mut Settings) {
        let n = (30.0 * s.s) as i32;
        let mut old = std::mem::take(&mut s.back);
        let users = s.users();
        let order: Vec<String> = old.iter().map(|b| b.path.clone()).collect();
        let mut all = if users { crate::ram::apps() } else { shell::background() };
        if users || s.tab == MODE {
            let mode = if users { "juego" } else { &self.cfg.mode };
            // Las elegidas para este modo salen aunque ahora no estén abiertas: si no, no se podrían quitar.
            let more: Vec<_> = self.cfg.shut.iter().filter(|c| c.0 == mode && !all.iter().any(|g| g.path == c.1)).map(|c| c.1.clone()).collect();
            all.extend(more.into_iter().map(|path| crate::back::Group { path, pids: vec![], mem: 0, shown: false, system: false }));
        }
        s.back = all.into_iter().map(|g| {
            // El nombre y el icono se leen del disco una sola vez.
            let (name, icon) = match old.iter().position(|b| b.path == g.path) {
                Some(i) => { let b = old.swap_remove(i); (b.name, b.icon) }
                None => (shell::name(&g.path), shell::icon(&g.path, n, false).map(Rc::new)),
            };
            Back { path: g.path, name, icon, mem: g.mem, open: !g.pids.is_empty(), shown: g.shown }
        }).collect();
        // Por nombre y no por memoria: así la fila no se mueve al ir a hacer clic.
        if users {
            // Aquí las que más usan van primero, pero solo al entrar: después cada una guarda su lugar.
            s.back.sort_by_key(|b| (order.iter().position(|p| *p == b.path).unwrap_or(usize::MAX), std::cmp::Reverse(b.mem)));
        } else {
            s.back.sort_by_cached_key(|b| (b.name.to_lowercase(), b.path.clone()));
        }
        // Si a los seis segundos sigue ahí, se puede volver a intentar.
        s.closing.retain(|c| c.1.elapsed().as_secs() < 6 && s.back.iter().any(|b| b.path == c.0));
        s.looked = Some(Instant::now());
    }

    fn paint(&self, s: &mut Settings, rows: Vec<(String, Option<Rc<Img>>)>) {
        s.dirty = false;
        let (w, h) = s.size;
        let px = unsafe { std::slice::from_raw_parts_mut(s.px, (w * h) as usize) };
        let glass = self.cfg.glass_settings;
        let tint = self.background();
        let (bg, card, fg, veil) = match (glass, self.light) {
            (true, _) => (tint, 0xffffff, ink(tint), if ink(tint) > 0x808080 { 0.07 } else { 0.42 }),
            (_, true) => (0xf2f2f7, 0xffffff, 0x1c1c1e, 1.0),
            _ => (0x1e1e20, 0x2c2c2f, 0xf5f5f7, 1.0),
        };
        let hot = s.zones.iter().rfind(|(r, _)| inside(r, s.mouse)).filter(|(_, d)| !matches!(d, Do::Nothing | Do::Slide(..))).map(|z| z.0);
        let down = s.fade.before(px, hot);
        px.fill(0xff000000 | bg);
        let lens = Lens { bend: self.cfg.glass[2] * s.s, ..self.crystal() };
        let mut ui = Ui { c: Canvas { w, h, px }, s: s.s, texts: &mut s.texts, zones: vec![], mouse: s.mouse, cfg: &self.cfg, fg, card, veil, y: 0.0, a: 1.0, press: hot.filter(|_| down), deep: None };
        if glass {
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(s.hwnd, &mut r) };
            // El mismo redondeo que Windows 11 le da a la ventana.
            let edge = Lens { radius: 0.0, air: 0.0, line: 0.0, ..lens };
            s.liquid.draw(&mut ui.c, POINT { x: r.left, y: r.top }, vec![Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 }], self.cfg.glass[0].max(12.0) * s.s, edge);
        }
        ui.sidebar(s.tab, &s.text);
        match s.tab {
            control::TUNE if s.page == Some(control::RAM) && s.text.trim().is_empty() => ui.ram(s.scroll, &s.back),
            PC.. => s.pc.iter().for_each(|p| ui.control(s.tab, s.page.unwrap_or(0), s.scroll, p, &s.text, &s.liquid.raw, lens)),
            0 => match &s.shelf {
                Some(f) => ui.styles(s.scroll, f, &s.text, &s.liquid.raw, lens, self.light),
                None => ui.appearance(),
            },
            ICONS => ui.icons(&s.samples, ["normal", "oscuro", "transparente", "tenido"].map(|k| self.skin_like(k))),
            WALL => s.wall.iter().for_each(|w| ui.wallpapers(s.page.unwrap_or(0), s.scroll, w, { let r = Self::screen(); (r.right - r.left, r.bottom - r.top) }, !self.live.bad.is_empty())),
            GADGETS if s.page == Some(1) => ui.boards(),
            GADGETS if s.page == Some(2) => ui.depth(&s.liquid.raw, self.desktop.cut.as_ref(), self.desktop.behind),
            GADGETS => ui.gadgets(&s.text, s.caret, self.gadgets.city, self.gadgets.offline),
            GLASS => ui.glass(&s.liquid.raw, lens),
            START if s.page == Some(1) => ui.start_button(),
            START => ui.start(),
            PANEL => ui.notices(),
            BEHAVIOR if s.page.is_some() => ui.corners(),
            BEHAVIOR => ui.behavior(),
            MODE => ui.modes(s.scroll, &s.back),
            PETS => ui.pets(),
            ITEMS => ui.elements(s.page.unwrap_or(0)),
            APPS => ui.apps(s.scroll, &rows),
            BACK => ui.background(s.scroll, &s.back, &s.closing),
            DEVICES if s.page.is_some() => ui.phones(&self.phones.seen()),
            DEVICES => ui.other_pc(&self.hands.view(), &s.text),
            UPDATES => ui.updates(),
            COMMUNITY => ui.community(),
            _ => ui.guide(s.page),
        }
        if let Some((r, _)) = s.focus.and_then(|f| ui.zones.get(f)).cloned() {
            let o = 2.0 * s.s;
            ui.c.rrect(Rect { x: r.x - o, y: r.y - o, w: r.w + 2.0 * o, h: r.h + 2.0 * o }, 8.0 * s.s, accent(), 1.0, o);
        }
        s.zones = ui.zones;
        s.fade.after(px);
        unsafe {
            let _ = InvalidateRect(Some(s.hwnd), None, false);
        }
    }

    pub fn settings_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(s) = &mut self.settings else { return };
        if msg == WM_QUICK && unsafe { IsIconic(s.hwnd) }.as_bool() {
            return;
        }
        s.dirty = true;
        let at = |s: &Settings| s.zones.iter().rposition(|(r, _)| inside(r, s.mouse));
        match msg {
            WM_CLOSE => {
                self.end_slide();
                self.settings = None;
                self.refresh();
            }
            WM_MOUSEMOVE => {
                if let Some(from) = s.grab {
                    let mut p = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut p);
                        let _ = SetWindowPos(s.hwnd, None, p.x - from.x, p.y - from.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                    return;
                }
                s.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                if self.sliding.is_some() {
                    self.slide_to_mouse();
                }
            }
            WM_MOUSELEAVE => s.mouse = (-1.0, -1.0),
            WM_LBUTTONDOWN => {
                // Tras un aviso encima, el primer clic puede llegar sin que el mouse se mueva.
                s.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                (s.focus, s.caret) = (None, false);
                s.press = at(s);
                // Donde no hay nada que pulsar, se agarra la ventana.
                s.grab = s.press.is_none().then(|| POINT { x: (lp.0 as i16) as i32, y: ((lp.0 >> 16) as i16) as i32 });
                unsafe { SetCapture(s.hwnd) };
                if let Some(Do::Slide(key, ..)) = s.press.map(|i| &s.zones[i].1) {
                    self.sliding = Some(key);
                    self.slide_to_mouse();
                }
            }
            WM_LBUTTONUP => {
                s.grab = None;
                let hit = s.press.take().filter(|&p| at(s) == Some(p)).map(|p| s.zones[p].1.clone());
                let _ = unsafe { ReleaseCapture() };
                if self.sliding.is_some() {
                    self.end_slide();
                } else if let Some(act) = hit {
                    self.run(act);
                }
            }
            // Otra ventana se quedó con el mouse a mitad de un arrastre.
            WM_CAPTURECHANGED => {
                s.grab = None;
                self.end_slide();
            }
            WM_MOUSEWHEEL => {
                // Allí los renglones son más bajos.
                let n = if s.tab == control::ZED { 3 } else { 1 };
                s.scroll = if (wp.0 >> 16) as i16 > 0 { s.scroll.saturating_sub(n) } else { s.scroll + n };
            }
            WM_CHAR if s.tab == COMMUNITY => {
                s.focus = None;
                community::typed(&if wp.0 == 0x16 { shell::pasted(s.hwnd) } else { char::from_u32(wp.0 as u32).map_or(String::new(), String::from) });
            }
            // Pegar con Ctrl+V.
            WM_CHAR if wp.0 == 0x16 && (s.tab >= PC || s.tab == GADGETS || s.linking()) => {
                let new: String = shell::pasted(s.hwnd).chars().filter(|c| !c.is_control()).take(60).collect();
                if s.tab == GADGETS || s.linking() {
                    s.text.clear();
                }
                s.text.push_str(new.trim());
                self.retype();
            }
            WM_CHAR if wp.0 == 0x16 && s.styling() => self.run_style(styles::Wear::Paste, None),
            WM_CHAR if s.tab >= PC || s.tab == GADGETS || s.styling() || s.linking() => match char::from_u32(wp.0 as u32) {
                Some('\u{8}') => {
                    s.text.pop();
                    self.retype();
                }
                Some(c) if !c.is_control() && s.text.len() < 60 && !(c == ' ' && s.text.is_empty()) => {
                    s.text.push(c);
                    s.focus = None;
                    self.retype();
                }
                _ => {}
            },
            WM_KEYDOWN if !s.zones.is_empty() => self.settings_key(VIRTUAL_KEY(wp.0 as u16)),
            _ => {}
        }
    }

    fn settings_key(&mut self, key: VIRTUAL_KEY) {
        let Some(s) = &mut self.settings else { return };
        let n = s.zones.len();
        let current = s.focus.and_then(|f| s.zones.get(f)).map(|z| z.1.clone());
        match key {
            VK_TAB => {
                let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                s.focus = Some(match s.focus {
                    None => 0,
                    Some(f) if back => (f + n - 1) % n,
                    Some(f) => (f + 1) % n,
                });
            }
            VK_ESCAPE if !s.text.is_empty() || s.caret => s.clear(),
            VK_ESCAPE => self.settings_event(WM_CLOSE, WPARAM(0), LPARAM(0)),
            VK_UP => s.scroll = s.scroll.saturating_sub(1),
            VK_DOWN => s.scroll += 1,
            VK_LEFT | VK_RIGHT => {
                if let Some(Do::Slide(k, min, max, step)) = current {
                    let own = k.starts_with("pc_");
                    let v = if own { self.pc_get(k) } else { self.cfg.get(k).parse().unwrap_or(min) };
                    let v = (if key == VK_LEFT { v - step } else { v + step }).clamp(min, max);
                    if own { self.pc_set(k, v) } else { self.act(Act::Set(k, tidy(v))) }
                }
            }
            VK_SPACE | VK_RETURN => {
                if key == VK_RETURN && s.styling() && current.is_none() {
                    return self.run_style(styles::Wear::Keep, None);
                }
                if key == VK_RETURN && s.linking() && !s.text.is_empty() {
                    return self.run(Do::Pair(1));
                }
                if key == VK_RETURN && s.tab == GADGETS && !s.text.is_empty() {
                    return self.run(Do::City);
                }
                let first = (key == VK_RETURN && !s.text.is_empty()).then(|| control::results(&s.text).into_iter().next().map(|h| h.4)).flatten();
                if let Some(act) = current.or(first) {
                    self.run(act);
                }
            }
            _ => {}
        }
    }

    /// Mientras se arrastra, el dock cambia en vivo pero sin tocar el disco,
    /// recargar iconos ni mover las ventanas maximizadas: eso va al soltar.
    fn slide_to_mouse(&mut self) {
        let Some(s) = &self.settings else { return };
        let Some((r, Do::Slide(key, min, max, step))) = s.press.and_then(|p| s.zones.get(p)).cloned() else { return };
        let knob = 18.0 * s.s;
        let t = ((s.mouse.0 - r.x - knob / 2.0) / (r.w - knob)).clamp(0.0, 1.0);
        let v = min + ((max - min) * t / step).round() * step;
        if key.starts_with("pc_") {
            if (self.pc_get(key) - v).abs() > step / 2.0 {
                self.pc_set(key, v);
            }
            return;
        }
        self.cfg.set(key, &tidy(v));
        self.relayout();
        if key == "escritorio_tamano" {
            self.tick_desktop();
        }
    }

    fn end_slide(&mut self) {
        let key = self.sliding.take().filter(|k| !k.starts_with("pc_"));
        if let Some(key) = key {
            self.save_config();
            self.apply();
            if key.starts_with("fondo") {
                self.put_wall();
            }
            self.keep_live();
        }
    }

    pub fn run(&mut self, act: Do) {
        let owner = self.settings.as_ref().map(|s| s.hwnd);
        match act {
            Do::Start => self.toggle_start(false),
            Do::Sweep(_) | Do::Bin | Do::Boot(_) => self.run_tune(act),
            Do::Space(act) => self.run_space(act, owner),
            Do::Lean(go) => self.run_lean(go),
            Do::Mode(_) | Do::Calm | Do::Shut(_) => self.run_modes(act),
            Do::Wear(act) => self.run_style(act, owner),
            Do::Bulletin => self.open_bulletin(),
            Do::Undress => {
                crate::theme::undress(&shell::dir());
                self.act(Act::Quit);
            }
            Do::Notices => self.act(Act::Notices),
            Do::Close => self.settings_event(WM_CLOSE, WPARAM(0), LPARAM(0)),
            Do::Minimize => _ = owner.map(|h| unsafe { ShowWindow(h, SW_MINIMIZE) }),
            Do::Shortcut(i) => {
                let mut on = self.cfg.tiles.clone();
                match on.iter().position(|t| t == TILES[i]) {
                    Some(at) => _ = on.remove(at),
                    None => on.push(TILES[i].into()),
                }
                self.act(Act::Set("panel_botones", on.join(",")));
            }
            Do::Tab(i) => {
                self.settings.iter_mut().for_each(|s| s.show(i));
            }
            Do::Board(i) => self.toggle_board(i),
            Do::Touch | Do::Side(_) | Do::Uncut => self.fix_cut(act),
            Do::Guide(page) => self.settings.iter_mut().for_each(|s| {
                (s.page, s.scroll) = (page, 0);
                s.back.clear();
                s.looked = None;
            }),
            Do::Free => self.act(Act::Free),
            Do::Deep => crate::ram::set_deep(!crate::ram::deep()),
            Do::Say(what) => community::run(what),
            Do::Change(go) => self.run_change(Some(go)),
            Do::Report => {
                if let Some((h, z)) = self.settings.as_ref().and_then(|s| Some((s.hwnd, s.pc.as_ref()?.specs.as_ref()?))) {
                    let text = crate::specs::report(&*z.pages.lock().unwrap());
                    z.copied.store(tray::copy(h, &text), std::sync::atomic::Ordering::Relaxed);
                }
            }
            Do::Watch(name, title) => _ = std::env::current_exe().and_then(|me| std::process::Command::new(me).args(["--manual", &name, &title]).spawn()),
            Do::Quit(path, name) => {
                let text = say!("¿Cerrar {name}?\n\nDejará de avisarte, sincronizar o sonar hasta que la vuelvas a abrir. Lo que no hayas guardado en ella se pierde.", "Close {name}?\n\nIt will stop notifying you, syncing or playing until you open it again. Anything you have not saved in it is lost.");
                let ok = ask(owner, &text, MB_OKCANCEL | MB_ICONQUESTION);
                if ok == IDOK {
                    self.settings.iter_mut().for_each(|s| s.closing.push((path.clone(), Instant::now())));
                    std::thread::spawn(move || {
                        if !shell::quit(&path) {
                            install::ask(&say!("Windows no dejó cerrar {name}. Suele pasar si se abrió como administrador o si otro programa la vuelve a abrir.", "Windows did not let {name} be closed. This usually happens if it was opened as administrator or if another program opens it again."), MB_ICONWARNING);
                        }
                    });
                }
            }
            Do::Search => self.toggle_search(),
            Do::Tasks => tasks::open(&self.cfg),
            Do::Files => {
                if !(self.cfg.finder && finder::spawn(&[])) {
                    shell::open("explorer.exe", "");
                }
            }
            Do::Flip(key) if key.starts_with("pc_") => self.pc_set(key, 1.0 - self.pc_get(key)),
            Do::Open(page) => self.open_place(page),
            Do::Network => self.open_panel(Some(Part::Wifi)),
            Do::Output(i) => {
                let quick = self.settings.as_ref().and_then(|s| Some(&s.pc.as_ref()?.quick));
                quick.iter().for_each(|q| q.pick(i));
            }
            Do::Screen(_) | Do::Wallpaper | Do::Wall(_) | Do::Live(_) | Do::LiveVideo | Do::WallColor | Do::WallDir | Do::WallPlain => self.run_wall(act, owner),
            Do::FinderWall => {
                if let Some(p) = shell::pick_file(owner, shell::Pick::Photo) {
                    self.act(Act::Set("finder_fondo", p));
                }
            }
            Do::Flip(key) => {
                let v = if self.cfg.get(key) == "si" { "no" } else { "si" };
                self.act(Act::Set(key, v.into()));
                if key == "tema_windows" {
                    self.keep_folders(owner);
                }
            }
            Do::Pick(key, v) => {
                // Las carpetas normales van aparte: Windows pide permiso.
                self.act(Act::Set(key, v));
                if key == "iconos_windows" {
                    self.keep_folders(owner);
                }
            }
            Do::Folders(on) => self.run_folders(on, owner),
            Do::Arrows(hide) => self.run_arrows(hide, owner),
            Do::Saver => _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("/s").spawn()),
            Do::Keep => crate::desk::keep(),
            Do::Corner(i) => self.choose_move(i),
            Do::Font => self.choose_font(),
            Do::Pair(what) => self.run_hands(what),
            Do::Phone(what) => self.run_phone(what),
            Do::Firewall => shell::open("control.exe", "/name Microsoft.WindowsFirewall /page pageConfigureApps"),
            Do::PutBack => crate::desk::put_back(),
            Do::Day(_) => self.toggle_calendar(None),
            Do::TypeCity => {
                owner.into_iter().for_each(shell::focus);
                self.settings.iter_mut().for_each(|s| {
                    // Tras una que no apareció, se escribe otra desde cero.
                    if self.gadgets.city == Some(false) {
                        s.text.clear();
                    }
                    s.caret = true;
                });
                self.gadgets.city = self.gadgets.city.filter(|b| *b);
            }
            Do::City => {
                let text = self.settings.as_ref().map(|s| s.text.clone()).unwrap_or_default();
                self.find_city(&text);
            }
            Do::MoreColors(key) => {
                let now = match key {
                    "color" => self.cfg.color.unwrap_or(0x1e1e2e),
                    "inicio_color" => crate::config::color(&self.cfg.start_color).unwrap_or(self.cfg.accent),
                    "iconos_tinte" => crate::config::color(&self.cfg.skin_tint).unwrap_or(self.cfg.accent),
                    _ => self.cfg.accent,
                };
                if let Some(c) = shell::pick_color(owner, now) {
                    self.act(Act::Set(key, format!("#{c:06x}")));
                }
            }
            Do::Update => {
                if matches!(update::state(), update::State::Ready(_)) {
                    return self.restart_updated(true);
                }
                self.asked_update = true;
                update::check(self.hwnd, WM_UPDATE);
            }
            Do::Autostart => shell::set_autostart(std::env::current_exe().ok().filter(|_| !shell::autostart()).as_deref()),
            Do::Move(from, to) => {
                let p = self.cfg.pins.remove(from);
                self.cfg.pins.insert(to, p);
                self.pins_changed();
            }
            Do::Remove(i) => {
                self.cfg.pins.remove(i);
                self.pins_changed();
            }
            Do::Icon(i) => {
                let pin = &self.cfg.pins[i];
                let icon = if pin.icon.is_some() { None } else { shell::pick_file(owner, shell::Pick::Icon) };
                if icon != pin.icon {
                    self.cfg.pins[i].icon = icon;
                    self.icons.clear();
                    self.pins_changed();
                }
            }
            Do::Add => {
                if let Some(f) = shell::pick_file(owner, shell::Pick::App) {
                    self.act(Act::Pin(shell::resolve(&f)));
                }
            }
            Do::Reset => {
                let ok = ask(owner, tr("¿Volver a los ajustes originales? Tus apps fijadas se conservan.", "Go back to the original settings? Your pinned apps are kept."), MB_OKCANCEL | MB_ICONQUESTION);
                if ok == IDOK {
                    let old = std::mem::take(&mut self.cfg);
                    // El fondo, los calendarios y la ciudad son del usuario, no ajustes de aspecto.
                    self.cfg = Config {
                        mode: old.mode, calm: old.calm, shut: old.shut, kept: old.kept,
                        pins: old.pins, menu_apps: old.menu_apps, lang: old.lang, feeds: old.feeds, weather_place: old.weather_place, wall: old.wall, wall_blur: old.wall_blur, wall_light: old.wall_light,
                        wall_color: old.wall_color, wall_tint: old.wall_tint, wall_fit: old.wall_fit, wall_dir: old.wall_dir, wall_every: old.wall_every, live: old.live, news: old.news, live_speed: old.live_speed, live_force: old.live_force, live_fps: old.live_fps, live_battery: old.live_battery, ..Default::default()
                    };
                    styles::forget();
                    self.save_config();
                    self.apply();
                }
            }
            // Lo demás es de otras ventanas.
            _ => {}
        }
    }
}

fn megas(bytes: u64) -> String {
    let mb = bytes as f64 / 1048576.0;
    if mb < 1000.0 { format!("{mb:.0} MB") } else { crate::lang::decimals(format!("{:.1} GB", mb / 1024.0)) }
}

pub fn percent(v: f32) -> String {
    say!("{:.0} %", "{:.0}%", v * 100.0)
}

/// Sin colas de decimales: 1.6500001 -> "1.65".
fn tidy(v: f32) -> String {
    ((v * 100.0).round() / 100.0).to_string()
}
