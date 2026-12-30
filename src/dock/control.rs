//! "Mi PC": la Configuración de Windows, en la misma ventana de los ajustes.
//! Lo que Windows deja cambiar se cambia aquí; lo demás abre su página.

use super::{settings::*, *};
use crate::{pc, query, quick::{Cmd, Quick, State}, tune::Tune};

/// Desde aquí, las pestañas son de Windows y no de Dockito.
pub const PC: usize = 100;
const NET: usize = PC + 1;
const DEVICES: usize = PC + 2;
pub const SOUND: usize = PC + 3;
const SCREEN: usize = PC + 4;
const LOOK: usize = PC + 5;
const SYSTEM: usize = PC + 6;
const INSTALLED: usize = PC + 7;
const ACCOUNT: usize = PC + 8;
const TIME: usize = PC + 9;
const GAMES: usize = PC + 10;
const ACCESS: usize = PC + 11;
const WINDOWS: usize = PC + 13;
/// Aplicaciones.
pub const PROGRAMS: usize = PC + 7;
pub const STYLE: usize = PC + 14;
pub const TUNE: usize = PC + 15;
/// Apps de inicio que caben a la vez.
const BOOTS: usize = 4;
pub const SECTIONS: [([&str; 2], &str, u32); 16] = [
    (["Inicio", "Home"], "\u{e80f}", 0x0a84ff),
    (["Red e Internet", "Network"], "\u{e774}", 0x32ade6),
    (["Dispositivos", "Devices"], "\u{e702}", 0x0a84ff),
    (["Sonido", "Sound"], "\u{e767}", 0xff375f),
    (["Pantalla", "Display"], "\u{e7f4}", 0x5e5ce6),
    (["Personalización", "Personalization"], "\u{e771}", 0xbf5af2),
    (["Sistema", "System"], "\u{e770}", 0x8e8e93),
    (["Aplicaciones", "Apps"], "\u{e71d}", 0x30b158),
    (["Cuentas", "Accounts"], "\u{e77b}", 0x32ade6),
    (["Hora e idioma", "Time & Language"], "\u{e775}", 0xff9f0a),
    (["Juegos", "Gaming"], "\u{e7fc}", 0x30b158),
    (["Accesibilidad", "Accessibility"], "\u{e776}", 0x0a84ff),
    (["Privacidad", "Privacy"], "\u{e72e}", 0x5e5ce6),
    (["Windows Update", "Windows Update"], "\u{e895}", 0xff9f0a),
    (["Estilo Dockito", "Dockito Style"], "\u{e790}", 0xff2d92),
    (["Optimizar", "Optimize"], "\u{ec4a}", 0x30b158),
];

/// Páginas de la Configuración de Windows: sección, nombre y dirección. Si una
/// no existe en esa versión de Windows, se abre su portada.
const PAGES: [(usize, [&str; 2], &str); 88] = [
    (1, ["Wi-Fi", "Wi-Fi"], "ms-settings:network-wifi"),
    (1, ["Redes conocidas", "Known networks"], "ms-settings:network-wifisettings"),
    (1, ["Ethernet", "Ethernet"], "ms-settings:network-ethernet"),
    (1, ["VPN", "VPN"], "ms-settings:network-vpn"),
    (1, ["Zona Wi-Fi", "Mobile hotspot"], "ms-settings:network-mobilehotspot"),
    (1, ["Modo avión", "Airplane mode"], "ms-settings:network-airplanemode"),
    (1, ["Proxy", "Proxy"], "ms-settings:network-proxy"),
    (1, ["Uso de datos", "Data usage"], "ms-settings:datausage"),
    (1, ["Estado de la red", "Network status"], "ms-settings:network-status"),
    (1, ["Opciones avanzadas de red", "Advanced network settings"], "ms-settings:network-advancedsettings"),
    (2, ["Bluetooth", "Bluetooth"], "ms-settings:bluetooth"),
    (2, ["Impresoras y escáneres", "Printers & scanners"], "ms-settings:printers"),
    (2, ["Mouse", "Mouse"], "ms-settings:mousetouchpad"),
    (2, ["Panel táctil", "Touchpad"], "ms-settings:devices-touchpad"),
    (2, ["Teclado y escritura", "Keyboard & typing"], "ms-settings:typing"),
    (2, ["Lápiz", "Pen"], "ms-settings:pen"),
    (2, ["Cámaras", "Cameras"], "ms-settings:camera"),
    (2, ["USB", "USB"], "ms-settings:usb"),
    (2, ["Reproducción automática", "AutoPlay"], "ms-settings:autoplay"),
    (2, ["Tu teléfono", "Your phone"], "ms-settings:mobile-devices"),
    (3, ["Entrada y salida de sonido", "Sound input & output"], "ms-settings:sound"),
    (3, ["Volumen de cada app", "Volume mixer"], "ms-settings:apps-volume"),
    (3, ["Todos los dispositivos de sonido", "All sound devices"], "ms-settings:sound-devices"),
    (3, ["Permiso del micrófono", "Microphone access"], "ms-settings:privacy-microphone"),
    (4, ["Resolución y escala", "Resolution & scale"], "ms-settings:display"),
    (4, ["Luz nocturna", "Night light"], "ms-settings:nightlight"),
    (4, ["Frecuencia de actualización", "Refresh rate"], "ms-settings:display-advanced"),
    (4, ["Gráficos", "Graphics"], "ms-settings:display-advancedgraphics"),
    (4, ["Proyectar en otra pantalla", "Connect to a wireless display"], "ms-settings-connectabledevices:devicediscovery"),
    (4, ["Proyectar en este PC", "Projecting to this PC"], "ms-settings:project"),
    (5, ["Fondo de pantalla", "Background"], "ms-settings:personalization-background"),
    (5, ["Colores", "Colors"], "ms-settings:colors"),
    (5, ["Temas", "Themes"], "ms-settings:themes"),
    (5, ["Pantalla de bloqueo", "Lock screen"], "ms-settings:lockscreen"),
    (5, ["Fuentes", "Fonts"], "ms-settings:fonts"),
    (5, ["Inicio de Windows", "Windows Start"], "ms-settings:personalization-start"),
    (5, ["Barra de tareas de Windows", "Windows taskbar"], "ms-settings:taskbar"),
    (6, ["Energía y suspensión", "Power & sleep"], "ms-settings:powersleep"),
    (6, ["Batería", "Battery"], "ms-settings:batterysaver"),
    (6, ["Almacenamiento", "Storage"], "ms-settings:storagesense"),
    (6, ["Notificaciones de Windows", "Windows notifications"], "ms-settings:notifications"),
    (6, ["No molestar y concentración", "Do not disturb & focus"], "ms-settings:quiethours"),
    (6, ["Multitarea", "Multitasking"], "ms-settings:multitasking"),
    (6, ["Portapapeles", "Clipboard"], "ms-settings:clipboard"),
    (6, ["Escritorio remoto", "Remote Desktop"], "ms-settings:remotedesktop"),
    (6, ["Solucionar problemas", "Troubleshoot"], "ms-settings:troubleshoot"),
    (6, ["Activación", "Activation"], "ms-settings:activation"),
    (6, ["Para programadores", "For developers"], "ms-settings:developers"),
    (6, ["Acerca de este PC", "About this PC"], "ms-settings:about"),
    (7, ["Aplicaciones instaladas", "Installed apps"], "ms-settings:appsfeatures"),
    (7, ["Aplicaciones predeterminadas", "Default apps"], "ms-settings:defaultapps"),
    (7, ["Abrir videos con Dockito", "Open videos with Dockito"], "ms-settings:defaultapps?registeredAppUser=Dockito"),
    (7, ["Abrir al iniciar Windows", "Startup apps"], "ms-settings:startupapps"),
    (7, ["Características opcionales", "Optional features"], "ms-settings:optionalfeatures"),
    (7, ["Apps para sitios web", "Apps for websites"], "ms-settings:appsforwebsites"),
    (7, ["Reproducción de video", "Video playback"], "ms-settings:videoplayback"),
    (8, ["Tu información", "Your info"], "ms-settings:yourinfo"),
    (8, ["Contraseña, PIN y huella", "Password, PIN & fingerprint"], "ms-settings:signinoptions"),
    (8, ["Correo y cuentas", "Email & accounts"], "ms-settings:emailandaccounts"),
    (8, ["Familia y otros usuarios", "Family & other users"], "ms-settings:otherusers"),
    (8, ["Copia de seguridad", "Windows Backup"], "ms-settings:backup"),
    (8, ["Trabajo o escuela", "Work or school"], "ms-settings:workplace"),
    (9, ["Fecha y hora", "Date & time"], "ms-settings:dateandtime"),
    (9, ["Idioma y región", "Language & region"], "ms-settings:regionlanguage"),
    (9, ["Formato de fecha y números", "Regional format"], "ms-settings:regionformatting"),
    (9, ["Voz", "Speech"], "ms-settings:speech"),
    (10, ["Barra de juego", "Game Bar"], "ms-settings:gaming-gamebar"),
    (10, ["Capturas y grabaciones", "Captures"], "ms-settings:gaming-gamedvr"),
    (10, ["Modo de juego", "Game Mode"], "ms-settings:gaming-gamemode"),
    (11, ["Tamaño del texto", "Text size"], "ms-settings:easeofaccess-display"),
    (11, ["Puntero del mouse", "Mouse pointer"], "ms-settings:easeofaccess-mousepointer"),
    (11, ["Lupa", "Magnifier"], "ms-settings:easeofaccess-magnifier"),
    (11, ["Filtros de color", "Color filters"], "ms-settings:easeofaccess-colorfilter"),
    (11, ["Contraste", "Contrast themes"], "ms-settings:easeofaccess-highcontrast"),
    (11, ["Narrador", "Narrator"], "ms-settings:easeofaccess-narrator"),
    (11, ["Subtítulos", "Captions"], "ms-settings:easeofaccess-closedcaptioning"),
    (11, ["Teclado accesible", "Accessible keyboard"], "ms-settings:easeofaccess-keyboard"),
    (12, ["Seguridad de Windows (antivirus)", "Windows Security (antivirus)"], "ms-settings:windowsdefender"),
    (12, ["Permisos generales", "General permissions"], "ms-settings:privacy"),
    (12, ["Ubicación", "Location"], "ms-settings:privacy-location"),
    (12, ["Cámara", "Camera"], "ms-settings:privacy-webcam"),
    (12, ["Micrófono", "Microphone"], "ms-settings:privacy-microphone"),
    (12, ["Notificaciones", "Notifications"], "ms-settings:privacy-notifications"),
    (12, ["Encontrar mi dispositivo", "Find my device"], "ms-settings:findmydevice"),
    (13, ["Historial de actualizaciones", "Update history"], "ms-settings:windowsupdate-history"),
    (13, ["Opciones avanzadas", "Advanced options"], "ms-settings:windowsupdate-options"),
    (13, ["Actualizaciones opcionales", "Optional updates"], "ms-settings:windowsupdate-optionalupdates"),
    (13, ["Recuperación", "Recovery"], "ms-settings:recovery"),
];

/// Salidas de audio que caben a la vez.
const OUTPUTS: usize = 5;
/// Ancho útil de la página.
const IN: f32 = W - SIDE - 48.0;

pub struct Pc {
    pub quick: Quick,
    facts: pc::Facts,
    /// Solo mientras se ve Optimizar.
    pub tune: Option<Tune>,
}

impl Pc {
    /// Filas de la lista que se desliza, y cuántas caben.
    pub fn list(&self) -> (usize, usize) {
        match &self.tune {
            Some(t) => (t.boot.len(), BOOTS),
            None => (self.quick.state().outputs.as_ref().map_or(0, Vec::len), OUTPUTS),
        }
    }
}

/// Lo que coincide con lo escrito: nombre, dónde está, dibujo, color y a dónde lleva.
type Hit = (&'static str, &'static str, &'static str, u32, Do);

pub fn results(text: &str) -> Vec<Hit> {
    let l = lang::en() as usize;
    let sections = SECTIONS.iter().enumerate().map(|(i, s)| (s.0, tr("Mi PC", "My PC"), s, Do::Tab(PC + i)));
    let own = TABS.iter().enumerate().map(|(i, s)| (s.0, "Dockito", s, Do::Tab(i)));
    let pages = PAGES.iter().map(|&(i, name, page)| (name, SECTIONS[i].0[l], &SECTIONS[i], Do::Open(page)));
    let mut out: Vec<(usize, Hit)> = sections.chain(own).chain(pages).chain([(["Borrar archivos temporales", "Delete temporary files"], SECTIONS[15].0[l], &SECTIONS[15], Do::Tab(TUNE))])
        // Vale en cualquiera de los dos idiomas: se ve el nombre en el de la app.
        .filter_map(|(name, place, s, act)| Some((name.iter().filter_map(|n| query::score(n, text)).min()?, (name[l], place, s.1, s.2, act))))
        .collect();
    out.sort_by_key(|h| h.0);
    out.into_iter().map(|h| h.1).take(10).collect()
}

fn free(what: Option<(u64, u64)>) -> String {
    what.map_or(String::new(), |(free, all)| say!("{} libres de {}", "{} free of {}", query::bytes(free), query::bytes(all)))
}

impl Ui<'_> {
    /// Nombre a la izquierda y dato a la derecha; `room` es lo que ocupa lo que vaya después.
    fn info(&mut self, label: &str, value: &str, room: f32) -> f32 {
        let cy = self.row(label);
        self.fit(value, W - 40.0 - room, cy, 1.0, 13.0, 400, self.dim(), 330.0 - room);
        cy
    }

    /// Barra de cuánto está usado.
    fn used(&mut self, label: &str, what: Option<(u64, u64)>) {
        let Some((left, all)) = what else {
            self.row(label);
            return;
        };
        let cy = self.y + ROW / 2.0;
        self.text(label, SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(&free(what), W - 40.0, cy - 8.0, 1.0, 12.5, 400, self.dim());
        self.gauge(SIDE + 40.0, cy + 11.0, IN - 32.0, left, all);
        self.y += ROW;
    }

    fn gauge(&mut self, x: f32, cy: f32, w: f32, left: u64, all: u64) {
        let used = 1.0 - left as f32 / all as f32;
        self.fill(x, cy - 3.0, w, 6.0, 3.0, self.fg, 0.15);
        self.fill(x, cy - 3.0, (w * used).max(6.0), 6.0, 3.0, if used > 0.9 { 0xff453a } else { accent() }, 1.0);
    }

    fn volume_row(&mut self, s: &State) {
        match s.volume {
            Some((v, quiet)) => self.track(tr("Volumen", "Volume"), if quiet { 0.0 } else { v }, "pc_volumen", (0.0, 1.0, 0.02), percent),
            None => _ = self.info(tr("Volumen", "Volume"), if s.outputs.is_some() { tr("No hay salidas de audio", "No audio outputs") } else { "" }, 0.0),
        }
    }

    fn light_row(&mut self, s: &State) {
        if let Some(v) = s.light {
            self.track(tr("Brillo", "Brightness"), v, "pc_brillo", (0.0, 1.0, 0.02), percent);
        }
    }

    /// Un interruptor de Windows.
    fn own(&mut self, label: &str, hint: &str, key: &'static str) {
        self.switch(label, hint, pc::get(key) > 0.5, Do::Flip(key));
    }

    fn tune(&mut self, p: &Pc, first: usize) {
        let Some(t) = &p.tune else { return };
        let f = *t.found.lock().unwrap();
        self.button(tr("Optimizar todo", "Optimize All"), W - 24.0 - 130.0, 38.0, 130.0, self.fg, Do::Sweep(true));
        self.card(2);
        let wait = tr("Calculando…", "Calculating…").to_string();
        let temp = match (f.busy, f.freed, f.temp) {
            (true, ..) | (_, _, None) => wait.clone(),
            (_, Some(n), _) if n > 0 => say!("Listo: se liberaron {}.", "Done: {} freed.", query::bytes(n)),
            (_, _, Some(0)) => tr("Todo limpio.", "All clean.").into(),
            (_, _, Some(n)) => say!("{}. Solo lo que lleva más de un día sin usarse.", "{}. Only what has not been used for over a day.", query::bytes(n)),
        };
        let bin = f.bin.map_or(wait, |n| if n == 0 { tr("Vacía.", "Empty.").into() } else { query::bytes(n) });
        for (name, hint, label, act) in [
            (tr("Archivos temporales", "Temporary files"), temp, tr("Borrar", "Delete"), Do::Sweep(false)),
            (tr("Papelera", "Recycle Bin"), bin, tr("Vaciar", "Empty"), Do::Bin),
        ] {
            let cy = self.y + ROW / 2.0;
            self.text(name, SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(&hint, SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.button(label, W - 40.0 - 90.0, cy, 90.0, self.fg, act);
            self.y += ROW;
        }
        self.y += 14.0;
        self.card(3);
        self.own(tr("Sugerencias y anuncios de Windows", "Windows suggestions and ads"), tr("Consejos, apps sugeridas y las que se instalan solas.", "Tips, suggested apps and the ones that install themselves."), "pc_sugerencias");
        self.own(tr("Grabar siempre mientras juegas", "Always record while you play"), tr("Apagado, los juegos van más ligeros.", "When off, games run lighter."), "pc_grabar");
        self.own(tr("Modo de juego", "Game Mode"), tr("Windows le da prioridad al juego que tengas abierto.", "Windows gives priority to the game you are playing."), "pc_juego");
        self.y += 24.0;
        self.text(tr("Abren al iniciar Windows", "Open when Windows starts"), SIDE + 40.0, self.y, 0.0, 12.0, 600, self.dim());
        self.button(tr("Ver todas", "See All"), W - 24.0 - 90.0, self.y, 90.0, self.fg, Do::Open("ms-settings:startupapps"));
        self.y += 20.0;
        let first = first.min(t.boot.len().saturating_sub(BOOTS));
        self.card(t.boot.len().clamp(1, BOOTS));
        if t.boot.is_empty() {
            self.row(tr("Ninguna app tuya abre sola.", "None of your apps opens by itself."));
        }
        let top = self.y;
        for (i, b) in t.boot.iter().enumerate().skip(first).take(BOOTS) {
            self.switch("", "", b.on, Do::Boot(i));
            self.fit(b.label(), SIDE + 40.0, self.y - ROW / 2.0, 0.0, 14.0, 400, self.fg, IN - 100.0);
        }
        self.scrollbar(top, first, t.boot.len(), BOOTS);
    }

    /// Windows vestido de Dockito; lo pone `theme`.
    fn style(&mut self) {
        let c = self.cfg;
        self.sheet(56.0);
        let (fill, edge) = match &*c.cursors { "blanco" => (0xffffff, 0x202024), "acento" => (c.accent, 0xffffff), _ => (0x101012, 0xffffff) };
        let all = crate::cursor::pointers();
        let straight = |px: Vec<u32>| px.iter().map(|c| { let a = c >> 24; a << 24 | [16, 8, 0].iter().map(|s| (c >> s & 255) * a / 255 << s).sum::<u32>() }).collect::<Vec<u32>>();
        for (i, p) in all.iter().take(8).enumerate() {
            let r = self.px(SIDE + 40.0 + i as f32 * 29.0, self.y + 14.0, 28.0, 28.0);
            let n = r.w.round() as usize;
            let px = straight(p.draw(n, fill, edge, 0));
            self.c.image(&Img { n: n as i32, px }, r, if c.cursors == "windows" { 0.35 } else { 1.0 });
        }
        let rgb = crate::theme::folder_color(c);
        for (i, name) in ["carpeta", "descargas", "equipo", "red", "papelera", "disco"].iter().enumerate() {
            let r = self.px(W - 40.0 - 36.0 - (5 - i) as f32 * 38.0, self.y + 10.0, 36.0, 36.0);
            let n = r.w.round() as usize;
            let px = straight(crate::icons::draw(name, rgb, n));
            self.c.image(&Img { n: n as i32, px }, r, if c.win_icons == "windows" { 0.35 } else { 1.0 });
        }
        self.y += 66.0;
        self.card(2);
        self.segments(tr("Puntero", "Pointer"), "punteros", &[("Windows", "windows"), (tr("Negro", "Black"), "negro"), (tr("Blanco", "White"), "blanco"), (tr("Acento", "Accent"), "acento")]);
        self.slider(tr("Tamaño", "Size"), "punteros_tamano", (32.0, 96.0, 16.0), |v| format!("{v:.0} px"));
        self.y += 10.0;
        self.card(3);
        self.segments(tr("Carpetas e iconos", "Folders and icons"), "iconos_windows", &[("Windows", "windows"), (tr("Azul", "Blue"), "azul"), (tr("Acento", "Accent"), "acento"), (tr("Oscuro", "Dark"), "oscuro")]);
        self.flag(tr("Windows con tu color de acento", "Windows in your accent color"), tr("Botones, selección y menús, con el color de Dockito.", "Buttons, selection and menus, in Dockito's color."), "acento_windows");
        self.flag(tr("También en los bordes de las ventanas", "On window borders too"), tr("Necesita la opción de arriba.", "Needs the option above."), "bordes_windows");
        self.y += 10.0;
        self.card(4);
        self.segments(tr("Sonidos", "Sounds"), "sonidos", &[("Windows", "windows"), (tr("Suaves", "Soft"), "suave"), (tr("Ninguno", "None"), "nada")]);
        self.flag(tr("Tu fondo en la pantalla de bloqueo", "Your wallpaper on the lock screen"), tr("Cambia cuando cambies el fondo.", "Changes when you change the wallpaper."), "bloqueo");
        self.flag(tr("Oscuro de noche", "Dark at night"), tr("De 7 p. m. a 7 a. m., en Windows y en tus apps.", "From 7 pm to 7 am, in Windows and your apps."), "noche");
        self.flag(tr("Volumen de cristal", "Glass volume"), tr("Con las teclas de volumen, en vez del cuadro de Windows.", "With the volume keys, instead of the Windows box."), "volumen");
        let (all, on) = (crate::theme::everywhere(), c.win_icons != "windows");
        let note = if on && !all { tr("Tus carpetas normales siguen como estaban: falta tu permiso.", "Your regular folders have not changed: they need your permission.") } else { tr("Al apagar algo, Windows vuelve a como estaba.", "Turn something off and Windows goes back to how it was.") };
        self.text(note, SIDE + 24.0, H - 18.0, 0.0, 11.5, 400, self.dim());
        if all != on {
            self.button(if on { tr("Cambiarlas…", "Change them…") } else { tr("Quitar de las carpetas", "Remove from folders") }, W - 24.0 - 160.0, H - 18.0, 160.0, self.fg, Do::Folders(on));
        }
    }

    /// Las páginas de Windows de esa sección, en dos columnas.
    fn pages(&mut self, section: usize) {
        self.y += 22.0;
        self.text(tr("En la Configuración de Windows", "In Windows Settings"), SIDE + 40.0, self.y, 0.0, 12.0, 600, self.dim());
        self.y += 16.0;
        let (w, h) = ((IN - 10.0) / 2.0, 38.0);
        for (n, (_, name, page)) in PAGES.iter().filter(|p| p.0 == section).enumerate() {
            let (x, y) = (SIDE + 24.0 + (n % 2) as f32 * (w + 10.0), self.y + (n / 2) as f32 * (h + 8.0));
            let hot = self.zone(x, y, w, h, Do::Open(page));
            self.fill(x, y, w, h, 12.0, self.card, self.veil);
            if hot {
                self.fill(x, y, w, h, 12.0, self.fg, 0.08);
            }
            self.fit(name[lang::en() as usize], x + 16.0, y + h / 2.0, 0.0, 13.0, 400, self.fg, w - 48.0);
            self.text("\u{e8a7}", x + w - 14.0, y + h / 2.0, 1.0, 11.0, 400, self.dim());
        }
    }

    /// Una ficha de la portada. Con `flip`, su círculo enciende y apaga.
    fn tile(&mut self, n: usize, tab: usize, on: bool, status: &str, flip: Option<&'static str>, go: Do) {
        let (name, glyph, rgb) = SECTIONS[tab - PC];
        let (w, h) = ((IN - 24.0) / 3.0, 94.0);
        let (x, y) = (SIDE + 24.0 + (n % 3) as f32 * (w + 12.0), self.y + (n / 3) as f32 * (h + 12.0));
        let hot = self.zone(x, y, w, h, go);
        self.fill(x, y, w, h, 16.0, self.card, self.veil);
        if hot {
            self.fill(x, y, w, h, 16.0, self.fg, 0.06);
        }
        if self.veil < 1.0 {
            self.ring(x, y, w, h, 16.0, 0xffffff, 0.16, 1.0);
        }
        if let Some(key) = flip {
            self.zone(x + 10.0, y + 10.0, 40.0, 40.0, Do::Flip(key));
        }
        self.fill(x + 13.0, y + 13.0, 34.0, 34.0, 17.0, if on { rgb } else { self.fg }, if on { 1.0 } else { 0.16 });
        self.text(glyph, x + 30.0, y + 30.0, 0.5, 15.0, 400, if on { 0xffffff } else { self.fg });
        self.text(if tab == DEVICES { "Bluetooth" } else { name[lang::en() as usize] }, x + 14.0, y + 61.0, 0.0, 13.0, 600, self.fg);
        self.fit(status, x + 14.0, y + 78.0, 0.0, 11.5, 400, self.dim(), w - 26.0);
    }

    fn face(&mut self, f: &pc::Facts, x: f32, y: f32, d: f32) {
        match f.user.get().and_then(|u| u.1.as_ref()) {
            Some(img) => self.c.image(img, self.px(x, y, d, d), 1.0),
            None => {
                self.fill(x, y, d, d, d / 2.0, accent(), 1.0);
                self.text("\u{e77b}", x + d / 2.0, y + d / 2.0, 0.5, d * 0.45, 400, 0xffffff);
            }
        }
    }

    fn front(&mut self, p: &Pc, s: &State, raw: &Photo, lens: Lens) {
        let f = &p.facts;
        self.y = 24.0;
        self.sheet(100.0);
        let (x, y) = (SIDE + 38.0, self.y + 14.0);
        self.view(raw, lens, x, y, 128.0, 72.0);
        self.fit(&f.pc, x + 146.0, y + 13.0, 0.0, 19.0, 600, self.fg, 250.0);
        self.fit(&f.model, x + 146.0, y + 38.0, 0.0, 12.5, 400, self.dim(), 250.0);
        self.fit(&f.windows, x + 146.0, y + 58.0, 0.0, 12.5, 400, self.dim(), 250.0);
        self.zone(W - 92.0, y + 10.0, 52.0, 52.0, Do::Tab(ACCOUNT));
        self.face(f, W - 92.0, y + 10.0, 52.0);
        self.y += 112.0;

        let known = s.outputs.is_some();
        let radio = |i: usize| match s.radios[i] {
            Some(true) => tr("Activado", "On"),
            Some(false) => tr("Desactivado", "Off"),
            None if known => tr("No disponible", "Not available"),
            None => "",
        };
        let net = if s.network.is_empty() { radio(0) } else { &s.network };
        self.tile(0, NET, !s.network.is_empty() || s.radios[0] == Some(true), net, s.radios[0].map(|_| "pc_wifi"), Do::Tab(NET));
        self.tile(1, DEVICES, s.radios[1] == Some(true), radio(1), s.radios[1].map(|_| "pc_bluetooth"), Do::Tab(DEVICES));
        let out = s.outputs.iter().flatten().find(|o| o.on).map_or(if known { tr("Sin salidas de audio", "No audio outputs") } else { "" }, |o| &o.name);
        self.tile(2, SOUND, s.volume.is_some_and(|v| !v.1), out, s.volume.map(|_| "pc_silencio"), Do::Tab(SOUND));
        self.tile(3, SYSTEM, true, &free(pc::disk()), None, Do::Tab(SYSTEM));
        let charge = shell::battery().map(|(n, plugged)| if plugged { say!("Batería: {n} %, cargando", "Battery: {n}%, charging") } else { say!("Batería: {n} %", "Battery: {n}%") });
        self.tile(4, SCREEN, true, &charge.unwrap_or_else(size), None, Do::Tab(SCREEN));
        self.tile(5, WINDOWS, true, tr("Buscar actualizaciones", "Check for updates"), None, Do::Open("ms-settings:windowsupdate-action"));
        self.y += 2.0 * 106.0;

        self.card(3 + s.light.is_some() as usize);
        self.volume_row(s);
        self.light_row(s);
        self.own(tr("Modo oscuro", "Dark mode"), tr("En Windows y en tus apps.", "In Windows and in your apps."), "pc_oscuro");
        self.flag(tr("Abrir esta ventana en vez de la de Windows", "Open this window instead of the Windows one"), tr("Con Win + I, el engranaje o el icono de Configuración.", "With Win + I, the gear or the Settings icon."), "configuracion");
        self.button(tr("Abrir la de Windows", "Open the Windows One"), SIDE + 24.0, H - 30.0, 170.0, self.fg, Do::Open("ms-settings:home"));
    }

    fn found(&mut self, text: &str) {
        self.title(tr("Resultados", "Results"));
        let hits = results(text);
        if hits.is_empty() {
            self.card(1);
            self.row(&say!("No hay ajustes con “{text}”.", "No settings match “{text}”."));
            return;
        }
        self.card(hits.len());
        for (name, place, glyph, rgb, act) in hits {
            let cy = self.y + ROW / 2.0;
            let away = matches!(act, Do::Open(_));
            if self.zone(SIDE + 24.0, self.y, IN, ROW, act) {
                self.fill(SIDE + 24.0, self.y, IN, ROW, 12.0, self.fg, 0.06);
            }
            self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 7.0, rgb, 1.0);
            self.text(glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, 0xffffff);
            self.text(name, SIDE + 80.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(place, SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.text(if away { "\u{e8a7}" } else { "\u{e76c}" }, W - 40.0, cy, 1.0, 11.0, 400, self.dim());
            self.y += ROW;
        }
    }

    pub fn control(&mut self, tab: usize, first: usize, p: &Pc, text: &str, raw: &Photo, lens: Lens) {
        let s = &*p.quick.state();
        if !text.trim().is_empty() {
            return self.found(text.trim());
        }
        if tab == PC {
            return self.front(p, s, raw, lens);
        }
        self.title(SECTIONS[tab - PC].0[lang::en() as usize]);
        match tab {
            NET => {
                self.card(1 + s.radios[0].is_some() as usize);
                if let Some(on) = s.radios[0] {
                    self.switch("Wi-Fi", "", on, Do::Flip("pc_wifi"));
                }
                let none = tr("Sin conexión", "Not connected");
                let cy = self.info(tr("Conectado a", "Connected to"), if s.network.is_empty() { none } else { &s.network }, 110.0);
                self.button(tr("Ver redes", "Networks"), W - 40.0 - 96.0, cy, 96.0, self.fg, Do::Network);
            }
            DEVICES => {
                self.card(3 + s.radios[1].is_some() as usize);
                if let Some(on) = s.radios[1] {
                    self.switch("Bluetooth", "", on, Do::Flip("pc_bluetooth"));
                }
                self.track(tr("Velocidad del mouse", "Mouse speed"), pc::get("pc_raton"), "pc_raton", (1.0, 20.0, 1.0), |v| format!("{v:.0}"));
                self.track(tr("Líneas por giro de la rueda", "Lines per scroll"), pc::get("pc_rueda"), "pc_rueda", (1.0, 20.0, 1.0), |v| format!("{v:.0}"));
                self.own(tr("Mouse para zurdos", "Left-handed mouse"), tr("Cambia el botón izquierdo por el derecho.", "Swaps the left and right buttons."), "pc_zurdo");
            }
            SOUND => {
                self.card(1 + s.volume.is_some() as usize * 2 + s.extras.is_some() as usize);
                self.volume_row(s);
                if let Some((_, quiet)) = s.volume {
                    self.switch(tr("Silencio", "Mute"), "", quiet, Do::Flip("pc_silencio"));
                    match s.extras {
                        Some((db, even)) => {
                            self.track(tr("Más graves", "Bass boost"), db as f32, "pc_graves", (0.0, 24.0, 3.0), |v| if v > 0.0 { format!("{v:.0} dB") } else { tr("No", "Off").into() });
                            self.switch(tr("Volumen parejo", "Even volume"), tr("Sube lo que suena bajito y frena lo muy fuerte.", "Raises quiet sounds and tames very loud ones."), even, Do::Flip("pc_parejo"));
                        }
                        // Sin inventar controles que no harían nada.
                        None => {
                            let cy = self.y + ROW / 2.0;
                            self.text(tr("Mejoras de sonido", "Sound enhancements"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
                            self.text(tr("El controlador de esta salida no usa las de Windows.", "This output's driver does not use the Windows ones."), SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
                            self.button(tr("Ver opciones", "Options"), W - 40.0 - 110.0, cy, 110.0, self.fg, Do::Open("ms-settings:sound-defaultoutputproperties"));
                            self.y += ROW;
                        }
                    }
                }
                let all = s.outputs.as_deref().unwrap_or_default();
                let first = first.min(all.len().saturating_sub(OUTPUTS));
                if !all.is_empty() {
                    self.y += 14.0;
                    self.card(all.len().min(OUTPUTS));
                }
                for (i, o) in all.iter().enumerate().skip(first).take(OUTPUTS) {
                    let cy = self.y + ROW / 2.0;
                    self.zone(SIDE + 24.0, self.y, IN, ROW, Do::Output(i));
                    self.fill(SIDE + 38.0, cy - 15.0, 30.0, 30.0, 15.0, if o.on { accent() } else { self.fg }, if o.on { 1.0 } else { 0.14 });
                    self.text(o.glyph, SIDE + 53.0, cy, 0.5, 14.0, 400, if o.on { 0xffffff } else { self.fg });
                    self.fit(&o.name, SIDE + 80.0, cy, 0.0, 14.0, if o.on { 600 } else { 400 }, self.fg, IN - 110.0);
                    if o.on {
                        self.text("\u{e73e}", W - 40.0, cy, 1.0, 13.0, 400, self.fg);
                    }
                    self.y += ROW;
                }
            }
            SCREEN => {
                self.card(2 + s.light.is_some() as usize);
                self.light_row(s);
                self.info(tr("Pantalla principal", "Main display"), &size(), 0.0);
                self.own(tr("Modo oscuro", "Dark mode"), tr("En Windows y en tus apps.", "In Windows and in your apps."), "pc_oscuro");
            }
            LOOK => {
                self.sheet(118.0);
                self.view(raw, lens, SIDE + 38.0, self.y + 14.0, 160.0, 90.0);
                self.text(tr("Fondo de pantalla", "Background"), SIDE + 216.0, self.y + 42.0, 0.0, 14.0, 600, self.fg);
                self.button(tr("Elegir imagen…", "Choose Image…"), SIDE + 216.0, self.y + 76.0, 130.0, self.fg, Do::Wallpaper);
                self.button(tr("Personalizar…", "Customize…"), SIDE + 354.0, self.y + 76.0, 120.0, self.fg, Do::Tab(WALL));
                self.y += 132.0;
                self.card(1);
                let cy = self.info(tr("Punteros, color, sonidos y bloqueo", "Pointers, color, sounds and lock screen"), "", 0.0);
                self.button(tr("Estilo Dockito", "Dockito Style"), W - 40.0 - 120.0, cy, 120.0, self.fg, Do::Tab(STYLE));
                self.y += 14.0;
                self.card(2);
                self.own(tr("Modo oscuro", "Dark mode"), tr("En Windows y en tus apps.", "In Windows and in your apps."), "pc_oscuro");
                self.own(tr("Transparencia de Windows", "Windows transparency"), tr("En sus menús y ventanas. No cambia el cristal de Dockito.", "In its menus and windows. Does not change Dockito's glass."), "pc_transparencia");
            }
            SYSTEM => {
                self.card(4);
                self.used(tr("Almacenamiento", "Storage"), pc::disk());
                self.used(tr("Memoria", "Memory"), pc::memory());
                self.info(tr("Procesador", "Processor"), &p.facts.cpu, 0.0);
                self.info("Windows", &p.facts.windows, 0.0);
            }
            INSTALLED => {
                self.card(1);
                let cy = self.info(tr("Apps en segundo plano", "Apps in the background"), "", 0.0);
                self.button(tr("Ver y cerrar", "View and Close"), W - 40.0 - 120.0, cy, 120.0, self.fg, Do::Tab(BACK));
            }
            ACCOUNT => {
                self.sheet(92.0);
                self.face(&p.facts, SIDE + 40.0, self.y + 16.0, 60.0);
                self.fit(p.facts.user.get().map_or("", |u| &u.0), SIDE + 118.0, self.y + 36.0, 0.0, 17.0, 600, self.fg, 340.0);
                self.text(&p.facts.pc, SIDE + 118.0, self.y + 58.0, 0.0, 12.5, 400, self.dim());
                self.y += 92.0;
            }
            TIME => {
                let (time, date) = shell::clock();
                self.sheet(92.0);
                self.text(&time, SIDE + 40.0, self.y + 36.0, 0.0, 26.0, 600, self.fg);
                self.text(&date, SIDE + 40.0, self.y + 66.0, 0.0, 13.0, 400, self.dim());
                self.y += 92.0;
            }
            GAMES => {
                self.card(1);
                self.own(tr("Modo de juego", "Game Mode"), tr("Windows le da prioridad al juego que tengas abierto.", "Windows gives priority to the game you are playing."), "pc_juego");
            }
            ACCESS => {
                self.card(1);
                self.own(tr("Efectos de animación", "Animation effects"), tr("Apagados, Windows y Dockito se mueven menos.", "When off, Windows and Dockito move less."), "pc_animaciones");
            }
            WINDOWS => {
                self.card(1);
                let cy = self.info(&p.facts.windows, "", 0.0);
                self.button(tr("Buscar actualizaciones", "Check for Updates"), W - 40.0 - 160.0, cy, 160.0, self.fg, Do::Open("ms-settings:windowsupdate-action"));
            }
            STYLE => return self.style(),
            TUNE => return self.tune(p, first),
            _ => self.y -= 14.0,
        }
        self.pages(tab - PC);
    }
}

/// Resolución y escala de la pantalla principal.
fn size() -> String {
    let r = App::screen();
    format!("{} × {}, {}", r.right - r.left, r.bottom - r.top, percent(unsafe { GetDpiForSystem() } as f32 / 96.0))
}

impl App {
    /// La Configuración propia, donde se dejó.
    pub fn open_control(&mut self) {
        let tab = self.settings.as_ref().map(|s| s.tab).filter(|t| *t >= PC).unwrap_or(PC);
        self.open_settings(Some(tab));
    }

    /// Los datos de Windows, solo mientras se ven.
    pub fn stock(&self, s: &mut Settings) {
        if s.tab < PC {
            s.pc = None;
        } else if s.pc.is_none() {
            s.pc = Some(Pc { quick: Quick::new(s.hwnd, WM_QUICK, Some(0), false), facts: pc::facts(s.hwnd, WM_QUICK, (60.0 * self.dpi) as i32), tune: None });
        }
        let Some(p) = &mut s.pc else { return };
        if s.tab != TUNE {
            p.tune = None;
        } else if p.tune.is_none() {
            let t = Tune::new();
            t.look(s.hwnd, WM_QUICK, false);
            p.tune = Some(t);
        }
    }

    /// Las carpetas normales, con permiso de administrador.
    pub fn run_folders(&mut self, on: bool, owner: Option<HWND>) {
        let text = tr("Las carpetas especiales ya cambiaron. Las normales son de todo el PC, y Windows pide permiso para cambiarlas.\n\nSolo lo pide esta vez y al quitarlas; cambiar de color no lo vuelve a pedir. Las del escritorio se ven al reiniciar.", "Special folders have already changed. Regular ones belong to the whole PC, and Windows asks for permission to change them.\n\nIt only asks now and when you remove them; changing color does not ask again. The ones on the desktop update after a restart.");
        if on && unsafe { MessageBoxW(owner, PCWSTR(wide(text).as_ptr()), w!("Dockito"), MB_OKCANCEL | MB_ICONINFORMATION) } != IDOK {
            return;
        }
        std::thread::spawn(move || crate::theme::all_folders(on, &shell::dir()));
    }

    /// Los botones de Optimizar.
    pub fn run_tune(&mut self, act: Do) {
        if matches!(act, Do::Bin) {
            self.act(Act::EmptyTrash);
        }
        let Some(s) = &mut self.settings else { return };
        let Some(t) = s.pc.as_mut().and_then(|p| p.tune.as_mut()) else { return };
        match act {
            Do::Boot(i) => t.boot.get_mut(i).into_iter().for_each(|b| b.set(!b.on)),
            Do::Bin => t.look(s.hwnd, WM_QUICK, false),
            _ => {
                t.look(s.hwnd, WM_QUICK, true);
                if matches!(act, Do::Sweep(true)) {
                    [("pc_sugerencias", 0.0), ("pc_grabar", 0.0), ("pc_juego", 1.0)].iter().for_each(|(k, v)| pc::set(k, *v));
                }
            }
        }
    }

    pub fn pc_get(&self, key: &str) -> f32 {
        let Some(p) = self.settings.as_ref().and_then(|s| s.pc.as_ref()) else { return 0.0 };
        let s = p.quick.state();
        let flag = |v: Option<bool>| v.unwrap_or(false) as u8 as f32;
        match key {
            "pc_volumen" => s.volume.map_or(0.0, |v| v.0),
            "pc_silencio" => flag(s.volume.map(|v| v.1)),
            "pc_graves" => s.extras.map_or(0.0, |e| e.0 as f32),
            "pc_parejo" => flag(s.extras.map(|e| e.1)),
            "pc_brillo" => s.light.unwrap_or(0.0),
            "pc_wifi" => flag(s.radios[0]),
            "pc_bluetooth" => flag(s.radios[1]),
            _ => pc::get(key),
        }
    }

    pub fn pc_set(&mut self, key: &str, v: f32) {
        let Some(p) = self.settings.as_ref().and_then(|s| s.pc.as_ref()) else { return };
        let on = v > 0.5;
        match key {
            "pc_volumen" => p.quick.send(Cmd::Volume(v)),
            "pc_silencio" => p.quick.send(Cmd::Mute(on)),
            "pc_graves" => p.quick.send(Cmd::Bass(v as i32)),
            "pc_parejo" => p.quick.send(Cmd::Even(on)),
            "pc_brillo" => p.quick.send(Cmd::Light(v)),
            "pc_wifi" => p.quick.send(Cmd::Radio(0, on)),
            "pc_bluetooth" => p.quick.send(Cmd::Radio(1, on)),
            _ => pc::set(key, v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_found() {
        assert!(PAGES.iter().all(|p| (1..SECTIONS.len()).contains(&p.0) && p.2.starts_with("ms-settings")));
        for (text, page) in [("resolucion", "ms-settings:display"), ("antivirus", "ms-settings:windowsdefender"), ("night light", "ms-settings:nightlight")] {
            assert!(matches!(results(text)[0].4, Do::Open(p) if p == page), "{text}");
        }
        assert!(matches!(results("sonido")[0].4, Do::Tab(SOUND)));
        assert!(matches!(results("temporales")[0].4, Do::Tab(TUNE)));
        assert!(results("zzzz").is_empty());
    }
}
