//! Estilos: la apariencia de Dockito en una línea de texto que se puede compartir. Sin Win32: se
//! prueba en cualquier sistema. Solo viaja lo de `LOOKS`, y del fondo, únicamente los dibujados:
//! ni rutas, ni apps, ni nada del usuario.

use crate::config::{self, Config};

const HEAD: &str = "dockito:1;";

/// Lo que es apariencia. Fuera queda lo que mueve ventanas o iconos del escritorio (posición,
/// espacio reservado, barra) y lo que cambia Windows (punteros, sonidos, bordes).
const LOOKS: [&str; 41] = [
    "tema", "color", "opacidad", "redondeo", "margen", "espaciado", "tamano", "zoom", "desenfoque", "animacion", "acento", "iconos", "iconos_tinte", "iconos_placa",
    "widgets_compactos", "escritorio_color", "reloj_estilo", "escritorio_tamano",
    "cristal_desenfoque", "cristal_color", "cristal_refraccion", "cristal_brillo", "cristal_redondeo", "cristal_ajustes",
    "menu_diseno", "menu_lugar", "menu_columnas", "menu_filas", "menu_iconos", "menu_fichas", "menu_recientes",
    "inicio_dibujo", "inicio_color", "inicio_tono", "inicio_saturacion", "inicio_brillo", "inicio_opacidad", "inicio_tamano",
    "panel_columnas", "panel_musica", "panel_calendario",
];
const WALL: [&str; 8] = ["fondo", "fondo_desenfoque", "fondo_luz", "fondo_color", "fondo_tinte", "fondo_ajuste", "vivo", "vivo_velocidad"];

/// Los que vienen listos: nombre en español y en inglés, y lo que cambian.
pub const READY: [(&str, &str, &str); 12] = [
    ("Original", "Original", ""),
    ("Medianoche", "Midnight", "tema=oscuro;color=#0d1330;opacidad=0.55;acento=#6e7bff;iconos=oscuro;redondeo=22;cristal_color=0.3;cristal_redondeo=30;fondo=#0b1026-#3b1d6e-#0f4c81-#e0457b"),
    ("Hielo", "Ice", "tema=claro;color=#ffffff;opacidad=0.25;acento=#1f8fe0;iconos=transparente;redondeo=26;cristal_color=0.3;cristal_refraccion=44;cristal_brillo=1;reloj_estilo=plantilla;fondo=#7fa6c9-#4f7fae-#a9c4dc-#6b93bd"),
    ("Atardecer", "Sunset", "tema=oscuro;color=#4a1d3c;opacidad=0.5;acento=#ff7043;redondeo=24;inicio_color=#f07a10;cristal_color=0.25;fondo=#ff9a5a-#7b2ff7-#ff4d8d-#ffd36e-#ff6f61"),
    ("Bosque", "Forest", "tema=oscuro;color=#12372a;opacidad=0.6;acento=#28a745;redondeo=16;inicio_color=#18d828;cristal_color=0.35;menu_diseno=tarjetas;fondo=#0f2027-#2c7744-#1a5f7a-#a8e063"),
    ("Papel", "Paper", "tema=claro;color=#f5e6d3;opacidad=0.9;acento=#c8651b;redondeo=12;cristal_desenfoque=40;cristal_color=0.7;cristal_refraccion=10;cristal_brillo=0.4;cristal_redondeo=16;fondo=#f6d5c3-#c9d6ff-#ffc3d8-#fff1d6-#e2c8f5"),
    ("Grafito", "Graphite", "tema=oscuro;color=#1c1c1e;opacidad=0.7;acento=#8e8e93;iconos=tenido;iconos_tinte=#d0d0d8;redondeo=14;inicio_saturacion=0;cristal_desenfoque=40;cristal_color=0.5;cristal_refraccion=14;cristal_brillo=0.5;fondo=#1c1c1e-#3a3a3f-#26262b-#101012"),
    ("Rubí", "Ruby", "tema=oscuro;color=#3a0f1c;opacidad=0.6;acento=#ff375f;iconos=tenido;redondeo=20;reloj_estilo=rieles;fondo=#2b0a3d-#ff5f6d-#5b1a5e-#ffc371"),
    ("Caramelo", "Candy", "tema=claro;color=#ffe3f0;opacidad=0.6;acento=#e0408f;tamano=52;redondeo=30;iconos_placa=si;cristal_redondeo=36;cristal_color=0.4;menu_iconos=52;menu_columnas=5;fondo=#ffd1e8-#b8c6ff-#ffe6b8-#c8f0e0-#f7b8d8"),
    ("Minimalista", "Minimal", "opacidad=0.05;tamano=40;zoom=1.3;espaciado=12;redondeo=0;margen=2;acento=#8e8e93;cristal_desenfoque=24;cristal_color=0.45;cristal_refraccion=0;cristal_brillo=0.2;cristal_redondeo=10;menu_diseno=apps"),
    ("Neón", "Neon", "tema=oscuro;color=#08060f;opacidad=0.7;acento=#ff2d92;iconos=tenido;iconos_tinte=#2de2ff;redondeo=10;inicio_color=#f0209a;cristal_color=0.4;cristal_brillo=1;cristal_redondeo=14;fondo=#08060f-#160a2a-#ff2d92-#2de2ff;vivo=neon #08060f-#160a2a-#ff2d92-#2de2ff"),
    ("Océano", "Ocean", "tema=oscuro;color=#0a2f5c;opacidad=0.4;acento=#0a9ec9;redondeo=28;inicio_color=#18d8d0;cristal_refraccion=50;fondo=#7cc6f2-#1f6fb8-#2a8fd0-#0a2f5c;vivo=olas #7cc6f2-#1f6fb8-#2a8fd0-#0a2f5c"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    pub name: String,
    pairs: Vec<(String, String)>,
}

/// Un nombre que cabe en una casilla y no rompe la línea.
fn tidy(name: &str) -> String {
    let t: String = name.chars().filter(|c| !c.is_control() && !";=".contains(*c)).take(24).collect();
    t.trim().into()
}

fn pairs(list: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = vec![];
    for (k, v) in list.split(';').filter_map(|p| p.split_once('=')) {
        let (k, v) = (k.trim(), v.trim());
        // Lo que viene de otra persona no puede traer una ruta: solo dibujos que Dockito conoce.
        let fine = match k {
            "fondo" => config::mesh(v).is_some(),
            "vivo" => config::live(v).is_some(),
            _ => LOOKS.contains(&k) || WALL.contains(&k),
        };
        if fine && !all.iter().any(|p| p.0 == k) {
            all.push((k.into(), v.into()));
        }
    }
    all
}

impl Style {
    pub fn ready(i: usize) -> Self {
        let r = READY[i];
        Self { name: if crate::lang::en() { r.1 } else { r.0 }.into(), pairs: pairs(r.2) }
    }

    /// La del usuario, sin ningún estilo encima.
    pub fn mine() -> Self {
        Self { name: crate::lang::tr("Lo tuyo", "Yours").into(), pairs: vec![] }
    }

    /// La apariencia de ahora: solo lo que no es de fábrica.
    pub fn of(c: &Config, name: &str) -> Self {
        let plain = Config::default();
        let drawn = config::mesh(&c.wall).is_some();
        let keys = LOOKS.iter().chain(WALL.iter().filter(|_| drawn));
        let list = keys.map(|k| (k.to_string(), c.get(k))).filter(|(k, v)| *v != plain.get(k) && (k != "vivo" || config::live(v).is_some()));
        Self { name: tidy(name), pairs: list.collect() }
    }

    /// Busca un estilo en un texto cualquiera: puede venir con un saludo delante.
    pub fn read(text: &str) -> Option<Self> {
        let line = text.get(text.find(HEAD)? + HEAD.len()..)?.lines().next()?;
        let (name, rest) = line.split_once(';').unwrap_or((line, ""));
        Some(Self { name: tidy(name.strip_prefix("nombre=")?), pairs: pairs(rest) })
    }

    pub fn code(&self) -> String {
        let list: Vec<_> = self.pairs.iter().map(|(k, v)| format!(";{k}={v}")).collect();
        format!("{HEAD}nombre={}{}", self.name, list.concat())
    }

    /// Trae su propio fondo.
    pub fn wall(&self) -> bool {
        self.pairs.iter().any(|p| p.0 == "fondo")
    }

    /// Pone el estilo sobre `mine`, lo del usuario. En uno `whole`, lo que no dice es que era de fábrica.
    pub fn wear(&self, c: &mut Config, mine: &str, whole: bool) {
        let plain = Config::default();
        undo(c, mine);
        LOOKS.iter().filter(|_| whole).chain(WALL.iter().filter(|_| self.wall())).for_each(|k| c.set(k, &plain.get(k)));
        self.pairs.iter().filter(|p| self.wall() || !WALL.contains(&&*p.0)).for_each(|(k, v)| c.set(k, v));
    }
}

/// Todo lo que un estilo puede cambiar, con el fondo del usuario: para volver atrás. No se comparte.
pub fn before(c: &Config) -> String {
    LOOKS.iter().chain(&WALL).map(|k| format!("{k} = {}\n", c.get(k))).collect()
}

/// Lo que `a`, `b` y `c` dicen de `k`.
fn said<'a>(k: &str, texts: [&'a str; 3]) -> [&'a str; 3] {
    texts.map(|t| t.lines().filter_map(|l| l.split_once(" = ")).find(|l| l.0 == k).map_or("", |l| l.1))
}

/// Si el fondo de ahora lo puso el estilo.
fn borrowed(mine: &str, worn: &str, now: &str) -> bool {
    let [_, w, n] = said("fondo", [mine, worn, now]);
    w == n && WALL.iter().any(|k| { let [m, w, _] = said(k, [mine, worn, now]); m != w })
}

/// Lo del usuario, al día: lo que tenía antes de ponerse el estilo `worn`, y lo que cambió después sin que
/// fuera cosa del estilo.
pub fn merged(mine: &str, worn: &str, c: &Config) -> String {
    let now = before(c);
    let lent = borrowed(mine, worn, &now);
    let line = |k: &&str| {
        let [m, w, n] = said(k, [mine, worn, &now]);
        format!("{k} = {}\n", if if WALL.contains(k) { lent } else { m != w } { m } else { n })
    };
    LOOKS.iter().chain(&WALL).map(line).collect()
}

/// Si el usuario retocó algo que era del estilo puesto.
pub fn retouched(mine: &str, worn: &str, c: &Config) -> bool {
    let now = before(c);
    let lent = borrowed(mine, worn, &now);
    LOOKS.iter().chain(&WALL).any(|k| {
        let [m, w, n] = said(k, [mine, worn, &now]);
        w != n && if WALL.contains(k) { lent } else { m != w }
    })
}

pub fn undo(c: &mut Config, text: &str) {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).filter(|p| LOOKS.contains(&p.0) || WALL.contains(&p.0)).for_each(|(k, v)| c.set(k, v));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travels_whole() {
        for (i, r) in READY.iter().enumerate() {
            let s = Style::ready(i);
            // Todo lo escrito vale, y nada queda recortado o ignorado al ponerlo.
            assert_eq!(s.pairs.len(), r.2.split(';').filter(|p| !p.is_empty()).count(), "{}", r.0);
            let mut c = Config { wall: r"C:\yo\foto.jpg".into(), ..Default::default() };
            let mine = before(&c);
            s.wear(&mut c, &mine, true);
            s.pairs.iter().for_each(|(k, v)| assert_eq!(c.get(k), *v, "{}", r.0));
            assert_eq!(Style::of(&c, &s.name).code().len(), s.code().len(), "{}", Style::of(&c, &s.name).code());
            assert_eq!(Style::read(&format!("mira:\n{}\nadiós", s.code())), Some(s));
        }
        for k in LOOKS.iter().chain(&WALL) {
            assert!(Config::default().dump().contains(&format!("\n{k} = ")), "{k}");
        }
    }

    #[test]
    fn trying_styles_loses_nothing() {
        let mut c = Config::parse("fondo = C:\\yo.jpg\nvivo = foto relieve\ntamano = 60\nmenu_columnas = 7\ncolor = #112233");
        let own = before(&c);
        let (mut mine, mut worn) = (own.clone(), own.clone());
        let mut put = |c: &mut Config, i: usize| {
            mine = merged(&mine, &worn, c);
            Style::ready(i).wear(c, &mine, false);
            worn = before(c);
            mine.clone()
        };
        // Pasar por todos, en cualquier orden, deja lo del usuario como estaba y nada pegado del anterior.
        for i in 0..READY.len() {
            for j in 0..READY.len() {
                assert_eq!((put(&mut c, i), put(&mut c, j)), (own.clone(), own.clone()));
                let mut alone = Config::default();
                Style::ready(j).wear(&mut alone, &own, false);
                assert_eq!(before(&c), before(&alone), "{} > {}", READY[i].0, READY[j].0);
            }
        }
        // Con Neón puesto se cambia algo que el estilo no toca (queda para siempre) y algo que sí (es solo de ahí).
        put(&mut c, 10);
        let neon = before(&c);
        c.set("menu_columnas", "4");
        assert!(!retouched(&own, &neon, &c));
        c.set("redondeo", "3");
        assert!(retouched(&own, &neon, &c));
        put(&mut c, 0);
        assert_eq!(before(&c), own.replace("menu_columnas = 7", "menu_columnas = 4"));
        // Un fondo nuevo elegido con un estilo puesto es el del usuario, sin la animación del estilo.
        put(&mut c, 10);
        c.set("fondo", "C:\\otra.jpg");
        c.set("vivo", "");
        put(&mut c, 0);
        assert_eq!((c.wall.as_str(), c.live.as_str()), ("C:\\otra.jpg", ""));
    }

    #[test]
    fn nothing_private_leaves_or_enters() {
        let mut c = Config::parse("fondo = C:\\Users\\ana\\foto.jpg\nvivo = foto relieve\napp = C:\\secreto.exe\nclima_lugar = 4.6,-74.0 Bogotá\ncalendario = #ff0000 | Yo | https://x.com/a.ics\nacento = #ff0000");
        assert_eq!(Style::of(&c, " Mi; estilo=1 ").code(), "dockito:1;nombre=Mi estilo1;acento=#ff0000");
        let old = before(&c);
        let evil = Style::read("dockito:1;nombre=x;fondo=\\\\malo\\a.jpg;vivo=C:\\b.mp4;app=C:\\c.exe;posicion=izquierda;tamano=9999;acento=#00ff00").unwrap();
        evil.wear(&mut c, &old, true);
        assert_eq!((c.wall.as_str(), c.live.as_str(), c.pins.len(), c.edge, c.size, c.accent), (r"C:\Users\ana\foto.jpg", "foto relieve", 1, config::Edge::Bottom, 96.0, 0x00ff00));
        Style::ready(10).wear(&mut c, &old, false);
        assert!(c.wall.starts_with('#') && c.live.starts_with("neon"));
        undo(&mut c, &old);
        assert_eq!((c.wall.as_str(), c.live.as_str(), c.accent, c.size), (r"C:\Users\ana\foto.jpg", "foto relieve", 0xff0000, 48.0));
        for bad in ["", "hola", "dockito:1;", "dockito:2;nombre=a", "dockito:1;tema=claro"] {
            assert_eq!(Style::read(bad), None, "{bad}");
        }
    }
}
