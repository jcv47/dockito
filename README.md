<img src="dockito.svg" width="96" alt="">

# Dockito

Dock estilo macOS para Windows 10/11, en Rust y Win32 puro: sin navegador
embebido ni GPU. En reposo duerme; solo dibuja cuando algo se mueve.

[![Video de lanzamiento de Dockito](https://raw.githubusercontent.com/jcv47/dockito/videos/lanzamiento/portada-es.jpg)](https://github.com/jcv47/dockito/blob/videos/lanzamiento/dockito-es.mp4)

**[Ver el video](https://github.com/jcv47/dockito/blob/videos/lanzamiento/dockito-es.mp4)** (1:16, con la instalación al final) · **[Watch in English](https://github.com/jcv47/dockito/blob/videos/lanzamiento/dockito-en.mp4)**

- **Transformación en un minuto**: al estrenarlo, o en Ajustes > Apariencia, se elige uno de doce estilos viendo cómo queda y
  cambian a la vez el dock, el fondo, las carpetas, los punteros, los sonidos y las ventanas. Al final salen el antes y el después,
  y «Volver atrás» lo deja todo como estaba.
- **Clic**: abrir, enfocar o minimizar. Con varias ventanas, rota entre ellas.
- **Dejar el mouse** en una app con varias ventanas: se ven todas en vivo, para entrar o cerrar la que sea.
- **Clic central**: ventana nueva.
- **Clic derecho**: ventanas de la app, fijar/quitar y **Ajustes…** También en cualquier app del escritorio, Finder,
  el menú Inicio o la lupa: **Fijar al dock**
- **Esquina inferior derecha**: mostrar el escritorio.
- **Barra superior**: inicio, app activa, Wi-Fi, ajustes, controles rápidos y reloj. El notch del
  centro muestra lo que suena; al pasar el mouse crece con los controles y el volumen, que
  también cambia con la rueda. Trae pestañas: volumen de cada app por separado, historial del portapapeles (solo en memoria, y sin
  lo que un gestor marca como contraseña), bandeja para dejar archivos y arrastrarlos a otra app,
  notas, temporizador y recordatorios escritos como se dicen. Al abrir un juego la barra se quita sola y vuelve al cerrarlo.
  El notch también puede ser una **isla**: una píldora que flota, crece con rebote y se parte en dos burbujas
  cuando hay música y otra cosa a la vez (Ajustes > Elementos > Forma del notch).
  Muestra un punto cuando una app usa la cámara o el micrófono, tus llamadas de Discord, Teams o WhatsApp con un botón
  para silenciarte, y salta al conectar el cargador o, con la isla, al llegar un aviso.
  En reposo, la isla es una píldora chica. Si quieres, muestra la **letra de la canción** y late con la música junto al dock
  (las dos apagadas de fábrica, en Ajustes > Elementos > Notch e isla).
  También puede esconderse siempre y salir al llevar el mouse arriba; el notch se queda (Ajustes > Elementos)
  y las ventanas empiezan justo debajo: no les tapa nada.
- **Ventana flotante**: clic derecho en una app abierta del dock y queda en pequeño, viva y siempre encima.
- **Modos que cambian solos**, si los enciendes: Juego con Steam o un juego, Estudio con Word y Normal a las 10 p. m.
- **Tu semana en Dockito**: los domingos, una tarjeta con tu tiempo en pantalla. No sale del PC.
- **Menú Inicio** propio, en mosaico: cada app en su ficha de cristal (o en panel, tarjetas o apps). Se abre con la tecla Windows, Ctrl + Esc o desde el dock,
  y si el dock está escondido sale con él (o solo el dock, si lo prefieres). Apps
  fijadas o todas, archivos recientes, búsqueda al escribir y apagado. Cuatro diseños.
  Su botón cambia de logo, color, tono, brillo, opacidad y tamaño.
- **Sonido**: el altavoz de la barra superior trae el volumen y las salidas de audio, para pasar
  de los altavoces a los audífonos con un clic. En Ajustes > Mi PC > Sonido, más graves y volumen
  parejo con las mejoras del propio Windows, si el controlador de la salida las usa.
- **Audífonos**: al conectar unos Bluetooth sale una tarjeta con su nombre y su batería; en los AirPods, la de cada
  uno y la del estuche. Se apaga en Ajustes > Elementos.
- **Actividades en vivo**: mientras se copia, se descarga o se instala algo, el notch lo muestra. Las
  copias llevan su porcentaje; de una descarga se ve cuánto lleva y la velocidad, porque los
  navegadores no comparten el total. Mira la carpeta Descargas. Se apaga en Ajustes > Elementos.
- **Potenciador de sonido** (apagado de fábrica): más volumen, graves y claridad en
  todas las apps, con un limitador para que no distorsione y sin instalar controladores. En Ajustes >
  Mi PC > Sonido > Potenciador. Necesita Windows 11 y añade unas centésimas de segundo de retraso.
- **Avisos de cristal**: los que llegan salen en una tarjeta de Dockito, arriba o abajo, y ahí mismo se
  responde o se usan sus botones. Los que traen una foto grande, una lista o un avance quedan con los de Windows. Respetan No molestar.
- **Configuración**: con Win + I, la de Windows en la ventana de Dockito: Wi-Fi, Bluetooth,
  sonido, brillo, fondo, modo oscuro, mouse… Escribe para buscar. Lo que Windows no deja
  cambiar desde fuera abre su página. Se apaga en Ajustes > Elementos.
- **Panel de notificaciones**: clic en la hora. Música, accesos rápidos, volumen, brillo,
  avisos y calendario; cada parte se puede quitar.
- **Widgets** en el dock: calendario, clima, sistema, tiempo en pantalla, música y
  batería. Se eligen y ordenan en Ajustes > Widgets, y cada uno abre su tarjeta. El clima viene de
  [Open-Meteo](https://open-meteo.com), que solo recibe las coordenadas de la ciudad; el tiempo en pantalla no
  sale del PC.
- **Widgets en el escritorio**: reloj, música, un vinilo que gira con la carátula, clima, gráfica del
  sistema, calendario y tus apps, en cristal o del color del fondo o de la canción. Se arrastran a
  cualquier parte y quedan siempre debajo de las ventanas.
- **Reloj con profundidad**: grande y detrás de lo que hay en la foto, como en el iPhone. El recorte se
  hace en el PC, sin internet, y se corrige con un clic en Ajustes > Widgets > En el escritorio. Si la foto
  no dejara leer la hora, el reloj va delante. Los
  números son de cristal: rellenos, de plantilla, en rieles o altos.
- **Calendario**: el mes, la agenda del día y tus eventos, que se escriben como se dicen:
  `10:30 Dentista`, `Gym a las 7 pm cada semana`. Los de Google, Outlook e iCloud se leen con
  su enlace iCal, sin dar la cuenta. Avisa antes de cada evento.
- **Iconos**: normales, oscuros, transparentes o teñidos con el acento o el fondo.
- **Fondo de pantalla**: colores propios, los de Windows o tus fotos, con desenfoque, brillo,
  color y tinte, y cambio automático. La foto original no se toca.
- **Fondos en movimiento**: doce escenas que dibuja la tarjeta gráfica, o un video propio
  (MP4 y los que Windows sepa leer). Corren en su propio proceso: se detienen detrás de una
  ventana maximizada o con batería, y en los juegos se cierran del todo.
- **Fotos animadas**: le da vida a una foto quieta, en el propio PC y sin internet: 3D, cámara,
  brisa (corren el cielo y el agua, se mecen las plantas), agua, lluvia, nieve, luces y niebla.
- **Mascotas** que pasean, se sientan y duermen en el borde del dock: doce, desde un gato hasta un
  búho con gafas. Los clics las atraviesan, y se van con una app maximizada o un juego.
- **Mensajes**: las preguntas y los avisos de Dockito salen de cristal, no con la ventana de Windows.
- **Novedades**: después de cada actualización, una tarjeta cuenta lo nuevo. Al tocar una sale su video.
- **Optimizar** (Ajustes > Mi PC): borra los archivos temporales en un clic (solo lo que lleva más de un día sin usarse y
  ningún programa tiene abierto), vacía la papelera, elige qué apps abren con Windows y apaga sugerencias y anuncios.
- **Windows ligero** (Ajustes > Mi PC > Optimizar): mide y apaga lo que Windows deja encendido y casi nadie usa: telemetría, sus widgets,
  Edge de fondo, Copilot, repartir actualizaciones, servicios que casi nadie usa y, si quieres, Enlace Móvil, Xbox o la impresión. Los servicios
  salen de la guía de Microsoft para Windows IoT Enterprise. Pide permiso una vez y anota cómo estaba, para volver con un botón o al desinstalar. No toca el antivirus, las actualizaciones ni la búsqueda.
- **Memoria para tus juegos** (Ajustes > Mi PC > Optimizar > RAM): muestra cuánta usa cada app y cuánta Windows. Con un botón, o sola al abrir
  un juego, cierra las apps que marques (solo si no tienen ventana abierta) y las demás sueltan lo que no están usando. El juego no se toca.
  Con **Limpieza a fondo** hace además lo de RAMMap: los servicios de Windows sueltan memoria, junta las páginas repetidas y vacía la caché.
- **Windows base** (Ajustes > Apariencia): quita el dock, la barra y todo lo del estilo Mac, y deja lo útil: potenciador, memoria, limpieza,
  búsqueda y vista previa. Dockito queda en un icono junto al reloj, y al apagarlo todo vuelve tal como lo tenías.
- **Estilo Dockito para Windows** (Ajustes > Mi PC): punteros, carpetas e iconos de sistema estilo Mac, color de acento en botones,
  menús y bordes, sonidos suaves, tu fondo en la pantalla de bloqueo y modo oscuro de noche. «Todo Windows con tu estilo» lo pone
  completo de un clic y sigue al estilo que elijas. El volumen, el brillo y Bloq Mayús avisan en una píldora de cristal, y las consolas también pueden ser de cristal con tu color. Solo usa ajustes del usuario: al apagarlo o desinstalar, vuelve lo que había.
- **Detalles de Windows** (Ajustes > Mi PC > Estilo Dockito > Detalles): cursor de texto más ancho,
  salvapantallas con tu fondo y el reloj de cristal, la letra de los menús y ventanas clásicas, nombres con su terminación, Explorador compacto y accesos directos sin flecha.
- **Dockito Drop**: en la bandeja del notch, **Al celular** muestra un código QR. Se escanea con la cámara y los archivos pasan
  en los dos sentidos desde el navegador del celular, sin instalar nada ni salir de la red de la casa. El PC solo escucha mientras se
  ve el código, que es distinto cada vez y se queda con el primer celular que lo abre. Todo va cifrado (XChaCha20-Poly1305) con una
  clave nueva cada vez que solo está en el código QR y nunca viaja por la red.
- **Control universal** (Ajustes > Otros aparatos): un mouse y un teclado para dos PC con Dockito en la misma red. Se unen con un código
  y, al empujar el mouse contra el borde, pasa al otro. Lo que copias viaja con él, y un archivo arrastrado hasta el borde llega a las
  Descargas del otro. Ctrl + Alt + Esc siempre te devuelve. Viene apagado, va cifrado, y no cruza en los juegos. Windows no deja usarlo
  en la pantalla de bloqueo ni en ventanas de administrador.
- **Celular como control remoto** (Ajustes > Otros aparatos > Celular): se escanea un código una sola vez y el navegador del celular
  maneja la música, el volumen, las diapositivas, y bloquea, suspende o apaga el PC. Sin instalar nada, en la misma red y cifrado.
  Viene apagado; cada celular unido se ve en la lista y se puede quitar.
- **Seguir en el PC**: en esa misma página se pega un enlace y aparece como un icono en el dock, para abrirlo con un clic. Un texto
  queda listo para pegar, y también se puede traer al celular lo copiado en el PC.
- **Tu pantalla en el celular o la tablet**: la página muestra una pantalla del PC, o una sola ventana aunque otra la tape. Tocar es
  hacer clic; mantener, clic derecho o arrastrar; con dos dedos se acerca, y se puede escribir. Se activa aparte, y el notch avisa
  mientras se ve. Repite lo que ya hay en el PC: no agrega un monitor nuevo.
- **Pilas en el escritorio**: tus archivos por tipo en una tarjeta de cristal; un clic abre cada grupo.
  Ningún archivo se mueve: al quitarla o cerrar Dockito, los iconos vuelven a su sitio.
- **Esquinas activas**: lleva el mouse a una esquina para buscar, ver el escritorio, bloquear y más.
- **Gestos con tres dedos** en paneles táctiles de precisión: arriba, abajo, a los lados o un toque.
- **Orden del escritorio**: cada icono vuelve a su lugar después de un juego, un cambio de
  resolución o una actualización. También se puede guardar y restaurar a mano.
- **Wi-Fi**: las redes, la contraseña y la conexión, en una tarjeta de cristal.
- **Menús** de clic derecho de cristal, en el dock, el menú Inicio, Finder y el escritorio. Ahí, con Mayús sale el de Windows.
- **Liquid glass**: nítido (casi transparente, con una línea de luz en el borde), líquido, esmerilado o
  sólido. Desenfoque, color, refracción, brillo, borde, esquinas y color de acento se ajustan, y la propia ventana de ajustes los usa.
- **Vista previa**: Espacio sobre un archivo, en Finder, el escritorio o el Explorador, lo
  muestra sin abrirlo: imágenes, PDF, texto, video, música y lo que tu Office permita.
- **Espacio**: en qué se va el disco, archivos duplicados o de nombre parecido, los más pesados y
  las apps. Recorre el disco con varios hilos, como la búsqueda de Finder. Los repetidos solo los busca en tus carpetas personales, y lo que borras va a la Papelera.
- **Dockito-Z**: en Ajustes > Mi PC, el procesador, la placa, la memoria, la gráfica y los discos a detalle, y a qué
  velocidad va cada hilo ahora. Solo mide mientras lo miras, y no instala ningún controlador.
- **Reproductor de video** con controles de cristal que se esconden solos: velocidad, siempre
  visible y pantalla completa. Se elige con clic derecho > Abrir con > Dockito.
  En sus tres puntos se edita: recortar, girar, quitar el sonido (siempre en una copia) o guardar un
  cuadro como foto.
- **Lupa** de la barra superior o **Alt + Espacio**: busca apps y archivos, hace cuentas
  y, si no hay nada, busca en la web. Flechas y Enter para abrir, Esc para cerrar.
  También convierte (`5 km a millas`, `72 f a c`, `100 usd a cop`), abre los ajustes de Windows (`bluetooth`,
  `impresoras`) y hace cosas: `apagar` (pregunta antes), `captura`, `volumen 40`, `temporizador 10`,
  `nota comprar pan`, `recuérdame llamar mañana a las 9`, `modo juego`.
- **Archivos**: en la misma búsqueda, `pdf de ayer`, `videos más grandes en descargas`,
  `fotos de marzo`, `word de más de 5 mb`, `documentos que digan factura`,
  `cuántas fotos tengo` o `cuánto espacio me queda`. Ctrl + Enter lo muestra en su
  carpeta y el clic derecho abre el menú de Windows. `ordenar descargas` (o escritorio, o
  documentos) reparte los archivos sueltos en carpetas por tipo, después de preguntar;
  `deshacer` los devuelve. Son reglas, no IA: nada sale del computador.
- **Organizador de apps**: como el Stage Manager del Mac. La app que usas queda en el centro y las demás
  esperan en pequeño a un lado; clic para cambiar. Se enciende en Comportamiento.
- **Bienvenida**: al entrar a Windows y al desbloquear, tu foto y un saludo sobre tu fondo, y se deshace para dejar
  ver el escritorio. La pantalla de bloqueo sigue siendo la de Windows. Se apaga en Estilo Dockito > Cristal.
- **Salvapantallas con widgets**: bajo el reloj de cristal, el clima, el próximo evento y la batería. Como el evento
  se ve sin tocar el PC, se puede apagar en Estilo Dockito > Detalles.
- **Semáforo en las ventanas**: los botones de minimizar, maximizar y cerrar de cada app se ven como los del Mac,
  en su mismo sitio. Es un dibujo encima: no toca las apps. Las que dibujan sus propios botones, como Steam, se los quedan. Se activa en Ajustes > Mi PC > Estilo Dockito > Cristal,
  y se quita por app con clic derecho en su icono del dock.
- **Todas las ventanas a la vez**: Windows + Tab las aparta sin taparse, como el Mission Control del Mac. Clic
  en una, o flechas y Enter, y vuelve a su sitio con ella delante. Arriba están los escritorios de Windows, para
  cambiar, crear o cerrar uno. También se abre con una esquina o con tres dedos. Se apaga en
  Comportamiento > Esquinas y queda la vista de tareas de Windows.
- **Alt + Tab**: una fila con un icono por app, y la pantalla se desliza, como en macOS. Flechas o mouse para
  elegir, Esc para cancelar. Alt + la tecla encima de Tab rota entre las ventanas de la
  misma app. En juegos y a pantalla completa queda el de Windows.
- **Finder**: las carpetas se abren en una ventana estilo macOS, con barra lateral,
  iconos, lista o galería (Ctrl + 1, 2, 3), búsqueda (Ctrl + F), carpeta nueva
  (Ctrl + Shift + N) y pestañas (Ctrl + T, Ctrl + W, Ctrl + Tab, o la rueda del mouse
  sobre una carpeta). La lista de archivos es la de Windows. Corre en su propio proceso,
  que se va al cerrarla. Sin Dockito, vuelve el Explorador.
  Windows + E lo abre directo. Al pegar 100 archivos o más en un disco SSD copia ocho a la vez (con eso no
  hay Ctrl + Z; con menos, o si algo ya existe, lo hace Windows), y la búsqueda recorre las carpetas sin
  índice. Cada cosa tiene su interruptor. «Sin pasar por el Explorador» viene apagado: es el único que cambia
  algo de Windows (con qué abre las carpetas), y vuelve a su sitio al apagarlo o al desinstalar.
  Cuando Dockito pide una foto, un video, una app o una carpeta, sale este mismo Finder.
  Arriba muestra la ruta completa: clic en una carpeta para ir a ella, y Ctrl + L para copiarla o escribir otra.
  Puede llevar una foto de fondo, tuya o la del escritorio, con cuánto se ve y desenfoque (Ajustes > Elementos > Finder).
- **Captura y grabación**: en el notch o con Windows + Mayús + S. Se elige una zona o una ventana, y ahí mismo
  se ponen flechas, cuadros, lápiz y texto, o se tapa lo privado. También graba video (con el sonido del PC y el
  micrófono, si se quiere) y GIF. Nada sale del PC, y solo gasta memoria mientras se usa.
- **Galería de estilos**: en Ajustes > Apariencia > Estilos hay doce para cambiar colores, cristal, iconos y fondo con
  un clic. Lo que cada quien tenía queda aparte y vuelve con «Lo tuyo». También se puede guardar el propio o compartirlo como código o archivo. Solo viaja la apariencia: ni apps, ni
  notas, ni calendarios, ni rutas.
- **Modos**: con la luna de la barra superior (o clic derecho en el dock) se pasa a Estudio, Trabajo, Juego o
  Stream. Cada uno recuerda su dock y su fondo, puede callar los avisos y cerrar apps que corren detrás; siempre
  muestra cuáles antes de cerrarlas. Al volver a Normal vuelve todo lo de antes, menos las apps cerradas.
- **Segundo plano**: el pulso de la barra superior muestra las apps que siguen abiertas
  sin ventana, cuánta memoria usan, y permite cerrarlas. Lo que es de Windows no sale.
- **Arrastrar** un icono fijado lo reordena; soltar un archivo o app en el dock lo fija.

Toda la app está **en español y en inglés** (Ajustes > Apariencia > Idioma).

El **manual de uso** está en la app: clic derecho en el dock >
Manual de uso. Se abre solo la primera vez, después de la transformación. Cada función tiene un ▶ con un video
corto; se baja la primera vez que lo ves.

Los ajustes también se abren desde el menú Inicio con Dockito ya abierto. Se guardan en
`%APPDATA%\Dockito\config.ini`.

## Instalar

Ejecuta `dockito.exe` y acepta: queda en el menú Inicio y arranca con Windows.
Se actualiza solo (Ajustes > Actualizaciones), y solo si la huella de lo que baja es la publicada, y se desinstala desde
Configuración > Aplicaciones.

La primera vez, Windows puede decir que protegió tu PC: avisa así de los programas que aún
no conoce, no de que haya encontrado un virus. Descárgalo solo desde
[Releases](https://github.com/jcv47/dockito/releases); en [SECURITY.md](SECURITY.md) está cómo comprobar
que es el original, y en [PRIVACY.md](PRIVACY.md), qué datos usa y cuáles no.

## Errores e ideas

En **Ajustes > Comunidad** escribes qué falla o qué te gustaría, y se abre GitHub con todo lleno para revisarlo y enviarlo.
También puedes hacerlo [desde aquí](https://github.com/jcv47/dockito/issues/new/choose). Es público y hace falta una cuenta gratis de
GitHub. Si alguien ya lo contó, un 👍 ayuda a saber qué es más urgente.

Something wrong, or an idea? **Settings > Community**, or [here](https://github.com/jcv47/dockito/issues/new/choose).

Qué hay, cómo está hecho y qué sigue: [docs/DOCKITO.md](docs/DOCKITO.md).

## Publicar una versión

Sube `version` en `Cargo.toml` y haz push a `main`: GitHub Actions compila y
publica, y los docks instalados se actualizan. El repositorio tiene que ser
público, porque la descarga no usa contraseña.

## Si la barra de Windows no vuelve

Al salir por el menú se restaura sola. Si cerraste Dockito desde el
Administrador de tareas:

    dockito.exe --restaurar

## Compilar

    cargo build --release
