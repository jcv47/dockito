//! Archivo de configuración `clave = valor`. Sin Win32: se prueba en cualquier sistema.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Bottom,
    Left,
    Right,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Pin {
    pub path: String,
    pub icon: Option<String>,
}

/// Accesos rápidos que puede llevar el panel.
pub const TILES: [&str; 13] = ["wifi", "bluetooth", "oscuro", "nocturna", "avion", "proyectar", "captura", "energia", "zona", "transmitir", "subtitulos", "accesibilidad", "compartir"];

/// Widgets que puede llevar el dock.
/// Las mascotas del dock.
/// Los que van sueltos en el escritorio.
pub const BOARDS: [&str; 9] = ["reloj", "profundidad", "musica", "disco", "clima", "sistema", "calendario", "tus_apps", "pilas"];
pub const PETS: [&str; 12] = ["gato", "perro", "conejo", "pato", "dino", "fantasma", "buho", "pinguino", "capibara", "rana", "zorro", "panda"];
/// Lo que puede hacer una esquina o un gesto.
pub const MOVES: [&str; 14] = ["no", "escritorio", "ventanas", "inicio", "lupa", "avisos", "calendario", "captura", "escritorio_siguiente", "escritorio_anterior", "pausa", "siguiente", "anterior", "bloquear"];
pub const WIDGETS: [&str; 6] = ["calendario", "clima", "sistema", "tiempo", "musica", "bateria"];

/// Fondos de pantalla que se dibujan solos, por sus colores.
pub const MESHES: [&str; 15] = [
    "#1b2a6b-#ff7a59-#6a3de8-#12a6c9-#f03e8a", "#0b1026-#3b1d6e-#0f4c81-#e0457b", "#ff9a5a-#7b2ff7-#ff4d8d-#ffd36e-#ff6f61", "#0f2027-#2c7744-#1a5f7a-#a8e063",
    "#0a84ff-#64d2ff-#5e5ce6-#30d5c8", "#f6d5c3-#c9d6ff-#ffc3d8-#fff1d6-#e2c8f5", "#134e5e-#f2a65a-#71b280-#0b3b4a", "#3a0ca3-#f72585-#4361ee-#4cc9f0-#7209b7",
    "#141e30-#35577d-#1f3a5f-#0b132b", "#2b0a3d-#ff5f6d-#5b1a5e-#ffc371", "#dfe9f3-#b8c6db-#ffffff-#c9d6e8", "#1c1c1e-#3a3a3f-#26262b-#101012",
    "#1e1e2e", "#0b2545", "#8e9aaf",
];

/// Fondos en movimiento: nombre en español y en inglés, y la escena con sus colores.
pub const LIVE: [(&str, &str, &str); 12] = [
    ("Seda", "Silk", "seda #1b2a6b-#6a3de8-#12a6c9-#f03e8a"), ("Atardecer", "Sunset", "seda #7b2ff7-#ff4d8d-#ff9a5a-#ffd36e"),
    ("Aurora", "Aurora", "seda #0b1026-#0f4c81-#2c9c74-#8a4be0"), ("Humo", "Smoke", "seda #101012-#26262b-#4a4a52-#1c1c1e"),
    ("Océano", "Ocean", "olas #7cc6f2-#1f6fb8-#2a8fd0-#0a2f5c"), ("Dunas", "Dunes", "olas #ffd9a0-#ff8a5c-#e0607a-#4a1f5c"),
    ("Estrellas", "Stars", "estrellas #050814-#141a3c-#5a4bd0-#ffffff"), ("Galaxia", "Galaxy", "estrellas #0a0414-#2b0a3d-#e0457b-#ffe3c4"),
    ("Lluvia", "Rain", "lluvia #0b132b-#1f3a5f-#ffb45a-#a8d0ff"), ("Burbujas", "Bubbles", "burbujas #0f3a6b-#0a8f9c-#7fe0ff-#ffffff"),
    ("Neón", "Neon", "neon #08060f-#160a2a-#ff2d92-#2de2ff"), ("Láser", "Laser", "neon #04100c-#0a1f1a-#30d158-#ffd60a"),
];

/// Lo que se le puede hacer a una foto quieta para que se mueva.
pub const MOTIONS: [(&str, &str, &str); 8] = [
    ("3D", "3D", "foto relieve"), ("Cámara", "Camera", "foto camara"), ("Brisa", "Breeze", "foto brisa"), ("Agua", "Water", "foto agua"),
    ("Lluvia", "Rain", "foto goteo"), ("Nieve", "Snow", "foto nieve"), ("Luces", "Lights", "foto luces"), ("Niebla", "Fog", "foto niebla"),
];

/// `foto efecto` -> efecto. La foto es la de `fondo`.
pub fn motion(v: &str) -> Option<&'static str> {
    MOTIONS.iter().find(|m| m.2 == v).and_then(|m| m.2.strip_prefix("foto "))
}

/// `escena #rrggbb-…` -> escena y colores. Si no, es la ruta de un video.
pub fn live(v: &str) -> Option<(&str, Vec<u32>)> {
    let (name, colors) = v.split_once(' ')?;
    Some((LIVE.iter().find_map(|l| l.2.split(' ').next().filter(|n| *n == name))?, mesh(colors)?))
}

/// `#rrggbb`.
pub fn color(v: &str) -> Option<u32> {
    v.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok())
}

/// `#rrggbb-#rrggbb` -> colores. Hasta seis.
pub fn mesh(v: &str) -> Option<Vec<u32>> {
    v.split('-').take(6).map(color).collect()
}

/// Un calendario de internet: color, nombre y enlace iCal.
#[derive(Clone, PartialEq, Debug)]
pub struct Feed {
    pub rgb: u32,
    pub name: String,
    pub url: String,
}

/// Estilos de cristal: desenfoque, color, refracción, brillo y borde. El primero es el de fábrica.
const STYLES: [(&str, [f32; 5]); 4] = [("nitido", [2.0, 0.15, 16.0, 1.0, 1.5]), ("liquido", [10.0, 0.2, 36.0, 0.8, 0.0]), ("esmerilado", [40.0, 0.5, 14.0, 0.5, 0.0]), ("solido", [0.0, 1.0, 0.0, 0.3, 0.0])];

/// Lo que cambia la cara de Windows, y cómo queda con el "Windows base". Lo que solo ayuda (potenciador,
/// búsqueda, vista previa, celular, limpieza) no está: sigue igual.
const FACE: [(&str, &str); 48] = [
    ("finder_copia_chica", "no"),
    ("descargas", "no"),
    ("tareas", "no"),
    ("finder_comprimidos", "no"),
    ("finder_doble", "no"),
    ("finder_quien", "no"),
    ("finder_propiedades", "no"),
    ("iconos_reloj", "no"),
    ("emojis", "no"),
    ("iconos_archivos", "no"),
    ("portapapeles_tecla", "no"),
    ("memorias", "no"),
    ("acomodar", "no"),
    ("proyectar", "no"),
    ("ocultar_barra_windows", "no"), ("barra_superior", "no"), ("escritorio", "no"), ("cambiar_apps", "no"), ("deslizar_apps", "no"), ("organizador", "no"),
    ("finder", "no"), ("finder_directo", "no"), ("configuracion", "no"), ("menu", "no"), ("menu_tecla", "no"), ("panel", "no"), ("avisos", "windows"),
    ("volumen", "no"), ("indicadores", "no"), ("ventanas", "no"), ("vistas", "no"), ("semaforo", "no"), ("bienvenida", "no"), ("clic_escritorio", "no"), ("captura", "no"), ("audifonos", "no"),
    ("widgets", ""), ("mascotas", ""), ("escritorio_widgets", ""), ("tema_windows", "no"), ("letra_windows", "windows"), ("punteros", "windows"), ("acento_windows", "no"), ("bordes_windows", "no"),
    ("iconos_windows", "windows"), ("sonidos", "windows"), ("terminal", "no"), ("salvapantallas", "0"),
];
/// Bajo qué nombre se guarda lo de antes, junto a lo de los modos.
const BASE: &str = "base";

pub const MODES: [&str; 5] = ["normal", "estudio", "trabajo", "juego", "stream"];

/// Modos automáticos: a las diez de la noche se vuelve a Normal.
pub const NIGHT: i64 = 22 * 60;

/// Modos automáticos: lo que los pidió la última vez y, si Dockito cambió solo de modo, a cuál y desde cuál.
#[derive(Default)]
pub struct Auto {
    had: Vec<&'static str>,
    back: Option<(&'static str, String)>,
    minute: Option<i64>,
}

impl Auto {
    /// `now`: los modos que piden las apps abiertas, el primero el que manda; `minute`: del día.
    /// Devuelve el modo al que pasar. Solo cuando algo aparece o se va, para no pisar un cambio a mano, y al
    /// cerrarse lo que lo pidió vuelve al de antes.
    pub fn step(&mut self, mode: &str, now: Vec<&'static str>, minute: i64) -> Option<String> {
        let bell = self.minute.is_some_and(|m| m < NIGHT && minute >= NIGHT);
        self.minute = Some(minute);
        // Se cambió a mano: lo que había antes ya no cuenta.
        if self.back.as_ref().is_some_and(|b| b.0 != mode) {
            self.back = None;
        }
        let new = now.iter().find(|m| !self.had.contains(m)).copied();
        self.had = now.clone();
        if bell {
            self.back = None;
            return (mode != MODES[0]).then(|| MODES[0].into());
        }
        let go = new.or_else(|| {
            let (m, _) = self.back.as_ref()?;
            // Lo que lo pidió se cerró: a otro que siga pidiendo, o al de antes.
            (!now.contains(m)).then(|| now.first().copied().unwrap_or(""))
        })?;
        if go == mode {
            return None;
        }
        let before = self.back.take().map_or_else(|| mode.to_string(), |b| b.1);
        if go.is_empty() {
            return Some(before);
        }
        self.back = Some((go, before));
        Some(go.into())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    /// El modo de ahora (ver `MODES`), y en cuáles no salen avisos.
    pub mode: String,
    pub calm: Vec<String>,
    /// Windows con su propia cara: sin dock ni nada de Dockito a la vista, pero con lo que ayuda.
    pub base: bool,
    /// Al abrir un juego, le deja libre la memoria que otras apps no están usando.
    pub ram_games: bool,
    /// Qué hace cada esquina: arriba izquierda, arriba derecha, abajo izquierda, abajo derecha.
    pub corners: [String; 4],
    /// Y cada gesto de tres dedos: arriba, abajo, izquierda, derecha, toque.
    pub swipes: [String; 5],
    /// Lo que cada modo cierra al entrar: modo y app.
    pub shut: Vec<(String, String)>,
    /// El dock y el fondo de los demás modos: modo, clave y valor, como en el archivo.
    pub kept: Vec<[String; 3]>,
    pub size: f32,
    pub zoom: f32,
    pub edge: Edge,
    pub theme: String,
    pub color: Option<u32>,
    pub opacity: f32,
    pub radius: f32,
    pub margin: f32,
    pub spacing: f32,
    pub blur: bool,
    pub auto_hide: bool,
    /// La barra de arriba se esconde sola; el notch se queda.
    pub top_hide: bool,
    /// El notch como una isla: una píldora que flota y crece con rebote.
    pub isle: bool,
    /// Junto al notch, un punto cuando una app usa la cámara o el micrófono.
    pub isle_eyes: bool,
    /// En una llamada de Discord, Teams o WhatsApp, su tiempo en el notch, y silenciarse desde ahí.
    pub isle_calls: bool,
    /// Al conectar el cargador, el notch se estira un momento con el rayo y la carga.
    pub isle_charge: bool,
    /// Con la isla, un aviso, una descarga terminada o el temporizador saltan en ella en vez de en una tarjeta aparte.
    pub isle_pops: bool,
    /// Con una canción sonando, el verso del momento en el notch. Las letras vienen de LRCLIB.
    pub isle_lyrics: bool,
    /// La letra de la canción como fondo de pantalla; un estilo por monitor (ver `poster::LOOKS`), separados por comas; y
    /// qué lleva detrás: `colores` (de la carátula), `caratula` o `mio` (el fondo de siempre).
    pub words_wall: bool,
    pub words_looks: String,
    pub words_back: String,
    /// Cambia solo de modo: Juego con Steam o un juego, Estudio con Word, y Normal a las diez de la noche.
    pub auto_modes: bool,
    /// El dock y el notch laten con la música: un borde de luz que sube con cada golpe.
    pub beat: bool,
    /// En el clic derecho de una app del dock, sacar su ventana en pequeño y siempre encima.
    pub float: bool,
    /// Los domingos, la tarjeta de la semana: el tiempo en pantalla y las apps más usadas. Y el día en que salió la última.
    pub weekly: bool,
    pub week_seen: i64,
    /// El icono de una app que pide atención salta en el dock.
    pub attention: bool,
    /// En los demás monitores: `seguir` (el dock va a donde lo llames), `windows` (su barra) o `no`.
    pub monitors: String,
    /// Windows + P abre el panel propio.
    pub project: bool,
    /// Windows + Z abre el panel para acomodar ventanas.
    pub arrange: bool,
    /// Tarjeta al conectar una memoria USB.
    pub usb: bool,
    /// Windows + V abre lo copiado en el notch.
    pub clips_key: bool,
    /// Los archivos llevan un icono según su tipo, al estilo de Dockito (ver `icons`).
    pub file_icons: bool,
    /// Windows + punto abre los emojis de Dockito.
    pub emojis: bool,
    /// Botón para los iconos junto al reloj, mientras la barra de Windows esté escondida.
    pub clock_icons: bool,
    /// Finder muestra su propia ventana de Propiedades.
    pub finder_props: bool,
    /// El clic derecho de Finder dice qué app usa un archivo (ver `held`).
    pub finder_who: bool,
    /// Finder puede partirse en dos carpetas.
    pub finder_double: bool,
    /// Finder abre RAR, 7z y TAR como carpetas (ver `unpack`).
    pub finder_packed: bool,
    /// El gestor de descargas, en la búsqueda.
    pub downloads: bool,
    /// Control + Mayús + Escape abre el Administrador de tareas de Dockito.
    pub tasks: bool,
    /// Guarda treinta días de lo que gastó el PC (ver `history`).
    pub history: bool,
    /// Finder también copia cuando son pocos archivos, con su avance (ver `swift`).
    pub finder_few: bool,
    pub reserve: bool,
    pub hide_taskbar: bool,
    pub labels: bool,
    pub start: bool,
    pub trash: bool,
    pub clock: bool,
    pub desktop: bool,
    pub effect: String,
    pub top: String,
    pub search_key: bool,
    /// Vista previa de archivos con Espacio.
    pub look: bool,
    pub switch: bool,
    /// Al cambiar de app se desliza la pantalla entera.
    pub slide: bool,
    /// La app que se usa, sola; las demás, en pequeño a un lado.
    pub stage: bool,
    pub finder: bool,
    /// Lo rápido del Finder: una ventana ya lista, y copiar y buscar con varios hilos.
    pub finder_ready: bool,
    pub finder_copy: bool,
    pub finder_find: bool,
    /// Windows le da las carpetas a Dockito, sin abrir antes el Explorador.
    pub finder_direct: bool,
    /// La franja con la ruta completa.
    pub finder_path: bool,
    /// La foto detrás de Finder: vacío, "escritorio" (la misma de Windows) o su ruta.
    pub finder_wall: String,
    pub finder_wall_show: f32,
    pub finder_wall_blur: f32,
    /// Configuración propia, o la de Windows.
    pub control: bool,
    pub accent: u32,
    /// Cómo se ven los iconos: normal, oscuro, transparente o tenido.
    pub skin: String,
    /// De qué color se tiñen: acento, fondo o un `#rrggbb`.
    pub skin_tint: String,
    pub plate: bool,
    /// Los elegidos, en orden.
    pub widgets: Vec<String>,
    pub widgets_small: bool,
    pub pets: Vec<String>,
    /// Los del escritorio, y dónde está la esquina de cada uno.
    pub boards: Vec<(String, f32, f32)>,
    /// cristal, fondo o caratula.
    /// El botón de inicio: `windows` o `cuadricula`; `normal`, `acento` o un color; y tono,
    /// saturación, brillo, opacidad y tamaño.
    pub start_shape: String,
    pub start_color: String,
    pub start_tune: [f32; 5],
    pub board_tint: String,
    /// Los números del reloj de cristal: lleno, plantilla, rieles o alto.
    pub clock_style: String,
    pub board_size: f32,
    /// Los punteros del mouse: windows, negro, blanco o acento.
    pub cursors: String,
    pub cursor_size: f32,
    /// Windows usa el color de acento de Dockito; y también en los bordes.
    pub win_accent: bool,
    pub win_borders: bool,
    /// Carpetas e iconos de sistema: windows, azul, acento u oscuro.
    pub win_icons: String,
    /// windows, suave o nada.
    pub sounds: String,
    /// La pantalla de bloqueo lleva el fondo del escritorio.
    pub lock_wall: bool,
    /// Nombres con su terminación, carpetas más juntas y consolas de cristal.
    pub endings: bool,
    pub compact: bool,
    pub terminal: bool,
    /// Ancho del cursor de texto, en píxeles; 1 = el de Windows.
    pub caret: f32,
    /// Salvapantallas propio, a los minutos que diga; 0 = el de Windows.
    pub saver: f32,
    /// Oscuro de noche y claro de día.
    pub night: bool,
    /// La píldora de volumen en vez del cuadro de Windows.
    pub volume: bool,
    /// Y la del brillo y la de Bloq Mayús.
    pub hints: bool,
    /// Todas las ventanas a la vez con Windows + Tab.
    pub mission: bool,
    /// Los botones de las ventanas como los del Mac, y las apps que se quedan con los suyos.
    pub lights: bool,
    /// El saludo al entrar y al desbloquear, y lo que acompaña al reloj del salvapantallas.
    pub welcome: bool,
    pub saver_cards: bool,
    pub unlit: Vec<String>,
    /// El clic derecho del escritorio, con los menús de cristal.
    pub desk_menu: bool,
    /// Windows entero según el estilo puesto (ver `windows`).
    pub full: bool,
    /// La letra de los menús y ventanas de Windows; `windows`, la suya.
    pub font: String,
    /// Guardar lo copiado en el notch.
    pub clips: bool,
    /// La captura propia con Windows + Mayús + S, y qué se oye en las grabaciones.
    pub snap: bool,
    /// Las ventanas de una app en pequeño, al dejar el mouse en su icono.
    pub glance: bool,
    pub rec_sound: bool,
    pub rec_mic: bool,
    /// Copias, descargas e instalaciones en el notch.
    pub jobs: bool,
    /// Tarjeta al conectar unos audífonos Bluetooth.
    pub buds: bool,
    /// El mismo mouse y teclado para otro PC, a qué lado está, y si lo copiado viaja con él.
    pub hands: bool,
    pub hands_side: String,
    pub hands_copy: bool,
    /// Atender a los celulares unidos.
    pub phone: bool,
    /// Y mostrarles la pantalla.
    pub phone_screen: bool,
    /// Potenciador de sonido, y cuánto sube el volumen, los graves y la claridad (dB).
    pub boost: bool,
    pub boost_gain: f32,
    pub boost_bass: f32,
    pub boost_clear: f32,
    /// Dónde salen los avisos de cristal: arriba o abajo; o `windows`, los suyos.
    pub toasts: String,
    /// Los toques que corrigen el recorte de la foto, y de qué foto son.
    pub cut: (Vec<crate::cut::Touch>, String),
    /// Cuánto mide cada punto de su dibujo.
    pub pet_size: f32,
    /// `latitud,longitud nombre`.
    pub weather_place: String,
    pub weather_unit: String,
    pub feeds: Vec<Feed>,
    /// Cuántos minutos antes avisa de un evento; 0 = nunca.
    pub remind: f32,
    /// Fondo de pantalla: la imagen sin tocar y lo que se le hace.
    pub wall: String,
    pub wall_blur: f32,
    pub wall_light: f32,
    pub wall_color: f32,
    pub wall_tint: f32,
    /// rellenar, ajustar, centrar o mosaico.
    pub wall_fit: String,
    /// Carpeta de donde salen, y cada cuántos minutos cambia solo; 0 = nunca.
    pub wall_dir: String,
    pub wall_every: f32,
    /// Fondo en movimiento: una escena, un video o un efecto sobre la foto. Vacío = quieto.
    pub live: String,
    pub live_speed: f32,
    pub live_fps: f32,
    /// La última versión de la que ya se vieron las novedades.
    pub news: String,
    /// Cuánto se mueve una foto.
    pub live_force: f32,
    /// Quieto mientras el portátil use la batería.
    pub live_battery: bool,
    /// El cristal de los paneles: desenfoque, color, refracción, brillo y borde.
    pub glass: [f32; 5],
    pub glass_radius: f32,
    /// También en la ventana de ajustes.
    pub glass_settings: bool,
    /// Menú Inicio propio, o el de Windows.
    pub menu: bool,
    pub menu_key: bool,
    /// Con el dock escondido, qué saca la tecla Windows: "menu" (con el dock) o "dock" solo.
    pub win_key: String,
    pub menu_design: String,
    pub menu_place: String,
    pub menu_cols: f32,
    pub menu_rows: f32,
    pub menu_icon: f32,
    pub menu_plates: bool,
    pub menu_recent: bool,
    pub menu_apps: Vec<String>,
    /// Panel de notificaciones propio, o el de Windows.
    pub panel: bool,
    pub panel_cols: String,
    pub panel_music: bool,
    pub panel_quick: bool,
    pub panel_notes: bool,
    pub panel_calendar: bool,
    pub tiles: Vec<String>,
    /// auto (el de Windows), es o en.
    pub lang: String,
    pub update: bool,
    pub pins: Vec<Pin>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            size: 48.0,
            zoom: 1.6,
            edge: Edge::Bottom,
            theme: "auto".into(),
            color: None,
            opacity: 0.75,
            radius: 18.0,
            margin: 6.0,
            spacing: 8.0,
            blur: false,
            auto_hide: false,
            top_hide: false,
            isle: false,
            isle_eyes: true,
            isle_calls: true,
            isle_charge: true,
            isle_pops: true,
            isle_lyrics: false,
            words_wall: false,
            words_looks: "variado".into(),
            words_back: "colores".into(),
            auto_modes: false,
            beat: false,
            float: true,
            weekly: true,
            week_seen: 0,
            attention: true,
            monitors: "seguir".into(),
            project: true,
            arrange: true,
            usb: true,
            clips_key: true,
            file_icons: false,
            emojis: true,
            clock_icons: true,
            finder_props: true,
            finder_who: true,
            finder_double: true,
            finder_packed: true,
            downloads: true,
            tasks: true,
            history: false,
            finder_few: false,
            reserve: true,
            hide_taskbar: true,
            labels: true,
            start: true,
            trash: true,
            clock: true,
            desktop: true,
            effect: "genie".into(),
            top: "completa".into(),
            search_key: true,
            look: true,
            switch: true,
            slide: true,
            stage: false,
            finder: true,
            finder_ready: true,
            finder_copy: true,
            finder_path: true,
            finder_find: true,
            finder_direct: false,
            finder_wall: String::new(),
            finder_wall_show: 0.4,
            finder_wall_blur: 0.0,
            control: true,
            accent: 0x0a84ff,
            skin: "normal".into(),
            skin_tint: "acento".into(),
            plate: false,
            widgets: ["calendario", "sistema"].iter().map(|t| t.to_string()).collect(),
            widgets_small: false,
            pets: vec![],
            boards: vec![],
            start_shape: "cuadricula".into(),
            start_color: "normal".into(),
            start_tune: [0.0, 1.0, 1.0, 1.0, 1.0],
            board_tint: "cristal".into(),
            clock_style: "lleno".into(),
            board_size: 1.0,
            cursors: "windows".into(),
            cursor_size: 32.0,
            win_accent: false,
            win_borders: false,
            win_icons: "windows".into(),
            sounds: "windows".into(),
            lock_wall: false,
            endings: false,
            compact: false,
            terminal: false,
            caret: 1.0,
            saver: 0.0,
            night: false,
            volume: true,
            hints: true,
            mission: true,
            lights: false,
            welcome: true,
            saver_cards: true,
            unlit: vec![],
            desk_menu: true,
            full: false,
            font: "windows".into(),
            clips: true,
            snap: true,
            glance: true,
            rec_sound: true,
            rec_mic: false,
            jobs: true,
            buds: true,
            hands: true,
            hands_side: "derecha".into(),
            hands_copy: true,
            phone: false,
            phone_screen: false,
            boost: false,
            boost_gain: 4.0,
            boost_bass: 5.0,
            boost_clear: 3.0,
            toasts: "arriba".into(),
            mode: MODES[0].into(),
            base: false,
            ram_games: false,
            corners: std::array::from_fn(|_| "no".into()),
            swipes: std::array::from_fn(|_| "no".into()),
            calm: ["estudio", "juego", "stream"].map(String::from).into(),
            shut: vec![],
            kept: vec![],
            cut: Default::default(),
            pet_size: 2.0,
            weather_place: String::new(),
            weather_unit: "c".into(),
            feeds: vec![],
            remind: 10.0,
            wall: String::new(),
            wall_blur: 0.0,
            wall_light: 1.0,
            wall_color: 1.0,
            wall_tint: 0.0,
            wall_fit: "rellenar".into(),
            wall_dir: String::new(),
            wall_every: 0.0,
            live: String::new(),
            live_speed: 1.0,
            live_fps: 30.0,
            news: String::new(),
            live_force: 1.0,
            live_battery: true,
            glass: STYLES[0].1,
            glass_radius: 26.0,
            glass_settings: true,
            menu: true,
            menu_key: true,
            win_key: "menu".into(),
            menu_design: "mosaico".into(),
            menu_place: "dock".into(),
            menu_cols: 6.0,
            menu_rows: 3.0,
            menu_icon: 44.0,
            menu_plates: false,
            menu_recent: true,
            menu_apps: vec![],
            panel: true,
            panel_cols: "2".into(),
            panel_music: true,
            panel_quick: true,
            panel_notes: true,
            panel_calendar: true,
            tiles: TILES[..9].iter().map(|t| t.to_string()).collect(),
            lang: "auto".into(),
            update: true,
            pins: vec![],
        }
    }
}

impl Config {
    pub fn start_look(&self) -> crate::draw::StartLook {
        let color = if self.start_color == "acento" { Some(self.accent) } else { color(&self.start_color) };
        let shape = match &*self.start_shape { "windows" => crate::draw::Shape::Windows, "dockito" => crate::draw::Shape::Dockito, _ => crate::draw::Shape::Grid };
        crate::draw::StartLook { shape, color, tune: self.start_tune }
    }

    /// Lo que se le pide a Windows. Con el tema completo lo decide el estilo; lo elegido pieza por
    /// pieza no se toca, y vuelve al apagarlo.
    pub fn windows(&self) -> Self {
        let mut c = self.clone();
        if c.full {
            for (k, v) in [("punteros", "negro"), ("iconos_windows", "acento"), ("acento_windows", "si"), ("bordes_windows", "si"), ("sonidos", "suave"), ("bloqueo", "si"), ("terminal", "si")] {
                c.set(k, v);
            }
        }
        c
    }

    pub fn parse(text: &str) -> Self {
        // Un archivo sin idioma es de cuando la app solo hablaba español: no cambia por actualizarse.
        let mut c = Self { lang: "es".into(), ..Self::default() };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                c.set(k.trim(), v.trim());
            }
        }
        // De antes de que hubiera borde: el cristal de fábrica pasa al nuevo, y el que se retocó queda igual.
        if text.contains("cristal_desenfoque") && !text.contains("cristal_borde") {
            c.glass[4] = 0.0;
            if c.glass == STYLES[1].1 {
                c.glass = STYLES[0].1;
            }
        }
        // De antes del mosaico: el menú de fábrica pasa a él, y el que se retocó queda igual.
        let d = Self::default();
        let plain = (c.menu_cols, c.menu_rows, c.menu_icon, c.menu_plates) == (d.menu_cols, d.menu_rows, d.menu_icon, d.menu_plates);
        if c.menu_design == "panel" && plain && newer("0.59.0", &c.news) {
            c.menu_design = d.menu_design;
        }
        c
    }

    /// Un valor inválido se ignora y uno fuera de rango se recorta: un error
    /// de dedo en el archivo nunca debe dejar al usuario sin dock.
    pub fn set(&mut self, key: &str, v: &str) {
        fn num(dst: &mut f32, v: &str, min: f32, max: f32) {
            if let Some(n) = v.parse::<f32>().ok().filter(|n| n.is_finite()) {
                *dst = n.clamp(min, max);
            }
        }
        fn flag(dst: &mut bool, v: &str) {
            match v.to_lowercase().as_str() {
                "si" | "sí" | "true" | "1" => *dst = true,
                "no" | "false" | "0" => *dst = false,
                _ => {}
            }
        }
        match key {
            "tamano" => num(&mut self.size, v, 24.0, 96.0),
            "zoom" => num(&mut self.zoom, v, 1.0, 2.0),
            "opacidad" => num(&mut self.opacity, v, 0.05, 1.0),
            "redondeo" => num(&mut self.radius, v, 0.0, 60.0),
            "margen" => num(&mut self.margin, v, 0.0, 60.0),
            "espaciado" => num(&mut self.spacing, v, 0.0, 40.0),
            "posicion" => match v {
                "abajo" => self.edge = Edge::Bottom,
                "izquierda" => self.edge = Edge::Left,
                "derecha" => self.edge = Edge::Right,
                _ => {}
            },
            "tema" if ["auto", "claro", "oscuro"].contains(&v) => self.theme = v.into(),
            "color" => self.color = color(v),
            "desenfoque" => flag(&mut self.blur, v),
            "auto_ocultar" => flag(&mut self.auto_hide, v),
            "barra_oculta" => flag(&mut self.top_hide, v),
            "isla" => flag(&mut self.isle, v),
            "isla_camara" => flag(&mut self.isle_eyes, v),
            "isla_llamadas" => flag(&mut self.isle_calls, v),
            "isla_carga" => flag(&mut self.isle_charge, v),
            "isla_avisos" => flag(&mut self.isle_pops, v),
            "isla_letras" => flag(&mut self.isle_lyrics, v),
            "letra_fondo" => flag(&mut self.words_wall, v),
            "letra_estilos" if !v.is_empty() && v.split(',').all(|l| crate::poster::LOOKS.contains(&l.trim())) => self.words_looks = v.into(),
            "letra_detras" if ["colores", "caratula", "mio"].contains(&v) => self.words_back = v.into(),
            "modos_auto" => flag(&mut self.auto_modes, v),
            "latido" => flag(&mut self.beat, v),
            "ventana_flotante" => flag(&mut self.float, v),
            "resumen_semanal" => flag(&mut self.weekly, v),
            "resumen_visto" => self.week_seen = v.parse().unwrap_or(0),
            "atencion" => flag(&mut self.attention, v),
            "monitores" if ["seguir", "windows", "no"].contains(&v) => self.monitors = v.into(),
            "proyectar" => flag(&mut self.project, v),
            "acomodar" => flag(&mut self.arrange, v),
            "memorias" => flag(&mut self.usb, v),
            "portapapeles_tecla" => flag(&mut self.clips_key, v),
            "iconos_archivos" => flag(&mut self.file_icons, v),
            "emojis" => flag(&mut self.emojis, v),
            "iconos_reloj" => flag(&mut self.clock_icons, v),
            "finder_propiedades" => flag(&mut self.finder_props, v),
            "historial" => flag(&mut self.history, v),
            "descargas" => flag(&mut self.downloads, v),
            "tareas" => flag(&mut self.tasks, v),
            "finder_comprimidos" => flag(&mut self.finder_packed, v),
            "finder_doble" => flag(&mut self.finder_double, v),
            "finder_quien" => flag(&mut self.finder_who, v),
            "finder_copia_chica" => flag(&mut self.finder_few, v),
            "reservar_espacio" => flag(&mut self.reserve, v),
            "ocultar_barra_windows" => flag(&mut self.hide_taskbar, v),
            "etiquetas" => flag(&mut self.labels, v),
            "inicio" => flag(&mut self.start, v),
            "papelera" => flag(&mut self.trash, v),
            "reloj" => flag(&mut self.clock, v),
            "escritorio" => flag(&mut self.desktop, v),
            "animacion" if ["genie", "escala", "no"].contains(&v) => self.effect = v.into(),
            "barra_superior" if ["completa", "notch", "no"].contains(&v) => self.top = v.into(),
            "vista_previa" => flag(&mut self.look, v),
            "atajo_buscar" => flag(&mut self.search_key, v),
            "cambiar_apps" => flag(&mut self.switch, v),
            "deslizar_apps" => flag(&mut self.slide, v),
            "organizador" => flag(&mut self.stage, v),
            "finder" => flag(&mut self.finder, v),
            "finder_listo" => flag(&mut self.finder_ready, v),
            "finder_copia" => flag(&mut self.finder_copy, v),
            "finder_busca" => flag(&mut self.finder_find, v),
            "finder_ruta" => flag(&mut self.finder_path, v),
            "finder_directo" => flag(&mut self.finder_direct, v),
            "finder_fondo" => self.finder_wall = v.into(),
            "finder_fondo_fuerza" => num(&mut self.finder_wall_show, v, 0.1, 0.8),
            "finder_fondo_desenfoque" => num(&mut self.finder_wall_blur, v, 0.0, 60.0),
            "configuracion" => flag(&mut self.control, v),
            "acento" => self.accent = color(v).unwrap_or(self.accent),
            "iconos" if ["normal", "oscuro", "transparente", "tenido"].contains(&v) => self.skin = v.into(),
            "iconos_tinte" if ["acento", "fondo"].contains(&v) || color(v).is_some() => self.skin_tint = v.into(),
            "iconos_placa" => flag(&mut self.plate, v),
            "widgets" => {
                self.widgets.clear();
                for w in v.split(',').map(str::trim).filter(|w| WIDGETS.contains(w)) {
                    if !self.widgets.iter().any(|o| o == w) {
                        self.widgets.push(w.into());
                    }
                }
            }
            "mascotas" => {
                self.pets = PETS.iter().filter(|p| v.split(',').any(|w| w.trim() == **p)).map(|p| p.to_string()).collect();
            }
            "escritorio_widgets" => {
                self.boards.clear();
                for w in v.split(',') {
                    let mut p = w.split_whitespace();
                    let at = |p: &mut std::str::SplitWhitespace| p.next()?.parse::<f32>().ok().filter(|n| n.is_finite());
                    if let (Some(id), Some(x), Some(y)) = (p.next().filter(|w| BOARDS.contains(w)), at(&mut p), at(&mut p)) {
                        if !self.boards.iter().any(|b| b.0 == id) {
                            self.boards.push((id.into(), x, y));
                        }
                    }
                }
            }
            "recorte" => {
                let (list, of) = v.split_once('|').unwrap_or(("", ""));
                let one = |t: &str| {
                    let mut p = t.split_whitespace().map(|n| n.parse::<f32>().ok().filter(|n| (0.0..=1.0).contains(n)));
                    Some((p.next()??, p.next()??, p.next()?? > 0.5))
                };
                self.cut = (list.split(',').filter_map(one).collect(), of.trim().into());
            }
            "reloj_estilo" if ["lleno", "plantilla", "rieles", "alto"].contains(&v) => self.clock_style = v.into(),
            "escritorio_color" if ["cristal", "fondo", "caratula"].contains(&v) => self.board_tint = v.into(),
            "escritorio_tamano" => num(&mut self.board_size, v, 0.6, 1.4),
            "punteros" if ["windows", "negro", "blanco", "acento"].contains(&v) => self.cursors = v.into(),
            "punteros_tamano" => num(&mut self.cursor_size, v, 32.0, 96.0),
            "acento_windows" => flag(&mut self.win_accent, v),
            "bordes_windows" => flag(&mut self.win_borders, v),
            "iconos_windows" if ["windows", "azul", "acento", "oscuro"].contains(&v) => self.win_icons = v.into(),
            "sonidos" if ["windows", "suave", "nada"].contains(&v) => self.sounds = v.into(),
            "bloqueo" => flag(&mut self.lock_wall, v),
            "terminaciones" => flag(&mut self.endings, v),
            "explorador_compacto" => flag(&mut self.compact, v),
            "terminal" => flag(&mut self.terminal, v),
            "cursor_texto" => num(&mut self.caret, v, 1.0, 8.0),
            "salvapantallas" => num(&mut self.saver, v, 0.0, 30.0),
            "noche" => flag(&mut self.night, v),
            "avisos" if ["windows", "arriba", "abajo"].contains(&v) => self.toasts = v.into(),
            "volumen" => flag(&mut self.volume, v),
            "indicadores" => flag(&mut self.hints, v),
            "ventanas" => flag(&mut self.mission, v),
            "semaforo" => flag(&mut self.lights, v),
            "bienvenida" => flag(&mut self.welcome, v),
            "salvapantallas_widgets" => flag(&mut self.saver_cards, v),
            "semaforo_no" => self.unlit = v.split('|').map(str::trim).filter(|p| !p.is_empty()).map(Into::into).collect(),
            "clic_escritorio" => flag(&mut self.desk_menu, v),
            "tema_windows" => flag(&mut self.full, v),
            // Lo que cabe en el nombre de una fuente de Windows.
            "letra_windows" if !v.is_empty() && v.encode_utf16().count() < 32 => self.font = v.into(),
            "portapapeles" => flag(&mut self.clips, v),
            "captura" => flag(&mut self.snap, v),
            "vistas" => flag(&mut self.glance, v),
            "audifonos" => flag(&mut self.buds, v),
            "control_universal" => flag(&mut self.hands, v),
            "otro_lado" if ["derecha", "izquierda"].contains(&v) => self.hands_side = v.into(),
            "otro_copia" => flag(&mut self.hands_copy, v),
            "celular" => flag(&mut self.phone, v),
            "celular_pantalla" => flag(&mut self.phone_screen, v),
            "grabar_sonido" => flag(&mut self.rec_sound, v),
            "grabar_microfono" => flag(&mut self.rec_mic, v),
            "actividades" => flag(&mut self.jobs, v),
            "potenciador" => flag(&mut self.boost, v),
            "potenciador_volumen" => num(&mut self.boost_gain, v, 0.0, 12.0),
            "potenciador_graves" => num(&mut self.boost_bass, v, 0.0, 12.0),
            "potenciador_claridad" => num(&mut self.boost_clear, v, 0.0, 12.0),
            "potenciador_gusto" => {
                if let [a, b, c] = v.split(' ').collect::<Vec<_>>()[..] {
                    [("volumen", a), ("graves", b), ("claridad", c)].iter().for_each(|(k, v)| self.set(&format!("potenciador_{k}"), v));
                }
            }
            "mascotas_tamano" => num(&mut self.pet_size, v, 1.5, 3.0),
            "widgets_compactos" => flag(&mut self.widgets_small, v),
            "clima_lugar" if v.is_empty() || crate::widget::spot(v).is_some() => self.weather_place = v.into(),
            "clima_unidad" if ["c", "f"].contains(&v) => self.weather_unit = v.into(),
            "aviso_eventos" => num(&mut self.remind, v, 0.0, 60.0),
            "calendario" => {
                // El enlace va al final: puede llevar cualquier cosa.
                let mut p = v.splitn(3, '|').map(str::trim);
                if let (Some(rgb), Some(name), Some(url)) = (p.next().and_then(color), p.next(), p.next().filter(|u| u.starts_with("https://"))) {
                    self.feeds.push(Feed { rgb, name: name.into(), url: url.into() });
                }
            }
            "fondo" => self.wall = v.into(),
            "fondo_desenfoque" => num(&mut self.wall_blur, v, 0.0, 60.0),
            "fondo_luz" => num(&mut self.wall_light, v, 0.2, 1.4),
            "fondo_color" => num(&mut self.wall_color, v, 0.0, 2.0),
            "fondo_tinte" => num(&mut self.wall_tint, v, 0.0, 1.0),
            "fondo_ajuste" if ["rellenar", "ajustar", "centrar", "mosaico"].contains(&v) => self.wall_fit = v.into(),
            "fondo_carpeta" => self.wall_dir = v.into(),
            "fondo_cada" => num(&mut self.wall_every, v, 0.0, 1440.0),
            "vivo" => self.live = v.into(),
            "vivo_velocidad" => num(&mut self.live_speed, v, 0.25, 2.0),
            "novedades" => self.news = v.into(),
            "modo" if MODES.contains(&v) => self.mode = v.into(),
            "esquinas" => moves(&mut self.corners, v),
            "gestos" => moves(&mut self.swipes, v),
            "modo_sin_avisos" => self.calm = MODES.iter().filter(|m| v.split(',').any(|v| v.trim() == **m)).map(|m| m.to_string()).collect(),
            "modo_cierra" => {
                if let Some((m, app)) = v.split_once('|').filter(|p| MODES.contains(&p.0.trim())) {
                    self.shut.push((m.trim().into(), app.trim().into()));
                }
            }
            "modo_guarda" => {
                if let Some((m, (k, v))) = v.split_once('|').and_then(|(m, r)| Some((m.trim(), r.split_once('=')?))).filter(|p| MODES.contains(&p.0) || p.0 == BASE) {
                    self.kept.push([m.into(), k.trim().into(), v.trim().into()]);
                }
            }
            "windows_base" => flag(&mut self.base, v),
            "ram_juegos" => flag(&mut self.ram_games, v),
            "vivo_fuerza" => num(&mut self.live_force, v, 0.25, 2.0),
            "vivo_cuadros" => num(&mut self.live_fps, v, 15.0, 60.0),
            "vivo_bateria" => flag(&mut self.live_battery, v),
            "cristal" => self.glass = STYLES.iter().find(|s| s.0 == v).map_or(self.glass, |s| s.1),
            "cristal_desenfoque" => num(&mut self.glass[0], v, 0.0, 60.0),
            "cristal_color" => num(&mut self.glass[1], v, 0.0, 1.0),
            "cristal_refraccion" => num(&mut self.glass[2], v, 0.0, 60.0),
            "cristal_brillo" => num(&mut self.glass[3], v, 0.0, 1.0),
            "cristal_borde" => num(&mut self.glass[4], v, 0.0, 3.0),
            "cristal_redondeo" => num(&mut self.glass_radius, v, 0.0, 40.0),
            "cristal_ajustes" => flag(&mut self.glass_settings, v),
            "menu" => flag(&mut self.menu, v),
            "inicio_dibujo" if ["cuadricula", "windows", "dockito"].contains(&v) => self.start_shape = v.into(),
            "inicio_color" if ["normal", "acento"].contains(&v) || color(v).is_some() => self.start_color = v.into(),
            "inicio_tono" => num(&mut self.start_tune[0], v, -180.0, 180.0),
            "inicio_saturacion" => num(&mut self.start_tune[1], v, 0.0, 2.0),
            "inicio_brillo" => num(&mut self.start_tune[2], v, 0.3, 1.7),
            "inicio_opacidad" => num(&mut self.start_tune[3], v, 0.2, 1.0),
            "inicio_tamano" => num(&mut self.start_tune[4], v, 0.5, 1.1),
            "menu_tecla" => flag(&mut self.menu_key, v),
            "tecla_saca" if ["menu", "dock"].contains(&v) => self.win_key = v.into(),
            "menu_diseno" if ["mosaico", "panel", "tarjetas", "apps"].contains(&v) => self.menu_design = v.into(),
            "menu_lugar" if ["dock", "centro", "esquina"].contains(&v) => self.menu_place = v.into(),
            "menu_columnas" => num(&mut self.menu_cols, v, 4.0, 9.0),
            "menu_filas" => num(&mut self.menu_rows, v, 1.0, 5.0),
            "menu_iconos" => num(&mut self.menu_icon, v, 28.0, 72.0),
            "menu_fichas" => flag(&mut self.menu_plates, v),
            "menu_recientes" => flag(&mut self.menu_recent, v),
            "menu_app" if !v.is_empty() => self.menu_apps.push(v.into()),
            "panel" => flag(&mut self.panel, v),
            "panel_columnas" if ["1", "2"].contains(&v) => self.panel_cols = v.into(),
            "panel_musica" => flag(&mut self.panel_music, v),
            "panel_accesos" => flag(&mut self.panel_quick, v),
            "panel_notificaciones" => flag(&mut self.panel_notes, v),
            "panel_calendario" => flag(&mut self.panel_calendar, v),
            "panel_botones" => self.tiles = TILES.iter().filter(|t| v.split(',').any(|v| v.trim() == **t)).map(|t| t.to_string()).collect(),
            "idioma" if ["auto", "es", "en"].contains(&v) => self.lang = v.into(),
            // Así se llamaba cuando solo era del manual (0.10.0).
            "idioma_manual" if ["es", "en"].contains(&v) => self.lang = v.into(),
            "actualizar" => flag(&mut self.update, v),
            "app" if !v.is_empty() => {
                // `|` no puede aparecer en una ruta de Windows.
                let (path, icon) = match v.split_once('|') {
                    Some((p, i)) => (p.trim(), Some(i.trim().to_string())),
                    None => (v, None),
                };
                self.pins.push(Pin { path: path.into(), icon });
            }
            _ => {}
        }
    }

    /// Lo que es de cada modo: las apps del dock y el fondo.
    fn mine(&self) -> Vec<(String, String)> {
        let own = |k: &str| k == "app" || k.starts_with("vivo") || k.starts_with("fondo");
        self.dump().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|p| own(&p.0)).collect()
    }

    /// Guarda el dock y el fondo del modo que se deja, y pone los del otro. La primera vez que se
    /// entra a uno son los de ahora; en Juego, con el fondo quieto. Devuelve si cambió el fondo.
    pub fn enter(&mut self, mode: &str) -> bool {
        let now = self.mine();
        self.kept.retain(|k| k[0] != self.mode);
        self.kept.extend(now.iter().map(|(k, v)| [self.mode.clone(), k.clone(), v.clone()]));
        let next: Vec<_> = self.kept.iter().filter(|k| k[0] == mode).cloned().collect();
        self.mode = mode.into();
        if next.is_empty() && mode == "juego" {
            self.live.clear();
        }
        if !next.is_empty() {
            self.pins.clear();
        }
        next.iter().for_each(|k| self.set(&k[1], &k[2]));
        let walls = |l: Vec<(String, String)>| l.into_iter().filter(|p| p.0.starts_with("fondo")).collect::<Vec<_>>();
        walls(now) != walls(self.mine())
    }

    /// Le devuelve a Windows su cara, o vuelve a poner la de Dockito tal como estaba.
    pub fn plain(&mut self, on: bool) {
        if self.base == on {
            return;
        }
        self.base = on;
        if on {
            self.kept.retain(|k| k[0] != BASE);
            self.kept.extend(FACE.map(|(k, _)| [BASE.into(), k.into(), self.get(k)]));
            FACE.iter().for_each(|(k, v)| self.set(k, v));
        } else {
            let (was, rest) = std::mem::take(&mut self.kept).into_iter().partition::<Vec<_>, _>(|k| k[0] == BASE);
            self.kept = rest;
            was.iter().for_each(|k| self.set(&k[1], &k[2]));
        }
    }

    /// Cuánto tapan el dock y la barra de arriba, de color `bg`: con borde de luz dejan ver más, como los
    /// paneles. Con letra oscura no, que detrás suele haber algo oscuro.
    pub fn bar(&self, bg: u32) -> f32 {
        let dark = crate::draw::ink(bg) > 0x808080;
        self.opacity * if dark { 1.0 - 0.33 * self.glass[4].min(1.0) } else { 1.0 }
    }

    /// Valor actual de una clave, tal como se escribe en el archivo.
    pub fn get(&self, key: &str) -> String {
        if key == "cristal" {
            // No se guarda: es cualquiera de los estilos, mientras no se retoque.
            return STYLES.iter().find(|s| s.1 == self.glass).map_or("", |s| s.0).into();
        }
        if key == "potenciador_gusto" {
            return format!("{} {} {}", self.boost_gain, self.boost_bass, self.boost_clear);
        }
        let dump = self.dump();
        dump.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(" = ")).unwrap_or_default().into()
    }

    pub fn dump(&self) -> String {
        let b = |v: bool| if v { "si" } else { "no" };
        let edge = match self.edge {
            Edge::Bottom => "abajo",
            Edge::Left => "izquierda",
            Edge::Right => "derecha",
        };
        let color = self.color.map(|c| format!("#{c:06x}")).unwrap_or_default();
        let mut s = format!(
            "# Dockito. Los cambios se aplican solos al guardar.\n\
             # Lo normal es usar la ventana de ajustes, que reescribe este archivo.\n\n\
             # Iconos en px (24-96) y cuánto crecen bajo el mouse (1.0 = nada, 2.0 = doble)\n\
             tamano = {}\nzoom = {}\nespaciado = {}\n\n\
             # abajo | izquierda | derecha\nposicion = {edge}\n\n\
             # auto | claro | oscuro. color es opcional y manda sobre el tema: #1e1e2e\n\
             tema = {}\ncolor = {color}\nopacidad = {}\nredondeo = {}\n\
             # Separación con el borde de la pantalla\nmargen = {}\n\
             # Vidrio esmerilado detrás de la barra (experimental)\ndesenfoque = {}\n\n\
             auto_ocultar = {}\n\
             # Que las ventanas maximizadas no queden debajo del dock\nreservar_espacio = {}\n\
             ocultar_barra_windows = {}\n\n\
             etiquetas = {}\ninicio = {}\npapelera = {}\nreloj = {}\n\
             # Botón para ver el escritorio, en la esquina inferior derecha\nescritorio = {}\n\n\
             # Al minimizar: genie | escala | no\nanimacion = {}\n\
             # Barra de arriba con notch para la música: completa | notch | no\nbarra_superior = {}\n\
             # Alt + Espacio abre la búsqueda\natajo_buscar = {}\n\
             # Espacio muestra el archivo elegido sin abrirlo\nvista_previa = {}\n\
             # Alt + Tab con una fila de iconos, como en macOS\ncambiar_apps = {}\ndeslizar_apps = {}\n\
             # La app que usas en el centro y las demás en pequeño a un lado, como Stage Manager\norganizador = {}\n\
             # Las carpetas se abren en una ventana estilo Finder. Con una ya lista, copia rápida y búsqueda rápida\nfinder = {}\nfinder_listo = {}\nfinder_copia = {}\nfinder_busca = {}\nfinder_directo = {}\nfinder_ruta = {}\n\
             # Foto detrás de Finder: vacío, escritorio o la ruta. Cuánto se ve (0.1-0.8) y desenfoque (0-60)\n\
             finder_fondo = {}\nfinder_fondo_fuerza = {}\nfinder_fondo_desenfoque = {}\n\
             # La Configuración de Windows, en la ventana de ajustes\nconfiguracion = {}\n\
             # Color de lo que está elegido o encendido\nacento = #{:06x}\n\n\
             # Iconos: normal | oscuro | transparente | tenido. iconos_tinte: acento | fondo | #rrggbb\n\
             iconos = {}\niconos_tinte = {}\niconos_placa = {}\n\n\
             # Widgets del dock, en orden: calendario, clima, sistema, tiempo, musica, bateria\n\
             widgets = {}\nwidgets_compactos = {}\nclima_lugar = {}\nclima_unidad = {}\n\
             # gato, perro, conejo, pato, dino, fantasma, buho, pinguino, capibara, rana, zorro, panda\nmascotas = {}\nmascotas_tamano = {}\n\
             # Sueltos en el escritorio, con su lugar: reloj 40 60, musica 40 190. Color: cristal | fondo | caratula\n\
             escritorio_widgets = {}\nescritorio_color = {}\nreloj_estilo = {}\nescritorio_tamano = {}\n\
             punteros = {}\npunteros_tamano = {}\nacento_windows = {}\nbordes_windows = {}\niconos_windows = {}\nsonidos = {}\nbloqueo = {}\nterminaciones = {}\nexplorador_compacto = {}\nterminal = {}\ncursor_texto = {}\nsalvapantallas = {}\nnoche = {}\nvolumen = {}\nportapapeles = {}\ncaptura = {}\nvistas = {}\naudifonos = {}\ngrabar_sonido = {}\ngrabar_microfono = {}\nactividades = {}\npotenciador = {}\npotenciador_volumen = {}\npotenciador_graves = {}\npotenciador_claridad = {}\navisos = {}\nrecorte = {} | {}\n\
             # Minutos antes de cada evento; 0 = sin aviso\naviso_eventos = {}\n\n\
             # Fondo de pantalla: la imagen original y sus efectos\n\
             fondo = {}\nfondo_desenfoque = {}\nfondo_luz = {}\nfondo_color = {}\nfondo_tinte = {}\n\
             # rellenar | ajustar | centrar | mosaico. fondo_cada: minutos para cambiarlo solo; 0 = nunca\n\
             fondo_ajuste = {}\nfondo_carpeta = {}\nfondo_cada = {}\n\
             # En movimiento: una escena con sus colores, la ruta de un video, o un efecto sobre la foto\n\
             # de arriba: foto relieve | camara | brisa | agua | goteo | nieve | luces | niebla. Vacío = quieto\n\
             vivo = {}\nvivo_velocidad = {}\nvivo_fuerza = {}\nvivo_cuadros = {}\nvivo_bateria = {}\n\n\
             # Cristal de los paneles: desenfoque (0-60), color (0-1), refracción del borde (0-60),\n\
             # brillo (0-1) y esquinas (0-40)\n\
             cristal_desenfoque = {}\ncristal_color = {}\ncristal_refraccion = {}\ncristal_brillo = {}\n\
             # La línea de luz del borde, en píxeles (0-3)\ncristal_borde = {}\n\
             cristal_redondeo = {}\ncristal_ajustes = {}\n\n\
             # Menú Inicio propio. menu_diseno: mosaico | panel | tarjetas | apps. menu_lugar: dock | centro | esquina\n\
             menu = {}\nmenu_tecla = {}\n# Con el dock escondido, la tecla Windows saca: menu (con el dock) | dock (solo)\ntecla_saca = {}\nmenu_diseno = {}\nmenu_lugar = {}\nmenu_columnas = {}\nmenu_filas = {}\n\
             menu_iconos = {}\nmenu_fichas = {}\nmenu_recientes = {}\n\
             inicio_dibujo = {}\ninicio_color = {}\ninicio_tono = {}\ninicio_saturacion = {}\ninicio_brillo = {}\ninicio_opacidad = {}\ninicio_tamano = {}\n\n\
             # Panel de notificaciones propio\n\
             panel = {}\npanel_columnas = {}\npanel_musica = {}\npanel_accesos = {}\npanel_notificaciones = {}\n\
             panel_calendario = {}\npanel_botones = {}\n\n\
             # Idioma: auto (el de Windows) | es | en\nidioma = {}\nactualizar = {}\n\
             # La última versión de la que ya viste las novedades\nnovedades = {}\n\n\
             # Apps fijadas, en orden. Icono propio opcional: app = C:\\ruta\\app.exe | C:\\iconos\\app.png\n",
            self.size, self.zoom, self.spacing, self.theme, self.opacity, self.radius, self.margin,
            b(self.blur), b(self.auto_hide), b(self.reserve), b(self.hide_taskbar),
            b(self.labels), b(self.start), b(self.trash), b(self.clock), b(self.desktop),
            self.effect, self.top, b(self.search_key), b(self.look), b(self.switch), b(self.slide), b(self.stage), b(self.finder), b(self.finder_ready), b(self.finder_copy), b(self.finder_find), b(self.finder_direct), b(self.finder_path), self.finder_wall, self.finder_wall_show, self.finder_wall_blur, b(self.control),
            self.accent, self.skin, self.skin_tint, b(self.plate),
            self.widgets.join(","), b(self.widgets_small), self.weather_place, self.weather_unit, self.pets.join(","), self.pet_size,
            self.boards.iter().map(|b| format!("{} {} {}", b.0, b.1, b.2)).collect::<Vec<_>>().join(", "), self.board_tint, self.clock_style, self.board_size,
            self.cursors, self.cursor_size, b(self.win_accent), b(self.win_borders), self.win_icons, self.sounds, b(self.lock_wall), b(self.endings), b(self.compact), b(self.terminal), self.caret, self.saver, b(self.night), b(self.volume), b(self.clips), b(self.snap), b(self.glance), b(self.buds), b(self.rec_sound), b(self.rec_mic), b(self.jobs), b(self.boost), self.boost_gain, self.boost_bass, self.boost_clear, self.toasts,
            self.cut.0.iter().map(|t| format!("{:.3} {:.3} {}", t.0, t.1, t.2 as u8)).collect::<Vec<_>>().join(", "), self.cut.1, self.remind,
            self.wall, self.wall_blur, self.wall_light, self.wall_color, self.wall_tint, self.wall_fit, self.wall_dir, self.wall_every,
            self.live, self.live_speed, self.live_force, self.live_fps, b(self.live_battery),
            self.glass[0], self.glass[1], self.glass[2], self.glass[3], self.glass[4], self.glass_radius, b(self.glass_settings),
            b(self.menu), b(self.menu_key), self.win_key, self.menu_design, self.menu_place, self.menu_cols, self.menu_rows, self.menu_icon, b(self.menu_plates), b(self.menu_recent),
            self.start_shape, self.start_color, self.start_tune[0], self.start_tune[1], self.start_tune[2], self.start_tune[3], self.start_tune[4],
            b(self.panel), self.panel_cols, b(self.panel_music), b(self.panel_quick), b(self.panel_notes), b(self.panel_calendar), self.tiles.join(","),
            self.lang, b(self.update), self.news,
        );
        s += &format!("# Modos: normal | estudio | trabajo | juego | stream. Cada uno recuerda su dock y su fondo\nmodo = {}\nmodo_sin_avisos = {}\n", self.mode, self.calm.join(","));
        s += &format!("# Esquinas: arriba izquierda, arriba derecha, abajo izquierda, abajo derecha. Gestos de tres dedos: arriba, abajo, izquierda, derecha, toque\n# {}\nesquinas = {}\ngestos = {}\n", MOVES.join(" | "), self.corners.join(","), self.swipes.join(","));
        s += &format!("# El mismo mouse y teclado para otro PC. otro_lado: derecha | izquierda\ncontrol_universal = {}\notro_lado = {}\notro_copia = {}\n# Control remoto desde el celular\ncelular = {}\ncelular_pantalla = {}\n", b(self.hands), self.hands_side, b(self.hands_copy), b(self.phone), b(self.phone_screen));
        s += &format!("# Todo Windows según el estilo puesto, y la letra de sus menús y ventanas (windows = la suya)\ntema_windows = {}\nletra_windows = {}\n# Brillo y Bloq Mayús de cristal, y el clic derecho del escritorio\nindicadores = {}\nclic_escritorio = {}\n# Todas las ventanas a la vez con Windows + Tab\nventanas = {}\n# Los botones de las ventanas como los del Mac, y las apps que se quedan con los suyos, separadas por |\nsemaforo = {}\nsemaforo_no = {}\n# Un saludo al entrar y al desbloquear; clima, evento y batería en el salvapantallas\nbienvenida = {}\nsalvapantallas_widgets = {}\n# La barra de arriba sale al llevar el mouse al borde; el notch se queda siempre\nbarra_oculta = {}\n# El notch como una isla que flota, con rebote y dos burbujas\nisla = {}\n# Junto al notch: un punto verde con la cámara en uso y naranja con el micrófono\nisla_camara = {}\n# Las llamadas de Discord, Teams y WhatsApp en el notch: su tiempo, y silenciar el micrófono\nisla_llamadas = {}\n# Al conectar el cargador, el notch se estira un momento con el rayo y la carga\nisla_carga = {}\n# Con la isla, los avisos, las descargas terminadas y el temporizador saltan en ella\nisla_avisos = {}\n# El verso de la canción en el notch, sincronizado; la letra la da LRCLIB, que solo recibe el título y el artista\nisla_letras = {}\n# Cambiar solo de modo: Juego al abrir Steam o un juego, Estudio con Word, y Normal a las diez de la noche\nmodos_auto = {}\n# El dock y el notch laten con la música que suena\nlatido = {}\n# En el clic derecho de una app del dock, «Ventana flotante»: en pequeño, viva y siempre encima\nventana_flotante = {}\n# Los domingos, la tarjeta de tu semana: tiempo en pantalla y apps más usadas; se queda en el PC\nresumen_semanal = {}\nresumen_visto = {}\n", b(self.full), self.font, b(self.hints), b(self.desk_menu), b(self.mission), b(self.lights), self.unlit.join("|"), b(self.welcome), b(self.saver_cards), b(self.top_hide), b(self.isle), b(self.isle_eyes), b(self.isle_calls), b(self.isle_charge), b(self.isle_pops), b(self.isle_lyrics), b(self.auto_modes), b(self.beat), b(self.float), b(self.weekly), self.week_seen);
        s += &format!("# Windows con su propia cara, y lo útil de Dockito. Al abrir un juego, dejarle libre la memoria\nwindows_base = {}\nram_juegos = {}\n", b(self.base), b(self.ram_games));
        s += &format!("# El icono de una app que te llama salta en el dock, y su punto queda rojo hasta que vayas\natencion = {}\n", b(self.attention));
        s += &format!("# En los demás monitores: seguir (el dock va al llevar el mouse a su borde) | windows (la barra de Windows) | no\nmonitores = {}\n", self.monitors);
        s += &format!("# Windows + P: elegir la pantalla en un panel de cristal\nproyectar = {}\n", b(self.project));
        s += &format!("# Windows + Z: mitades, cuartos y demás para la ventana de delante\nacomodar = {}\n", b(self.arrange));
        s += &format!("# tarjeta al conectar una memoria USB, con su boton para expulsarla\nmemorias = {}\n", b(self.usb));
        s += &format!("# Windows + V abre el notch en lo copiado\nportapapeles_tecla = {}\n", b(self.clips_key));
        s += &format!("# iconos propios para PDF, Word, ZIP y demas; al apagarlo vuelven los de antes\niconos_archivos = {}\n", b(self.file_icons));
        s += &format!("# Windows + punto: emojis en un panel propio\nemojis = {}\n", b(self.emojis));
        s += &format!("# boton para los iconos que Windows pone junto al reloj\niconos_reloj = {}\n", b(self.clock_icons));
        s += &format!("# Propiedades propias en Finder\nfinder_propiedades = {}\n", b(self.finder_props));
        s += &format!("# El clic derecho dice que app esta usando un archivo\nfinder_quien = {}\n", b(self.finder_who));
        s += &format!("# Dos carpetas en una ventana de Finder\nfinder_doble = {}\n", b(self.finder_double));
        s += &format!("# RAR, 7z y TAR se abren como carpetas en Finder\nfinder_comprimidos = {}\n", b(self.finder_packed));
        s += &format!("# Gestor de descargas: pegar un enlace en la búsqueda ofrece bajarlo\ndescargas = {}\n", b(self.downloads));
        s += &format!("# Ctrl + Mayus + Esc abre el Administrador de tareas de Dockito\ntareas = {}\n", b(self.tasks));
        s += &format!("# Guardar 30 dias de lo que gasto el PC, solo aqui\nhistorial = {}\n", b(self.history));
        s += &format!("# Copiar pocos archivos con el avance en Finder; Ctrl + Z no lo deshace, su boton si\nfinder_copia_chica = {}\n", b(self.finder_few));
        s += &format!("# La letra de la cancion como fondo de pantalla, mientras suena. Un estilo por monitor: {}\n# Detras: colores (de la caratula) | caratula | mio (el fondo de siempre)\nletra_fondo = {}\nletra_estilos = {}\nletra_detras = {}\n", crate::poster::LOOKS.join(" | "), b(self.words_wall), self.words_looks, self.words_back);
        for (m, app) in &self.shut {
            s += &format!("modo_cierra = {m} | {app}\n");
        }
        for [m, k, v] in &self.kept {
            s += &format!("modo_guarda = {m} | {k} = {v}\n");
        }
        for f in &self.feeds {
            s += &format!("calendario = #{:06x} | {} | {}\n", f.rgb, f.name, f.url);
        }
        for p in &self.menu_apps {
            s += &format!("menu_app = {p}\n");
        }
        for p in &self.pins {
            s += &match &p.icon {
                Some(i) => format!("app = {} | {i}\n", p.path),
                None => format!("app = {}\n", p.path),
            };
        }
        s
    }
}

/// Si la versión publicada `new` es posterior a `current`. Solo acepta `n.n.n`:
/// el texto viene de internet y acaba en una dirección de descarga.
pub fn newer(new: &str, current: &str) -> bool {
    let parse = |v: &str| {
        let n: Vec<u32> = v.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
        (n.len() == 3 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.')).then_some(n)
    };
    parse(new).is_some_and(|n| Some(n) > parse(current))
}

/// Una acción por cada puesto; lo que no se conoce es no hacer nada.
fn moves(all: &mut [String], v: &str) {
    let mut said = v.split(',').map(str::trim);
    all.iter_mut().for_each(|m| *m = said.next().filter(|s| MOVES.contains(s)).unwrap_or("no").into());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ninguna versión sale sin poner al día el documento del proyecto.
    #[test]
    fn documented() {
        let doc = include_str!("../docs/DOCKITO.md");
        assert!(doc.contains(concat!("Estado a la versión **", env!("CARGO_PKG_VERSION"), "**")), "falta poner al día docs/DOCKITO.md");
    }

    #[test]
    fn roundtrip() {
        let mut c = Config { edge: Edge::Left, color: Some(0x00ff10), blur: true, ..Default::default() };
        c.set("app", r"C:\a b\x.exe | C:\i.png");
        c.set("app", r"shell:AppsFolder\Foo_1!App");
        assert_eq!(Config::parse(&c.dump()), c);
        for (k, v) in [("posicion", "izquierda"), ("color", "#00ff10"), ("desenfoque", "si"), ("tamano", "48"), ("nada", "")] {
            assert_eq!(c.get(k), v);
        }
        for (k, v) in [("cristal", "esmerilado"), ("panel_botones", "zona,wifi,nada"), ("menu_app", r"C:\x.lnk"), ("acento", "#ff0000"), ("acento", "rojo"), ("iconos", "tenido"), ("iconos_tinte", "#00ff00"), ("iconos_tinte", "azul"), ("widgets", "clima, nada,calendario,clima"), ("clima_lugar", "4.61,-74.08 Bogotá D.C."), ("clima_lugar", "x"), ("recorte", r"0.5 0.25 1, 2 1 1, 0.1 0.2 0 | C:\a.jpg"), ("escritorio_widgets", "reloj 40 60.5, nada 1 2, musica 3, reloj 1 1, disco 8 9"), ("calendario", "#ff0000 | Trabajo | https://x.com/a|b.ics"), ("calendario", "#ff0000 | Malo | file:///c:/x"), ("inicio_color", "rojo"), ("inicio_dibujo", "windows"), ("inicio_tono", "-40"), ("reloj_estilo", "alto"), ("isla", "si"), ("isla_camara", "no"), ("isla_llamadas", "no"), ("isla_carga", "no"), ("isla_avisos", "no"), ("isla_letras", "si"), ("modos_auto", "si"), ("latido", "si"), ("ventana_flotante", "no"), ("resumen_semanal", "no"), ("atencion", "no"), ("monitores", "windows"), ("monitores", "otro"), ("proyectar", "no"), ("acomodar", "no"), ("memorias", "no"), ("portapapeles_tecla", "no"), ("iconos_archivos", "si"), ("emojis", "no"), ("iconos_reloj", "no"), ("finder_propiedades", "no"), ("finder_quien", "no"), ("finder_doble", "no"), ("finder_comprimidos", "no"), ("descargas", "no"), ("tareas", "no"), ("historial", "si"), ("finder_copia_chica", "si"), ("resumen_visto", "20821")] {
            c.set(k, v);
        }
        assert_eq!((c.get("cristal").as_str(), c.get("cristal_desenfoque").as_str(), c.get("panel_botones").as_str(), c.accent), ("esmerilado", "40", "wifi,zona", 0xff0000));
        assert!(c.isle && c.get("isla") == "si" && !c.isle_eyes && c.get("isla_camara") == "no" && !c.isle_calls && !c.isle_charge && !c.isle_pops && c.isle_lyrics && c.auto_modes && c.beat && !c.float && !c.weekly && c.week_seen == 20821);
        for (k, v) in [("letra_fondo", "si"), ("letra_estilos", "tunel,cartel"), ("letra_estilos", "tunel,otro"), ("letra_detras", "mio"), ("letra_detras", "x")] {
            c.set(k, v);
        }
        assert!(c.words_wall && c.words_looks == "tunel,cartel" && c.words_back == "mio");
        assert_eq!(Config::parse(&c.dump()), c);
        assert_eq!(c.cut, (vec![(0.5, 0.25, true), (0.1, 0.2, false)], r"C:\a.jpg".to_string()));
        assert_eq!(c.boards, [("reloj".to_string(), 40.0, 60.5), ("disco".into(), 8.0, 9.0)]);
        assert_eq!((c.skin.as_str(), c.skin_tint.as_str(), c.widgets.join(","), c.weather_place.as_str()), ("tenido", "#00ff00", "clima,calendario".into(), "4.61,-74.08 Bogotá D.C."));
        assert_eq!(c.feeds, [Feed { rgb: 0xff0000, name: "Trabajo".into(), url: "https://x.com/a|b.ics".into() }]);
        // Una configuración de antes: la de fábrica estrena cristal, la retocada no cambia.
        let old = "cristal_desenfoque = 10\ncristal_color = 0.2\ncristal_refraccion = 36\ncristal_brillo = 0.8";
        assert_eq!(Config::parse(old).get("cristal"), "nitido");
        let kept = Config::parse(&old.replace("0.2", "0.35"));
        assert_eq!(kept.glass, [10.0, 0.35, 36.0, 0.8, 0.0]);
        assert_eq!(Config::parse(&format!("{old}\ncristal_borde = 0")).get("cristal"), "liquido");
        // Y el menú, igual.
        let menu = |t: &str| Config::parse(t).menu_design;
        assert_eq!(menu("menu_diseno = panel\nnovedades = 0.58.0"), "mosaico");
        assert_eq!(menu("menu_diseno = panel\nmenu_columnas = 7\nnovedades = 0.58.0"), "panel");
        assert_eq!(menu("menu_diseno = panel\nnovedades = 0.59.0"), "panel");
        c.set("cristal_color", "0.3");
        assert_eq!(c.get("cristal"), "");
        assert_eq!(c.pins[0].icon.as_deref(), Some(r"C:\i.png"));
    }

    #[test]
    fn modes_by_themselves() {
        let mut a = Auto::default();
        let mut mode = "trabajo".to_string();
        let go = |a: &mut Auto, mode: &mut String, now: &[&'static str], minute| {
            let to = a.step(mode, now.to_vec(), minute);
            if let Some(m) = &to {
                *mode = m.clone();
            }
            to
        };
        assert_eq!(go(&mut a, &mut mode, &[], 600), None);
        assert_eq!(go(&mut a, &mut mode, &["estudio"], 601).as_deref(), Some("estudio"), "abrió Word");
        assert_eq!(go(&mut a, &mut mode, &["estudio"], 602), None, "sigue abierto: no insiste");
        assert_eq!(go(&mut a, &mut mode, &["juego", "estudio"], 603).as_deref(), Some("juego"), "abrió Steam");
        assert_eq!(go(&mut a, &mut mode, &["estudio"], 604).as_deref(), Some("estudio"), "cerró Steam, Word sigue");
        assert_eq!(go(&mut a, &mut mode, &[], 605).as_deref(), Some("trabajo"), "vuelve al de antes");
        // Un cambio a mano manda: al cerrarse Word no vuelve a nada.
        go(&mut a, &mut mode, &["estudio"], 606);
        mode = "stream".into();
        assert_eq!(go(&mut a, &mut mode, &[], 607), None);
        // Las diez de la noche: una vez, al llegar.
        assert_eq!(go(&mut a, &mut mode, &[], NIGHT).as_deref(), Some("normal"));
        mode = "juego".into();
        assert_eq!(go(&mut a, &mut mode, &[], NIGHT + 1), None);
        assert_eq!(go(&mut a, &mut mode, &[], 0), None, "y no a medianoche");
    }

    #[test]
    fn full_theme_lends() {
        let mut c = Config::parse("punteros = blanco\nsonidos = nada\ntema_windows = si\nletra_windows = Trebuchet MS");
        assert_eq!((c.windows().cursors.as_str(), c.windows().win_borders, c.windows().font.as_str()), ("negro", true, "Trebuchet MS"));
        // Ni se guarda ni se pierde nada del usuario.
        assert_eq!((c.get("punteros"), c.get("sonidos"), Config::parse(&c.dump())), ("blanco".into(), "nada".into(), c.clone()));
        c.full = false;
        assert_eq!(c.windows(), c);
    }

    #[test]
    fn modes_remember() {
        let mut c = Config::parse("app = C:\\a.exe | C:\\i.png\nfondo = C:\\uno=1.jpg\nvivo = mar");
        assert!(!c.enter("juego") && c.live.is_empty() && c.pins.len() == 1);
        c.set("app", r"C:\b.exe");
        c.set("fondo", r"C:\dos.jpg");
        c.set("modo_cierra", r"juego | C:\x.exe");
        c.set("modo_cierra", r"nada | C:\y.exe");
        let mut c = Config::parse(&c.dump());
        assert!(c.enter("normal"));
        assert_eq!((c.wall.as_str(), c.live.as_str(), c.pins.len(), c.pins[0].icon.as_deref()), (r"C:\uno=1.jpg", "mar", 1, Some(r"C:\i.png")));
        assert_eq!(Config::parse(&c.dump()), c);
        assert!(c.enter("juego"));
        assert_eq!((c.wall.as_str(), c.pins.len(), c.shut.len()), (r"C:\dos.jpg", 2, 1));
    }

    #[test]
    fn plain_windows_goes_back() {
        // Todo distinto de como queda con el Windows base, para ver que nada se pierde.
        let mut c = Config::parse("barra_superior = completa\norganizador = si\nfinder = si\nmascotas = buho,gato\nescritorio_widgets = reloj 40 60, musica 40 190\nwidgets = clima\navisos = arriba\nletra_windows = Inter\nsalvapantallas = 5\npotenciador = si\napp = C:\\a.exe");
        let before = c.clone();
        c.plain(true);
        FACE.iter().for_each(|(k, v)| assert_eq!(c.get(k), *v, "{k}"));
        assert!(c.base && c.boost && c.pins.len() == 1);
        // Aguanta guardarse, pulsarlo dos veces, cambiar de modo y tocar algo útil.
        let mut c = Config::parse(&c.dump());
        c.plain(true);
        c.enter("juego");
        c.enter("normal");
        c.set("potenciador", "no");
        c.plain(false);
        assert!(!c.kept.iter().any(|k| k[0] == BASE));
        (c.boost, c.kept) = (true, vec![]);
        assert_eq!(c.dump(), before.dump());
    }

    #[test]
    fn versions() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.9.9"));
        for v in ["0.3.0", "0.2.9", "", "0.4", "9.9.9/../x", "+9.0.0", "<html>"] {
            assert!(!newer(v, "0.3.0"), "{v}");
        }
    }

    #[test]
    fn bad_values_are_harmless() {
        let c = Config::parse("\u{feff}tamano = 9999\nzoom = NaN\ntema = rosa\nbasura\nreloj = quizas\ncolor = #12");
        assert_eq!(c, Config { size: 96.0, lang: "es".into(), ..Default::default() });
        assert_eq!(["idioma = auto", "idioma_manual = en", "idioma_manual = auto", "idioma = fr"].map(|t| Config::parse(t).lang), ["auto", "en", "es", "es"]);
    }
}
