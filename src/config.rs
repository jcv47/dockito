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

/// Estilos de cristal: desenfoque, color, refracción y brillo.
const STYLES: [(&str, [f32; 4]); 3] = [("liquido", [10.0, 0.2, 36.0, 0.8]), ("esmerilado", [40.0, 0.5, 14.0, 0.5]), ("solido", [0.0, 1.0, 0.0, 0.3])];

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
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
    pub finder: bool,
    /// Configuración propia, o la de Windows.
    pub control: bool,
    pub accent: u32,
    /// El cristal de los paneles: desenfoque, color, refracción y brillo.
    pub glass: [f32; 4],
    pub glass_radius: f32,
    /// También en la ventana de ajustes.
    pub glass_settings: bool,
    /// Menú Inicio propio, o el de Windows.
    pub menu: bool,
    pub menu_key: bool,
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
            finder: true,
            control: true,
            accent: 0x0a84ff,
            glass: STYLES[0].1,
            glass_radius: 26.0,
            glass_settings: true,
            menu: true,
            menu_key: true,
            menu_design: "panel".into(),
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
        let color = |v: &str| v.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok());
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
            "finder" => flag(&mut self.finder, v),
            "configuracion" => flag(&mut self.control, v),
            "acento" => self.accent = color(v).unwrap_or(self.accent),
            "cristal" => self.glass = STYLES.iter().find(|s| s.0 == v).map_or(self.glass, |s| s.1),
            "cristal_desenfoque" => num(&mut self.glass[0], v, 0.0, 60.0),
            "cristal_color" => num(&mut self.glass[1], v, 0.0, 1.0),
            "cristal_refraccion" => num(&mut self.glass[2], v, 0.0, 60.0),
            "cristal_brillo" => num(&mut self.glass[3], v, 0.0, 1.0),
            "cristal_redondeo" => num(&mut self.glass_radius, v, 0.0, 40.0),
            "cristal_ajustes" => flag(&mut self.glass_settings, v),
            "menu" => flag(&mut self.menu, v),
            "menu_tecla" => flag(&mut self.menu_key, v),
            "menu_diseno" if ["panel", "tarjetas", "apps"].contains(&v) => self.menu_design = v.into(),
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

    /// Valor actual de una clave, tal como se escribe en el archivo.
    pub fn get(&self, key: &str) -> String {
        if key == "cristal" {
            // No se guarda: es cualquiera de los estilos, mientras no se retoque.
            return STYLES.iter().find(|s| s.1 == self.glass).map_or("", |s| s.0).into();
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
             # Alt + Tab con una fila de iconos, como en macOS\ncambiar_apps = {}\n\
             # Las carpetas se abren en una ventana estilo Finder\nfinder = {}\n\
             # La Configuración de Windows, en la ventana de ajustes\nconfiguracion = {}\n\
             # Color de lo que está elegido o encendido\nacento = #{:06x}\n\n\
             # Cristal de los paneles: desenfoque (0-60), color (0-1), refracción del borde (0-60),\n\
             # brillo (0-1) y esquinas (0-40)\n\
             cristal_desenfoque = {}\ncristal_color = {}\ncristal_refraccion = {}\ncristal_brillo = {}\n\
             cristal_redondeo = {}\ncristal_ajustes = {}\n\n\
             # Menú Inicio propio. menu_diseno: panel | tarjetas | apps. menu_lugar: dock | centro | esquina\n\
             menu = {}\nmenu_tecla = {}\nmenu_diseno = {}\nmenu_lugar = {}\nmenu_columnas = {}\nmenu_filas = {}\n\
             menu_iconos = {}\nmenu_fichas = {}\nmenu_recientes = {}\n\n\
             # Panel de notificaciones propio\n\
             panel = {}\npanel_columnas = {}\npanel_musica = {}\npanel_accesos = {}\npanel_notificaciones = {}\n\
             panel_calendario = {}\npanel_botones = {}\n\n\
             # Idioma: auto (el de Windows) | es | en\nidioma = {}\nactualizar = {}\n\n\
             # Apps fijadas, en orden. Icono propio opcional: app = C:\\ruta\\app.exe | C:\\iconos\\app.png\n",
            self.size, self.zoom, self.spacing, self.theme, self.opacity, self.radius, self.margin,
            b(self.blur), b(self.auto_hide), b(self.reserve), b(self.hide_taskbar),
            b(self.labels), b(self.start), b(self.trash), b(self.clock), b(self.desktop),
            self.effect, self.top, b(self.search_key), b(self.look), b(self.switch), b(self.finder), b(self.control),
            self.accent, self.glass[0], self.glass[1], self.glass[2], self.glass[3], self.glass_radius, b(self.glass_settings),
            b(self.menu), b(self.menu_key), self.menu_design, self.menu_place, self.menu_cols, self.menu_rows, self.menu_icon, b(self.menu_plates), b(self.menu_recent),
            b(self.panel), self.panel_cols, b(self.panel_music), b(self.panel_quick), b(self.panel_notes), b(self.panel_calendar), self.tiles.join(","),
            self.lang, b(self.update),
        );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut c = Config { edge: Edge::Left, color: Some(0x00ff10), blur: true, ..Default::default() };
        c.set("app", r"C:\a b\x.exe | C:\i.png");
        c.set("app", r"shell:AppsFolder\Foo_1!App");
        assert_eq!(Config::parse(&c.dump()), c);
        for (k, v) in [("posicion", "izquierda"), ("color", "#00ff10"), ("desenfoque", "si"), ("tamano", "48"), ("nada", "")] {
            assert_eq!(c.get(k), v);
        }
        for (k, v) in [("cristal", "esmerilado"), ("panel_botones", "zona,wifi,nada"), ("menu_app", r"C:\x.lnk"), ("acento", "#ff0000"), ("acento", "rojo")] {
            c.set(k, v);
        }
        assert_eq!((c.get("cristal").as_str(), c.get("cristal_desenfoque").as_str(), c.get("panel_botones").as_str(), c.accent), ("esmerilado", "40", "wifi,zona", 0xff0000));
        assert_eq!(Config::parse(&c.dump()), c);
        c.set("cristal_color", "0.3");
        assert_eq!(c.get("cristal"), "");
        assert_eq!(c.pins[0].icon.as_deref(), Some(r"C:\i.png"));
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
