//! "Mi PC": la Configuración de Windows, en la misma ventana de los ajustes.
//! Lo que Windows deja cambiar se cambia aquí; lo demás abre su página.

use super::{settings::*, *};
use crate::{lean::{Go, Lean, THINGS}, pc, query, quick::{Cmd, Quick, State}, shell::day, space::{self, File, Space}, specs::{self, Specs}, tune::Tune};
use std::sync::{Arc, atomic::Ordering::Relaxed};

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
pub const STYLE: usize = PC + 14;
pub const TUNE: usize = PC + 15;
pub const SPACE: usize = PC + 16;
/// Dockito-Z (ver `specs`).
pub const ZED: usize = PC + 17;
/// Apps de inicio que caben a la vez.
const BOOTS: usize = 4;
/// La parte de Optimizar donde se ve la memoria, y cuántas apps caben en ella.
pub const RAM: usize = 2;
pub const USERS: usize = 5;
/// La de Windows ligero, y las cosas que caben.
const LEAN: usize = 1;
const THIN_OUT: usize = 6;
pub const SECTIONS: [([&str; 2], &str, u32); 18] = [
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
    (["Espacio", "Storage"], "\u{eda2}", 0xff9f0a),
    (["Dockito-Z", "Dockito-Z"], "\u{e950}", 0x5e5ce6),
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
    pub lean: Option<Lean>,
    /// Se conserva mientras se esté en "Mi PC": volver a mirar el disco tarda.
    pub space: Option<Space>,
    /// Solo mientras se ve Dockito-Z.
    pub specs: Option<Arc<Specs>>,
}

#[derive(Clone)]
pub enum Clean {
    Scan,
    View(usize),
    /// Muestra el archivo en su carpeta.
    Show(String),
    Trash(String),
    /// Las copias de un archivo: el primero se queda.
    Copies(Vec<String>),
    AllCopies,
    Remove(space::Program),
}

/// Filas que caben en las listas del escáner.
const SEEN: usize = 9;
/// Las de Dockito-Z, y lo que mide cada una.
const THIN: usize = 17;
const LOW: f32 = 26.0;

impl Pc {
    /// Filas de la lista que se desliza, y cuántas caben.
    pub fn list(&self, tab: usize, page: usize) -> (usize, usize) {
        if let Some(z) = self.specs.as_ref().filter(|_| tab == ZED) {
            return (z.pages.lock().unwrap()[z.page.load(Relaxed)].len(), THIN);
        }
        match (&self.tune, &self.space) {
            (_, Some(s)) if tab == SPACE => (s.rows(), SEEN),
            (Some(_), _) if page == LEAN => (self.lean.as_ref().map_or(0, |l| l.seen.lock().unwrap().things.iter().flatten().count()), THIN_OUT),
            (Some(t), _) => (t.boot.len(), BOOTS),
            _ => (self.quick.state().outputs.as_ref().map_or(0, Vec::len), OUTPUTS),
        }
    }
}

/// Lo que coincide con lo escrito: nombre, dónde está, dibujo, color y a dónde lleva.
type Hit = (&'static str, &'static str, &'static str, u32, Do);

pub fn results(text: &str) -> Vec<Hit> {
    scored(text).into_iter().map(|h| h.1).take(10).collect()
}

pub fn scored(text: &str) -> Vec<(usize, Hit)> {
    let l = lang::en() as usize;
    let sections = SECTIONS.iter().enumerate().map(|(i, s)| (s.0, tr("Mi PC", "My PC"), s, Do::Tab(PC + i)));
    let own = TABS.iter().enumerate().map(|(i, s)| (s.0, "Dockito", s, Do::Tab(i)));
    let pages = PAGES.iter().map(|&(i, name, page)| (name, SECTIONS[i].0[l], &SECTIONS[i], Do::Open(page)));
    let mut out: Vec<(usize, Hit)> = sections.chain(own).chain(pages).chain([(["Borrar archivos temporales", "Delete temporary files"], SECTIONS[15].0[l], &SECTIONS[15], Do::Tab(TUNE)), (["Aligerar Windows: telemetría, servicios, consumo", "Lighten Windows: telemetry, services, usage"], SECTIONS[15].0[l], &SECTIONS[15], Do::Tab(TUNE)), (["Archivos duplicados", "Duplicate files"], SECTIONS[16].0[l], &SECTIONS[16], Do::Tab(SPACE)), (["Desinstalar apps", "Uninstall apps"], SECTIONS[16].0[l], &SECTIONS[16], Do::Tab(SPACE)), (["Componentes del PC: procesador, memoria, gráfica, discos", "PC components: processor, memory, graphics, disks"], SECTIONS[17].0[l], &SECTIONS[17], Do::Tab(ZED)), (["Reportar un error o mandar una idea", "Report a bug or send an idea"], TABS[COMMUNITY].0[l], &TABS[COMMUNITY], Do::Tab(COMMUNITY))])
        // Vale en cualquiera de los dos idiomas: se ve el nombre en el de la app.
        .filter_map(|(name, place, s, act)| Some((name.iter().filter_map(|n| query::score(n, text)).min()?, (name[l], place, s.1, s.2, act))))
        .collect();
    out.sort_by_key(|h| h.0);
    out
}

/// Cada clase de `space`, lo de Windows, y los accesos del resumen: nombre, dibujo y color.
const SORTS: [([&str; 2], &str, u32); space::KINDS + 4] = [
    (["Apps", "Apps"], "\u{e71d}", 0x0a84ff),
    (["Videos", "Videos"], "\u{e714}", 0xbf5af2),
    (["Imágenes", "Pictures"], "\u{e91b}", 0xff9f0a),
    (["Música", "Music"], "\u{e8d6}", 0xff375f),
    (["Documentos", "Documents"], "\u{e8a5}", 0x30b158),
    (["Comprimidos e instaladores", "Archives & installers"], "\u{e7b8}", 0xac8e68),
    (["Otros archivos tuyos", "Your other files"], "\u{e7c3}", 0x32ade6),
    (["Datos de tus apps", "App data"], "\u{e950}", 0x5e5ce6),
    (["Windows y lo demás", "Windows and the rest"], "\u{e782}", 0x8e8e93),
    (["", ""], "\u{e8c8}", 0xff9f0a),
    (["", ""], "\u{eda2}", 0xff375f),
    (["", ""], "\u{e74d}", 0x8e8e93),
];

fn files(n: usize) -> String {
    if n == 1 { tr("1 archivo", "1 file").into() } else { say!("{n} archivos", "{n} files") }
}

fn copies(n: usize) -> String {
    if n == 1 { tr("1 copia", "1 copy").into() } else { say!("{n} copias", "{n} copies") }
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
        let x = self.pills(&parts_of_tune(), 0);
        self.button(tr("Optimizar todo", "Optimize All"), x - 10.0 - 110.0, 38.0, 110.0, self.fg, Do::Sweep(true));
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
        self.scrollbar(top, BOOTS as f32 * ROW, first, t.boot.len(), BOOTS);
    }

    /// Quién usa la memoria, y cómo dejársela libre a un juego.
    pub fn ram(&mut self, first: usize, all: &[Back]) {
        self.title(tr("Optimizar", "Optimize"));
        self.pills(&parts_of_tune(), RAM);
        let ((used, total), last) = (crate::ram::used(), *crate::ram::LAST.lock().unwrap());
        self.card(4);
        let cy = self.y + ROW / 2.0;
        self.text(tr("Memoria en uso", "Memory in use"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        self.text(&say!("{} de {}  ·  {} en caché", "{} of {}  ·  {} cached", query::bytes(used), query::bytes(total), query::bytes(crate::ram::cached())), W - 40.0, cy - 8.0, 1.0, 12.5, 400, self.dim());
        self.gauge(SIDE + 40.0, cy + 11.0, IN - 32.0, total - used, total);
        self.y += ROW;
        let cy = self.y + ROW / 2.0;
        self.text(tr("Liberar memoria", "Free up memory"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        let hint = match last {
            (true, _) => tr("Liberando…", "Freeing…").into(),
            (_, Some(l)) => freed(l),
            _ => tr("Cierra las que marques y las demás sueltan lo que no usan.", "Closes the ones you mark; the rest release what they are not using.").to_string(),
        };
        self.text(&hint, SIDE + 40.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
        if !last.0 {
            self.button(tr("Liberar", "Free Up"), W - 40.0 - 90.0, cy, 90.0, self.fg, Do::Free);
        }
        self.y += ROW;
        self.flag(tr("Hacerlo solo al abrir un juego", "Do it when a game opens"), tr("Una vez por juego y sin preguntar. El juego no se toca.", "Once per game, without asking. The game is not touched."), "ram_juegos");
        self.switch(tr("Limpieza a fondo", "Deep clean"), tr("Como RAMMap: también lo de Windows y la caché. Pide permiso una sola vez.", "Like RAMMap: also Windows itself and the cache. Asks for permission only once."), crate::ram::deep(), Do::Deep);
        self.y += 22.0;
        let apps: u64 = all.iter().map(|b| b.mem).sum();
        self.text(&say!("Tus apps: {}  ·  Windows y lo demás: {}", "Your apps: {}  ·  Windows and the rest: {}", query::bytes(apps), query::bytes(used.saturating_sub(apps))), SIDE + 24.0, self.y, 0.0, 12.0, 600, self.fg);
        self.text(tr("Cerrar", "Close"), W - 40.0, self.y, 1.0, 12.0, 600, self.fg);
        self.y += 16.0;
        self.card(all.len().clamp(1, USERS));
        if all.is_empty() {
            self.row(tr("Mirando qué hay abierto…", "Checking what is open…"));
        }
        let top = self.y;
        for b in all.iter().skip(first).take(USERS) {
            let cy = self.y + ROW / 2.0;
            let on = self.cfg.shut.iter().any(|s| s.0 == "juego" && s.1 == b.path);
            self.zone(SIDE + 24.0, self.y, IN, ROW, Do::Shut(b.path.clone()));
            self.icon(b.icon.as_deref(), cy);
            self.fit(&b.name, SIDE + 80.0, cy - 8.0, 0.0, 14.0, 400, self.fg, 300.0);
            let mem = query::bytes(b.mem);
            self.text(&if !b.open { tr("Cerrada", "Closed").into() } else if b.shown { say!("{mem} · con ventana abierta", "{mem} · has an open window") } else { mem }, SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            self.toggle(W - 40.0 - 42.0, cy, on);
            self.y += ROW;
        }
        self.scrollbar(top, USERS as f32 * ROW, first, all.len(), USERS);
        for (i, t) in [
            tr("Las que tienen ventana abierta no se cierran. Las cerradas no vuelven solas.", "Apps with an open window are never closed. Closed ones stay closed."),
            tr("Para bajar lo de Windows: Windows ligero, y las apps de inicio en Limpieza.", "To lower the Windows part: turn off extras in Light Windows, and startup apps in Cleanup."),
        ].into_iter().enumerate() {
            self.fit(t, SIDE + 24.0, H - 38.0 + i as f32 * 18.0, 0.0, 11.5, 400, self.dim(), IN);
        }
    }

    /// Lo que Windows trae encendido de más, y lo que gasta.
    fn lean(&mut self, p: &Pc, first: usize) {
        let Some(l) = &p.lean else { return };
        self.pills(&parts_of_tune(), 1);
        let s = l.seen.lock().unwrap().clone();
        self.card(1);
        let cy = self.y + ROW / 2.0;
        self.text(tr("Memoria en uso", "Memory in use"), SIDE + 40.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
        if s.ram.1 > 0 {
            let text = say!("{} de {} · {} procesos", "{} of {} · {} processes", query::bytes(s.ram.0), query::bytes(s.ram.1), s.procs);
            self.text(&text, W - 40.0, cy - 8.0, 1.0, 12.5, 400, self.dim());
            self.gauge(SIDE + 40.0, cy + 11.0, IN - 32.0, s.ram.1 - s.ram.0, s.ram.1);
        }
        self.y += ROW + 14.0;
        let here = || THINGS.iter().enumerate().filter_map(|(i, t)| Some((i, t, (*s.things.get(i)?)?)));
        self.card(here().count().clamp(1, THIN_OUT));
        let top = self.y;
        if s.things.is_empty() {
            self.row(tr("Mirando qué tiene encendido Windows…", "Checking what Windows has on…"));
        }
        for (i, t, (on, mem)) in here().skip(first).take(THIN_OUT) {
            let y = self.y;
            self.switch(t.name(), t.hint(), l.shown(i, on), Do::Lean(Go::Flip(i)));
            if on && mem > 0 {
                self.text(&query::bytes(mem), W - 40.0 - 54.0, y + ROW / 2.0 - 8.0, 1.0, 12.5, 400, self.dim());
            }
        }
        self.scrollbar(top, THIN_OUT as f32 * ROW, first, here().count(), THIN_OUT);
        self.y += 26.0;
        let moved = l.want.iter().any(Option::is_some);
        let left = here().any(|(_, t, (on, _))| t.usual && on);
        let text = match (s.busy, s.saved) {
            (true, _) => tr("Un momento…", "One moment…").to_string(),
            (_, Some(n)) if n > 0 && !moved => say!("Lo que apagaste usaba {}.", "What you turned off was using {}.", query::bytes(n)),
            _ if moved || left => tr("Windows te pedirá permiso una vez.", "Windows will ask for permission once.").into(),
            _ => tr("Windows ya va ligero.", "Windows is already light.").into(),
        };
        self.text(&text, SIDE + 32.0, self.y, 0.0, 12.5, 400, self.fg);
        if !s.busy && !s.things.is_empty() {
            if moved || left {
                self.button(if moved { tr("Aplicar", "Apply") } else { tr("Aligerar Windows", "Lighten Windows") }, W - 24.0 - 140.0, self.y, 140.0, self.fg, Do::Lean(Go::Apply));
            }
            if s.saved.is_some() && !moved {
                let x = if left { W - 24.0 - 140.0 - 10.0 - 110.0 } else { W - 24.0 - 110.0 };
                self.button(tr("Como estaba", "Put It Back"), x, self.y, 110.0, self.fg, Do::Lean(Go::Back));
            }
        }
        self.y += 32.0;
        for t in [
            tr("Se anota cómo estaba todo, y vuelve igual al desinstalar Dockito.", "How everything was is noted, and it goes back when you uninstall Dockito."),
            tr("Sigue la guía de Microsoft para Windows IoT. No toca el antivirus ni las actualizaciones.", "It follows the Microsoft guide for Windows IoT. Antivirus and updates are not touched."),
        ] {
            self.text(t, SIDE + 32.0, self.y, 0.0, 12.0, 400, self.dim());
            self.y += 18.0;
        }
    }

    /// El escáner: en qué se va el disco, y qué se puede borrar.
    /// Las partes de una página, a todo lo ancho.
    pub fn sorts(&mut self, names: &[&str], on: usize, act: fn(usize) -> Do) {
        let w = IN / names.len() as f32;
        self.fill(SIDE + 24.0, self.y, IN, 32.0, 16.0, self.fg, 0.1);
        for (i, name) in names.iter().enumerate() {
            let at = SIDE + 24.0 + i as f32 * w;
            self.zone(at, self.y, w, 32.0, act(i));
            if i == on {
                self.fill(at + 2.0, self.y + 2.0, w - 4.0, 28.0, 14.0, accent(), 1.0);
            }
            self.text(name, at + w / 2.0, self.y + 16.0, 0.5, 12.5, 400, if i == on { 0xffffff } else { self.fg });
        }
        self.y += 44.0;
    }

    /// Dockito-Z: cada componente, renglón por renglón.
    fn specs(&mut self, z: &Specs, page: usize, first: usize) {
        let page = page.min(specs::PAGES - 1);
        z.page.store(page, Relaxed);
        self.button(if z.copied.load(Relaxed) { tr("Copiado", "Copied") } else { tr("Copiar todo", "Copy All") }, W - 24.0 - 110.0, 38.0, 110.0, self.fg, Do::Report);
        self.sorts(&specs::titles(), page, |i| Do::Guide(Some(i)));
        let all = &z.pages.lock().unwrap()[page];
        let first = first.min(all.len().saturating_sub(THIN));
        self.sheet(all.len().clamp(1, THIN) as f32 * LOW);
        if all.is_empty() {
            self.text(tr("Leyendo tu PC…", "Reading your PC…"), SIDE + 40.0, self.y + LOW / 2.0, 0.0, 13.0, 400, self.dim());
        }
        let top = self.y;
        for (i, (name, value)) in all.iter().skip(first).take(THIN).enumerate() {
            let cy = self.y + LOW / 2.0;
            if value.is_empty() {
                self.fill(SIDE + 24.0, self.y, IN, LOW, if i == 0 { 12.0 } else { 0.0 }, self.fg, 0.07);
                self.fit(name, SIDE + 40.0, cy, 0.0, 12.5, 600, self.fg, IN - 32.0);
            } else {
                self.fit(name, SIDE + 40.0, cy, 0.0, 12.5, 400, self.dim(), 190.0);
                self.fit(value, W - 40.0, cy, 1.0, 12.5, 400, self.fg, IN - 32.0 - 180.0);
            }
            self.y += LOW;
        }
        self.scrollbar(top, THIN as f32 * LOW, first, all.len(), THIN);
        self.fit([tr("La velocidad se mide cada segundo, solo mientras miras esta página.", "Speed is measured every second, only while you look at this page."), "", "", tr("Lo que tu tarjeta no le cuenta a Windows no sale.", "What your card does not tell Windows is left out."), ""][page], SIDE + 24.0, H - 22.0, 0.0, 11.5, 400, self.dim(), IN);
    }

    fn space(&mut self, p: &Pc, first: usize) {
        let Some(x) = &p.space else { return };
        let f = x.found.lock().unwrap();
        if f.busy || f.adding {
            let text = if f.done && f.busy { tr("Un momento…", "One moment…").into() } else { say!("Analizando… {} archivos", "Scanning… {} files", f.seen) };
            self.text(&text, W - 24.0, 38.0, 1.0, 12.5, 400, self.dim());
        } else {
            self.button(tr("Volver a analizar", "Scan Again"), W - 24.0 - 130.0, 38.0, 130.0, self.fg, Do::Space(Clean::Scan));
        }
        self.sorts(&[tr("Resumen", "Summary"), tr("Duplicados", "Duplicates"), tr("Más pesados", "Largest"), "Apps"], x.view, |i| Do::Space(Clean::View(i)));
        if x.view == 0 {
            return self.summary(&f);
        }
        let total = match x.view { 1 => f.groups.iter().map(|g| 1 + g.files.len()).sum(), 2 => f.big.len(), _ => f.apps.len() };
        let first = first.min(total.saturating_sub(SEEN));
        self.card(total.clamp(1, SEEN));
        if total == 0 {
            self.row(if !f.done { tr("Buscando…", "Searching…") } else if x.view == 1 { tr("No hay archivos repetidos.", "There are no repeated files.") } else { tr("No hay nada por aquí.", "Nothing here.") });
        }
        let top = self.y;
        match x.view {
            1 => {
                let rows = f.groups.iter().flat_map(|g| std::iter::once((g, None)).chain((0..g.files.len()).map(move |i| (g, Some(i)))));
                for (g, i) in rows.skip(first).take(SEEN) {
                    let Some(i) = i else {
                        let one = &g.files[0];
                        let hint = if g.same { say!("{} iguales. Dejar uno libera {}.", "{} identical. Keeping one frees {}.", g.files.len(), query::bytes(g.spare())) } else { tr("Nombre parecido, contenido distinto. Revísalos.", "Similar name, different content. Take a look.").into() };
                        self.fill(SIDE + 24.0, self.y, IN, ROW, 12.0, self.fg, 0.05);
                        self.item(one.kind(), one.name(), &hint, 140.0);
                        if g.same && !f.busy {
                            self.button(tr("Dejar uno", "Keep One"), W - 40.0 - 100.0, self.y + ROW / 2.0, 100.0, 0xff453a, Do::Space(Clean::Copies(g.files.iter().map(|f| f.path.clone()).collect())));
                        }
                        self.y += ROW;
                        continue;
                    };
                    let keep = g.same && i == 0;
                    let when = if g.same { String::new() } else { format!("{} · ", query::bytes(g.files[i].size)) };
                    self.found_file(&g.files[i], &format!("{when}{}", g.files[i].place()), if keep { Some(tr("Se queda", "Stays")) } else { None }, f.busy, true);
                }
            }
            2 => {
                for file in f.big.iter().skip(first).take(SEEN) {
                    self.found_file(file, &format!("{} · {}", query::bytes(file.size), file.place()), None, f.busy, false);
                }
            }
            _ => {
                for a in f.apps.iter().skip(first).take(SEEN) {
                    self.item(space::APPS, &a.name, &if a.size > 0 { query::bytes(a.size) } else { tr("No dice cuánto ocupa", "It does not say how much it takes").into() }, 150.0);
                    self.button(tr("Desinstalar", "Uninstall"), W - 40.0 - 110.0, self.y + ROW / 2.0, 110.0, 0xff453a, Do::Space(Clean::Remove(a.clone())));
                    self.y += ROW;
                }
            }
        }
        self.scrollbar(top, SEEN as f32 * ROW, first, total, SEEN);
        let note = self.gone(&f).unwrap_or_else(|| match x.view {
            1 => tr("Clic en uno para verlo. No mira carpetas de programas.", "Click one to see it. Program folders are left out.").into(),
            2 => tr("De tus carpetas personales, de 20 MB en adelante.", "From your personal folders, 20 MB and up.").into(),
            _ => tr("Las de la Microsoft Store se quitan desde Windows.", "Microsoft Store apps are removed from Windows.").to_string(),
        });
        self.fit(&note, SIDE + 24.0, H - 24.0, 0.0, 11.5, 400, self.dim(), IN - 180.0);
        if x.view == 3 {
            self.button(tr("Ver todas", "See All"), W - 24.0 - 100.0, H - 24.0, 100.0, self.fg, Do::Open("ms-settings:appsfeatures"));
        } else if x.view == 1 && !f.busy && f.groups.iter().any(|g| g.same) {
            self.button(tr("Borrar todas las copias", "Delete All Copies"), W - 24.0 - 170.0, H - 24.0, 170.0, 0xff453a, Do::Space(Clean::AllCopies));
        }
    }

    /// Qué pasó con lo último que se borró.
    fn gone(&self, f: &space::Found) -> Option<String> {
        let (n, size, left) = f.gone?;
        Some(match (n, left) {
            (0, _) => tr("No se borró nada: cambió, está en uso o lo cancelaste.", "Nothing was deleted: it changed, is in use or you canceled.").into(),
            (_, 0) => say!("En la Papelera: {}, {}.", "In the Recycle Bin: {}, {}.", files(n), query::bytes(size)),
            _ => say!("En la Papelera: {}, {}. {left} no se pudo.", "In the Recycle Bin: {}, {}. {left} could not go.", files(n), query::bytes(size)),
        })
    }

    fn item(&mut self, kind: usize, name: &str, hint: &str, room: f32) {
        let cy = self.y + ROW / 2.0;
        let (_, glyph, rgb) = SORTS[kind];
        self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 7.0, rgb, 1.0);
        self.text(glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, 0xffffff);
        self.fit(name, SIDE + 80.0, cy - 8.0, 0.0, 14.0, 400, self.fg, IN - 72.0 - room);
        self.fit(hint, SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim(), IN - 72.0 - room);
    }

    /// Un archivo: clic lo muestra en su carpeta, y su botón lo borra.
    fn found_file(&mut self, file: &File, hint: &str, stays: Option<&str>, busy: bool, inner: bool) {
        let cy = self.y + ROW / 2.0;
        if self.zone(SIDE + 24.0, self.y, IN, ROW, Do::Space(Clean::Show(file.path.clone()))) {
            self.fill(SIDE + 24.0, self.y, IN, ROW, 12.0, self.fg, 0.06);
        }
        if inner {
            // Debajo de su grupo.
            let t = file.time as i64 / 10_000_000 - 11_644_473_600;
            let (name, when) = (file.name(), day(query::date(t.div_euclid(86400)), w!("d MMM yyyy")));
            self.fit(name, SIDE + 80.0, cy - 8.0, 0.0, 13.0, 400, self.fg, IN - 180.0);
            self.fit(&format!("{when} · {hint}"), SIDE + 80.0, cy + 10.0, 0.0, 11.5, 400, self.dim(), IN - 180.0);
        } else {
            self.item(file.kind(), file.name(), hint, 110.0);
        }
        match stays {
            Some(t) => self.text(t, W - 40.0 - 40.0, cy, 0.5, 12.5, 400, self.dim()),
            None if !busy => self.button(tr("Borrar", "Delete"), W - 40.0 - 80.0, cy, 80.0, 0xff453a, Do::Space(Clean::Trash(file.path.clone()))),
            None => {}
        }
        self.y += ROW;
    }

    fn summary(&mut self, f: &space::Found) {
        let l = lang::en() as usize;
        self.sheet(236.0);
        let (x, w) = (SIDE + 40.0, IN - 32.0);
        let (left, all) = f.disk.or_else(pc::disk).unwrap_or((0, 1));
        self.text(tr("Disco de Windows", "Windows drive"), x, self.y + 22.0, 0.0, 14.0, 600, self.fg);
        self.text(&free(Some((left, all))), x + w, self.y + 22.0, 1.0, 12.5, 400, self.dim());
        let known: u64 = f.kinds.iter().sum();
        // Lo que no se recorre: Windows, sus copias de seguridad y lo de otros usuarios.
        let rest = if !f.adding && f.done { (all - left).saturating_sub(known) } else { 0 };
        let parts: Vec<(usize, u64)> = f.kinds.iter().copied().enumerate().chain([(space::KINDS, rest)]).collect();
        self.fill(x, self.y + 40.0, w, 18.0, 6.0, self.fg, 0.12);
        let mut at = x;
        for &(k, n) in &parts {
            let part = (w * n as f32 / all as f32).min(x + w - at);
            if part >= 1.0 {
                self.fill(at, self.y + 40.0, part - 1.0, 18.0, 3.0_f32.min(part / 2.0), SORTS[k].2, 1.0);
                at += part;
            }
        }
        for (i, &(k, n)) in parts.iter().enumerate() {
            let (cx, cy) = (x + (i % 2) as f32 * (w / 2.0 + 8.0), self.y + 82.0 + (i / 2) as f32 * 32.0);
            self.fill(cx, cy - 5.0, 10.0, 10.0, 5.0, SORTS[k].2, 1.0);
            self.text(SORTS[k].0[l], cx + 18.0, cy, 0.0, 13.0, 400, self.fg);
            self.text(&if f.done && !f.adding || n > 0 { query::bytes(n) } else { "…".into() }, cx + w / 2.0 - 16.0, cy, 1.0, 13.0, 400, self.dim());
        }
        self.y += 236.0 + 14.0;
        self.card(4);
        let same: u64 = f.groups.iter().filter(|g| g.same).map(|g| g.spare()).sum();
        let big: u64 = f.big.iter().map(|b| b.size).sum();
        let wait = |t: String| if f.done { t } else { tr("Buscando…", "Searching…").into() };
        for (k, name, hint, act) in [
            (space::KINDS + 1, tr("Archivos duplicados", "Duplicate files"), wait(say!("Dejar uno de cada uno libera {}.", "Keeping one of each frees {}.", query::bytes(same))), Do::Space(Clean::View(1))),
            (space::KINDS + 2, tr("Archivos más pesados", "Largest files"), wait(say!("{} archivos, {}.", "{} files, {}.", f.big.len(), query::bytes(big))), Do::Space(Clean::View(2))),
            (space::APPS, tr("Apps instaladas", "Installed apps"), wait(say!("{} que puedes desinstalar.", "{} you can uninstall.", f.apps.len())), Do::Space(Clean::View(3))),
            (space::KINDS + 3, tr("Temporales y Papelera", "Temporary files and Recycle Bin"), tr("Lo que borras se queda en la Papelera hasta vaciarla.", "What you delete stays in the Recycle Bin until you empty it.").into(), Do::Tab(TUNE)),
        ] {
            if self.zone(SIDE + 24.0, self.y, IN, ROW, act) {
                self.fill(SIDE + 24.0, self.y, IN, ROW, 12.0, self.fg, 0.06);
            }
            self.item(k, name, &hint, 40.0);
            self.text("\u{e76c}", W - 40.0, self.y + ROW / 2.0, 1.0, 11.0, 400, self.dim());
            self.y += ROW;
        }
    }

    /// Windows vestido de Dockito; lo pone `theme`.
    fn style(&mut self, page: usize) {
        self.parts(&[tr("Colores", "Colors"), tr("Detalles", "Details"), tr("Cristal", "Glass")], page);
        let c = &self.cfg.windows();
        let mut note = tr("Al apagar algo, Windows vuelve a como estaba.", "Turn something off and Windows goes back to how it was.");
        match page {
            0 => note = self.colors_of_windows(c, note),
            1 => {
                self.card(4);
                self.flag(tr("Iconos por tipo de archivo", "Icons by file type"), tr("PDF, Word, ZIP y demás, a juego con tus carpetas. Al apagarlo, los de antes.", "PDF, Word, ZIP and more, matching your folders. Turn off for the old ones."), "iconos_archivos");
                self.flag(tr("Nombres completos", "Full names"), tr("En el Explorador, con su terminación: foto.jpg en vez de foto.", "In File Explorer, with their extension: photo.jpg instead of photo."), "terminaciones");
                self.flag(tr("Explorador compacto", "Compact File Explorer"), tr("Listas y carpetas más juntas. Solo en Windows 11.", "Lists and folders closer together. Windows 11 only."), "explorador_compacto");
                let bare = crate::theme::arrowless();
                self.switch(tr("Accesos directos sin flecha", "Shortcuts without the arrow"), tr("Pide permiso y se ve al reiniciar.", "Asks for permission and shows after a restart."), bare, Do::Arrows(!bare));
                self.y += 10.0;
                self.card(2);
                let cy = self.row(tr("Letra de Windows", "Windows font"));
                self.button(if c.font == "windows" { tr("La de Windows", "Default") } else { &c.font }, W - 40.0 - 180.0, cy, 180.0, self.fg, Do::Font);
                self.slider(tr("Cursor de texto", "Text cursor"), "cursor_texto", (1.0, 8.0, 1.0), |v| format!("{v:.0} px"));
                self.y += 10.0;
                self.card(3);
                self.flag(tr("Oscuro de noche", "Dark at night"), tr("De 7 p. m. a 7 a. m., en Windows y en tus apps.", "From 7 pm to 7 am, in Windows and your apps."), "noche");
                self.slider(tr("Salvapantallas", "Screen saver"), "salvapantallas", (0.0, 30.0, 1.0), |v| if v > 0.0 { format!("{v:.0} min") } else { tr("No", "Off").into() });
                self.flag(tr("Widgets en el salvapantallas", "Widgets on the screen saver"), tr("Clima, próximo evento y batería, bajo el reloj.", "Weather, next event and battery, below the clock."), "salvapantallas_widgets");
                self.button(tr("Ver cómo queda", "Preview"), W - 24.0 - 160.0, self.y + 26.0, 160.0, self.fg, Do::Saver);
            }
            _ => {
                self.card(5 + !c.full as usize);
                self.flag(tr("Volumen", "Volume"), tr("Con las teclas de volumen, en vez del cuadro de Windows.", "With the volume keys, instead of the Windows box."), "volumen");
                self.flag(tr("Brillo y mayúsculas", "Brightness and Caps Lock"), tr("Un aviso igual al cambiar el brillo o Bloq Mayús.", "The same kind of hint for brightness and Caps Lock."), "indicadores");
                self.flag(tr("Clic derecho del escritorio", "Desktop right-click"), tr("Con Mayús sale el de Windows.", "Hold Shift for the Windows one."), "clic_escritorio");
                self.flag(tr("Semáforo en las ventanas", "Traffic lights on windows"), tr("Los botones de cada app, como los del Mac. Se quita por app en el dock.", "Every app's buttons, like on a Mac. Turn it off per app in the dock."), "semaforo");
                self.flag(tr("Bienvenida", "Welcome"), tr("Un saludo con tu foto al entrar y al desbloquear.", "A greeting with your picture when you sign in or unlock."), "bienvenida");
                if !c.full {
                    self.flag(tr("Terminal", "Terminal"), tr("PowerShell y cmd translúcidos, con tu color. En ventanas nuevas.", "See-through PowerShell and cmd, in your color. In new windows."), "terminal");
                }
            }
        }
        self.text(note, SIDE + 24.0, H - 18.0, 0.0, 11.5, 400, self.dim());
    }

    /// Lo que de verdad se le pide a Windows va en `c`. Devuelve la nota de abajo.
    fn colors_of_windows(&mut self, c: &Config, note: &'static str) -> &'static str {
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
        self.card(1);
        self.flag(tr("Todo Windows con tu estilo", "All of Windows in your style"), tr("De un clic, y cambia cuando cambies de estilo.", "One click, and it follows when you change styles."), "tema_windows");
        self.y += 10.0;
        self.card(2 - c.full as usize);
        if !c.full {
            self.segments(tr("Puntero", "Pointer"), "punteros", &[("Windows", "windows"), (tr("Negro", "Black"), "negro"), (tr("Blanco", "White"), "blanco"), (tr("Acento", "Accent"), "acento")]);
        }
        self.slider(tr("Tamaño del puntero", "Pointer size"), "punteros_tamano", (32.0, 96.0, 16.0), |v| format!("{v:.0} px"));
        self.y += 10.0;
        if c.full {
            for t in [tr("Puntero, carpetas, colores, bordes, sonidos, pantalla de bloqueo, consolas y modo", "Pointer, folders, colors, borders, sounds, lock screen, consoles and light or"), tr("claro u oscuro siguen a tu estilo. Lo que tenías elegido vuelve al apagarlo.", "dark mode follow your style. What you had chosen comes back when you turn this off.")] {
                self.y += 18.0;
                self.text(t, SIDE + 40.0, self.y, 0.0, 12.0, 400, self.dim());
            }
        } else {
            self.card(3);
            self.segments(tr("Carpetas e iconos", "Folders and icons"), "iconos_windows", &[("Windows", "windows"), (tr("Azul", "Blue"), "azul"), (tr("Acento", "Accent"), "acento"), (tr("Oscuro", "Dark"), "oscuro")]);
            self.flag(tr("Windows con tu color de acento", "Windows in your accent color"), tr("Botones, selección y menús, con el color de Dockito.", "Buttons, selection and menus, in Dockito's color."), "acento_windows");
            self.flag(tr("También en los bordes de las ventanas", "On window borders too"), tr("Necesita la opción de arriba.", "Needs the option above."), "bordes_windows");
            self.y += 10.0;
            self.card(2);
            self.segments(tr("Sonidos", "Sounds"), "sonidos", &[("Windows", "windows"), (tr("Suaves", "Soft"), "suave"), (tr("Ninguno", "None"), "nada")]);
            self.flag(tr("Tu fondo en la pantalla de bloqueo", "Your wallpaper on the lock screen"), tr("Cambia cuando cambies el fondo.", "Changes when you change the wallpaper."), "bloqueo");
        }
        let (all, on) = (crate::theme::everywhere(), c.win_icons != "windows");
        if all != on {
            self.button(if on { tr("Cambiarlas…", "Change them…") } else { tr("Quitar de las carpetas", "Remove from folders") }, W - 24.0 - 160.0, H - 18.0, 160.0, self.fg, Do::Folders(on));
        }
        if on && !all { tr("Tus carpetas normales siguen como estaban: falta tu permiso.", "Your regular folders have not changed: they need your permission.") } else { note }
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

    pub fn control(&mut self, tab: usize, page: usize, first: usize, p: &Pc, text: &str, raw: &Photo, lens: Lens) {
        let second = page > 0;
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
            SOUND if second => {
                self.halves(halves_of_sound(), true);
                self.booster();
                return;
            }
            SOUND => {
                self.halves(halves_of_sound(), false);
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
                let cy = self.info(tr("Procesador", "Processor"), &p.facts.cpu, 90.0);
                self.button(tr("Detalles", "Details"), W - 40.0 - 80.0, cy, 80.0, self.fg, Do::Tab(ZED));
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
            STYLE => return self.style(page),
            TUNE if second => return self.lean(p, first),
            TUNE => return self.tune(p, first),
            SPACE => return self.space(p, first),
            ZED => return p.specs.iter().for_each(|z| self.specs(z, page, first)),
            _ => self.y -= 14.0,
        }
        self.pages(tab - PC);
    }
}

impl Ui<'_> {
    fn booster(&mut self) {
        let unfit = crate::boost::UNFIT.load(std::sync::atomic::Ordering::Relaxed);
        self.card(5);
        let hint = if unfit { tr("Este Windows no deja tomar el sonido de las apps: hace falta Windows 11.", "This Windows does not let Dockito process app sound: Windows 11 is needed.") } else { tr("Más volumen, graves y claridad en tus apps.", "More volume, bass and clarity in your apps.") };
        self.flag(tr("Potenciador de sonido", "Sound booster"), hint, "potenciador");
        self.segments(tr("Para", "For"), "potenciador_gusto", &[(tr("Música", "Music"), "4 5 3"), (tr("Películas", "Movies"), "7 4 4"), (tr("Voces", "Voices"), "5 0 6")]);
        let db = |v: f32| if v > 0.0 { format!("+{v:.0} dB") } else { tr("No", "Off").into() };
        self.slider(tr("Volumen extra", "Extra volume"), "potenciador_volumen", (0.0, 12.0, 1.0), db);
        self.slider(tr("Graves", "Bass"), "potenciador_graves", (0.0, 12.0, 1.0), db);
        self.slider(tr("Claridad", "Clarity"), "potenciador_claridad", (0.0, 12.0, 1.0), db);
        self.y += 14.0;
        for t in [
            tr("Un limitador cuida que no se distorsione por más que subas.", "A limiter keeps it from distorting, however high you go."),
            tr("Mientras está encendido, en el mezclador de Windows tus apps salen casi en 0:", "While it is on, your apps show almost 0 in the Windows volume mixer:"),
            tr("es normal, y al apagarlo vuelven a como estaban. En los juegos descansa.", "that is normal, and they go back when you turn it off. It rests during games."),
        ] {
            self.text(t, SIDE + 32.0, self.y + 8.0, 0.0, 12.0, 400, self.dim());
            self.y += 18.0;
        }
    }
}

/// Las dos mitades de Sonido.
fn halves_of_sound() -> [&'static str; 2] {
    [tr("Salida", "Output"), tr("Potenciador", "Booster")]
}

/// Las partes de Optimizar, y lo que mide el botón de cada una.
fn parts_of_tune() -> [(&'static str, f32); 3] {
    [(tr("Limpieza", "Cleanup"), 82.0), (tr("Windows ligero", "Light Windows"), 116.0), ("RAM", 58.0)]
}

/// Cómo quedó la memoria al liberarla.
pub fn freed([(before, after), cache]: crate::ram::Freed) -> String {
    // Con las apps en uso puede volver a subir enseguida: no se promete lo que no pasó.
    if cache.1 + (64 << 20) < cache.0 && crate::ram::deep() {
        return say!("En uso: de {} a {}. Caché: de {} a {}.", "In use: {} to {}. Cache: {} to {}.", query::bytes(before), query::bytes(after), query::bytes(cache.0), query::bytes(cache.1));
    }
    if after + (64 << 20) > before {
        return tr("Ya estaba todo suelto: no había nada de sobra.", "Everything was already released: nothing to spare.").into();
    }
    say!("Pasó de {} a {}.", "It went from {} to {}.", query::bytes(before), query::bytes(after))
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
            s.pc = Some(Pc { quick: Quick::new(s.hwnd, WM_QUICK, Some(0), false), facts: pc::facts(s.hwnd, WM_QUICK, (60.0 * self.dpi) as i32), tune: None, lean: None, space: None, specs: None });
        }
        let Some(p) = &mut s.pc else { return };
        if s.tab == SPACE && p.space.is_none() {
            let x = Space::new();
            x.scan(s.hwnd, WM_QUICK);
            p.space = Some(x);
        }
        if s.tab != ZED {
            p.specs = None;
        } else if p.specs.is_none() {
            p.specs = Some(Specs::new(s.hwnd, WM_QUICK));
        }
        if s.tab != TUNE {
            (p.tune, p.lean) = (None, None);
        } else if p.tune.is_none() {
            let t = Tune::new();
            t.look(s.hwnd, WM_QUICK, false);
            p.tune = Some(t);
            p.lean = Some(Lean::new(s.hwnd, WM_QUICK));
        }
    }

    /// Las carpetas normales, con permiso de administrador.
    pub fn keep_folders(&mut self, owner: Option<HWND>) {
        let on = self.cfg.windows().win_icons != "windows";
        if on != crate::theme::everywhere() {
            self.run_folders(on, owner);
        }
    }

    pub fn run_folders(&mut self, on: bool, owner: Option<HWND>) {
        let text = tr("Las carpetas especiales ya cambiaron. Las normales son de todo el PC, y Windows pide permiso para cambiarlas.\n\nSolo lo pide esta vez y al quitarlas; cambiar de color no lo vuelve a pedir. Las del escritorio se ven al reiniciar.", "Special folders have already changed. Regular ones belong to the whole PC, and Windows asks for permission to change them.\n\nIt only asks now and when you remove them; changing color does not ask again. The ones on the desktop update after a restart.");
        if on && ask(owner, text, MB_OKCANCEL | MB_ICONINFORMATION) != IDOK {
            return;
        }
        std::thread::spawn(move || crate::theme::all_folders(on, &shell::dir()));
    }

    /// La flecha de los accesos directos, con permiso de administrador.
    pub fn run_arrows(&mut self, hide: bool, owner: Option<HWND>) {
        let text = tr("La flecha de los accesos directos es de todo el PC, y Windows pide permiso para cambiarla. Se ve al reiniciar.", "The shortcut arrow belongs to the whole PC, and Windows asks for permission to change it. You will see it after a restart.");
        if ask(owner, text, MB_OKCANCEL | MB_ICONINFORMATION) == IDOK {
            std::thread::spawn(move || crate::theme::arrows(hide, &shell::dir()));
        }
    }

    /// Los botones del escáner. Todo lo que borra o quita algo pregunta antes.
    pub fn run_space(&mut self, act: Clean, owner: Option<HWND>) {
        let Some(s) = &mut self.settings else { return };
        let (hwnd, Some(x)) = (s.hwnd, s.pc.as_mut().and_then(|p| p.space.as_mut())) else { return };
        let sure = |text: String| ask(owner, &text, MB_OKCANCEL | MB_ICONQUESTION) == IDOK;
        let bin = tr("Puedes recuperarlo desde la Papelera. El espacio se libera al vaciarla.", "You can get it back from the Recycle Bin. The space is freed when you empty it.");
        let name = |p: &str| p.rsplit('\\').next().unwrap_or(p).to_string();
        match act {
            Clean::Scan => x.scan(hwnd, WM_QUICK),
            Clean::View(n) => {
                x.view = n;
                if n == 3 {
                    x.list_apps();
                }
                s.scroll = 0;
            }
            Clean::Show(path) => shell::open("explorer.exe", &format!("/select,\"{path}\"")),
            Clean::Trash(path) => {
                if sure(say!("¿Mandar “{}” a la Papelera?\n\n{path}\n\n{bin}", "Move “{}” to the Recycle Bin?\n\n{path}\n\n{bin}", name(&path))) {
                    x.trash(hwnd, WM_QUICK, vec![(None, path)]);
                }
            }
            Clean::Copies(files) => {
                let Some((keep, rest)) = files.split_first() else { return };
                if sure(say!("¿Mandar {} a la Papelera y dejar solo este?\n\n{keep}\n\n{bin}", "Move {} to the Recycle Bin and keep only this one?\n\n{keep}\n\n{bin}", copies(rest.len()))) {
                    x.trash(hwnd, WM_QUICK, rest.iter().map(|r| (Some(keep.clone()), r.clone())).collect());
                }
            }
            Clean::AllCopies => {
                let all: Vec<_> = x.found.lock().unwrap().groups.iter().filter(|g| g.same).flat_map(|g| g.files[1..].iter().map(|f| (Some(g.files[0].path.clone()), f.path.clone())).collect::<Vec<_>>()).collect();
                if !all.is_empty() && sure(say!("¿Mandar {} a la Papelera?\n\nDe cada archivo repetido se queda uno, el marcado como “Se queda”. Los que solo se parecen en el nombre no se tocan.\n\n{bin}", "Move {} to the Recycle Bin?\n\nOne of each repeated file stays, the one marked “Stays”. Files that only have a similar name are not touched.\n\n{bin}", copies(all.len()))) {
                    x.trash(hwnd, WM_QUICK, all);
                }
            }
            Clean::Remove(app) => {
                if sure(say!("¿Desinstalar {}?\n\nSe abre el desinstalador de la propia app.", "Uninstall {}?\n\nThe app's own uninstaller will open.", app.name)) {
                    let (exe, args) = space::command(&app.remove);
                    shell::open(&exe, &args);
                }
            }
        }
    }

    pub fn run_lean(&mut self, go: Go) {
        let Some(s) = &mut self.settings else { return };
        s.pc.iter_mut().filter_map(|p| p.lean.as_mut()).for_each(|l| l.run(go, s.hwnd, WM_QUICK));
        s.dirty = true;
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
        assert!(matches!(results("duplicados")[0].4, Do::Tab(SPACE)));
        assert!(matches!(results("dockito-z")[0].4, Do::Tab(ZED)));
        assert!(matches!(results("componentes")[0].4, Do::Tab(ZED)));
        assert!(results("zzzz").is_empty());
    }
}
