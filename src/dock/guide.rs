//! Manual de uso: una pestaña más de los ajustes, por temas. Cada tema cierra
//! con su propio interruptor, para probar y decidir sin salir de ahí.

use super::{settings::*, *};

/// En español y en inglés.
type Both = [&'static str; 2];

/// Dónde están los videos. Si cambian, otra etiqueta: los que ya se bajaron no se vuelven a pedir.
const CLIPS: &str = "manual-1";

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

const TOPICS: [Topic; 15] = [
    Topic {
        name: ["Primeros pasos", "Getting started"], hint: ["Qué es cada cosa en tu pantalla.", "What everything on your screen is."], glyph: "\u{e80f}", rgb: 0x0a84ff, try_it: None,
        rows: &[
            (["Dock", "The dock"], ["Tus apps. El punto junto al icono indica que está abierta.", "Your apps. A dot next to the icon means the app is open."], Do::Guide(Some(1))),
            (["Barra superior", "Top bar"], ["Menú Inicio, búsqueda, Wi-Fi, volumen y hora.", "Start menu, search, Wi-Fi, volume and clock."], Do::Guide(Some(2))),
            (["Notch", "Notch"], ["Muestra la música que suena. Pasa el mouse para ver los controles.", "Shows the music that is playing. Hover over it for the controls."], Do::Guide(Some(2))),
            (["Botón de escritorio", "Desktop button"], ["Un clic aparta las ventanas y otro las devuelve.", "One click hides every window and another brings them back."], Do::Nothing),
            (["Transformación en un minuto", "One-minute transformation"], ["Elige un estilo y cambian el dock, el fondo y Windows. “Volver atrás” lo deja como estaba.", "Choose a style and the dock, wallpaper and Windows change. “Go Back” puts it all back."], Do::Change(super::change::Go::Open)),
        ],
    },
    Topic {
        name: ["El dock", "The dock"], hint: ["Abrir, minimizar, fijar y ordenar tus apps.", "Open, minimize, pin and arrange your apps."], glyph: "\u{e90e}", rgb: 0x5e5ce6, try_it: None,
        rows: &[
            (["Clic en una app", "Click an app"], ["La abre o la trae al frente. Si ya está al frente, la minimiza.", "Opens it or brings it to the front. If it is already in front, minimizes it."], Do::Nothing),
            (["Clic con varias ventanas abiertas", "Click with several windows open"], ["Cada clic pasa a otra ventana de esa app.", "Each click moves to another window of that app."], Do::Nothing),
            (["Clic con la rueda del mouse", "Middle-click"], ["Abre una ventana nueva de la app.", "Opens a new window of the app."], Do::Nothing),
            (["Clic derecho", "Right-click"], ["Elige una ventana, cierra la app, o fíjala y quítala del dock.", "Pick a window, close the app, or pin and unpin it."], Do::Nothing),
            (["Fijar una app", "Pin an app"], ["Clic derecho en ella, en el escritorio, Finder, el menú Inicio o la lupa, y “Fijar al dock”.", "Right-click it on the desktop, Finder, the Start menu or search, then “Pin to Dock”."], Do::Nothing),
            (["Soltar una app o un archivo en el dock", "Drop an app or a file on the dock"], ["Queda fijo, siempre a mano.", "It stays pinned, always at hand."], Do::Nothing),
            (["Arrastrar un icono fijo", "Drag a pinned icon"], ["Lo cambia de lugar.", "Moves it to another spot."], Do::Nothing),
            (["Papelera", "Recycle Bin"], ["Clic para abrirla. Clic derecho para vaciarla.", "Click to open it. Right-click to empty it."], Do::Nothing),
            (["Mascotas", "Pets"], ["Doce para elegir: un búho con gafas, una capibara, un gato… Pasean por el dock.", "Twelve to choose from: an owl with glasses, a capybara, a cat… They stroll along the dock."], Do::Tab(super::settings::PETS)),
            (["Ver las ventanas de una app", "See the windows of an app"], ["Deja el mouse sobre su icono si tiene varias. Toca una para entrar, o ciérrala con la X.", "Rest the mouse on its icon when it has several. Click one to open it, or close it with the X."], Do::Nothing),
            (["Ventana flotante", "Floating window"], ["Clic derecho en una app abierta y “Ventana flotante”: su ventana en pequeño, viva y siempre encima. Arrástrala, la rueda la agranda, doble clic te lleva a ella y clic derecho la cierra.", "Right-click an open app and “Floating Window”: its window, small, live and always on top. Drag it, scroll to resize, double-click to go to it and right-click to close it."], Do::Nothing),
            (["Tu semana en Dockito", "Your week in Dockito"], ["Los domingos en la tarde, una tarjeta con tu tiempo en pantalla, cada día y tus apps más usadas, guardada en Capturas para compartirla. Nada sale del PC.", "On Sunday evenings, a card with your screen time, each day and your most used apps, saved in Screenshots to share. Nothing leaves the PC."], Do::Tab(ITEMS)),
            (["Apps que te llaman", "Apps that need you"], ["Si una app pide atención, su icono salta en el dock y su punto queda rojo hasta que vayas a ella.", "When an app needs you, its icon jumps in the dock and its dot stays red until you go to it."], Do::Tab(ITEMS)),
            (["El dock en otro monitor", "The dock on another monitor"], ["Lleva el mouse al borde de abajo del otro monitor y déjalo un momento: el dock va allá, y vuelve al suyo cuando lo dejas. En Elementos > Windows puedes dejar ahí la barra de Windows.", "Move the mouse to the bottom edge of the other monitor and wait a moment: the dock goes there, and returns when you leave it. In Items > Windows you can keep the Windows taskbar there."], Do::Tab(ITEMS)),
            (["Memorias USB", "USB drives"], ["Al conectar una sale una tarjeta con lo que le queda, para abrirla o expulsarla. Después, con clic derecho en el dock.", "Plugging one in shows a card with its free space, to open it or eject it. Later, by right-clicking the dock."], Do::Tab(ITEMS)),
        ],
    },
    Topic {
        name: ["Barra superior y notch", "Top bar and notch"], hint: ["Música, volumen, Wi-Fi y notificaciones.", "Music, volume, Wi-Fi and notifications."], glyph: "\u{e8d6}", rgb: 0xff375f, try_it: None,
        rows: &[
            (["Botón de la izquierda", "Button on the left"], ["Abre el menú Inicio.", "Opens the Start menu."], Do::Nothing),
            (["Barra que se esconde", "Bar that hides"], ["En Elementos: se va sola y sale al llevar el mouse arriba. Las ventanas usan toda la pantalla y el notch flota encima: se aparta al acercar el mouse, y el clic es de la ventana.", "In Items: it leaves by itself and shows when the mouse goes to the top. Windows use the full screen and the notch floats on top: it steps aside when the mouse comes near, and the click goes to the window."], Do::Tab(super::settings::ITEMS)),
            (["Pulso", "Pulse"], ["Muestra las apps en segundo plano y permite cerrarlas.", "Shows the apps running in the background and lets you close them."], Do::Tab(BACK)),
            (["Lupa", "Magnifying glass"], ["Busca apps y archivos.", "Finds apps and files."], Do::Guide(Some(4))),
            (["Wi-Fi", "Wi-Fi"], ["Elige una red, escribe la contraseña y listo. También desconecta.", "Choose a network, type its password and that's it. It disconnects too."], Do::Nothing),
            (["Altavoz", "Speaker"], ["Volumen y por dónde suena: altavoces, audífonos… La rueda encima también lo cambia.", "Volume and where it plays: speakers, headphones… Scrolling over it works too."], Do::Nothing),
            (["Botón junto a la hora", "Button next to the clock"], ["Volumen, brillo y accesos rápidos.", "Volume, brightness and quick settings."], Do::Nothing),
            (["Fecha y hora", "Date and time"], ["Abre el panel de notificaciones.", "Opens the notification panel."], Do::Guide(Some(3))),
            (["Notch", "Notch"], ["Pasa el mouse para pausar, cambiar de canción y mover el volumen. También con la rueda.", "Hover to pause, change the song and set the volume. The mouse wheel works too."], Do::Guide(Some(11))),
            (["Isla", "Island"], ["En Elementos, Forma del notch: una píldora negra que flota y crece con un rebote suave. Con música y otra cosa a la vez, como el temporizador, se parte en dos burbujas.", "In Items, Notch shape: a floating black pill that grows with a soft bounce. With music and something else at once, like the timer, it splits into two bubbles."], Do::Tab(ITEMS)),
            (["Cámara y micrófono en uso", "Camera and microphone in use"], ["Un punto verde junto al notch mientras una app usa la cámara, y naranja con el micrófono. Con el mouse encima dice cuál. En Elementos > Notch e isla.", "A green dot next to the notch while an app uses the camera, and orange for the microphone. Hover it to see which one. In Items > Notch & Island."], Do::Tab(ITEMS)),
            (["Llamadas en el notch", "Calls on the notch"], ["En Discord, Teams o WhatsApp sale el tiempo de la llamada, y se ilumina en verde cuando hablas. Ábrelo para silenciar tu micrófono o ir a la llamada.", "In Discord, Teams or WhatsApp the call time shows up, and it glows green while you talk. Open it to mute your microphone or go to the call."], Do::Tab(ITEMS)),
            (["Al conectar el cargador", "When the charger connects"], ["En un portátil, el notch se estira un momento con el rayo y el porcentaje, y se recoge solo.", "On a laptop, the notch stretches for a moment with the bolt and the percentage, then folds back by itself."], Do::Tab(ITEMS)),
            (["Avisos en la isla", "Notifications on the island"], ["Con la isla, un aviso, una descarga lista, un recordatorio o el temporizador saltan en ella con un rebote, en vez de en una tarjeta aparte. Clic para abrir el aviso.", "With the island, a notification, a finished download, a reminder or the timer pop out of it with a bounce, instead of on a separate card. Click to open the notification."], Do::Tab(ITEMS)),
            (["Letras en el notch", "Lyrics on the notch"], ["Mientras suena una canción, el notch muestra el verso del momento, sincronizado. Enciéndelo en Elementos > Notch e isla.", "While a song plays, the notch shows the current line, in sync. Turn it on in Items > Notch & Island."], Do::Tab(ITEMS)),
            (["El dock late con la música", "The dock pulses with the music"], ["El borde del dock y del notch brilla con cada golpe, del color de la carátula. Enciéndelo en Elementos > Notch e isla.", "The dock and notch edges glow with every beat, in the cover's color. Turn it on in Items > Notch & Island."], Do::Tab(ITEMS)),
            (["Modos", "Modes"], ["La luna: Estudio, Trabajo, Juego o Stream. Cada uno con su dock y su fondo, con o sin avisos.", "The moon: Study, Work, Gaming or Stream. Each with its own dock and wallpaper, with or without notifications."], Do::Tab(super::settings::MODE)),
            (["Modos que cambian solos", "Modes that switch by themselves"], ["En Modos, Cambiar solo: Juego al abrir Steam o un juego, Estudio al abrir Word, y Normal a las 10 p. m. Al cerrar la app vuelve al de antes.", "In Modes, Switch by itself: Gaming when Steam or a game opens, Study when Word opens, and Normal at 10 p.m. Closing the app goes back to the one before."], Do::Tab(super::settings::MODE)),
            (["Brillo y mayúsculas", "Brightness and Caps Lock"], ["Un aviso de cristal al cambiarlos, igual al del volumen.", "A glass hint when they change, just like the volume one."], Do::Tab(super::control::STYLE)),
            (["Audífonos que se conectan", "Headphones that connect"], ["Una tarjeta con su nombre y su batería. En los AirPods, cada uno y el estuche.", "A card with their name and battery. For AirPods, each one and the case."], Do::Tab(ITEMS)),
            (["Iconos junto al reloj", "Icons next to the clock"], ["La flechita abre los de Windows: clic, o clic derecho para el menú de cada app. Sin barra superior, están en el clic derecho del dock.", "The small arrow opens the Windows ones: click, or right-click for each app's menu. Without the top bar, they are in the dock's right-click menu."], Do::Tab(ITEMS)),
        ],
    },
    Topic {
        name: ["Menú Inicio y panel", "Start menu and panel"], hint: ["Tus apps, tus avisos y los accesos rápidos.", "Your apps, notifications and quick settings."], glyph: "\u{e71d}", rgb: 0x64d2ff, try_it: Some((["Probar el menú", "Try the menu"], Do::Start)),
        rows: &[
            (["Tecla Windows", "Windows key"], ["Abre y cierra el menú. También el botón de inicio del dock.", "Opens and closes the menu. So does the Start button on the dock."], Do::Nothing),
            (["Sacar el dock escondido", "Bring up the hidden dock"], ["La tecla Windows o Ctrl + Esc. En Ajustes > Menú Inicio eliges si sale también el menú.", "The Windows key or Ctrl + Esc. In Settings > Start Menu, choose if the menu comes too."], Do::Tab(START)),
            (["Escribir con el menú abierto", "Type with the menu open"], ["Busca apps y archivos al momento.", "Finds apps and files right away."], Do::Nothing),
            (["Clic derecho en una app", "Right-click an app"], ["La fija en el menú o en el dock.", "Pins it to the menu or the dock."], Do::Nothing),
            (["Cambiar el diseño del menú", "Change the menu layout"], ["Mosaico (fichas de cristal), panel, tarjetas o apps; columnas, filas e iconos.", "Mosaic (glass tiles), panel, cards or apps; columns, rows and icons."], Do::Tab(START)),
            (["Cambiar el botón de Inicio", "Change the Start button"], ["Logo, color, efectos y tamaño, en la pestaña Botón.", "Logo, color, effects and size, in the Button tab."], Do::Tab(START)),
            (["Avisos que llegan", "Incoming notifications"], ["En una tarjeta de cristal: tócala para abrirlo, o responde ahí mismo.", "On a glass card: click to open it, or reply right there."], Do::Tab(PANEL)),
            (["Panel de notificaciones", "Notification panel"], ["Haz clic en la hora o pulsa Windows + N. Trae música, botones y calendario.", "Click the clock or press Windows + N. It has music, buttons and a calendar."], Do::Notices),
            (["Elegir qué lleva el panel", "Choose what the panel has"], ["Quita partes o cambia sus botones.", "Remove parts or change its buttons."], Do::Tab(PANEL)),
            (["Cambiar el cristal", "Change the glass"], ["Nítido, líquido, esmerilado o sólido, y a tu gusto: desenfoque, color, refracción, brillo y la línea del borde.", "Clear, liquid, frosted or solid, and to your taste: blur, color, refraction, shine and the edge line."], Do::Tab(GLASS)),
        ],
    },
    Topic {
        name: ["Buscar", "Search"], hint: ["Apps, archivos y cuentas desde cualquier parte.", "Apps, files and quick math from anywhere."], glyph: "\u{e721}", rgb: 0x8e8e93, try_it: Some((["Probar la búsqueda", "Try the search"], Do::Search)),
        rows: &[
            (["Abrirla", "Open it"], ["Pulsa Alt + Espacio, o la lupa de la barra superior.", "Press Alt + Space, or the magnifying glass on the top bar."], Do::Nothing),
            (["Una app", "An app"], ["Escribe parte del nombre o sus iniciales. Enter la abre.", "Type part of its name or its initials. Enter opens it."], Do::Nothing),
            (["Un archivo", "A file"], ["“pdf de ayer”, “fotos de marzo”, “documentos que digan factura”.", "“yesterday's pdfs”, “photos from march”, “documents that mention invoice”."], Do::Nothing),
            (["Una cuenta", "Quick math"], ["“200 * 15%” muestra el resultado al momento.", "“200 * 15%” shows the result right away."], Do::Nothing),
            (["Tu computador", "Your computer"], ["“cuántas fotos tengo” o “cuánto espacio me queda”.", "“how many photos do I have” or “how much space is left”."], Do::Nothing),
            (["Ordenar", "Tidy up"], ["“ordenar descargas” separa los archivos por tipo; “deshacer” los devuelve.", "“sort downloads” puts the files in folders by type; “undo” brings them back."], Do::Nothing),
            (["Teclas", "Keys"], ["Flechas para elegir, Ctrl + Enter abre su carpeta, Esc cierra.", "Arrows to choose, Ctrl + Enter opens its folder, Esc closes."], Do::Nothing),
            (["Medidas y monedas", "Units and currencies"], ["“5 km a millas”, “72 f a c”, “100 usd a cop”. Las monedas necesitan internet.", "“5 km to miles”, “72 f to c”, “100 usd to eur”. Currencies need internet."], Do::Nothing),
            (["Hacer cosas", "Do things"], ["“apagar”, “captura”, “volumen 40”, “temporizador 10”, “nota…”, “modo juego”.", "“shut down”, “screenshot”, “volume 40”, “timer 10”, “note…”, “gaming mode”."], Do::Nothing),
            (["Ajustes de Windows", "Windows settings"], ["Escribe “bluetooth”, “impresoras” o “duplicados” y Enter te lleva.", "Type “bluetooth”, “printers” or “duplicate” and Enter takes you there."], Do::Nothing),
            (["Emojis", "Emoji"], ["Windows + punto: búscalos por su nombre y elige con las flechas e Intro, o con un clic. Se escribe donde estabas, y los que más usas quedan en la primera pestaña.", "Windows + period: search by name and pick with the arrows and Enter, or with a click. It is typed where you were, and your recent ones stay on the first tab."], Do::Tab(ITEMS)),
        ],
    },
    Topic {
        name: ["Finder", "Finder"], hint: ["Tus carpetas, con el estilo del Mac.", "Your folders, Mac style."], glyph: "\u{e8b7}", rgb: 0x32ade6, try_it: Some((["Abrir Finder", "Open Finder"], Do::Files)),
        rows: &[
            (["Vista previa", "Preview"], ["Elige un archivo y pulsa Espacio. También sirve en el escritorio.", "Select a file and press Space. It works on the desktop too."], Do::Nothing),
            (["Videos", "Videos"], ["Clic derecho, Abrir con, Dockito. Espacio pausa, F llena la pantalla.", "Right-click, Open with, Dockito. Space pauses, F fills the screen."], Do::Open("ms-settings:defaultapps?registeredAppUser=Dockito")),
            (["Editar un video", "Edit a video"], ["Tres puntos del reproductor. Guarda una copia; el original no cambia.", "Three dots in the player. It saves a copy; the original stays as is."], Do::Nothing),
            (["Botones de colores", "Colored buttons"], ["Rojo cierra, amarillo minimiza y verde agranda.", "Red closes, yellow minimizes and green enlarges."], Do::Nothing),
            (["Cambiar la vista", "Change the view"], ["Ctrl + 1 iconos, Ctrl + 2 lista, Ctrl + 3 galería.", "Ctrl + 1 icons, Ctrl + 2 list, Ctrl + 3 gallery."], Do::Nothing),
            (["Moverse", "Move around"], ["Alt + ← vuelve, Alt + → avanza y Alt + ↑ sube una carpeta.", "Alt + ← goes back, Alt + → forward and Alt + ↑ up one folder."], Do::Nothing),
            (["Buscar en la carpeta", "Search the folder"], ["Ctrl + F y escribe el nombre: aparecen al momento. Esc la borra.", "Ctrl + F and type the name: they show right away. Esc clears it."], Do::Nothing),
            (["Carpeta nueva", "New folder"], ["Ctrl + Shift + N, escribe el nombre y Enter.", "Ctrl + Shift + N, type the name and press Enter."], Do::Nothing),
            (["Pestañas", "Tabs"], ["Ctrl + T abre otra, Ctrl + W la cierra y Ctrl + Tab cambia.", "Ctrl + T opens one, Ctrl + W closes it, Ctrl + Tab switches."], Do::Nothing),
            (["Dos carpetas a la vez", "Two folders at once"], ["Ctrl + Mayús + D o su botón parte la ventana. Arrastra de un lado al otro; F6 o un clic cambia de lado.", "Ctrl + Shift + D or its button splits the window. Drag from one side to the other; F6 or a click switches sides."], Do::Nothing),
            (["Carpeta en otra pestaña", "Folder in a new tab"], ["Clic con la rueda del mouse, o clic derecho. Ctrl + N: otra ventana.", "Click it with the mouse wheel, or right-click. Ctrl + N: new window."], Do::Nothing),
            (["Copiar, pegar y borrar", "Copy, paste and delete"], ["Como siempre: Ctrl + C, Ctrl + V, Supr o clic derecho.", "As always: Ctrl + C, Ctrl + V, Delete or right-click."], Do::Nothing),
            (["Más rápido", "Faster"], ["Se abre al instante y copia muchos archivos a la vez. En Elementos > Finder.", "It opens instantly and copies many files at once. In Items > Finder."], Do::Tab(ITEMS)),
            (["Elegir una foto o un archivo", "Choosing a photo or file"], ["Cuando Dockito te pide uno, sale este mismo Finder, solo con lo que sirve.", "When Dockito asks for one, this same Finder shows only what fits."], Do::Nothing),
            (["Ponerle una foto a Finder", "Put a photo behind Finder"], ["La tuya o la del escritorio. En Elementos > Finder eliges cuánto se ve.", "Yours or the desktop one. In Items > Finder, choose how much it shows."], Do::Tab(ITEMS)),
            (["Ver y copiar la ruta", "See and copy the path"], ["Arriba en Finder. Clic en una carpeta para ir a ella. Ctrl + L para copiarla o escribir otra.", "At the top of Finder. Click a folder to go to it. Ctrl + L to copy it or type another."], Do::Tab(ITEMS)),
            (["Propiedades", "Properties"], ["Clic derecho > Propiedades, o Alt + Enter: qué es, cuánto pesa, de cuándo es, y si es de solo lectura o está escondido. Las de Windows quedan a un botón.", "Right-click > Properties, or Alt + Enter: what it is, its size and dates, and whether it is read only or hidden. The Windows ones are one button away."], Do::Tab(ITEMS)),
            (["RAR, 7z y TAR", "RAR, 7z and TAR"], ["Doble clic y se ven como una carpeta: arrastra lo que quieras afuera. Con clic derecho > “Extraer aquí” salen todos al lado. Los que tienen contraseña no.", "Double-click and they look like a folder: drag out what you want. Right-click > “Extract here” puts everything next to it. Not the ones with a password."], Do::Tab(ITEMS)),
            (["Quién usa un archivo", "What is using a file"], ["Cuando Windows no te deja borrarlo o moverlo: clic derecho > “¿Qué app lo está usando?”. Sale cuál es, con un botón para cerrarla. Guarda antes lo que tengas en ella.", "When Windows will not let you delete or move it: right-click > “What app is using it?”. It shows which one, with a button to close it. Save your work in it first."], Do::Tab(ITEMS)),
            (["Copias pequeñas", "Small copies"], ["Apagado de fábrica. El avance va abajo en la ventana, y Deshacer manda la copia a la papelera. Si ya hay algo con ese nombre, pregunta Windows.", "Off by default. Progress shows at the bottom of the window, and Undo sends the copy to the Recycle Bin. If something has that name already, Windows asks."], Do::Tab(ITEMS)),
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
            (["La pantalla se desliza", "The screen slides"], ["Hacia donde está la app en el dock. Se apaga en Comportamiento.", "Towards the app's place in the dock. Turn it off in Behavior."], Do::Tab(BEHAVIOR)),
            (["Organizador de apps", "Stage Manager"], ["La que usas en el centro y las demás en pequeño a un lado. Clic para cambiar.", "The one you use in the center, the rest small at the side. Click to switch."], Do::Tab(BEHAVIOR)),
            (["Todas las ventanas a la vez", "All windows at once"], ["Windows + Tab. Clic en una para ir a ella, o las flechas y Enter. Arriba están tus escritorios.", "Windows + Tab. Click one to go to it, or use the arrows and Enter. Your desktops are at the top."], Do::Tab(BEHAVIOR)),
            (["En juegos y a pantalla completa", "In games and full screen"], ["Queda el Alt + Tab normal de Windows.", "You get the regular Windows Alt + Tab."], Do::Nothing),
            (["Esquinas activas", "Hot corners"], ["Lleva el mouse a una esquina: buscar, escritorio, bloquear… Se eligen en Comportamiento > Esquinas.", "Move the mouse to a corner: search, desktop, lock… Choose them in Behavior > Corners."], Do::Tab(BEHAVIOR)),
            (["Gestos con tres dedos", "Three-finger gestures"], ["En el panel táctil de un portátil: arriba, abajo, a los lados o un toque.", "On a laptop touchpad: up, down, sideways or a tap."], Do::Tab(BEHAVIOR)),
            (["Acomodar ventanas", "Arrange windows"], ["Windows + Z: la de delante a una mitad, un cuarto o toda la pantalla; también dos o cuatro a la vez, y volver a como estaba. También con clic derecho en la app, en el dock.", "Windows + Z: puts the front one on a half, a quarter or the whole screen; two or four at once too, and back to how it was. Also by right-clicking the app in the dock."], Do::Tab(ITEMS)),
        ],
    },
    Topic {
        name: ["Widgets y calendario", "Widgets and calendar"], hint: ["El clima, tus eventos y más, en el dock.", "Weather, your events and more, on the dock."], glyph: "\u{e787}", rgb: 0xffb340, try_it: Some((["Abrir el calendario", "Open the calendar"], Do::Day(0))),
        rows: &[
            (["Elegir los widgets", "Choose your widgets"], ["Calendario, clima, sistema, tiempo en pantalla, música y más.", "Calendar, weather, system, screen time, music and more."], Do::Tab(GADGETS)),
            (["En el escritorio", "On the desktop"], ["Reloj, música, vinilo y más, sueltos. Arrástralos a donde quieras.", "Clock, music, record and more. Drag them anywhere."], Do::Tab(GADGETS)),
            (["Reloj con profundidad", "Depth clock"], ["Queda detrás de lo que hay en tu foto. En “Recorte…” lo corriges.", "Sits behind the subject of your photo. Fix it in “Cutout…”."], Do::Tab(GADGETS)),
            (["Números del reloj de cristal", "Glass clock numbers"], ["Relleno, plantilla, rieles o alto, en “En el escritorio”.", "Filled, stencil, rails or tall, in “On the desktop”."], Do::Tab(GADGETS)),
            (["Clic en un widget", "Click a widget"], ["Abre su tarjeta. Clic derecho para quitarlo.", "Opens its card. Right-click to remove it."], Do::Nothing),
            (["Añadir un evento", "Add an event"], ["En el calendario, escribe “10:30 Dentista” o “Gym 7 pm cada semana”.", "In the calendar, type “10:30 Dentist” or “Gym 7 pm every week”."], Do::Nothing),
            (["Cambiar o borrar uno tuyo", "Change or delete yours"], ["Clic en él para cambiarlo. Pasa el mouse para ver la papelera.", "Click it to change it. Hover over it to see the bin."], Do::Nothing),
            (["Ver Google, Outlook o iCloud", "See Google, Outlook or iCloud"], ["Pega su enlace iCal en Calendarios. Aquí solo se leen.", "Paste its iCal link in Calendars. They are read-only here."], Do::Nothing),
            (["Avisos", "Reminders"], ["Minutos antes, y con el botón Unirse si es una videollamada.", "Minutes before, with a Join button if it is a video call."], Do::Tab(GADGETS)),
            (["Pilas en el escritorio", "Desktop stacks"], ["Tus archivos por tipo, en una tarjeta. No mueve nada: al quitarla, los iconos vuelven a su sitio.", "Your files by kind, on one card. Nothing is moved: turn it off and the icons return to their place."], Do::Tab(GADGETS)),
        ],
    },
    Topic {
        name: ["Iconos y fondo de pantalla", "Icons and wallpaper"], hint: ["Transparentes, teñidos, y tu foto a tu gusto.", "Clear, tinted, and your photo your way."], glyph: "\u{e790}", rgb: 0xff2d92, try_it: None,
        rows: &[
            (["Estilo de los iconos", "Icon style"], ["Normal, oscuro, transparente o teñido.", "Default, dark, clear or tinted."], Do::Tab(ICONS)),
            (["De qué color teñirlos", "Which color to tint them"], ["El de acento, el de tu fondo de pantalla u otro.", "The accent, the one in your wallpaper or another."], Do::Tab(ICONS)),
            (["Cambiar el fondo", "Change the wallpaper"], ["Colores de Dockito, los de Windows o tus fotos.", "Dockito colors, the Windows ones or your photos."], Do::Tab(WALL)),
            (["Retocarlo", "Edit it"], ["Desenfoque, brillo, color y tinte. Tu foto original no se toca.", "Blur, brightness, color and tint. Your original photo is not touched."], Do::Tab(WALL)),
            (["La letra de la canción de fondo", "Song lyrics as the wallpaper"], ["En Letras: mientras suena una canción, tu fondo pasa a ser su letra, palabra por palabra y con los colores de la carátula. Cuatro estilos, uno distinto en cada pantalla si quieres. Con la pausa se queda quieta, y al terminar vuelve tu fondo.", "In Lyrics: while a song plays, your wallpaper becomes its lyrics, word by word and in the cover's colors. Four styles, a different one on each screen if you like. It freezes when you pause, and your wallpaper comes back at the end."], Do::Tab(WALL)),
            (["Fondos en movimiento", "Live wallpapers"], ["En Animados: doce escenas, o un video tuyo con “Video…”.", "In Live: twelve scenes, or your own video with “Video…”."], Do::Tab(WALL)),
            (["Animar una foto tuya", "Animate your own photo"], ["“Animar esta foto”, y elige el efecto: 3D, agua, lluvia…", "“Animate This Photo”, then pick an effect: 3D, water, rain…"], Do::Tab(WALL)),
            (["Que gaste menos", "Make it use less"], ["En Retoques: velocidad, fluidez y batería. En los juegos se cierra.", "In Edit: speed, smoothness and battery. It closes during games."], Do::Tab(WALL)),
            (["Que cambie solo", "Change it automatically"], ["En Retoques: cada 30 minutos, cada hora o cada día.", "In Edit: every 30 minutes, every hour or every day."], Do::Tab(WALL)),
            (["Galería de estilos", "Style gallery"], ["En Apariencia > Estilos: un clic cambia colores, cristal, iconos y fondo. “Lo tuyo” devuelve lo que tenías.", "In Appearance > Styles: one click changes colors, glass, icons and wallpaper. “Yours” brings back what you had."], Do::Tab(0)),
            (["Compartir tu estilo", "Share your style"], ["“Copiar código” y pégalo en un chat. Quien lo reciba usa “Pegar código”. Solo lleva la apariencia.", "“Copy Code” and paste it in a chat. Whoever gets it uses “Paste Code”. It only carries the look."], Do::Tab(0)),
        ],
    },
    Topic {
        name: ["Windows a tu estilo", "Windows in your style"], hint: ["Un clic y todo combina: punteros, carpetas, letra y más.", "One click and it all matches: pointers, folders, font and more."], glyph: "\u{e771}", rgb: 0x5e5ce6, try_it: Some((["Abrir Estilo Dockito", "Open Dockito Style"], Do::Tab(super::control::STYLE))),
        rows: &[
            (["Todo Windows en un clic", "All of Windows in one click"], ["En Ajustes > Mi PC > Estilo Dockito. Sigue a tu estilo, y al apagarlo vuelve lo que tenías.", "In Settings > My PC > Dockito Style. It follows your style, and turning it off brings back what you had."], Do::Tab(super::control::STYLE)),
            (["Darle tu estilo a Windows", "Give Windows your style"], ["O pieza por pieza: punteros, carpetas, color, sonidos y más.", "Or piece by piece: pointers, folders, color, sounds and more."], Do::Tab(super::control::STYLE)),
            (["La letra de Windows", "The Windows font"], ["En Estilo Dockito > Detalles. Cambia menús y ventanas clásicas, no las apps modernas.", "In Dockito Style > Details. Changes menus and classic windows, not modern apps."], Do::Tab(super::control::STYLE)),
            (["Clic derecho del escritorio", "Desktop right-click"], ["El mismo menú, en cristal: carpetas, ver, ordenar, fondo y widgets. Con Mayús sale el de Windows.", "The same menu, in glass: folders, view, sort, wallpaper and widgets. Hold Shift for the Windows one."], Do::Tab(super::control::STYLE)),
            (["Semáforo en las ventanas", "Traffic lights on windows"], ["En Estilo Dockito > Cristal. Los botones de cada app, como los del Mac. Se quita de una con clic derecho en su icono del dock.", "In Dockito Style > Glass. Every app's buttons, like on a Mac. Right-click an app's Dock icon to leave it out."], Do::Tab(super::control::STYLE)),
            (["Terminal y cursor", "Terminal and cursor"], ["En Estilo Dockito: consolas de cristal (en Cristal) y cursor de texto más ancho (en Detalles).", "In Dockito Style: glass consoles (under Glass) and a wider text cursor (under Details)."], Do::Tab(super::control::STYLE)),
            (["Bienvenida", "Welcome"], ["Al entrar a Windows y al desbloquear: tu foto, un saludo y tu fondo. Se apaga en Estilo Dockito > Cristal.", "When you sign in to Windows and when you unlock: your picture, a greeting and your wallpaper. Turn it off in Dockito Style > Glass."], Do::Tab(super::control::STYLE)),
            (["Salvapantallas", "Screen saver"], ["Tu fondo con el reloj de cristal, el clima, el próximo evento y la batería. En Estilo Dockito > Detalles.", "Your wallpaper with the glass clock, the weather, the next event and the battery. In Dockito Style > Details."], Do::Tab(super::control::STYLE)),
            (["El Explorador a tu gusto", "File Explorer your way"], ["Nombres completos, más compacto y accesos directos sin flecha.", "Full names, more compact and shortcuts without the arrow."], Do::Tab(super::control::STYLE)),
            (["Mensajes de Dockito", "Dockito messages"], ["Las preguntas y los avisos salen de cristal. Intro acepta y Esc cancela.", "Questions and warnings show in glass. Enter accepts and Esc cancels."], Do::Tab(GLASS)),
            (["Windows base", "Plain Windows"], ["En Apariencia: sin dock ni estilo Mac, con lo útil de Dockito en un icono junto al reloj.", "In Appearance: no dock or Mac look, with the useful parts in an icon next to the clock."], Do::Tab(0)),
            (["Elegir la pantalla", "Choose the display"], ["Windows + P: solo esta, duplicar, extender o solo la otra. Con el mouse, o con las flechas e Intro.", "Windows + P: this one only, duplicate, extend or the other one only. With the mouse, or the arrows and Enter."], Do::Tab(ITEMS)),
            (["Iconos por tipo de archivo", "Icons by file type"], ["PDF, Word, Excel, ZIP, música y más, a juego con tus carpetas. En Estilo Dockito, Detalles. Al apagarlo vuelven los de cada app.", "PDF, Word, Excel, ZIP, music and more, matching your folders. In Dockito Style, Details. Turn it off and each app gets its own back."], Do::Tab(super::control::STYLE)),
        ],
    },
    Topic {
        name: ["Ajustes y dudas", "Settings and help"], hint: ["Personalizar, actualizar, salir o desinstalar.", "Customize, update, quit or uninstall."], glyph: "\u{e713}", rgb: 0x30b158, try_it: None,
        rows: &[
            (["Abrir los ajustes", "Open settings"], ["Con el engranaje de la barra de arriba, o clic derecho en el dock.", "With the gear in the top bar, or right-click the dock."], Do::Nothing),
            (["Cambiar colores, tamaño y zoom", "Change colors, size and zoom"], ["En Apariencia y en Iconos.", "In Appearance and in Icons."], Do::Tab(0)),
            (["Mover u ocultar el dock", "Move or hide the dock"], ["En Comportamiento.", "In Behavior."], Do::Tab(BEHAVIOR)),
            (["Quitar lo que no uses", "Turn off what you don't use"], ["En Elementos.", "In Items."], Do::Tab(ITEMS)),
            (["Cambiar el icono de una app", "Change an app's icon"], ["En Apps fijadas.", "In Pinned Apps."], Do::Tab(APPS)),
            (["Tener la última versión", "Get the latest version"], ["Se actualiza solo y te cuenta lo nuevo: toca una novedad y sale su video.", "It updates itself and tells you what is new: click a piece of news for its video."], Do::Tab(UPDATES)),
            (["Se movieron los iconos del escritorio", "Desktop icons moved"], ["Vuelven solos. Guarda tu orden y restáuralo en Comportamiento.", "They go back alone. Save and restore your layout in Behavior."], Do::Tab(BEHAVIOR)),
            (["Desapareció la barra de arriba", "The top bar disappeared"], ["Se quita sola en los juegos y vuelve al cerrarlos.", "It hides during games and comes back when you close them."], Do::Nothing),
            (["Volver a la barra de Windows", "Go back to the Windows taskbar"], ["Clic derecho en el dock > Salir de Dockito.", "Right-click the dock > Quit Dockito."], Do::Nothing),
            (["Desinstalar", "Uninstall"], ["Configuración de Windows > Aplicaciones > Dockito.", "Windows Settings > Apps > Dockito."], Do::Nothing),
            (["Reportar un error o dar una idea", "Report a bug or share an idea"], ["En Comunidad: escríbelo y GitHub se abre con todo lleno.", "In Community: type it and GitHub opens with everything filled in."], Do::Tab(COMMUNITY)),
        ],
    },
    Topic {
        name: ["Las pestañas del notch", "The notch tabs"], hint: ["Volumen por app, portapapeles, archivos, notas y más.", "Volume per app, clipboard, files, notes and more."], glyph: "\u{e77f}", rgb: 0xffd60a, try_it: None,
        rows: &[
            (["Portapapeles", "Clipboard"], ["Los textos e imágenes que copiaste. Con Windows + V se abre ahí: elige con las flechas e Intro, o con un clic, y se pega donde estabas.", "The texts and images you copied. Windows + V opens it: pick with the arrows and Enter, or with a click, and it is pasted where you were."], Do::Tab(ITEMS)),
            (["Tu privacidad", "Your privacy"], ["No se guarda en disco ni entra lo que tu gestor marca como contraseña. Se puede apagar.", "Never saved to disk, and what your manager marks as a password stays out. You can turn it off."], Do::Nothing),
            (["Bandeja", "Shelf"], ["Suelta archivos sobre el notch y luego arrástralos a otra app. Se copian; el original no se mueve.", "Drop files on the notch, then drag them into another app. They are copied; the original stays."], Do::Nothing),
            (["Notas", "Notes"], ["Escribe y pulsa Enter. Un toque copia la nota; la X la borra.", "Type and press Enter. Click a note to copy it; the X deletes it."], Do::Nothing),
            (["Temporizador", "Timer"], ["Mientras corre, el tiempo se ve en el notch cerrado.", "While it runs, the time shows on the closed notch."], Do::Nothing),
            (["Recordatorios", "Reminders"], ["Como lo dirías: “llamar a mamá mañana a las 9” o “en 20 minutos sacar la ropa”.", "As you would say it: “call mom tomorrow at 9” or “in 20 minutes take out the laundry”."], Do::Nothing),
            (["Dockito Drop", "Dockito Drop"], ["En la bandeja, “Al celular”: escanea el código QR y pasa archivos en los dos sentidos por tu Wi-Fi. Todo viaja cifrado.", "On the shelf, “To phone”: scan the QR code and move files both ways over your Wi-Fi. It all travels encrypted."], Do::Nothing),
            (["Actividades en vivo", "Live activities"], ["Copias, descargas e instalaciones salen solas en el notch. Tócalas para ver el archivo o la ventana.", "Copies, downloads and installs show up on the notch by themselves. Click one to see its file or window."], Do::Nothing),
            (["Volumen por app", "Volume per app"], ["Una barrita para cada programa que tiene sonido. Un toque en su icono lo calla; la rueda sobre la barrita lo ajusta fino.", "A slider for each program with sound. Click its icon to mute it; the wheel over the slider fine-tunes it."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Captura y grabación", "Capture and recording"], hint: ["Fotos de la pantalla con flechas y texto, videos y GIF.", "Screenshots with arrows and text, videos and GIFs."], glyph: "\u{e722}", rgb: 0xff453a, try_it: None,
        rows: &[
            (["Capturar", "Take a screenshot"], ["En el notch, la pestaña de captura, o Windows + Mayús + S. Arrastra una zona o toca una ventana.", "The capture tab on the notch, or Windows + Shift + S. Drag an area or click a window."], Do::Nothing),
            (["Señalar y escribir", "Point and write"], ["Flechas, cuadros, lápiz y texto de varios colores. Ctrl + Z deshace.", "Arrows, boxes, pencil and text in several colors. Ctrl + Z undoes."], Do::Nothing),
            (["Tapar datos", "Hide details"], ["Los cuadritos cubren lo privado, y en la foto guardada ya no se puede recuperar.", "The squares cover private details, and they cannot be recovered from the saved picture."], Do::Nothing),
            (["Grabar la pantalla", "Record the screen"], ["Con el sonido del PC, el micrófono o ninguno. Para parar, abre el notch o repite el atajo.", "With PC sound, microphone or neither. To stop, open the notch or repeat the shortcut."], Do::Nothing),
            (["Hacer un GIF", "Make a GIF"], ["Hasta un minuto y sin sonido, listo para un chat.", "Up to a minute, with no sound, ready for a chat."], Do::Nothing),
        ],
    },
    Topic {
        name: ["Tus otros aparatos", "Your other devices"], hint: ["Un mouse para dos PC, y tu celular de control.", "One mouse for two PCs, and your phone as a remote."], glyph: "\u{e7f4}", rgb: 0x30b158, try_it: None,
        rows: &[
            (["Unir dos PC", "Link two PCs"], ["Ajustes > Otros aparatos: uno muestra un código y en el otro se escribe.", "Settings > Devices: one shows a code and you type it on the other."], Do::Tab(DEVICES)),
            (["Pasar al otro PC", "Cross to the other PC"], ["Empuja el mouse contra el borde. Vuelve igual, o con Ctrl + Alt + Esc.", "Push the mouse against the edge. Come back the same way, or with Ctrl + Alt + Esc."], Do::Tab(DEVICES)),
            (["Copiar aquí y pegar allá", "Copy here, paste there"], ["Textos, imágenes y archivos de hasta 200 MB viajan con el mouse.", "Texts, images and files of up to 200 MB travel with the mouse."], Do::Tab(DEVICES)),
            (["Enviar archivos al otro PC", "Send files to the other PC"], ["Arrástralos hasta el borde y suéltalos en la tarjeta. Caen en Descargas.", "Drag them to the edge and drop them on the card. They land in Downloads."], Do::Tab(DEVICES)),
            (["Unir tu celular", "Link your phone"], ["Ajustes > Otros aparatos > Celular: escanea el código con la cámara, una sola vez.", "Settings > Devices > Phone: scan the code with your camera, just once."], Do::Tab(PHONES)),
            (["Música desde el celular", "Music from your phone"], ["Pausa, cambia de canción y mueve el volumen del PC, sin instalar nada.", "Pause, skip songs and change the PC volume, with nothing to install."], Do::Tab(PHONES)),
            (["Diapositivas desde el celular", "Slides from your phone"], ["Pasa las de PowerPoint, Google o un PDF, y bloquea o apaga el PC.", "Turn the pages of PowerPoint, Google or a PDF, and lock or shut down the PC."], Do::Tab(PHONES)),
            (["Seguir un enlace en el PC", "Continue a link on the PC"], ["Pégalo en la página del celular: aparece en el dock y un clic lo abre.", "Paste it on the phone page: it shows up in the Dock and one click opens it."], Do::Tab(PHONES)),
            (["Pasar texto entre los dos", "Share text between them"], ["Lo que envías queda listo para pegar, y también traes lo copiado en el PC.", "What you send is ready to paste, and you can get what the PC copied too."], Do::Tab(PHONES)),
            (["Ver y tocar tu pantalla", "See and touch your screen"], ["Actívalo y ábrela en el celular: tocar es hacer clic, y con dos dedos se acerca.", "Turn it on and open it on the phone: a tap is a click, and two fingers zoom."], Do::Tab(PHONES)),
            (["Una ventana en la tablet", "A window on your tablet"], ["Elige cuál: se ve aunque otra la tape en el PC.", "Choose which: it shows even if another one covers it on the PC."], Do::Tab(PHONES)),
        ],
    },
    Topic {
        name: ["Tu PC", "Your PC"], hint: ["Sonido, memoria, espacio y limpieza.", "Sound, memory, storage and cleanup."], glyph: "\u{e7f8}", rgb: 0x0a84ff, try_it: None,
        rows: &[
            (["Configurar Windows", "Set up Windows"], ["En Mi PC: Wi-Fi, sonido, fondo, mouse… También con Win + I.", "In My PC: Wi-Fi, sound, background, mouse… Also with Win + I."], Do::Tab(super::control::PC)),
            (["Mejorar el sonido", "Improve the sound"], ["Más graves y volumen parejo, si tu salida usa las mejoras de Windows.", "Bass boost and even volume, if your output uses the Windows enhancements."], Do::Tab(super::control::SOUND)),
            (["Potenciar el sonido", "Boost the sound"], ["En Mi PC > Sonido > Potenciador: más volumen, graves y claridad en todo.", "In My PC > Sound > Booster: more volume, bass and clarity in everything."], Do::Tab(super::control::SOUND)),
            (["Liberar espacio", "Free up space"], ["En Mi PC > Espacio: duplicados, pesados y apps. Los temporales, en Optimizar.", "In My PC > Storage: duplicates, large files, apps. Temporary files, in Optimize."], Do::Tab(super::control::SPACE)),
            (["Descargas", "Downloads"], ["Pega un enlace en la búsqueda, o busca “descargas”. Baja en varias partes, se puede pausar y sigue después de un corte. En los juegos espera.", "Paste a link in the search, or look for “downloads”. It downloads in several parts, can be paused and carries on after a drop. It waits while you play."], Do::Tab(ITEMS)),
            (["Administrador de tareas", "Task Manager"], ["Ctrl + Mayús + Esc: qué gasta cada app, con un botón para cerrarla, y las gráficas del PC. El de Windows queda a un botón, y en Ctrl + Alt + Supr.", "Ctrl + Shift + Esc: what each app uses, with a button to close it, and the PC graphs. The Windows one is one button away, and in Ctrl + Alt + Delete."], Do::Tasks),
            (["La salud del PC", "PC health"], ["En el Administrador de tareas: discos, batería, memoria, gráfica, controladores y errores. Lo que Windows no informa, lo dice.", "In the Task Manager: disks, battery, memory, graphics, drivers and errors. What Windows does not report, it says so."], Do::Tasks),
            (["Qué lo puso lento", "What slowed it down"], ["En el Administrador de tareas, en Historial: enciéndelo y guarda 30 días. Toca un pico y dice la hora y qué app fue. Nada sale de tu PC.", "In the Task Manager, under History: turn it on and it keeps 30 days. Click a peak to see the time and which app it was. Nothing leaves your PC."], Do::Tasks),
            (["Dockito-Z", "Dockito-Z"], ["En Mi PC: procesador, placa, memoria, gráfica y discos a detalle, y su velocidad ahora.", "In My PC: processor, board, memory, graphics and disks in detail, and their speed now."], Do::Tab(super::control::ZED)),
            (["Aligerar Windows", "Lighten Windows"], ["En Mi PC > Optimizar: apaga lo que sobra, como en Windows IoT. Se puede volver atrás.", "In My PC > Optimize: turns off the extras, as in Windows IoT. You can go back."], Do::Tab(super::control::TUNE)),
            (["Memoria para tus juegos", "Memory for your games"], ["En Mi PC > Optimizar > RAM: qué app la gasta, y dejarla libre sola al abrir un juego.", "In My PC > Optimize > RAM: which app uses it, and freeing it when a game opens."], Do::Tab(super::control::TUNE)),
            (["Limpieza de memoria a fondo", "Deep memory clean"], ["En Mi PC > Optimizar > RAM: como RAMMap, suelta también lo de Windows y la caché.", "In My PC > Optimize > RAM: like RAMMap, it also releases Windows itself and the cache."], Do::Tab(super::control::TUNE)),
            (["Cerrar lo que quedó abierto de fondo", "Close what is still running"], ["En Segundo plano.", "In Background."], Do::Tab(BACK)),
        ],
    },
];

/// Las que no se pueden filmar: un juego, algo que se quita solo, y desinstalar.
const UNSEEN: [&str; 3] = ["In games and full screen", "The top bar disappeared", "Uninstall"];

/// "The dock" y "Click an app": `the-dock-click-an-app`. Así se llama su video, sin importar el orden.
fn slug(t: &Topic, row: &Row) -> String {
    let words = format!("{} {}", t.name[1], row.0[1]).to_lowercase();
    words.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

/// El video de una función (`--manual nombre título`): se baja la primera vez y se abre en el reproductor.
pub fn watch(name: &str, title: &str) {
    // También pone el idioma.
    let _ = shell::config();
    let lang = if lang::en() { "en" } else { "es" };
    let dir = shell::dir().join(CLIPS).join(name);
    let to = dir.join(format!("{title}.mp4"));
    if !to.exists() {
        let part = dir.join("bajando.tmp");
        let _ = fs::create_dir_all(&dir);
        let url = format!("https://raw.githubusercontent.com/{}/videos/{CLIPS}/{name}-{lang}.mp4", update::REPO.unwrap_or_default());
        let got = update::download(&url, &part, 60).is_ok() && fs::read(&part).is_ok_and(|b| b.get(4..8) == Some(b"ftyp")) && fs::rename(&part, &to).is_ok();
        if !got {
            let _ = fs::remove_file(part);
            let text = tr("No se pudo bajar el video. Revisa tu conexión a internet.", "The video could not be downloaded. Check your internet connection.");
            ask(None, text, MB_ICONINFORMATION);
            return;
        }
    }
    cinema::run(Some(to.to_string_lossy().into_owned()));
}

/// El video de la función que en inglés se llama así, y su título.
pub fn clip(name: &str) -> Option<Do> {
    let (t, r) = TOPICS.iter().flat_map(|t| t.rows.iter().map(move |r| (t, r))).find(|(_, r)| r.0[1] == name)?;
    Some(Do::Watch(slug(t, r), r.0[lang::en() as usize].into()))
}

impl Ui<'_> {
    /// Fila con título y explicación. `left`: espacio para el dibujo de la izquierda.
    fn tip(&mut self, (what, why, act): &Row, left: f32, tall: f32, clip: Option<String>) {
        let lang = lang::en() as usize;
        let (x, cy) = (SIDE + 40.0 + left, self.y + tall / 2.0);
        if !matches!(act, Do::Nothing) {
            if self.zone(SIDE + 24.0, self.y, W - SIDE - 48.0, tall, act.clone()) {
                self.fill(SIDE + 24.0, self.y, W - SIDE - 48.0, tall, 10.0, self.fg, 0.06);
            }
            self.text("\u{e76c}", W - 40.0, cy, 1.0, 11.0, 400, self.dim());
        }
        self.text(what[lang], x, cy - tall / 6.0, 0.0, 14.0, 400, self.fg);
        let mut end = W - 56.0;
        if let Some(name) = clip {
            let hot = self.zone(W - 90.0, self.y, 36.0, tall, Do::Watch(name, what[lang].into()));
            self.fill(W - 84.0, cy - 12.0, 24.0, 24.0, 12.0, accent(), if hot { 1.0 } else { 0.85 });
            self.text("\u{e768}", W - 71.5, cy, 0.5, 10.5, 400, 0xffffff);
            end = W - 94.0;
        }
        // Antes más pequeña que encima del botón.
        let mut size = 11.5;
        while size > 9.0 && self.mask(why[lang], size, 400).w as f32 > (end - x) * self.s {
            size -= 0.5;
        }
        self.text(why[lang], x, cy + tall / 6.0 + 2.0, 0.0, size, 400, self.dim());
        self.y += tall;
    }

    pub fn guide(&mut self, page: Option<usize>) {
        let lang = lang::en() as usize;
        let Some((n, t)) = page.and_then(|n| Some((n, TOPICS.get(n)?))) else {
            self.title(["Manual de uso", "User guide"][lang]);
            self.languages(W - 24.0);
            let tall = ((H - 14.0 - self.y) / TOPICS.len() as f32).min(ROW);
            self.sheet(tall * TOPICS.len() as f32);
            for (i, t) in TOPICS.iter().enumerate() {
                let cy = self.y + tall / 2.0;
                if i > 0 {
                    self.fill(SIDE + 40.0, self.y, W - SIDE - 80.0, 1.0 / self.s, 0.0, self.fg, 0.1);
                }
                self.tip(&(t.name, t.hint, Do::Guide(Some(i))), 40.0, tall, None);
                self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 7.0, t.rgb, 1.0);
                self.text(t.glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, 0xffffff);
            }
            return;
        };
        self.title(t.name[lang]);
        self.languages(W - 24.0 - 132.0);
        self.button(["Todos los temas", "All topics"][lang], W - 24.0 - 120.0, 38.0, 120.0, self.fg, Do::Guide(None));
        if n == 0 {
            self.map();
        }
        // Hasta los botones de abajo, con sitio para el ajuste: si son muchas, más bajas.
        let own = if (1..7).contains(&n) { ROW } else { 0.0 };
        let tall = ((H - 60.0 - 12.0 - own - self.y) / t.rows.len() as f32).min(ROW);
        self.sheet(t.rows.len() as f32 * tall);
        for i in 1..t.rows.len() {
            self.fill(SIDE + 40.0, self.y + i as f32 * tall, W - SIDE - 80.0, 1.0 / self.s, 0.0, self.fg, 0.1);
        }
        for (i, row) in t.rows.iter().enumerate() {
            let cy = self.y + tall / 2.0;
            self.tip(row, if n == 0 { 36.0 } else { 0.0 }, tall, Some(slug(t, row)).filter(|_| !UNSEEN.contains(&row.0[1])));
            if n == 0 {
                self.badge(i, SIDE + 52.0, cy);
            }
        }
        // El ajuste del que habla el tema, aquí mismo.
        self.y += 12.0;
        if (1..7).contains(&n) {
            self.card(1);
        }
        let flags: [(Both, Both, &str); 6] = [
            (["Ocultar automáticamente", "Hide automatically"], ["Aparece al llevar el mouse al borde de la pantalla.", "It shows up when the mouse reaches the edge of the screen."], "auto_ocultar"),
            (["", ""], ["", ""], "barra"),
            (["", ""], ["", ""], "menu"),
            (["Buscar con Alt + Espacio", "Search with Alt + Space"], ["Apágalo si otra app usa ese atajo.", "Turn it off if another app uses that shortcut."], "atajo_buscar"),
            (["Usar Finder", "Use Finder"], ["Apagado, las carpetas se abren en el Explorador de Windows.", "When off, folders open in Windows File Explorer."], "finder"),
            (["Cambiar de app como en Mac", "Switch apps like on a Mac"], ["Apagado, queda el Alt + Tab de Windows.", "When off, you get the Windows Alt + Tab."], "cambiar_apps"),
        ];
        if let Some((label, hint, key)) = n.checked_sub(1).and_then(|n| flags.get(n)) {
            match *key {
                "barra" => self.top_bar(),
                "menu" => self.own_menu(),
                key => self.flag(label[lang], hint[lang], key),
            }
        }
        if let Some((label, act)) = &t.try_it {
            self.button(label[lang], SIDE + 24.0, H - 34.0, 150.0, accent(), act.clone());
        }
        let (label, next) = TOPICS.get(n + 1).map_or((["Volver a los temas", "Back to topics"][lang].into(), None), |t| (format!("{}: {}", ["Siguiente", "Next"][lang], t.name[lang]), Some(n + 1)));
        self.button(&label, W - 24.0 - 230.0, H - 34.0, 230.0, self.fg, Do::Guide(next));
    }

    /// Selector de idioma de toda la app; `right` es donde termina.
    fn languages(&mut self, right: f32) {
        self.fill(right - 72.0, 24.0, 72.0, 28.0, 14.0, self.fg, 0.1);
        for (i, (name, v)) in [("ES", "es"), ("EN", "en")].into_iter().enumerate() {
            let x = right - 72.0 + i as f32 * 36.0;
            self.zone(x, 24.0, 36.0, 28.0, Do::Pick("idioma", v.into()));
            let on = i == lang::en() as usize;
            if on {
                self.fill(x + 2.0, 26.0, 32.0, 24.0, 12.0, accent(), 1.0);
            }
            self.text(name, x + 18.0, 38.0, 0.5, 12.5, 400, if on { 0xffffff } else { self.fg });
        }
    }

    fn badge(&mut self, i: usize, x: f32, cy: f32) {
        self.fill(x - 10.0, cy - 10.0, 20.0, 20.0, 10.0, accent(), 1.0);
        self.text(&(i + 1).to_string(), x, cy, 0.5, 12.0, 600, 0xffffff);
    }

    /// La pantalla en pequeño, con las partes numeradas como en la lista.
    fn map(&mut self) {
        let (w, h) = (300.0, 170.0);
        let (x, y) = (SIDE + (W - SIDE - w) / 2.0, self.y);
        self.fill(x, y, w, h, 10.0, accent(), 0.22);
        self.fill(x + 55.0, y + 36.0, 150.0, 84.0, 6.0, self.card, self.veil.max(0.3));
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
        self.open_settings(Some(GUIDE));
        self.settings.iter_mut().for_each(|s| s.page = page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_has_its_own_name() {
        let all: Vec<_> = TOPICS.iter().flat_map(|t| t.rows.iter().map(move |r| (slug(t, r), r.0))).collect();
        assert_eq!(all[5].0, "the-dock-click-an-app");
        let names: std::collections::HashSet<_> = all.iter().map(|a| &a.0).collect();
        assert_eq!(names.len(), all.len());
        assert!(UNSEEN.iter().all(|u| all.iter().any(|a| a.1[1] == *u)));
        // El título es también el nombre del archivo.
        assert!(all.iter().flat_map(|a| a.1).all(|t| !t.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])));
    }
}
