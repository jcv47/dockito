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
    pub switch: bool,
    pub finder: bool,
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
            switch: true,
            finder: true,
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
            "color" => {
                self.color = v
                    .strip_prefix('#')
                    .filter(|h| h.len() == 6)
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
            }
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
            "atajo_buscar" => flag(&mut self.search_key, v),
            "cambiar_apps" => flag(&mut self.switch, v),
            "finder" => flag(&mut self.finder, v),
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
             # Alt + Tab con una fila de iconos, como en macOS\ncambiar_apps = {}\n\
             # Las carpetas se abren en una ventana estilo Finder\nfinder = {}\n\
             # Idioma: auto (el de Windows) | es | en\nidioma = {}\nactualizar = {}\n\n\
             # Apps fijadas, en orden. Icono propio opcional: app = C:\\ruta\\app.exe | C:\\iconos\\app.png\n",
            self.size, self.zoom, self.spacing, self.theme, self.opacity, self.radius, self.margin,
            b(self.blur), b(self.auto_hide), b(self.reserve), b(self.hide_taskbar),
            b(self.labels), b(self.start), b(self.trash), b(self.clock), b(self.desktop),
            self.effect, self.top, b(self.search_key), b(self.switch), b(self.finder), self.lang, b(self.update),
        );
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
