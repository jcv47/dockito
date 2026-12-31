//! El boletín: después de actualizarse, una tarjeta en la esquina cuenta lo nuevo.
//! Sale una vez por versión, no quita el foco y nunca aparece sobre un juego.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use super::control::{PROGRAMS, SOUND, SPACE, STYLE, TUNE};
use crate::config::newer;

const W: f32 = 384.0;
const HEAD: f32 = 66.0;
const ROW: f32 = 54.0;
const FOOT: f32 = 54.0;
/// Las que caben sin que deje de ser un mini boletín.
const MOST: usize = 6;

type Item = (&'static str, u32, [&'static str; 2], [&'static str; 2], usize);

/// Lo nuevo de cada versión, primero la última: dibujo, color, título, detalle y la
/// pestaña de ajustes donde se prueba. Publicar una versión sin sus novedades no pasa las pruebas.
const NEWS: [(&str, &[Item]); 33] = [
    ("0.47.0", &[
        ("\u{e77b}", 0x0a84ff, ["Bienvenida", "Welcome"], ["Tu foto y un saludo al entrar y al desbloquear.", "Your picture and a greeting when you sign in or unlock."], STYLE),
        ("\u{e7f4}", 0x5e5ce6, ["Salvapantallas con widgets", "Screen saver with widgets"], ["Clima, próximo evento y batería, bajo el reloj.", "Weather, next event and battery, below the clock."], STYLE),
    ]),
    ("0.46.0", &[
        ("\u{e8bb}", 0xff5f57, ["Semáforo en tus ventanas", "Traffic lights on your windows"], ["Actívalo en Mi PC > Estilo Dockito > Cristal.", "Turn it on in My PC > Dockito Style > Glass."], STYLE),
        ("\u{e8a9}", 0x0a84ff, ["App por app", "App by app"], ["Clic derecho en su icono del dock para quitarlo.", "Right-click its Dock icon to turn it off."], STYLE),
    ]),
    ("0.45.0", &[
        ("\u{e7c4}", 0xff9f0a, ["Todas las ventanas a la vez", "All windows at once"], ["Con Windows + Tab: se apartan y eliges una.", "With Windows + Tab: they spread out, you pick one."], BEHAVIOR),
        ("\u{e8a9}", 0x0a84ff, ["Tus escritorios, arriba", "Your desktops, at the top"], ["Cambia, crea o cierra uno desde ahí.", "Switch, add or close one from there."], BEHAVIOR),
        ("\u{e8b0}", 0x5e5ce6, ["Con una esquina o un gesto", "With a corner or a gesture"], ["Se elige en Comportamiento > Esquinas.", "Choose it in Behavior > Corners."], BEHAVIOR),
    ]),
    ("0.44.0", &[
        ("\u{e771}", 0x5e5ce6, ["Todo Windows con tu estilo", "All of Windows in your style"], ["Un clic en Ajustes > Mi PC > Estilo Dockito.", "One click in Settings > My PC > Dockito Style."], STYLE),
        ("\u{e7c9}", 0x0a84ff, ["Clic derecho de cristal", "Glass right-click"], ["En el escritorio. Con Mayús sale el de Windows.", "On the desktop. Hold Shift for the Windows one."], STYLE),
        ("\u{e706}", 0xff9f0a, ["Brillo y mayúsculas", "Brightness and Caps Lock"], ["Con un aviso igual al del volumen.", "With a hint just like the volume one."], STYLE),
        ("\u{e90e}", 0x0a84ff, ["Dockito en el botón de Inicio", "Dockito on the Start button"], ["Un dibujo más, también en tu color.", "One more picture, in your color too."], START),
        ("\u{e823}", 0x30b158, ["El reloj ya no se corre", "The clock stays put"], ["Los widgets crecen sin moverse del centro.", "Widgets now grow from their center."], GADGETS),
    ]),
    ("0.43.0", &[
        ("\u{e7f4}", 0x0a84ff, ["Tu pantalla, en el celular", "Your screen on the phone"], ["O en la tablet: una pantalla o una sola ventana.", "Or on the tablet: a screen or a single window."], PHONES),
        ("\u{e7c9}", 0x30b158, ["Tócala y responde", "Touch it and it answers"], ["Clic, arrastrar, bajar, acercar y escribir.", "Click, drag, scroll, zoom and type."], PHONES),
    ]),
    ("0.42.0", &[
        ("\u{e71b}", 0x0a84ff, ["Sigue en el PC", "Continue on the PC"], ["Manda un enlace del celular y espera en el dock.", "Send a link from the phone and it waits in the Dock."], PHONES),
        ("\u{e8c8}", 0x30b158, ["Texto, listo para pegar", "Text, ready to paste"], ["Del celular al PC, y lo copiado en el PC de vuelta.", "From phone to PC, and what the PC copied back."], PHONES),
    ]),
    ("0.41.0", &[
        ("\u{e8ea}", 0x0a84ff, ["Tu celular, de control remoto", "Your phone as a remote"], ["Únelo en Ajustes > Otros aparatos > Celular.", "Link it in Settings > Devices > Phone."], PHONES),
        ("\u{e8d6}", 0xff375f, ["Música y volumen", "Music and volume"], ["Desde el sofá, sin instalar nada.", "From the couch, with nothing to install."], PHONES),
        ("\u{e786}", 0xff9f0a, ["Pasa diapositivas", "Turn slides"], ["Y bloquea, suspende o apaga el PC.", "And lock, sleep or shut down the PC."], PHONES),
    ]),
    ("0.40.0", &[
        ("\u{e7f4}", 0x30b158, ["Un mouse para dos PC", "One mouse, two PCs"], ["Únelos en Ajustes > Otros aparatos.", "Link them in Settings > Devices."], DEVICES),
        ("\u{e8c8}", 0x0a84ff, ["Copia aquí, pega allá", "Copy here, paste there"], ["Textos, imágenes y archivos viajan con el mouse.", "Texts, images and files travel with the mouse."], DEVICES),
        ("\u{e898}", 0xff9f0a, ["Archivos al otro PC", "Files to the other PC"], ["Arrástralos hasta el borde de la pantalla.", "Drag them to the edge of the screen."], DEVICES),
    ]),
    ("0.39.1", &[
        ("\u{e823}", 0x0a84ff, ["La hora siempre se lee", "The time always reads"], ["Si la foto tapa mucho, el reloj pasa adelante.", "If the photo hides too much, it moves in front."], GADGETS),
        ("\u{e91b}", 0x30b158, ["Sigue a tu fondo", "It follows your wallpaper"], ["Al cambiar de foto ya no queda la anterior en el reloj.", "The old photo no longer stays inside the clock."], GADGETS),
        ("\u{e7c2}", 0xff9f0a, ["Arrástralo sin tirones", "Drag it smoothly"], ["En el aire va entero; al soltarlo se acomoda.", "It stays whole in the air and settles when you drop it."], GADGETS),
    ]),
    ("0.39.0", &[
        ("\u{e945}", 0x0a84ff, ["Finder más rápido", "A faster Finder"], ["Windows + E lo abre directo, sin el Explorador.", "Windows + E opens it straight, without Explorer."], ITEMS),
        ("\u{e8c8}", 0x30b158, ["Copia muchos a la vez", "Copies many at once"], ["Al pegar 100 archivos o más, con su avance.", "When pasting 100 files or more, with progress."], ITEMS),
        ("\u{e721}", 0xff9f0a, ["Búsqueda al momento", "Search right away"], ["Los resultados aparecen mientras escribes.", "Results show up while you type."], ITEMS),
        ("\u{e771}", 0x5e5ce6, ["Estilos sin perder lo tuyo", "Styles keep your look"], ["«Lo tuyo» lo devuelve con un clic.", "“Yours” brings it back in one click."], 0),
        ("\u{e790}", 0xff375f, ["Logo nuevo", "A new logo"], ["Una D apoyada en su dock.", "A D resting on its dock."], STYLE),
    ]),
    ("0.38.0", &[
        ("\u{ec4a}", 0x30b158, ["Windows ligero", "Light Windows"], ["Apaga lo que Windows trae de más, en Optimizar.", "Turn off the extras Windows brings, in Optimize."], TUNE),
        ("\u{e9d9}", 0x0a84ff, ["Lo que gasta cada cosa", "What each thing uses"], ["Medido en tu PC, antes de decidir.", "Measured on your PC, before you decide."], TUNE),
        ("\u{e7a7}", 0xff9f0a, ["Con marcha atrás", "You can go back"], ["Un botón lo deja como estaba.", "One button puts it back as it was."], TUNE),
    ]),
    ("0.37.0", &[
        ("\u{e8f1}", 0x0a84ff, ["Pilas en el escritorio", "Desktop stacks"], ["Tus archivos por tipo, sin mover ninguno.", "Your files by kind, without moving any."], GADGETS),
        ("\u{e744}", 0x5e5ce6, ["Esquinas activas", "Hot corners"], ["Lleva el mouse a una esquina y pasa algo.", "Move the mouse to a corner to do something."], BEHAVIOR),
        ("\u{e815}", 0x30b158, ["Gestos con tres dedos", "Three-finger gestures"], ["Para el panel táctil de un portátil.", "For the touchpad of a laptop."], BEHAVIOR),
    ]),
    ("0.36.0", &[
        ("\u{e771}", 0xff2d92, ["Galería de estilos", "Style gallery"], ["Doce para cambiar todo con un clic, en Apariencia.", "Twelve to change it all in one click, in Appearance."], 0),
        ("\u{e72d}", 0x0a84ff, ["Comparte el tuyo", "Share yours"], ["Como código para un chat, o en un archivo.", "As a code for a chat, or as a file."], 0),
        ("\u{e721}", 0x30b158, ["Una lupa que hace cosas", "A search that does things"], ["“100 usd a cop”, “5 km a millas”, “apagar”.", "“100 usd to eur”, “5 km to miles”, “shut down”."], 0),
        ("\u{e9e9}", 0xff375f, ["Volumen por app", "Volume per app"], ["Una barrita para cada programa, en el notch.", "A slider for each program, on the notch."], ITEMS),
        ("\u{e7f6}", 0x64d2ff, ["Tarjeta de audífonos", "Headphones card"], ["Al conectarlos, su nombre y su batería.", "When they connect, their name and battery."], ITEMS),
        ("\u{e945}", 0xff9f0a, ["Gasta menos", "Lighter on your PC"], ["Menos procesador mientras suena música.", "Less processor use while music plays."], BEHAVIOR),
    ]),
    ("0.35.0", &[
        ("\u{e8a9}", 0x0a84ff, ["Todas las ventanas, a la vista", "Every window, in view"], ["Deja el mouse en una app que tenga varias.", "Rest the mouse on an app that has several."], ITEMS),
        ("\u{e711}", 0xff453a, ["Entra o cierra desde ahí", "Open or close from there"], ["Se ven en vivo, sin abrir la app.", "They are live, without opening the app."], ITEMS),
    ]),
    ("0.34.0", &[
        ("\u{e722}", 0x64d2ff, ["Captura con flechas y texto", "Capture with arrows and text"], ["En el notch o con Windows + Mayús + S.", "On the notch or Windows + Shift + S."], ITEMS),
        ("\u{e714}", 0xff453a, ["Graba tu pantalla", "Record your screen"], ["Video con sonido, o un GIF para un chat.", "Video with sound, or a GIF for a chat."], ITEMS),
        ("\u{e727}", 0x5e5ce6, ["Tapa lo privado", "Hide what is private"], ["Cubre un dato antes de enviar la foto.", "Cover a detail before sending the picture."], ITEMS),
    ]),
    ("0.33.0", &[
        ("\u{e708}", 0x7d7aff, ["Modos con un clic", "Modes in one click"], ["Estudio, Trabajo, Juego y Stream, en la luna.", "Study, Work, Gaming and Stream, on the moon."], MODE),
        ("\u{e7e7}", 0xff453a, ["Silencio cuando lo pides", "Quiet when you ask"], ["Cada modo decide si salen avisos.", "Each mode decides if notifications show."], MODE),
        ("\u{e91b}", 0x30b0c7, ["Un dock para cada cosa", "A dock for each thing"], ["Cada modo recuerda sus apps y su fondo.", "Each mode keeps its apps and wallpaper."], MODE),
    ]),
    ("0.32.0", &[
        ("\u{e945}", 0xff9f0a, ["Todo se mueve mejor", "Everything moves better"], ["Iconos que responden y paneles más suaves.", "Icons that respond and smoother panels."], BEHAVIOR),
        ("\u{e72e}", 0x30d158, ["Actualizaciones comprobadas", "Verified updates"], ["Solo se instala lo que se publicó de verdad.", "Only what was really published installs."], UPDATES),
        ("\u{e787}", 0x0a84ff, ["Un calendario solo tuyo", "A calendar just for you"], ["Sin cuenta de Google; iCal sigue igual.", "No Google account; iCal still works."], PANEL),
    ]),
    ("0.31.0", &[
        ("\u{e895}", 0x0a84ff, ["Actividades en vivo", "Live activities"], ["Copias, descargas e instalaciones en el notch, mientras pasan.", "Copies, downloads and installs on the notch, as they happen."], ITEMS),
        ("\u{e72e}", 0x30d158, ["Dockito Drop, cifrado", "Dockito Drop, encrypted"], ["Lo que pasas al celular viaja cifrado, con una clave que solo está en el código QR.", "What you send to your phone travels encrypted, with a key that is only in the QR code."], ITEMS),
    ]),
    ("0.30.0", &[
        ("\u{e8ea}", 0x0a84ff, ["Dockito Drop", "Dockito Drop"], ["Pasa archivos entre el PC y el celular con un código QR, desde el notch.", "Move files between your PC and phone with a QR code, from the notch."], GUIDE),
        ("\u{e756}", 0x5e5ce6, ["Consolas de cristal", "Glass consoles"], ["PowerShell y cmd translúcidos y con tu color.", "See-through PowerShell and cmd, in your color."], STYLE),
        ("\u{e7f4}", 0x30d158, ["Salvapantallas", "Screen saver"], ["Tu fondo con el reloj de cristal.", "Your wallpaper with the glass clock."], STYLE),
        ("\u{e8b7}", 0xff9f0a, ["El Explorador, a tu gusto", "File Explorer, your way"], ["Nombres completos, más compacto y accesos directos sin flecha.", "Full names, more compact and shortcuts without the arrow."], STYLE),
        ("\u{e767}", 0xffd60a, ["Potenciador y avisos, corregidos", "Booster and notifications, fixed"], ["El sonido ya no se queda sin mejorar, y borrar todos los avisos los borra.", "Sound stays enhanced, and clearing all notifications really clears them."], SOUND),
        ("\u{e7c4}", 0xff375f, ["Alt + Tab más firme", "Steadier Alt + Tab"], ["Responde antes, para que no se cuele el de Windows.", "It answers sooner, so the Windows one does not slip in."], BEHAVIOR),
    ]),
    ("0.29.0", &[
        ("\u{e767}", 0x5e5ce6, ["Potenciador de sonido", "Sound booster"], ["Más volumen, graves y claridad en todas tus apps. En Sonido.", "More volume, bass and clarity in all your apps. In Sound."], SOUND),
    ]),
    ("0.28.0", &[
        ("\u{e768}", 0xff375f, ["El manual, en video", "The guide, on video"], ["Toca ▶ en cualquier función y mira cómo se usa.", "Press ▶ on any feature to see how it works."], GUIDE),
        ("\u{e7b8}", 0xffd60a, ["Bandeja con iconos", "Icons on the shelf"], ["Lo que sueltas en el notch ya se ve con su imagen.", "What you drop on the notch now shows its picture."], ITEMS),
    ]),
    ("0.27.0", &[
        ("\u{eda2}", 0xff9f0a, ["Libera espacio", "Free up space"], ["Duplicados, lo más pesado y tus apps, en un solo lugar.", "Duplicates, the largest files and your apps, in one place."], SPACE),
        ("\u{e713}", 0x8e8e93, ["Ajustes a un clic", "Settings one click away"], ["Con el engranaje de la barra de arriba.", "With the gear in the top bar."], ITEMS),
        ("\u{e77f}", 0xffd60a, ["Portapapeles con Windows + V", "Clipboard with Windows + V"], ["El notch y Windows muestran el mismo historial.", "The notch and Windows show the same history."], ITEMS),
        ("\u{e712}", 0xbf5af2, ["Edita tus videos", "Edit your videos"], ["En los tres puntos del reproductor: recorta, gira, quita el sonido.", "In the player's three dots: trim, rotate, remove the sound."], PROGRAMS),
        ("\u{e768}", 0x5e5ce6, ["Fondos sin cargador", "Live wallpapers on battery"], ["Ya se ven aunque el portátil esté desconectado.", "They now show up even when unplugged."], WALL),
    ]),
    ("0.26.0", &[
        ("\u{e714}", 0xbf5af2, ["Reproductor de video", "Video player"], ["Con controles de cristal. Clic derecho en un video, Abrir con, Dockito.", "With glass controls. Right-click a video, Open with, Dockito."], PROGRAMS),
    ]),
    ("0.25.0", &[
        ("\u{e77f}", 0xffd60a, ["Un notch para todo", "A notch for everything"], ["Portapapeles, archivos, notas, temporizador y recordatorios. Pasa el mouse.", "Clipboard, files, notes, timer and reminders. Hover over it."], ITEMS),
        ("\u{ea8f}", 0xff375f, ["Avisos de cristal en Windows 11", "Glass notifications on Windows 11"], ["Ahora sí: también con foto o para responder.", "Now they do show up: with photos or replies too."], PANEL),
        ("\u{e7e7}", 0x64d2ff, ["Todas tus notificaciones", "All your notifications"], ["Más a la vez en el panel de cristal, también con Windows + N.", "See more at once on the glass panel, also with Windows + N."], PANEL),
    ]),
    ("0.24.0", &[
        ("\u{e7c4}", 0xff9f0a, ["Organizador de apps", "Stage Manager"], ["La que usas al centro y las demás en pequeño a un lado. En Comportamiento.", "The one you use in the center, the rest small at the side. In Behavior."], BEHAVIOR),
        ("\u{e8b7}", 0x0a84ff, ["Todas tus carpetas", "All your folders"], ["Al elegir su color cambian también las normales, con tu permiso.", "Picking their color now changes regular ones too, with your permission."], STYLE),
    ]),
    ("0.23.0", &[
        ("\u{e8bd}", 0x30d158, ["Responde desde el aviso", "Reply from the notification"], ["Los avisos con botones o respuesta, como WhatsApp, también son de cristal.", "Notifications with buttons or a reply box, like WhatsApp, are glass too."], GADGETS),
    ]),
    ("0.22.0", &[
        ("\u{ea8f}", 0xff375f, ["Avisos de cristal", "Glass notifications"], ["Los que llegan, con el estilo de Dockito.", "Incoming ones, in the Dockito style."], PANEL),
        ("\u{e81e}", 0xff9f0a, ["Cuatro relojes de cristal", "Four glass clocks"], ["Relleno, plantilla, rieles y alto.", "Filled, stencil, rails and tall."], GADGETS),
        ("\u{e71d}", 0x0a84ff, ["Tu botón de Inicio", "Your Start button"], ["Logo, color, efectos y tamaño.", "Logo, color, effects and size."], START),
        ("\u{e994}", 0x30b158, ["Volumen en el notch", "Volume in the notch"], ["Pasa el mouse por el notch y arrastra la barrita.", "Hover over the notch and drag the bar."], ITEMS),
        ("\u{e767}", 0x5e5ce6, ["Mejor sonido", "Better sound"], ["Más graves y volumen parejo, si tu PC los trae.", "Bass boost and even volume, if your PC has them."], SOUND),
    ]),
    ("0.21.0", &[
        ("\u{e8ab}", 0x0a84ff, ["Cambiar de app, deslizando", "Slide between apps"], ["Con Alt + Tab, la pantalla se corre como en el Mac.", "With Alt + Tab, the screen slides like on a Mac."], BEHAVIOR),
        ("\u{e8b7}", 0x32ade6, ["Carpetas e iconos", "Folders and icons"], ["Estilo Mac: azules, oscuros o de tu color.", "Mac style: blue, dark or in your color."], STYLE),
        ("\u{e81e}", 0xff9f0a, ["Reloj de cristal", "Glass clock"], ["El reloj con profundidad, en números de cristal.", "The depth clock, in glass numbers."], GADGETS),
        ("\u{ec4a}", 0x30b158, ["Optimizar Windows", "Optimize Windows"], ["Borra los temporales en un clic, y más.", "Delete temporary files in one click, and more."], TUNE),
    ]),
    ("0.20.0", &[
        ("\u{e8b0}", 0x5e5ce6, ["Punteros nuevos", "New pointers"], ["Estilo Mac: negros, blancos o de tu color.", "Mac style: black, white or your color."], STYLE),
        ("\u{e790}", 0xff2d92, ["Windows a tu color", "Windows in your color"], ["Botones, menús y bordes con tu color de acento.", "Buttons, menus and borders in your accent color."], STYLE),
        ("\u{e767}", 0xff375f, ["Volumen y sonidos", "Volume and sounds"], ["Una píldora de cristal y sonidos suaves.", "A glass pill and soft sounds."], STYLE),
        ("\u{e72e}", 0x32ade6, ["Bloqueo y noche", "Lock screen and night"], ["Tu fondo al bloquear, y modo oscuro automático.", "Your wallpaper when locked, and automatic dark mode."], STYLE),
    ]),
    ("0.19.0", &[
        ("\u{e7f4}", 0x5e5ce6, ["Widgets en el escritorio", "Desktop widgets"], ["Reloj, música, vinilo, clima y más. Arrástralos a donde quieras.", "Clock, music, record, weather and more. Drag them anywhere."], GADGETS),
        ("\u{e81e}", 0xff9f0a, ["Reloj con profundidad", "Depth clock"], ["Detrás de lo que hay en tu foto, como en el iPhone.", "Behind the subject of your photo, like on iPhone."], GADGETS),
    ]),
    ("0.18.0", &[
        ("\u{e76e}", 0xffa94d, ["Mascotas en el dock", "Pets on the dock"], ["Seis para elegir. Pasa el mouse para acariciarlas.", "Six to choose from. Hover to pet them."], PETS),
    ]),
    ("0.17.0", &[
        ("\u{e768}", 0x30b0c7, ["Tu foto, animada", "Your photo, animated"], ["Pon una foto de fondo y elige “Animar esta foto”.", "Set a photo and choose “Animate This Photo”."], WALL),
        ("\u{e790}", 0xff2d92, ["Ocho efectos", "Eight effects"], ["3D, cámara, brisa, agua, lluvia, nieve, luces y niebla.", "3D, camera, breeze, water, rain, snow, lights and fog."], WALL),
        ("\u{e740}", 0x5e5ce6, ["Fotos verticales completas", "Whole portrait photos"], ["En Retoques, “Entera” las muestra sin cortarlas.", "In Edit, “Whole” shows them without cropping."], WALL),
        ("\u{e789}", 0xff9f0a, ["Este boletín", "This bulletin"], ["Lo nuevo de cada versión, al actualizarse.", "What is new in each version, after updating."], UPDATES),
    ]),
    ("0.16.0", &[
        ("\u{e714}", 0x0a84ff, ["Fondos en movimiento", "Live wallpapers"], ["Doce escenas, o un video tuyo.", "Twelve scenes, or your own video."], WALL),
        ("\u{e8b7}", 0x32ade6, ["Finder con pestañas", "Finder with tabs"], ["Ctrl + T, o clic con la rueda en una carpeta.", "Ctrl + T, or middle-click a folder."], GUIDE),
        ("\u{e80a}", 0x30b158, ["El escritorio, en su sitio", "Your desktop, in its place"], ["Los iconos vuelven solos; también se pueden guardar.", "Icons return by themselves; you can also save them."], BEHAVIOR),
    ]),
];

/// Lo que no ha visto quien venía de la versión `seen`. Si ya lo vio todo, lo último.
fn since(seen: &str) -> Vec<&'static Item> {
    let fresh = NEWS.iter().enumerate().filter(|(i, n)| *i == 0 || newer(n.0, seen));
    fresh.flat_map(|(_, n)| n.1).take(MOST).collect()
}

/// Desde dónde contar en una configuración que aún no lo dice: `before` es la versión
/// que estaba instalada, si se sabe.
pub fn from(before: &str) -> &str {
    if before.is_empty() || !newer(update::VERSION, before) { NEWS[1].0 } else { before }
}

pub struct Bulletin {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    list: Vec<&'static Item>,
    shown: f32,
}

impl App {
    /// Cada segundo: sale si hay algo por contar, y se aparta si estorba.
    pub fn tick_bulletin(&mut self) {
        if self.fullscreen || self.game.is_some() || self.panel.is_some() || self.cal.is_some() || self.spot.is_some() {
            self.bulletin = None;
        } else if self.bulletin.is_none() && self.flights.is_empty() && newer(update::VERSION, &self.cfg.news) {
            self.open_bulletin();
        }
    }

    pub fn open_bulletin(&mut self) {
        let (scr, d) = (Self::screen(), self.dpi);
        let list = since(&self.cfg.news);
        let h = HEAD + list.len() as f32 * ROW + FOOT;
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        let dock = self.thick() + self.margin();
        let (x, y) = match self.cfg.edge { Edge::Right => (dock, 0.0), Edge::Bottom => (0.0, dock), _ => (0.0, 0.0) };
        let far = |edge: i32, used: f32, all: i32| edge - (used + (16.0 - AIR) * d) as i32 - all;
        let at = POINT { x: far(scr.right, x, size.cx), y: far(scr.bottom, y, size.cy) };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoNovedades"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers) = (true, true);
        pane.alpha = 0.0;
        self.bulletin = Some(Bulletin { pane, liquid, texts: Texts::new(), at, list, shown: 0.0 });
    }

    pub fn step_bulletin(&mut self, dt: f32) -> bool {
        let Some(b) = self.bulletin.as_mut().filter(|b| b.shown < 1.0) else { return false };
        b.shown = (b.shown + dt / 0.25).min(1.0);
        b.pane.alpha = b.shown;
        if !b.pane.dirty {
            b.pane.show(b.at, b.pane.size.cy);
        }
        true
    }

    pub fn draw_bulletin(&mut self) {
        let Some(mut b) = self.bulletin.take_if(|b| b.pane.dirty) else { return };
        let d = self.dpi;
        let h = HEAD + b.list.len() as f32 * ROW + FOOT;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (h * d).round() };
        let l = self.crystal();
        // ponytail: la foto de atrás es la del momento en que sale; más opaca, no se nota si cambia.
        let lens = Lens { opacity: l.opacity.max(0.8), ..l };
        let (blur, at, list, liquid) = (self.cfg.glass[0] * d, b.at, &b.list, &mut b.liquid);
        b.pane.paint(&self.cfg, d, &mut b.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            ui.bulletin(list, h);
        });
        self.bulletin = Some(b);
    }

    pub fn bulletin_event(&mut self, msg: u32, lp: LPARAM) {
        let Some(b) = &mut self.bulletin else { return };
        b.pane.dirty = true;
        b.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        if msg != WM_LBUTTONUP {
            return;
        }
        match b.pane.hit() {
            // Sigue ahí: se pueden probar las demás.
            Some((_, Do::Tab(tab))) => self.open_settings(Some(tab)),
            Some(_) => {
                self.bulletin = None;
                self.cfg.news = update::VERSION.into();
                self.save_config();
            }
            None => {}
        }
    }
}

impl Ui<'_> {
    fn bulletin(&mut self, list: &[&Item], h: f32) {
        let en = lang::en() as usize;
        let (x, y) = (AIR, AIR);
        self.text(tr("Novedades", "What's New"), x + 22.0, y + 26.0, 0.0, 18.0, 600, self.fg);
        self.text(&format!("Dockito {}", update::VERSION), x + 22.0, y + 47.0, 0.0, 12.0, 400, self.dim());
        let hot = self.zone(x + W - 42.0, y + 14.0, 26.0, 26.0, Do::Close);
        self.fill(x + W - 42.0, y + 14.0, 26.0, 26.0, 13.0, self.fg, if hot { 0.22 } else { 0.1 });
        self.text("\u{e8bb}", x + W - 29.0, y + 27.0, 0.5, 9.0, 400, self.fg);
        for (i, (glyph, rgb, title, text, tab)) in list.iter().enumerate() {
            let top = y + HEAD + i as f32 * ROW;
            let cy = top + ROW / 2.0;
            if self.zone(x + 10.0, top, W - 20.0, ROW, Do::Tab(*tab)) {
                self.fill(x + 10.0, top, W - 20.0, ROW, 12.0, self.fg, 0.1);
            }
            self.fill(x + 22.0, cy - 16.0, 32.0, 32.0, 9.0, *rgb, 1.0);
            self.text(glyph, x + 38.0, cy, 0.5, 15.0, 400, 0xffffff);
            self.fit(title[en], x + 66.0, cy - 9.0, 0.0, 14.0, 600, self.fg, W - 100.0);
            self.fit(text[en], x + 66.0, cy + 10.0, 0.0, 12.0, 400, self.dim(), W - 100.0);
            self.text("\u{e76c}", x + W - 24.0, cy, 0.5, 9.0, 400, self.dim());
        }
        let cy = y + h - FOOT / 2.0;
        self.text(tr("Toca una para probarla.", "Click one to try it."), x + 22.0, cy, 0.0, 12.0, 400, self.dim());
        let hot = self.zone(x + W - 132.0, cy - 15.0, 112.0, 30.0, Do::Close);
        self.fill(x + W - 132.0, cy - 15.0, 112.0, 30.0, 15.0, accent(), if hot { 0.85 } else { 1.0 });
        self.text(tr("Entendido", "Got It"), x + W - 76.0, cy, 0.5, 13.0, 600, 0xffffff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_has_its_news() {
        assert_eq!(NEWS[0].0, update::VERSION, "faltan las novedades de esta versión en bulletin.rs");
        assert!(NEWS.windows(2).all(|n| newer(n[0].0, n[1].0)));
        assert_eq!(since(NEWS[1].0).len(), NEWS[0].1.len());
        assert_eq!(since(update::VERSION).len(), NEWS[0].1.len());
        assert_eq!(since("0.1.0").len(), NEWS.iter().map(|n| n.1.len()).sum::<usize>().min(MOST));
        assert_eq!((from(""), from("0.15.0"), from(update::VERSION)), (NEWS[1].0, "0.15.0", NEWS[1].0));
    }
}
