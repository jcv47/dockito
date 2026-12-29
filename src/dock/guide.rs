//! Manual de uso: una pestaña más de los ajustes, por temas. Cada tema cierra
//! con su propio interruptor, para probar y decidir sin salir de ahí.

use super::{settings::*, *};

/// Lo que se hace, para qué sirve y a dónde lleva el clic.
type Row = (&'static str, &'static str, Do);

struct Topic {
    name: &'static str,
    hint: &'static str,
    glyph: &'static str,
    rgb: u32,
    rows: &'static [Row],
    /// Botón para probarlo ya mismo.
    try_it: Option<(&'static str, Do)>,
}

const TOPICS: [Topic; 7] = [
    Topic {
        name: "Primeros pasos", hint: "Qué es cada cosa en tu pantalla.", glyph: "\u{e80f}", rgb: 0x0a84ff, try_it: None,
        rows: &[
            ("Dock", "Tus apps. El punto junto al icono indica que está abierta.", Do::Guide(Some(1))),
            ("Barra superior", "Menú Inicio, búsqueda, Wi-Fi, volumen y hora.", Do::Guide(Some(2))),
            ("Notch", "Muestra la música que suena. Pasa el mouse para ver los controles.", Do::Guide(Some(2))),
            ("Botón de escritorio", "Un clic aparta las ventanas y otro las devuelve.", Do::Nothing),
        ],
    },
    Topic {
        name: "El dock", hint: "Abrir, minimizar, fijar y ordenar tus apps.", glyph: "\u{e90e}", rgb: 0x5e5ce6, try_it: None,
        rows: &[
            ("Clic en una app", "La abre o la trae al frente. Si ya está al frente, la minimiza.", Do::Nothing),
            ("Clic con varias ventanas abiertas", "Cada clic pasa a otra ventana de esa app.", Do::Nothing),
            ("Clic con la rueda del mouse", "Abre una ventana nueva de la app.", Do::Nothing),
            ("Clic derecho", "Elige una ventana, cierra la app, o fíjala y quítala del dock.", Do::Nothing),
            ("Soltar una app o un archivo en el dock", "Queda fijo, siempre a mano.", Do::Nothing),
            ("Arrastrar un icono fijo", "Lo cambia de lugar.", Do::Nothing),
            ("Papelera", "Clic para abrirla. Clic derecho para vaciarla.", Do::Nothing),
        ],
    },
    Topic {
        name: "Barra superior y notch", hint: "Música, volumen, Wi-Fi y notificaciones.", glyph: "\u{e8d6}", rgb: 0xff375f, try_it: None,
        rows: &[
            ("Botón de la izquierda", "Abre el menú Inicio de Windows.", Do::Nothing),
            ("Lupa", "Busca apps y archivos.", Do::Guide(Some(3))),
            ("Wi-Fi", "Muestra las redes para conectarte.", Do::Nothing),
            ("Botón junto a la hora", "Volumen, brillo, Bluetooth y batería.", Do::Nothing),
            ("Fecha y hora", "Abre las notificaciones y el calendario.", Do::Nothing),
            ("Mouse sobre el notch", "Pausa, cambia de canción o adelántala.", Do::Nothing),
            ("Rueda del mouse sobre el notch", "Sube y baja el volumen.", Do::Nothing),
        ],
    },
    Topic {
        name: "Buscar", hint: "Apps, archivos y cuentas desde cualquier parte.", glyph: "\u{e721}", rgb: 0x8e8e93, try_it: Some(("Probar la búsqueda", Do::Search)),
        rows: &[
            ("Abrirla", "Pulsa Alt + Espacio, o la lupa de la barra superior.", Do::Nothing),
            ("Una app", "Escribe parte del nombre o sus iniciales. Enter la abre.", Do::Nothing),
            ("Un archivo", "“pdf de ayer”, “fotos de marzo”, “documentos que digan factura”.", Do::Nothing),
            ("Una cuenta", "“200 * 15%” muestra el resultado al momento.", Do::Nothing),
            ("Tu computador", "“cuántas fotos tengo” o “cuánto espacio me queda”.", Do::Nothing),
            ("Ordenar", "“ordenar descargas” separa los archivos por tipo; “deshacer” los devuelve.", Do::Nothing),
            ("Teclas", "Flechas para elegir, Ctrl + Enter abre su carpeta, Esc cierra.", Do::Nothing),
        ],
    },
    Topic {
        name: "Finder", hint: "Tus carpetas, con el estilo del Mac.", glyph: "\u{e8b7}", rgb: 0x32ade6, try_it: Some(("Abrir Finder", Do::Files)),
        rows: &[
            ("Botones de colores", "Rojo cierra, amarillo minimiza y verde agranda.", Do::Nothing),
            ("Cambiar la vista", "Ctrl + 1 iconos, Ctrl + 2 lista, Ctrl + 3 galería.", Do::Nothing),
            ("Moverse", "Alt + ← vuelve, Alt + → avanza y Alt + ↑ sube una carpeta.", Do::Nothing),
            ("Buscar en la carpeta", "Ctrl + F y escribe el nombre. Esc borra la búsqueda.", Do::Nothing),
            ("Carpeta nueva", "Ctrl + Shift + N, escribe el nombre y Enter.", Do::Nothing),
            ("Ventanas", "Ctrl + N abre otra y Ctrl + W la cierra.", Do::Nothing),
            ("Copiar, pegar y borrar", "Como siempre: Ctrl + C, Ctrl + V, Supr o clic derecho.", Do::Nothing),
        ],
    },
    Topic {
        name: "Cambiar de app", hint: "Alt + Tab con una fila de iconos.", glyph: "\u{e7c4}", rgb: 0xff9f0a, try_it: None,
        rows: &[
            ("Alt + Tab", "Mantén Alt y pulsa Tab hasta llegar a la app. Suelta para abrirla.", Do::Nothing),
            ("Alt + Tab rápido", "Vuelve a la app que usabas antes.", Do::Nothing),
            ("Alt + Shift + Tab", "Avanza en sentido contrario.", Do::Nothing),
            ("Con la fila abierta", "También sirven las flechas y el mouse. Esc cancela.", Do::Nothing),
            ("Alt + la tecla encima de Tab", "Cambia entre las ventanas de una misma app.", Do::Nothing),
            ("En juegos y a pantalla completa", "Queda el Alt + Tab normal de Windows.", Do::Nothing),
        ],
    },
    Topic {
        name: "Ajustes y dudas", hint: "Personalizar, actualizar, salir o desinstalar.", glyph: "\u{e713}", rgb: 0x30b158, try_it: None,
        rows: &[
            ("Cambiar colores, tamaño y zoom", "En Apariencia.", Do::Tab(0)),
            ("Mover u ocultar el dock", "En Comportamiento.", Do::Tab(1)),
            ("Quitar lo que no uses", "En Elementos.", Do::Tab(2)),
            ("Cambiar el icono de una app", "En Apps fijadas.", Do::Tab(3)),
            ("Tener la última versión", "Se actualiza solo. En Actualizaciones puedes buscar ya.", Do::Tab(4)),
            ("Desapareció la barra de arriba", "Se quita sola en los juegos y vuelve al cerrarlos.", Do::Nothing),
            ("Volver a la barra de Windows", "Clic derecho en el dock > Salir de Dockito.", Do::Nothing),
            ("Desinstalar", "Configuración de Windows > Aplicaciones > Dockito.", Do::Nothing),
        ],
    },
];

impl Ui<'_> {
    /// Fila con título y explicación. `left`: espacio para el dibujo de la izquierda.
    fn tip(&mut self, (what, why, act): &Row, left: f32) {
        let (x, cy) = (SIDE + 40.0 + left, self.y + ROW / 2.0);
        if !matches!(act, Do::Nothing) {
            if self.zone(SIDE + 24.0, self.y, W - SIDE - 48.0, ROW, act.clone()) {
                self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, ROW, 10.0, self.fg, 0.06);
            }
            self.text("\u{e76c}", W - 40.0, cy, 1.0, 11.0, 400, self.dim());
        }
        self.text(what, x, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(why, x, cy + 10.0, 0.0, 11.5, 400, self.dim());
        self.y += ROW;
    }

    pub fn guide(&mut self, page: Option<usize>) {
        let Some((n, t)) = page.and_then(|n| Some((n, TOPICS.get(n)?))) else {
            self.title("Manual");
            self.card(TOPICS.len());
            for (i, t) in TOPICS.iter().enumerate() {
                let cy = self.y + ROW / 2.0;
                self.tip(&(t.name, t.hint, Do::Guide(Some(i))), 40.0);
                self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 7.0, t.rgb, 1.0);
                self.text(t.glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, 0xffffff);
            }
            self.text("También lo abres con clic derecho en el dock > Manual de uso.", SIDE + 24.0, H - 34.0, 0.0, 11.5, 400, self.dim());
            return;
        };
        self.title(t.name);
        self.button("Todos los temas", W - 24.0 - 120.0, 38.0, 120.0, self.fg, Do::Guide(None));
        if n == 0 {
            self.map();
        }
        self.card(t.rows.len());
        for (i, row) in t.rows.iter().enumerate() {
            let cy = self.y + ROW / 2.0;
            self.tip(row, if n == 0 { 36.0 } else { 0.0 });
            if n == 0 {
                self.badge(i, SIDE + 52.0, cy);
            }
        }
        // El ajuste del que habla el tema, aquí mismo.
        self.y += 12.0;
        if (1..6).contains(&n) {
            self.card(1);
        }
        match n {
            1 => self.flag("Ocultar automáticamente", "Aparece al llevar el mouse al borde de la pantalla.", "auto_ocultar"),
            2 => self.top_bar(),
            3 => self.flag("Buscar con Alt + Espacio", "Apágalo si otra app usa ese atajo.", "atajo_buscar"),
            4 => self.flag("Usar Finder", "Apagado, las carpetas se abren en el Explorador de Windows.", "finder"),
            5 => self.flag("Cambiar de app como en Mac", "Apagado, queda el Alt + Tab de Windows.", "cambiar_apps"),
            _ => {}
        }
        if let Some((label, act)) = &t.try_it {
            self.button(label, SIDE + 24.0, H - 34.0, 150.0, ACCENT, act.clone());
        }
        let (label, next) = TOPICS.get(n + 1).map_or(("Volver al inicio".into(), None), |t| (format!("Siguiente: {}", t.name), Some(n + 1)));
        self.button(&label, W - 24.0 - 230.0, H - 34.0, 230.0, self.fg, Do::Guide(next));
    }

    fn badge(&mut self, i: usize, x: f32, cy: f32) {
        self.fill(x - 10.0, cy - 10.0, 20.0, 20.0, 10.0, ACCENT, 1.0);
        self.text(&(i + 1).to_string(), x, cy, 0.5, 12.0, 600, 0xffffff);
    }

    /// La pantalla en pequeño, con las partes numeradas como en la lista.
    fn map(&mut self) {
        let (w, h) = (300.0, 170.0);
        let (x, y) = (SIDE + (W - SIDE - w) / 2.0, self.y);
        self.fill(x, y, w, h, 10.0, ACCENT, 0.22);
        self.fill(x + 55.0, y + 36.0, 150.0, 84.0, 6.0, self.card, 1.0);
        for (i, rgb) in [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate() {
            self.fill(x + 63.0 + i as f32 * 9.0, y + 43.0, 6.0, 6.0, 3.0, rgb, 1.0);
        }
        self.fill(x, y, w, 14.0, 4.0, self.fg, 0.3);
        self.fill(x + w / 2.0 - 32.0, y, 64.0, 16.0, 6.0, 0x000000, 1.0);
        let dock = match self.cfg.edge {
            Edge::Left => (x + 6.0, y + 35.0, 22.0, 110.0),
            Edge::Bottom => (x + w / 2.0 - 70.0, y + h - 28.0, 140.0, 22.0),
            Edge::Right => (x + w - 28.0, y + 25.0, 22.0, 100.0),
        };
        self.fill(dock.0, dock.1, dock.2, dock.3, 7.0, self.fg, 0.45);
        self.fill(x + w - 9.0, y + h - 25.0, 5.0, 19.0, 2.0, self.fg, 0.6);
        let spots = [
            (dock.0 + dock.2 / 2.0, dock.1 + dock.3 / 2.0),
            (x + 40.0, y + 12.0),
            (x + w / 2.0, y + 22.0),
            (x + w - 22.0, y + h - 15.0),
        ];
        for (i, (bx, by)) in spots.into_iter().enumerate() {
            self.badge(i, bx, by);
        }
        self.y += h + 12.0;
    }
}

impl App {
    /// `None` muestra la lista de temas.
    pub fn open_guide(&mut self, page: Option<usize>) {
        self.open_settings();
        self.show_tab(GUIDE);
        self.settings.iter_mut().for_each(|s| s.page = page);
    }
}
