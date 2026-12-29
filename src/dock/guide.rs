//! Manual de uso: una pestaña más de los ajustes, por temas. Cada tema cierra
//! con su propio interruptor, para probar y decidir sin salir de ahí.

use super::{settings::*, *};

/// En español y en inglés. Los nombres de los ajustes van siempre como se ven.
type Both = [&'static str; 2];

/// Lo que se hace, para qué sirve y a dónde lleva el clic.
type Row = (Both, Both, Do);

struct Topic {
    name: Both,
    hint: Both,
    glyph: &'static str,
    rgb: u32,
    rows: &'static [Row],
    /// Botón para probarlo ya mismo.
    try_it: Option<(Both, Do)>,
}

const TOPICS: [Topic; 7] = [
    Topic {
        name: ["Primeros pasos", "Getting started"], hint: ["Qué es cada cosa en tu pantalla.", "What everything on your screen is."], glyph: "\u{e80f}", rgb: 0x0a84ff, try_it: None,
        rows: &[
            (["Dock", "The dock"], ["Tus apps. El punto junto al icono indica que está abierta.", "Your apps. A dot next to the icon means the app is open."], Do::Guide(Some(1))),
            (["Barra superior", "Top bar"], ["Menú Inicio, búsqueda, Wi-Fi, volumen y hora.", "Start menu, search, Wi-Fi, volume and clock."], Do::Guide(Some(2))),
            (["Notch", "Notch"], ["Muestra la música que suena. Pasa el mouse para ver los controles.", "Shows the music that is playing. Hover over it for the controls."], Do::Guide(Some(2))),
            (["Botón de escritorio", "Desktop button"], ["Un clic aparta las ventanas y otro las devuelve.", "One click hides every window and another brings them back."], Do::Nothing),
        ],
    },
    Topic {
        name: ["El dock", "The dock"], hint: ["Abrir, minimizar, fijar y ordenar tus apps.", "Open, minimize, pin and arrange your apps."], glyph: "\u{e90e}", rgb: 0x5e5ce6, try_it: None,
        rows: &[
            (["Clic en una app", "Click an app"], ["La abre o la trae al frente. Si ya está al frente, la minimiza.", "Opens it or brings it to the front. If it is already in front, minimizes it."], Do::Nothing),
            (["Clic con varias ventanas abiertas", "Click with several windows open"], ["Cada clic pasa a otra ventana de esa app.", "Each click moves to another window of that app."], Do::Nothing),
            (["Clic con la rueda del mouse", "Middle-click"], ["Abre una ventana nueva de la app.", "Opens a new window of the app."], Do::Nothing),
            (["Clic derecho", "Right-click"], ["Elige una ventana, cierra la app, o fíjala y quítala del dock.", "Pick a window, close the app, or pin and unpin it."], Do::Nothing),
            (["Soltar una app o un archivo en el dock", "Drop an app or a file on the dock"], ["Queda fijo, siempre a mano.", "It stays pinned, always at hand."], Do::Nothing),
            (["Arrastrar un icono fijo", "Drag a pinned icon"], ["Lo cambia de lugar.", "Moves it to another spot."], Do::Nothing),
            (["Papelera", "Recycle Bin"], ["Clic para abrirla. Clic derecho para vaciarla.", "Click to open it. Right-click to empty it."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Barra superior y notch", "Top bar and notch"], hint: ["Música, volumen, Wi-Fi y notificaciones.", "Music, volume, Wi-Fi and notifications."], glyph: "\u{e8d6}", rgb: 0xff375f, try_it: None,
        rows: &[
            (["Botón de la izquierda", "Button on the left"], ["Abre el menú Inicio de Windows.", "Opens the Windows Start menu."], Do::Nothing),
            (["Pulso", "Pulse"], ["Muestra las apps en segundo plano y permite cerrarlas.", "Shows the apps running in the background and lets you close them."], Do::Tab(BACK)),
            (["Lupa", "Magnifying glass"], ["Busca apps y archivos.", "Finds apps and files."], Do::Guide(Some(3))),
            (["Wi-Fi", "Wi-Fi"], ["Muestra las redes para conectarte.", "Shows the networks you can join."], Do::Nothing),
            (["Botón junto a la hora", "Button next to the clock"], ["Volumen y batería.", "Volume and battery."], Do::Nothing),
            (["Fecha y hora", "Date and time"], ["Abre las notificaciones.", "Opens your notifications."], Do::Nothing),
            (["Notch", "Notch"], ["Pasa el mouse para pausar o cambiar de canción. La rueda cambia el volumen.", "Hover to pause or change the song. The mouse wheel changes the volume."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Buscar", "Search"], hint: ["Apps, archivos y cuentas desde cualquier parte.", "Apps, files and quick math from anywhere."], glyph: "\u{e721}", rgb: 0x8e8e93, try_it: Some((["Probar la búsqueda", "Try the search"], Do::Search)),
        rows: &[
            (["Abrirla", "Open it"], ["Pulsa Alt + Espacio, o la lupa de la barra superior.", "Press Alt + Space, or the magnifying glass on the top bar."], Do::Nothing),
            (["Una app", "An app"], ["Escribe parte del nombre o sus iniciales. Enter la abre.", "Type part of its name or its initials. Enter opens it."], Do::Nothing),
            (["Un archivo", "A file"], ["“pdf de ayer”, “fotos de marzo”, “documentos que digan factura”.", "By name. Phrases are in Spanish: “pdf de ayer” is yesterday's PDFs."], Do::Nothing),
            (["Una cuenta", "Quick math"], ["“200 * 15%” muestra el resultado al momento.", "“200 * 15%” shows the result right away."], Do::Nothing),
            (["Tu computador", "Your computer"], ["“cuántas fotos tengo” o “cuánto espacio me queda”.", "“cuánto espacio me queda” tells you how much space is left."], Do::Nothing),
            (["Ordenar", "Tidy up"], ["“ordenar descargas” separa los archivos por tipo; “deshacer” los devuelve.", "“ordenar descargas” sorts Downloads by file type; “deshacer” undoes it."], Do::Nothing),
            (["Teclas", "Keys"], ["Flechas para elegir, Ctrl + Enter abre su carpeta, Esc cierra.", "Arrows to choose, Ctrl + Enter opens its folder, Esc closes."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Finder", "Finder"], hint: ["Tus carpetas, con el estilo del Mac.", "Your folders, Mac style."], glyph: "\u{e8b7}", rgb: 0x32ade6, try_it: Some((["Abrir Finder", "Open Finder"], Do::Files)),
        rows: &[
            (["Botones de colores", "Colored buttons"], ["Rojo cierra, amarillo minimiza y verde agranda.", "Red closes, yellow minimizes and green enlarges."], Do::Nothing),
            (["Cambiar la vista", "Change the view"], ["Ctrl + 1 iconos, Ctrl + 2 lista, Ctrl + 3 galería.", "Ctrl + 1 icons, Ctrl + 2 list, Ctrl + 3 gallery."], Do::Nothing),
            (["Moverse", "Move around"], ["Alt + ← vuelve, Alt + → avanza y Alt + ↑ sube una carpeta.", "Alt + ← goes back, Alt + → forward and Alt + ↑ up one folder."], Do::Nothing),
            (["Buscar en la carpeta", "Search the folder"], ["Ctrl + F y escribe el nombre. Esc borra la búsqueda.", "Ctrl + F and type the name. Esc clears the search."], Do::Nothing),
            (["Carpeta nueva", "New folder"], ["Ctrl + Shift + N, escribe el nombre y Enter.", "Ctrl + Shift + N, type the name and press Enter."], Do::Nothing),
            (["Ventanas", "Windows"], ["Ctrl + N abre otra y Ctrl + W la cierra.", "Ctrl + N opens another one and Ctrl + W closes it."], Do::Nothing),
            (["Copiar, pegar y borrar", "Copy, paste and delete"], ["Como siempre: Ctrl + C, Ctrl + V, Supr o clic derecho.", "As always: Ctrl + C, Ctrl + V, Delete or right-click."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Cambiar de app", "Switch apps"], hint: ["Alt + Tab con una fila de iconos.", "Alt + Tab with a row of icons."], glyph: "\u{e7c4}", rgb: 0xff9f0a, try_it: None,
        rows: &[
            (["Alt + Tab", "Alt + Tab"], ["Mantén Alt y pulsa Tab hasta llegar a la app. Suelta para abrirla.", "Hold Alt and press Tab until you reach the app. Let go to open it."], Do::Nothing),
            (["Alt + Tab rápido", "Quick Alt + Tab"], ["Vuelve a la app que usabas antes.", "Goes back to the app you were using before."], Do::Nothing),
            (["Alt + Shift + Tab", "Alt + Shift + Tab"], ["Avanza en sentido contrario.", "Moves the other way."], Do::Nothing),
            (["Con la fila abierta", "With the row open"], ["También sirven las flechas y el mouse. Esc cancela.", "The arrow keys and the mouse work too. Esc cancels."], Do::Nothing),
            (["Alt + la tecla encima de Tab", "Alt + the key above Tab"], ["Cambia entre las ventanas de una misma app.", "Switches between windows of the same app."], Do::Nothing),
            (["En juegos y a pantalla completa", "In games and full screen"], ["Queda el Alt + Tab normal de Windows.", "You get the regular Windows Alt + Tab."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Ajustes y dudas", "Settings and help"], hint: ["Personalizar, actualizar, salir o desinstalar.", "Customize, update, quit or uninstall."], glyph: "\u{e713}", rgb: 0x30b158, try_it: None,
        rows: &[
            (["Cambiar colores, tamaño y zoom", "Change colors, size and zoom"], ["En Apariencia.", "In “Apariencia”."], Do::Tab(0)),
            (["Mover u ocultar el dock", "Move or hide the dock"], ["En Comportamiento.", "In “Comportamiento”."], Do::Tab(1)),
            (["Quitar lo que no uses", "Turn off what you don't use"], ["En Elementos.", "In “Elementos”."], Do::Tab(2)),
            (["Cambiar el icono de una app", "Change an app's icon"], ["En Apps fijadas.", "In “Apps fijadas”."], Do::Tab(3)),
            (["Cerrar lo que quedó abierto de fondo", "Close what is still running"], ["En Segundo plano.", "In “Segundo plano”."], Do::Tab(BACK)),
            (["Tener la última versión", "Get the latest version"], ["Se actualiza solo. En Actualizaciones puedes buscar ya.", "It updates itself. In “Actualizaciones” you can check now."], Do::Tab(UPDATES)),
            (["Desapareció la barra de arriba", "The top bar disappeared"], ["Se quita sola en los juegos y vuelve al cerrarlos.", "It hides during games and comes back when you close them."], Do::Nothing),
            (["Volver a la barra de Windows", "Go back to the Windows taskbar"], ["Clic derecho en el dock > Salir de Dockito.", "Right-click the dock > “Salir de Dockito”."], Do::Nothing),
            (["Desinstalar", "Uninstall"], ["Configuración de Windows > Aplicaciones > Dockito.", "Windows Settings > Apps > Dockito."], Do::Nothing),
        ],
    },
];

impl Ui<'_> {
    /// Fila con título y explicación. `left`: espacio para el dibujo de la izquierda.
    fn tip(&mut self, (what, why, act): &Row, lang: usize, left: f32) {
        let (x, cy) = (SIDE + 40.0 + left, self.y + ROW / 2.0);
        if !matches!(act, Do::Nothing) {
            if self.zone(SIDE + 24.0, self.y, W - SIDE - 48.0, ROW, act.clone()) {
                self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, ROW, 10.0, self.fg, 0.06);
            }
            self.text("\u{e76c}", W - 40.0, cy, 1.0, 11.0, 400, self.dim());
        }
        self.text(what[lang], x, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(why[lang], x, cy + 10.0, 0.0, 11.5, 400, self.dim());
        self.y += ROW;
    }

    pub fn guide(&mut self, page: Option<usize>) {
        let lang = match self.cfg.guide.as_str() {
            "es" => 0,
            "en" => 1,
            _ => !shell::spanish() as usize,
        };
        let Some((n, t)) = page.and_then(|n| Some((n, TOPICS.get(n)?))) else {
            self.title(["Manual de uso", "User guide"][lang]);
            self.languages(lang, W - 24.0);
            self.card(TOPICS.len());
            for (i, t) in TOPICS.iter().enumerate() {
                let cy = self.y + ROW / 2.0;
                self.tip(&(t.name, t.hint, Do::Guide(Some(i))), lang, 40.0);
                self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 7.0, t.rgb, 1.0);
                self.text(t.glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, 0xffffff);
            }
            let how = ["También lo abres con clic derecho en el dock > Manual de uso.", "You can also open it by right-clicking the dock > “Manual de uso”."];
            self.text(how[lang], SIDE + 24.0, H - 34.0, 0.0, 11.5, 400, self.dim());
            return;
        };
        self.title(t.name[lang]);
        self.languages(lang, W - 24.0 - 132.0);
        self.button(["Todos los temas", "All topics"][lang], W - 24.0 - 120.0, 38.0, 120.0, self.fg, Do::Guide(None));
        if n == 0 {
            self.map();
        }
        self.card(t.rows.len());
        for (i, row) in t.rows.iter().enumerate() {
            let cy = self.y + ROW / 2.0;
            self.tip(row, lang, if n == 0 { 36.0 } else { 0.0 });
            if n == 0 {
                self.badge(i, SIDE + 52.0, cy);
            }
        }
        // El ajuste del que habla el tema, aquí mismo.
        self.y += 12.0;
        if (1..6).contains(&n) {
            self.card(1);
        }
        let flags: [(Both, Both, &str); 5] = [
            (["Ocultar automáticamente", "Hide automatically"], ["Aparece al llevar el mouse al borde de la pantalla.", "It shows up when the mouse reaches the edge of the screen."], "auto_ocultar"),
            (["Barra superior", "Top bar"], ["", ""], ""),
            (["Buscar con Alt + Espacio", "Search with Alt + Space"], ["Apágalo si otra app usa ese atajo.", "Turn it off if another app uses that shortcut."], "atajo_buscar"),
            (["Usar Finder", "Use Finder"], ["Apagado, las carpetas se abren en el Explorador de Windows.", "When off, folders open in Windows File Explorer."], "finder"),
            (["Cambiar de app como en Mac", "Switch apps like on a Mac"], ["Apagado, queda el Alt + Tab de Windows.", "When off, you get the Windows Alt + Tab."], "cambiar_apps"),
        ];
        if let Some((label, hint, key)) = n.checked_sub(1).and_then(|n| flags.get(n)) {
            if key.is_empty() {
                let [full, only, no] = [["Completa", "Full"], ["Solo notch", "Notch only"], ["No", "Off"]].map(|t| t[lang]);
                self.segments(label[lang], "barra_superior", [(full, "completa"), (only, "notch"), (no, "no")]);
            } else {
                self.flag(label[lang], hint[lang], key);
            }
        }
        if let Some((label, act)) = &t.try_it {
            self.button(label[lang], SIDE + 24.0, H - 34.0, 150.0, ACCENT, act.clone());
        }
        let (label, next) = TOPICS.get(n + 1).map_or((["Volver a los temas", "Back to topics"][lang].into(), None), |t| (format!("{}: {}", ["Siguiente", "Next"][lang], t.name[lang]), Some(n + 1)));
        self.button(&label, W - 24.0 - 230.0, H - 34.0, 230.0, self.fg, Do::Guide(next));
    }

    /// Selector de idioma; `right` es donde termina.
    fn languages(&mut self, lang: usize, right: f32) {
        self.fill(right - 72.0, 24.0, 72.0, 28.0, 7.0, self.fg, 0.1);
        for (i, (name, v)) in [("ES", "es"), ("EN", "en")].into_iter().enumerate() {
            let x = right - 72.0 + i as f32 * 36.0;
            self.zone(x, 24.0, 36.0, 28.0, Do::Pick("idioma_manual", v.into()));
            if i == lang {
                self.fill(x + 2.0, 26.0, 32.0, 24.0, 6.0, ACCENT, 1.0);
            }
            self.text(name, x + 18.0, 38.0, 0.5, 12.5, 400, if i == lang { 0xffffff } else { self.fg });
        }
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
