//! Ventana de ajustes. Se dibuja entera en cada cambio: al dibujar un control
//! se anota su zona, y el mouse y el teclado actúan sobre esas zonas.

use super::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};

pub const W: f32 = 760.0;
pub const H: f32 = 560.0;
pub const SIDE: f32 = 200.0;
pub const ROW: f32 = 48.0;
pub const ACCENT: u32 = 0x0a84ff;
/// Pestañas que se abren desde otras partes.
pub const BACK: usize = 4;
pub const UPDATES: usize = 5;
pub const GUIDE: usize = 6;
const TABS: [([&str; 2], u32); 7] = [
    (["Apariencia", "Appearance"], 0x0a84ff),
    (["Comportamiento", "Behavior"], 0x8e8e93),
    (["Elementos", "Items"], 0xff9f0a),
    (["Apps fijadas", "Pinned Apps"], 0x30b158),
    (["Segundo plano", "Background"], 0x32ade6),
    (["Actualizaciones", "Updates"], 0xbf5af2),
    (["Manual", "Guide"], 0xff375f),
];
const COLORS: [u32; 8] = [0x000000, 0x1e1e2e, 0x0b2545, 0x12372a, 0x4a1d5c, 0x6b1a2a, 0xf5e6d3, 0xffffff];
/// Filas de apps que caben a la vez.
const VISIBLE: usize = 8;

#[derive(Clone)]
pub enum Do {
    Nothing,
    /// Botones de la barra superior (ver `top`).
    Media(crate::media::Cmd),
    Seek,
    Keys(&'static [VIRTUAL_KEY]),
    Notices,
    /// Volumen, brillo y batería.
    Quick,
    Search,
    /// Redes Wi-Fi.
    Network,
    /// Resultado de la búsqueda (ver `spot`).
    Hit(usize),
    /// Botones de la ventana de archivos.
    Finder(super::finder::Cmd),
    Tab(usize),
    Flip(&'static str),
    Pick(&'static str, String),
    Slide(&'static str, f32, f32, f32), // clave, mínimo, máximo, paso
    MoreColors,
    Autostart,
    Move(usize, usize),
    Remove(usize),
    Icon(usize),
    Add,
    Reset,
    Update,
    /// Tema del manual; `None` es la lista.
    Guide(Option<usize>),
    Files,
    /// Cierra una app de fondo: ruta y nombre.
    Quit(String, String),
}

/// Una app de fondo ya lista para dibujarse.
#[derive(Clone)]
struct Back {
    path: String,
    name: String,
    icon: Option<Rc<Img>>,
    mem: u64,
}

pub struct Settings {
    pub hwnd: HWND,
    pub dirty: bool,
    s: f32,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    size: (i32, i32),
    tab: usize,
    scroll: usize,
    pub page: Option<usize>,
    back: Vec<Back>,
    /// Cuándo se miraron por última vez las apps de fondo.
    looked: Option<Instant>,
    zones: Vec<(Rect, Do)>,
    mouse: (f32, f32),
    press: Option<usize>,
    /// Control con el foco del teclado; solo se ve al usar Tab.
    focus: Option<usize>,
    texts: Texts,
}

impl Settings {
    /// Si está a la vista la lista de apps de fondo, que cambia sola.
    pub fn watching(&self) -> bool {
        self.tab == BACK && !unsafe { IsIconic(self.hwnd) }.as_bool()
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
    pub y: f32,
    /// Opacidad de todo lo que se dibuje.
    pub a: f32,
}

impl Ui<'_> {
    pub fn px(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let s = self.s;
        Rect { x: (x * s).round(), y: (y * s).round(), w: (w * s).round(), h: (h * s).round() }
    }

    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32) {
        self.c.rrect(self.px(x, y, w, h), r * self.s, rgb, a * self.a, 0.0);
    }

    pub fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32, t: f32) {
        self.c.rrect(self.px(x, y, w, h), r * self.s, rgb, a * self.a, t * self.s);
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
        inside(&r, self.mouse)
    }

    pub fn title(&mut self, t: &str) {
        self.text(t, SIDE + 24.0, 38.0, 0.0, 22.0, 600, self.fg);
        self.y = 68.0;
    }

    pub fn card(&mut self, rows: usize) {
        self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, rows as f32 * ROW, 10.0, self.card, 1.0);
        for i in 1..rows {
            self.fill(SIDE + 40.0, self.y + i as f32 * ROW, W - SIDE - 80.0, 1.0 / self.s, 0.0, self.fg, 0.1);
        }
    }

    /// Nombre de la fila; devuelve su centro vertical y avanza.
    fn row(&mut self, label: &str) -> f32 {
        let cy = self.y + ROW / 2.0;
        self.text(label, SIDE + 40.0, cy, 0.0, 14.0, 400, self.fg);
        self.y += ROW;
        cy
    }

    fn switch(&mut self, label: &str, hint: &str, on: bool, act: Do) {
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
        self.fill(x, cy - 12.0, 42.0, 24.0, 12.0, if on { 0x30b158 } else { self.fg }, if on { 1.0 } else { 0.2 });
        self.fill(if on { x + 20.0 } else { x + 2.0 }, cy - 10.0, 20.0, 20.0, 10.0, 0xffffff, 1.0);
    }

    pub fn flag(&mut self, label: &str, hint: &str, key: &'static str) {
        let on = self.cfg.get(key) == "si";
        self.switch(label, hint, on, Do::Flip(key));
    }

    fn slider(&mut self, label: &str, key: &'static str, (min, max, step): (f32, f32, f32), show: fn(f32) -> String) {
        let cy = self.row(label);
        let v: f32 = self.cfg.get(key).parse().unwrap_or(min);
        let (x, w) = (W - 330.0, 220.0);
        self.zone(x, cy - 14.0, w, 28.0, Do::Slide(key, min, max, step));
        let at = ((v - min) / (max - min)).clamp(0.0, 1.0) * (w - 18.0);
        self.fill(x, cy - 2.0, w, 4.0, 2.0, self.fg, 0.18);
        self.fill(x, cy - 2.0, at + 9.0, 4.0, 2.0, ACCENT, 1.0);
        self.fill(x + at - 0.5, cy - 9.5, 19.0, 19.0, 9.5, 0x000000, 0.25);
        self.fill(x + at, cy - 9.0, 18.0, 18.0, 9.0, 0xffffff, 1.0);
        self.text(&show(v), W - 40.0, cy, 1.0, 13.0, 400, self.dim());
    }

    pub fn segments(&mut self, label: &str, key: &'static str, options: [(&str, &str); 3]) {
        let cy = self.row(label);
        let w = 88.0;
        let x0 = W - 40.0 - 3.0 * w;
        let now = self.cfg.get(key);
        self.fill(x0, cy - 14.0, 3.0 * w, 28.0, 7.0, self.fg, 0.1);
        for (i, (t, v)) in options.into_iter().enumerate() {
            let x = x0 + i as f32 * w;
            self.zone(x, cy - 14.0, w, 28.0, Do::Pick(key, v.into()));
            let on = now == v;
            if on {
                self.fill(x + 2.0, cy - 12.0, w - 4.0, 24.0, 6.0, ACCENT, 1.0);
            }
            self.text(t, x + w / 2.0, cy, 0.5, 12.5, 400, if on { 0xffffff } else { self.fg });
        }
    }

    pub fn button(&mut self, t: &str, x: f32, cy: f32, w: f32, rgb: u32, act: Do) {
        let hot = self.zone(x, cy - 14.0, w, 28.0, act);
        self.fill(x, cy - 14.0, w, 28.0, 7.0, self.fg, if hot { 0.2 } else { 0.1 });
        self.text(t, x + w / 2.0, cy, 0.5, 12.5, 400, rgb);
    }

    pub fn dim(&self) -> u32 {
        if self.fg > 0x808080 { 0xa0a0a6 } else { 0x66666c }
    }

    fn sidebar(&mut self, tab: usize) {
        self.fill(0.0, 0.0, SIDE, H, 0.0, self.fg, 0.05);
        for (i, (name, rgb)) in TABS.into_iter().enumerate() {
            let y = 24.0 + i as f32 * 42.0;
            let hot = self.zone(12.0, y, SIDE - 24.0, 36.0, Do::Tab(i));
            if i == tab {
                self.fill(12.0, y, SIDE - 24.0, 36.0, 8.0, ACCENT, 1.0);
            } else if hot {
                self.fill(12.0, y, SIDE - 24.0, 36.0, 8.0, self.fg, 0.08);
            }
            let (x, y) = (22.0, y + 7.0);
            self.fill(x, y, 22.0, 22.0, 6.0, if i == tab { 0xffffff } else { rgb }, if i == tab { 0.25 } else { 1.0 });
            // Glifos hechos con rectángulos: (x, y, ancho, alto, radio).
            let glyph: &[(f32, f32, f32, f32, f32)] = match i {
                0 => &[(5.0, 5.0, 12.0, 12.0, 6.0)],
                1 => &[(5.0, 7.0, 12.0, 1.5, 0.7), (12.0, 5.3, 5.0, 5.0, 2.5), (5.0, 14.0, 12.0, 1.5, 0.7), (6.0, 12.3, 5.0, 5.0, 2.5)],
                2 => &[(4.0, 9.0, 4.0, 4.0, 1.0), (9.0, 9.0, 4.0, 4.0, 1.0), (14.0, 9.0, 4.0, 4.0, 1.0)],
                BACK => &[(4.5, 4.5, 9.0, 9.0, 2.0), (15.0, 8.0, 2.0, 9.0, 1.0), (8.0, 15.0, 9.0, 2.0, 1.0)],
                UPDATES => &[(9.75, 4.0, 2.5, 9.0, 1.0), (7.0, 9.5, 8.0, 2.0, 1.0), (8.5, 11.5, 5.0, 2.0, 1.0), (10.0, 13.5, 2.0, 1.0, 0.5), (5.0, 16.0, 12.0, 2.0, 1.0)],
                GUIDE => &[],
                _ => &[(5.0, 5.0, 5.0, 5.0, 1.5), (12.0, 5.0, 5.0, 5.0, 1.5), (5.0, 12.0, 5.0, 5.0, 1.5), (12.0, 12.0, 5.0, 5.0, 1.5)],
            };
            for &(gx, gy, w, h, r) in glyph {
                self.fill(x + gx, y + gy, w, h, r, 0xffffff, 1.0);
            }
            if i == 0 {
                self.fill(x + 7.5, y + 7.5, 7.0, 7.0, 3.5, if i == tab { ACCENT } else { rgb }, 1.0);
            }
            if i == GUIDE {
                self.text("?", x + 11.0, y + 11.0, 0.5, 14.0, 700, 0xffffff);
            }
            self.text(name[lang::en() as usize], 54.0, y + 11.0, 0.0, 14.0, 400, if i == tab { 0xffffff } else { self.fg });
        }
        self.button(tr("Restablecer ajustes", "Reset Settings"), 20.0, H - 34.0, SIDE - 40.0, self.fg, Do::Reset);
    }

    fn appearance(&mut self) {
        self.title(tr("Apariencia", "Appearance"));
        self.card(5);
        self.segments(tr("Tema", "Theme"), "tema", [(tr("Automático", "Automatic"), "auto"), (tr("Claro", "Light"), "claro"), (tr("Oscuro", "Dark"), "oscuro")]);

        let cy = self.row("Color");
        let n = COLORS.len() + 2;
        for i in 0..n {
            let x = W - 40.0 - (n - i) as f32 * 30.0 + 6.0;
            let (rgb, act) = match i {
                0 => (None, Do::Pick("color", String::new())),
                _ if i <= COLORS.len() => (Some(COLORS[i - 1]), Do::Pick("color", format!("#{:06x}", COLORS[i - 1]))),
                _ => (self.cfg.color.filter(|c| !COLORS.contains(c)), Do::MoreColors),
            };
            let more = i == n - 1;
            self.zone(x - 3.0, cy - 15.0, 30.0, 30.0, act);
            if (more && rgb.is_some()) || (!more && rgb == self.cfg.color) {
                self.ring(x - 3.0, cy - 15.0, 30.0, 30.0, 15.0, ACCENT, 1.0, 2.0);
            }
            match rgb {
                Some(c) => self.fill(x, cy - 12.0, 24.0, 24.0, 12.0, c, 1.0),
                None => self.fill(x, cy - 12.0, 24.0, 24.0, 12.0, self.fg, 0.12),
            }
            self.ring(x, cy - 12.0, 24.0, 24.0, 12.0, self.fg, 0.35, 1.0);
            if more {
                let ink = rgb.map_or(self.fg, ink);
                self.fill(x + 7.0, cy - 0.75, 10.0, 1.5, 0.0, ink, 1.0);
                self.fill(x + 11.25, cy - 5.0, 1.5, 10.0, 0.0, ink, 1.0);
            } else if i == 0 {
                self.text("A", x + 12.0, cy, 0.5, 12.0, 600, self.fg);
            }
        }
        self.slider(tr("Opacidad", "Opacity"), "opacidad", (0.05, 1.0, 0.05), |v| percent(v));
        self.slider(tr("Esquinas redondeadas", "Rounded corners"), "redondeo", (0.0, 40.0, 1.0), |v| format!("{v:.0} px"));
        self.flag(tr("Efecto vidrio", "Glass effect"), tr("Desenfoca el fondo. Se nota más con poca opacidad.", "Blurs what is behind. Easier to see with low opacity."), "desenfoque");
        self.y += 16.0;
        self.card(3);
        self.slider(tr("Tamaño de los iconos", "Icon size"), "tamano", (24.0, 96.0, 2.0), |v| format!("{v:.0} px"));
        self.slider(tr("Zoom al pasar el mouse", "Zoom on hover"), "zoom", (1.0, 2.0, 0.05), |v| if v <= 1.0 { tr("No", "Off").into() } else { percent(v) });
        self.slider(tr("Espacio entre iconos", "Space between icons"), "espaciado", (0.0, 40.0, 1.0), |v| format!("{v:.0} px"));
        self.y += 16.0;
        self.card(1);
        self.segments(tr("Idioma", "Language"), "idioma", [(tr("Automático", "Automatic"), "auto"), ("Español", "es"), ("English", "en")]);
    }

    fn behavior(&mut self) {
        self.title(tr("Comportamiento", "Behavior"));
        self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, 134.0, 10.0, self.card, 1.0);
        self.text(tr("Posición en la pantalla", "Position on screen"), SIDE + 40.0, self.y + 20.0, 0.0, 14.0, 400, self.fg);
        for (i, (t, v, e)) in [(tr("Izquierda", "Left"), "izquierda", Edge::Left), (tr("Abajo", "Bottom"), "abajo", Edge::Bottom), (tr("Derecha", "Right"), "derecha", Edge::Right)].into_iter().enumerate() {
            let (x, y) = (SIDE + 24.0 + 26.0 + i as f32 * 162.0, self.y + 38.0);
            let on = self.cfg.edge == e;
            let hot = self.zone(x, y, 136.0, 88.0, Do::Pick("posicion", v.into()));
            let (x, w, h) = (x + 18.0, 100.0, 60.0);
            self.fill(x, y, w, h, 7.0, if on { ACCENT } else { self.fg }, if on { 0.25 } else if hot { 0.16 } else { 0.1 });
            if on {
                self.ring(x, y, w, h, 7.0, ACCENT, 1.0, 2.0);
            }
            let (dx, dy, dw, dh) = match e {
                Edge::Left => (5.0, 12.0, 7.0, 36.0),
                Edge::Bottom => (25.0, h - 12.0, 50.0, 7.0),
                Edge::Right => (w - 12.0, 12.0, 7.0, 36.0),
            };
            self.fill(x + dx, y + dy, dw, dh, 3.0, if on { ACCENT } else { self.fg }, if on { 1.0 } else { 0.6 });
            self.text(t, x + w / 2.0, y + h + 14.0, 0.5, 12.5, 400, self.fg);
        }
        self.y += 146.0;
        self.card(6);
        self.segments(tr("Animación al minimizar", "Minimize animation"), "animacion", [("Genie", "genie"), (tr("Escala", "Scale"), "escala"), (tr("Ninguna", "None"), "no")]);
        self.slider(tr("Distancia al borde", "Distance from the edge"), "margen", (0.0, 60.0, 1.0), |v| format!("{v:.0} px"));
        self.flag(tr("Ocultar automáticamente", "Hide automatically"), tr("Aparece al llevar el mouse al borde de la pantalla.", "It shows up when the mouse reaches the edge of the screen."), "auto_ocultar");
        self.flag(tr("Reservar espacio", "Reserve space"), tr("Las ventanas maximizadas no quedan debajo del dock.", "Maximized windows do not go under the dock."), "reservar_espacio");
        self.flag(tr("Ocultar la barra de Windows", "Hide the Windows taskbar"), tr("Vuelve sola al salir de Dockito.", "It comes back when you quit Dockito."), "ocultar_barra_windows");
        self.switch(tr("Abrir al iniciar Windows", "Open when Windows starts"), "", shell::autostart(), Do::Autostart);
    }

    pub fn top_bar(&mut self) {
        self.segments(tr("Barra superior", "Top bar"), "barra_superior", [(tr("Completa", "Full"), "completa"), (tr("Solo notch", "Notch only"), "notch"), (tr("No", "Off"), "no")]);
    }

    fn elements(&mut self) {
        self.title(tr("Elementos", "Items"));
        self.card(9);
        self.top_bar();
        self.flag(tr("Buscar con Alt + Espacio", "Search with Alt + Space"), tr("Abre la búsqueda desde cualquier app, sin usar la lupa.", "Opens the search from any app, without the magnifying glass."), "atajo_buscar");
        self.flag(tr("Cambiar de app como en Mac", "Switch apps like on a Mac"), tr("Alt + Tab muestra una fila con el icono de cada app.", "Alt + Tab shows a row with the icon of each app."), "cambiar_apps");
        self.flag("Finder", tr("Las carpetas se abren en una ventana estilo macOS.", "Folders open in a macOS-style window."), "finder");
        self.flag(tr("Botón de inicio", "Start button"), tr("Abre el menú Inicio de Windows.", "Opens the Windows Start menu."), "inicio");
        self.flag(tr("Papelera", "Recycle Bin"), tr("Clic derecho para vaciarla.", "Right-click to empty it."), "papelera");
        self.flag(tr("Reloj", "Clock"), tr("Hora y fecha. Al hacer clic abre las notificaciones.", "Time and date. Click it to open your notifications."), "reloj");
        self.flag(tr("Nombres", "Names"), tr("Muestra el nombre de la app al pasar el mouse.", "Shows the name of the app on hover."), "etiquetas");
        self.flag(tr("Botón de escritorio", "Desktop button"), tr("En la esquina inferior derecha. Muestra el escritorio y vuelve.", "In the bottom right corner. Shows the desktop and comes back."), "escritorio");
    }

    fn updates(&mut self) {
        use update::State::*;
        self.title(tr("Actualizaciones", "Updates"));
        self.card(2);
        let cy = self.y + ROW / 2.0;
        let state = match update::state() {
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
        self.flag(tr("Actualizar automáticamente", "Update automatically"), tr("Descarga e instala las versiones nuevas sin preguntar.", "Downloads and installs new versions without asking."), "actualizar");
    }

    fn icon(&mut self, icon: Option<&Img>, cy: f32) {
        match icon {
            Some(img) => self.c.image(img, self.px(SIDE + 38.0, cy - 15.0, 30.0, 30.0), 1.0),
            None => self.fill(SIDE + 38.0, cy - 15.0, 30.0, 30.0, 7.0, self.fg, 0.2),
        }
    }

    fn scrollbar(&mut self, top: f32, first: usize, total: usize) {
        if total > VISIBLE {
            let h = VISIBLE as f32 * ROW;
            self.fill(W - 18.0, top + h * first as f32 / total as f32, 4.0, h * VISIBLE as f32 / total as f32, 2.0, self.fg, 0.35);
        }
    }

    fn background(&mut self, first: usize, all: &[Back]) {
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
            self.button(tr("Cerrar", "Close"), W - 40.0 - 80.0, cy, 80.0, 0xff453a, Do::Quit(b.path.clone(), b.name.clone()));
            self.y += ROW;
        }
        self.scrollbar(top, first, all.len());
        let sum = match all.len() {
            0 => String::new(),
            1 => format!("1 app, {}.", megas(all[0].mem)),
            n => say!("{n} apps, {} en total.", "{n} apps, {} in total.", megas(all.iter().map(|b| b.mem).sum())),
        };
        self.text(&sum, SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
        self.text(tr("Siguen abiertas aunque no veas su ventana. Las que sí tienen ventana están en el dock.", "Still open even though you see no window. Apps with a window are in the dock."), SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim());
    }

    fn icon(&mut self, icon: Option<&Img>, cy: f32) {
        match icon {
            Some(img) => self.c.image(img, self.px(SIDE + 38.0, cy - 15.0, 30.0, 30.0), 1.0),
            None => self.fill(SIDE + 38.0, cy - 15.0, 30.0, 30.0, 7.0, self.fg, 0.2),
        }
    }

    fn scrollbar(&mut self, top: f32, first: usize, total: usize) {
        if total > VISIBLE {
            let h = VISIBLE as f32 * ROW;
            self.fill(W - 18.0, top + h * first as f32 / total as f32, 4.0, h * VISIBLE as f32 / total as f32, 2.0, self.fg, 0.35);
        }
    }

    fn background(&mut self, first: usize, all: &[Back]) {
        self.title("En segundo plano");
        if all.is_empty() {
            self.card(1);
            self.row("No hay apps en segundo plano.");
        } else {
            self.card(all.len().min(VISIBLE));
        }
        let top = self.y;
        for b in all.iter().skip(first).take(VISIBLE) {
            let cy = self.y + ROW / 2.0;
            self.icon(b.icon.as_deref(), cy);
            self.fit(&b.name, SIDE + 80.0, cy - 8.0, 0.0, 14.0, 400, self.fg, 300.0);
            self.text(&megas(b.mem), SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.button("Cerrar", W - 40.0 - 80.0, cy, 80.0, 0xff453a, Do::Quit(b.path.clone(), b.name.clone()));
            self.y += ROW;
        }
        self.scrollbar(top, first, all.len());
        let sum = match all.len() {
            0 => String::new(),
            1 => format!("1 app, {}.", megas(all[0].mem)),
            n => format!("{n} apps, {} en total.", megas(all.iter().map(|b| b.mem).sum())),
        };
        self.text(&sum, SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
        self.text("Siguen abiertas aunque no veas su ventana. Las que sí tienen ventana están en el dock.", SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim());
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
        self.scrollbar(top, first, total);
        self.text(tr("También puedes soltar apps o archivos en el dock, y arrastrar sus iconos para ordenarlos.", "You can also drop apps or files on the dock, and drag their icons to rearrange them."), SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
        self.text(tr("Para una app de la Store: ábrela, clic derecho en su icono y “Mantener en el dock”.", "For a Store app: open it, right-click its icon and choose “Keep in Dock”."), SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim());
    }
}

impl App {
    pub fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.settings = self.create_settings().ok();
            self.refresh();
        }
        if let Some(s) = &self.settings {
            shell::focus(s.hwnd);
        }
    }

    pub fn show_tab(&mut self, tab: usize) {
        if let Some(s) = &mut self.settings {
            s.tab = tab;
            s.dirty = true;
        }
    }

    fn create_settings(&self) -> Result<Settings> {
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
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), (self.dpi * 96.0) as u32)?;
            let (ww, wh) = (r.right - r.left, r.bottom - r.top);
            let (dc, bmp, px) = shell::dib(w, h).ok_or_else(Error::from_thread)?;
            let (x, y) = ((scr.left + scr.right - ww) / 2, ((scr.top + scr.bottom - wh) / 2 - (40.0 * s) as i32).max(scr.top));
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(tr("Ajustes de Dockito", "Dockito Settings")), style, x, y, ww, wh, None, None, Some(inst.into()), None)?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dc.0 as isize);
            DragAcceptFiles(hwnd, true);
            let mut s = Settings {
                hwnd, dirty: true, s, dc, bmp, px, size: (w, h), tab: 0, scroll: 0, page: None, back: vec![], looked: None, zones: vec![], mouse: (-1.0, -1.0),
                press: None, focus: None, texts: HashMap::new(),
            };
            // Pintada antes de mostrarse: nunca aparece vacía.
            self.paint(&mut s, vec![]);
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            Ok(s)
        }
    }

    pub fn draw_settings(&mut self) {
        let Some(mut s) = self.settings.take() else { return };
        if s.watching() && s.looked.is_none_or(|t| t.elapsed() > Duration::from_millis(900)) {
            self.look_back(&mut s);
        }
        let total = if s.tab == BACK { s.back.len() } else { self.cfg.pins.len() };
        s.scroll = s.scroll.min(total.saturating_sub(VISIBLE));
        let mut rows = vec![];
        if s.tab == 3 {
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
        s.back = shell::background().into_iter().map(|g| {
            // El nombre y el icono se leen del disco una sola vez.
            let (name, icon) = match old.iter().position(|b| b.path == g.path) {
                Some(i) => { let b = old.swap_remove(i); (b.name, b.icon) }
                None => (shell::name(&g.path), shell::icon(&g.path, n, false).map(Rc::new)),
            };
            Back { path: g.path, name, icon, mem: g.mem }
        }).collect();
        // Por nombre y no por memoria: así la fila no se mueve al ir a hacer clic.
        s.back.sort_by_cached_key(|b| (b.name.to_lowercase(), b.path.clone()));
        s.looked = Some(Instant::now());
    }

    fn paint(&self, s: &mut Settings, rows: Vec<(String, Option<Rc<Img>>)>) {
        s.dirty = false;
        let (w, h) = s.size;
        let px = unsafe { std::slice::from_raw_parts_mut(s.px, (w * h) as usize) };
        let (bg, card, fg) = if self.light { (0xf2f2f7, 0xffffff, 0x1c1c1e) } else { (0x1e1e20, 0x2c2c2f, 0xf5f5f7) };
        px.fill(0xff000000 | bg);
        let mut ui = Ui { c: Canvas { w, h, px }, s: s.s, texts: &mut s.texts, zones: vec![], mouse: s.mouse, cfg: &self.cfg, fg, card, y: 0.0, a: 1.0 };
        ui.sidebar(s.tab);
        match s.tab {
            0 => ui.appearance(),
            1 => ui.behavior(),
            2 => ui.elements(),
            3 => ui.apps(s.scroll, &rows),
            BACK => ui.background(s.scroll, &s.back),
            UPDATES => ui.updates(),
            _ => ui.guide(s.page),
        }
        if let Some((r, _)) = s.focus.and_then(|f| ui.zones.get(f)).cloned() {
            let o = 2.0 * s.s;
            ui.c.rrect(Rect { x: r.x - o, y: r.y - o, w: r.w + 2.0 * o, h: r.h + 2.0 * o }, 8.0 * s.s, ACCENT, 1.0, o);
        }
        s.zones = ui.zones;
        unsafe {
            let dark = BOOL::from(!self.light);
            let _ = DwmSetWindowAttribute(s.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
            let _ = InvalidateRect(Some(s.hwnd), None, false);
        }
    }

    pub fn settings_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(s) = &mut self.settings else { return };
        s.dirty = true;
        let at = |s: &Settings| s.zones.iter().rposition(|(r, _)| inside(r, s.mouse));
        match msg {
            WM_CLOSE => {
                self.end_slide();
                self.settings = None;
                self.refresh();
            }
            WM_MOUSEMOVE => {
                s.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                if self.sliding.is_some() {
                    self.slide_to_mouse();
                }
            }
            WM_MOUSELEAVE => s.mouse = (-1.0, -1.0),
            WM_LBUTTONDOWN => {
                s.focus = None;
                s.press = at(s);
                unsafe { SetCapture(s.hwnd) };
                if let Some(Do::Slide(key, ..)) = s.press.map(|i| &s.zones[i].1) {
                    self.sliding = Some(key);
                    self.slide_to_mouse();
                }
            }
            WM_LBUTTONUP => {
                let hit = s.press.take().filter(|&p| at(s) == Some(p)).map(|p| s.zones[p].1.clone());
                let _ = unsafe { ReleaseCapture() };
                if self.sliding.is_some() {
                    self.end_slide();
                } else if let Some(act) = hit {
                    self.run(act);
                }
            }
            // Otra ventana se quedó con el mouse a mitad de un arrastre.
            WM_CAPTURECHANGED => self.end_slide(),
            WM_MOUSEWHEEL => s.scroll = if (wp.0 >> 16) as i16 > 0 { s.scroll.saturating_sub(1) } else { s.scroll + 1 },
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
            VK_ESCAPE => self.settings_event(WM_CLOSE, WPARAM(0), LPARAM(0)),
            VK_UP => s.scroll = s.scroll.saturating_sub(1),
            VK_DOWN => s.scroll += 1,
            VK_LEFT | VK_RIGHT => {
                if let Some(Do::Slide(k, min, max, step)) = current {
                    let v: f32 = self.cfg.get(k).parse().unwrap_or(min);
                    let v = if key == VK_LEFT { v - step } else { v + step };
                    self.act(Act::Set(k, tidy(v.clamp(min, max))));
                }
            }
            VK_SPACE | VK_RETURN => {
                if let Some(act) = current {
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
        self.cfg.set(key, &tidy(v));
        self.relayout();
    }

    fn end_slide(&mut self) {
        if self.sliding.take().is_some() {
            self.save_config();
            self.apply();
        }
    }

    fn run(&mut self, act: Do) {
        let owner = self.settings.as_ref().map(|s| s.hwnd);
        match act {
            Do::Slide(..) | Do::Nothing | Do::Media(_) | Do::Seek | Do::Keys(_) | Do::Notices | Do::Quick | Do::Network | Do::Hit(_) | Do::Finder(_) => {}
            Do::Tab(i) => {
                if let Some(s) = &mut self.settings {
                    s.tab = i;
                    s.scroll = 0;
                    s.page = None;
                }
            }
            Do::Guide(page) => self.settings.iter_mut().for_each(|s| s.page = page),
            Do::Quit(path, name) => {
                let text = say!("¿Cerrar {name}?\n\nDejará de avisarte, sincronizar o sonar hasta que la vuelvas a abrir. Lo que no hayas guardado en ella se pierde.", "Close {name}?\n\nIt will stop notifying you, syncing or playing until you open it again. Anything you have not saved in it is lost.");
                let ok = unsafe { MessageBoxW(owner, PCWSTR(wide(&text).as_ptr()), w!("Dockito"), MB_OKCANCEL | MB_ICONQUESTION) };
                if ok == IDOK {
                    std::thread::spawn(move || {
                        if !shell::quit(&path) {
                            install::ask(&say!("Windows no dejó cerrar {name}. Suele pasar si se abrió como administrador.", "Windows did not let {name} be closed. This usually happens if it was opened as administrator."), MB_ICONWARNING);
                        }
                    });
                }
            }
            Do::Search => self.toggle_search(),
            Do::Files => {
                if !(self.cfg.finder && finder::spawn(&[])) {
                    shell::open("explorer.exe", "");
                }
            }
            Do::Flip(key) => {
                let v = if self.cfg.get(key) == "si" { "no" } else { "si" };
                self.act(Act::Set(key, v.into()));
            }
            Do::Pick(key, v) => self.act(Act::Set(key, v)),
            Do::MoreColors => {
                if let Some(c) = shell::pick_color(owner, self.cfg.color.unwrap_or(0x1e1e2e)) {
                    self.act(Act::Set("color", format!("#{c:06x}")));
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
                let icon = if pin.icon.is_some() { None } else { shell::pick_file(owner, true) };
                if icon != pin.icon {
                    self.cfg.pins[i].icon = icon;
                    self.icons.clear();
                    self.pins_changed();
                }
            }
            Do::Add => {
                if let Some(f) = shell::pick_file(owner, false) {
                    self.act(Act::Pin(shell::resolve(&f)));
                }
            }
            Do::Reset => {
                let ok = unsafe {
                    MessageBoxW(owner, &HSTRING::from(tr("¿Volver a los ajustes originales? Tus apps fijadas se conservan.", "Go back to the original settings? Your pinned apps are kept.")), w!("Dockito"), MB_OKCANCEL | MB_ICONQUESTION)
                };
                if ok == IDOK {
                    self.cfg = Config { pins: std::mem::take(&mut self.cfg.pins), lang: self.cfg.lang.clone(), ..Default::default() };
                    self.save_config();
                    self.apply();
                }
            }
        }
    }
}

fn megas(bytes: u64) -> String {
    let mb = bytes as f64 / 1048576.0;
    if mb < 1000.0 { format!("{mb:.0} MB") } else { crate::lang::decimals(format!("{:.1} GB", mb / 1024.0)) }
}

fn percent(v: f32) -> String {
    say!("{:.0} %", "{:.0}%", v * 100.0)
}

/// Sin colas de decimales: 1.6500001 -> "1.65".
fn tidy(v: f32) -> String {
    ((v * 100.0).round() / 100.0).to_string()
}
