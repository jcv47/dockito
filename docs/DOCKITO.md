# Dockito: lo que hay y lo que viene

Estado a la versión **0.60.0** (2 de enero de 2027). Para aprender a usarlo está el manual dentro de la app;
este documento cuenta qué existe, cómo está hecho, qué se descartó y qué sigue.

1. [Qué es](#1-qué-es)
2. [Lo que ya hace](#2-lo-que-ya-hace)
3. [Historia por versiones](#3-historia-por-versiones)
4. [Cómo está hecho](#4-cómo-está-hecho)
5. [Consumo y velocidad medidos](#5-consumo-y-velocidad-medidos)
6. [Seguridad y privacidad](#6-seguridad-y-privacidad)
7. [Cómo se prueba y se publica](#7-cómo-se-prueba-y-se-publica)
8. [Lo que se descartó, y por qué](#8-lo-que-se-descartó-y-por-qué)
9. [Límites conocidos](#9-límites-conocidos)
10. [Lo que viene](#10-lo-que-viene)

## 1. Qué es

Un dock al estilo de macOS para Windows 10 y 11, con barra superior, notch, Finder, menú Inicio, búsqueda y ajustes
propios. Está escrito en Rust sobre Win32, en un solo `.exe` de 3,8 MB, sin navegador embebido.

Reglas que cumple todo lo que se agrega:

- **Ligero.** Lo pesado vive en su propio proceso, que se cierra al terminar. En reposo, el dock duerme.
- **Se elige en los ajustes**, con interruptores. Nadie tiene que editar un archivo.
- **No estorba.** Ni a los juegos, ni a las ventanas maximizadas, ni al orden del escritorio.
- **Con marcha atrás.** Lo que cambia de Windows se anota antes, y vuelve al apagarlo o al desinstalar.
- **En español y en inglés**, con su parte en el manual y un video corto por función.
- **Sin asistente de IA**, sin cuentas y sin telemetría.

## 2. Lo que ya hace

El número es la versión en la que llegó.

### Dock

| Función | Desde |
|---|---|
| Fijar, ordenar y abrir apps, varias ventanas, clic central, botón de escritorio | 0.3 |
| Animación de genio al minimizar, cerrar y abrir, en todas las apps | 0.3 – 0.4 |
| Ocultarse solo, y salir al llevar el mouse abajo | 0.4 |
| Widgets: calendario, clima, sistema, tiempo en pantalla, música y batería | 0.15 |
| Iconos normales, oscuros, transparentes o teñidos | 0.15 |
| Mascotas que pasean por el borde: seis, y doce desde la 0.51 | 0.18 |
| Ver todas las ventanas de una app al dejar el mouse en su icono | 0.35 |
| Ventana flotante: una ventana en pequeño, viva y siempre encima, desde el clic derecho del dock | 0.60 |

### Barra superior y notch

| Función | Desde |
|---|---|
| Música, y la barra que se quita sola en los juegos | 0.4 – 0.5 |
| Wi-Fi, volumen y salidas de audio, apps en segundo plano | 0.7 – 0.15 |
| Portapapeles con historial, bandeja de archivos, notas, temporizador y recordatorios | 0.25 |
| El portapapeles se une con el de Windows + V | 0.27 |
| La barra se esconde sola y sale con el mouse; el notch se queda | 0.50 |
| El notch se aparta con el mouse cuando tapa una ventana, y los clics son de ella | 0.54 |
| El notch tiene su franja: las ventanas empiezan debajo, también con el notch solo | 0.56 |
| Con la barra escondida no hay franja: las ventanas usan toda la pantalla y el notch flota encima | 0.61 |
| Isla: el notch como una píldora que flota, crece con rebote y se parte en dos burbujas (música y otra cosa) | 0.56 |
| Punto verde junto al notch con la cámara en uso, naranja con el micrófono, y cuál app al pasar el mouse | 0.57 |
| Llamadas de Discord, Teams y WhatsApp en el notch: su tiempo, verde al hablar, silenciarse e ir a la llamada | 0.57 |
| Al conectar el cargador, el notch se estira un momento con el rayo y el porcentaje | 0.57 |
| Avisos en la isla: un aviso, una descarga lista, un recordatorio o el temporizador saltan en ella, sin tarjeta aparte | 0.57 |
| La isla en reposo es una píldora chica (80 × 22) que crece con rebote al llegar algo y se encoge al acabar | 0.60 |
| Letras de la canción en el notch, verso a verso, de LRCLIB | 0.60 |
| El dock y el notch laten con la música, del color de la carátula | 0.60 |
| Dockito Drop: archivos entre el PC y el celular con un QR | 0.30 |
| Actividades en vivo: copias, descargas e instalaciones | 0.31 |
| Windows + V abre el notch en lo copiado, también las imágenes, y pega lo que se elija | 0.61 |
| Los iconos junto al reloj (Steam, OneDrive…), con sus menús, desde la barra superior o el clic derecho del dock | 0.61 |
| Modos: Estudio, Trabajo, Juego y Stream | 0.33 |
| Modos que cambian solos: Juego con Steam o un juego, Estudio con Word, Normal a las 10 p. m. | 0.60 |
| Captura y grabación, con flechas, texto, GIF y sonido | 0.34 |
| Volumen por app y tarjeta de audífonos con su batería | 0.36 |

### Buscar y organizar

| Función | Desde |
|---|---|
| Lupa (Alt + Espacio): apps, archivos y cuentas | 0.6 |
| Archivos con frases: `pdf de ayer`, `videos más grandes en descargas` | 0.7 |
| Lupa que convierte medidas y monedas, y hace cosas: `apagar`, `volumen 40`, `modo juego` | 0.36 |
| Finder propio, con pestañas desde la 0.16 | 0.8 |
| Finder rápido: ventana lista, copia de ocho en ocho y búsqueda propia | 0.39 |
| Elegir fotos, videos, apps y carpetas con el Finder de Dockito | 0.39 |
| Vista previa con la barra espaciadora | 0.12 |
| Alt + Tab como el del Mac; con la pantalla que se desliza desde la 0.21 | 0.8 |
| Organizador de apps, como Stage Manager | 0.24 |
| Todas las ventanas a la vez, como Mission Control, con los escritorios de Windows arriba | 0.45 |
| Semáforo del Mac en las ventanas de las demás apps | 0.46 |
| Bienvenida al entrar y al desbloquear, y salvapantallas con clima, evento y batería | 0.47 |
| Panel de emojis con Windows + punto, que se buscan en español o en inglés | 0.61 |
| Acomodar ventanas en mitades y cuartos, o dos y cuatro a la vez, con Windows + Z | 0.61 |
| Finder: ventana de Propiedades propia, y copias pequeñas con su avance y deshacer | 0.61 |
| Finder partido en dos carpetas (Ctrl + Mayús + D), para arrastrar de un lado al otro | 0.62 |
| RAR, 7z y TAR se abren en Finder como una carpeta, con lo que trae Windows y sin otro programa; «Extraer aquí» en el clic derecho | 0.62 |
| «¿Qué app lo está usando?» en el clic derecho de un archivo o carpeta, con un botón para cerrarla | 0.62 |
| Pilas en el escritorio, esquinas activas y gestos con tres dedos | 0.37 |
| Clic derecho del escritorio, de cristal | 0.44 |

### Apariencia

| Función | Desde |
|---|---|
| Menú Inicio, panel de notificaciones y ajustes de cristal | 0.12 |
| Fondos: colores, fotos, retoques y cambio automático cada tantos minutos | 0.15 |
| Fondos en movimiento (doce escenas o un video) | 0.16 |
| Dar vida a una foto quieta | 0.17 |
| La letra de la canción como fondo, palabra por palabra, en cuatro estilos y uno por monitor | 0.62 |
| Widgets de cristal en el escritorio y reloj con profundidad | 0.19 |
| Windows al estilo Dockito: punteros, color, sonidos, bloqueo, oscuro de noche | 0.20 |
| Carpetas e iconos de sistema estilo Mac | 0.21 |
| Avisos de cristal, con respuesta y botones desde la 0.23 | 0.22 |
| Galería de estilos. «Lo tuyo» devuelve la apariencia propia desde la 0.39 | 0.36 |
| Transformación en un minuto: estilo, dock y Windows a la vez, con antes y después y marcha atrás | 0.50 |
| Todo Windows con tu estilo de un clic, y la letra de sus menús y ventanas clásicas | 0.44 |
| Brillo y mayúsculas con el mismo aviso de cristal que el volumen | 0.44 |
| Iconos por tipo de archivo (PDF, Word, ZIP…), a juego con las carpetas | 0.61 |

### El PC

| Función | Desde |
|---|---|
| Configuración propia en vez de la de Windows (Win + I) | 0.14 |
| Calendario con eventos propios y enlaces iCal | 0.15 |
| Optimizar: temporales, papelera, apps de inicio y sugerencias | 0.21 |
| Reproductor de video, y editor desde la 0.27 | 0.26 |
| Espacio: en qué se va el disco, duplicados y archivos pesados | 0.27 |
| Potenciador de sonido propio, sin controladores (Windows 11) | 0.29 |
| Windows ligero: apagar telemetría, widgets, Edge de fondo y más | 0.38 |
| Memoria para los juegos: quién la usa, y liberarla con un botón o sola al abrir uno | 0.52 |
| Windows base: sin nada del estilo Mac, con lo útil en un icono junto al reloj | 0.52 |
| Limpieza de memoria a fondo, como RAMMap, y seis cosas más en Windows ligero | 0.53 |
| Fijar una app al dock con clic derecho en el escritorio, Finder, Inicio o la lupa | 0.53.1 |
| Sacar el dock escondido con la tecla Windows o Ctrl + Esc, con el menú o solo | 0.53.2 |
| Foto de fondo en Finder: propia o la del escritorio, con cuánto se ve y desenfoque | 0.54 |
| Control universal: un mouse, un teclado y lo copiado para dos PC, y archivos por el borde | 0.40 |
| Celular como control remoto: música, volumen, diapositivas y apagado, desde el navegador | 0.41 |
| Seguir en el PC: un enlace del celular espera en el dock, y el texto pasa en los dos sentidos | 0.42 |
| Ver y tocar una pantalla o una ventana del PC en el celular o la tablet | 0.43 |
| Dockito-Z: procesador, placa, memoria, gráfica y discos a detalle, con la velocidad de ahora | 0.48 |
| El icono de una app que pide atención salta en el dock y su punto queda rojo | 0.61 |
| El dock va al monitor donde esté el mouse, al llevarlo a su borde | 0.61 |
| Memorias USB: una tarjeta al conectar, con lo que le queda y el botón para expulsarla | 0.61 |
| Windows + P: elegir la pantalla en un panel de cristal | 0.61 |
| Comunidad: contar un error o una idea, con el formulario de GitHub ya lleno | 0.49 |
| Administrador de tareas propio (Ctrl + Mayús + Esc): qué gasta cada app, gráficas y apps de inicio | 0.62 |
| Salud del PC: procesador, memoria, gráfica, discos, batería, placa, controladores y caídas, solo con lo que Windows lee | 0.62 |
| Descargas: un enlace pegado en la búsqueda o en su ventana baja en cuatro partes, con pausa, y sigue después de un corte o de apagar | 0.62 |
| Historial del PC: 30 días, minuto a minuto, con las cinco apps que más gastaron. Apagado de fábrica | 0.62 |
| Tu semana en Dockito: los domingos, una tarjeta para compartir con el tiempo en pantalla y las apps más usadas | 0.60 |

### Lo que ya cubre ideas que se volvieron a proponer

| Idea | ¿Existe? | Detalle |
|---|---|---|
| Vista rápida con la barra espaciadora | **Sí**, 0.12 | En Finder, el escritorio y el Explorador: fotos, PDF, texto, video y música |
| Centro de control de cristal | **Sí**, 0.12 | Es el panel de la hora: Wi-Fi, Bluetooth, volumen y brillo. La concentración está en los Modos |
| Fondos dinámicos | **Casi todo** | En movimiento, y se cierran en los juegos (0.16). También cambian cada tantos minutos (0.15). No existe elegir uno según la hora |
| Portapapeles universal | **Sí** | Entre dos PC viaja solo (0.40). Con el celular pasan archivos (0.30) y texto (0.42), con un toque |
| Atajos automáticos por reglas | **En parte**, 0.60 | Los Modos cambian solos con Steam o un juego, con Word y a las 10 p. m. Las reglas son fijas: no se eligen otras apps ni otras horas |

## 3. Historia por versiones

| Versión | Qué trajo |
|---|---|
| 0.3 | Dock con animaciones, vidrio, botón de escritorio y actualizaciones solas |
| 0.4 – 0.5 | Barra superior con notch, ocultarse rápido y dejar libres los juegos |
| 0.6 – 0.7 | Lupa, Wi-Fi en la barra y archivos por frases; los iconos del escritorio dejan de desordenarse |
| 0.8 | Finder y Alt + Tab |
| 0.9 – 0.11 | Manual, apps en segundo plano y toda la app en inglés |
| 0.12 | Menú Inicio, panel y ajustes de cristal; vista previa con Espacio |
| 0.13 – 0.14 | Salidas de audio y Configuración propia |
| 0.15 | Calendario, widgets, fondos, iconos y menús de cristal |
| 0.16 – 0.17 | Fondos en movimiento, pestañas en Finder, fotos animadas y boletín de novedades |
| 0.18 – 0.19 | Mascotas, widgets en el escritorio y reloj con profundidad |
| 0.20 – 0.21 | Windows al estilo Dockito, carpetas estilo Mac y Optimizar |
| 0.22 – 0.23 | Avisos de cristal que se responden, cuatro relojes y botón de Inicio |
| 0.24 | Organizador de apps |
| 0.25 | Notch con pestañas |
| 0.26 – 0.27 | Reproductor y editor de video, escáner de espacio y botón de ajustes |
| 0.28 | Manual en video |
| 0.29 | Potenciador de sonido |
| 0.30 – 0.31 | Dockito Drop, que luego se cifró, y actividades en vivo |
| 0.32 | Más fluidez, actualizaciones verificadas y fuera la cuenta de Google |
| 0.33 – 0.34 | Modos; captura y grabación |
| 0.35 | Ver las ventanas de una app |
| 0.36 | Estilos, volumen por app, audífonos y lupa que hace cosas |
| 0.37 | Pilas, esquinas activas y gestos |
| 0.38 | Windows ligero |
| 0.39 | Finder rápido, logo nuevo, selector de archivos y estilos que no pierden lo propio |
| 0.39.1 | Arreglos del reloj con profundidad: se lee siempre, sigue al fondo y se arrastra sin tirones |
| 0.40 | Control universal: un mouse y un teclado para dos PC |
| 0.41 | Celular como control remoto |
| 0.42 | Handoff: enlaces y texto entre el celular y el PC |
| 0.43 | Celular o tablet como segunda pantalla |
| 0.44 | Clic derecho del escritorio, brillo y mayúsculas de cristal, Windows entero de un clic, y los widgets crecen sin correrse |
| 0.45 | Mission Control: todas las ventanas a la vez |
| 0.46 | Semáforo en las ventanas de las demás apps |
| 0.47 | Bienvenida y salvapantallas con widgets |
| 0.48 | Dockito-Z, novedades que abren el video de cada función, y mensajes de cristal |
| 0.49 | Comunidad: errores e ideas de quienes lo usan |
| 0.50 | Transformación en un minuto: el asistente de la primera vez, con antes y después; y la barra que se esconde |
| 0.51 | Seis mascotas nuevas: búho con gafas, pingüino, capibara, rana, zorro y panda |
| 0.52 | Windows base, para quien quiere lo útil sin el estilo Mac, y memoria para los juegos |
| 0.53 | Limpieza de memoria a fondo y un Windows más ligero, con lo aprendido de RAMMap y de Windows IoT LTSC |

El detalle de cada una está en [Releases](https://github.com/jcv47/dockito/releases) y en el historial de `main`.

## 4. Cómo está hecho

### Procesos

El mismo `dockito.exe` hace varios papeles. El dock siempre está; los demás nacen al usarse.

| Proceso | Qué hace | Cuánto dura |
|---|---|---|
| Dock | Dock, barra, notch, menús, búsqueda y ajustes | Siempre |
| `--fondo` | Fondos en movimiento | Mientras haya uno puesto; se cierra en los juegos |
| `--letras` | La letra de la canción como fondo | Desde que suena una canción hasta 30 s después de la última; se cierra en los juegos |
| `--tareas` | Administrador de tareas | Hasta cerrarlo; minimizado no mide |
| `--finder` | Ventanas del Finder y el selector de archivos | Hasta cerrarlas. Con «Siempre listo» queda una esperando |
| `--finder --abre` | Saca lo de un RAR, 7z o TAR, con un tope de 2 GB de memoria | Hasta que termina |
| `--video` | Reproductor | Mientras se ve el video |
| `--captura` | Captura y grabación | Mientras se usa |
| `--descargas` | Gestor de descargas | Hasta cerrarlo; si algo está bajando, se esconde y se va al terminar. En los juegos espera |
| `--sonido` | Potenciador de sonido | Mientras esté encendido |

### Dónde está cada cosa

| Parte | Archivos |
|---|---|
| Dock: estado, entrada, animación | `src/dock.rs`, `dock/motion.rs`, `dock/glance.rs`, `dock/pets.rs` |
| Dibujo y cristal | `src/draw.rs`, `src/glass.rs`, `dock/liquid.rs` |
| El dock en los demás monitores | `dock/visit.rs` |
| Elegir pantalla y acomodar ventanas; dónde cae cada parte, en `src/tile.rs` | `dock/pick.rs`, `src/tile.rs` |
| Emojis: el panel, y cuáles hay y cómo se llaman | `dock/emojis.rs`, `src/emoji.rs`, `src/emoji.txt` |
| Memorias USB | `dock/usb.rs` |
| Iconos junto al reloj | `dock/near.rs` |
| Barra superior y notch | `dock/top.rs`, `dock/tray.rs`, `src/jobs.rs`, `src/media.rs`; la forma de la isla, su latido y cómo leer quién usa la cámara, en `src/isle.rs`; las letras, en `src/lyrics.rs`; el borde que late, en `dock/beat.rs` |
| Búsqueda | `dock/spot.rs`, `dock/orders.rs`, `src/find.rs`, `src/query.rs`, `src/units.rs` |
| Finder y vista previa | `dock/finder.rs`, `src/swift.rs`, `dock/look.rs`; las Propiedades, en `dock/props.rs` |
| Qué app usa un archivo | `dock/held.rs` |
| Comprimidos: leerlos con la biblioteca de Windows, y su ventana de avance | `src/unpack.rs`, `dock/unzip.rs` |
| Descargas: bajar un archivo por partes con el `curl.exe` de Windows, y su ventana | `src/fetch.rs`, `dock/downloads.rs` |
| Historial del PC: lo que se anota y cómo se lee | `src/history.rs` |
| Administrador de tareas: la ventana; lo que gasta cada app, en `src/load.rs`, y la salud, en `src/health.rs` | `dock/tasks.rs`, `src/load.rs`, `src/pdh.rs`, `src/health.rs`, `src/back.rs` |
| La ventana que comparten las que viven en su propio proceso | `dock/own.rs` |
| Dockito Drop | `src/beam.rs`, `src/beam.js` |
| Control universal: el enlace cifrado y lo que se le pide a Windows | `src/link.rs`, `dock/hands.rs` |
| Celular: el servidor, su página y lo que hace el dock | `src/phone.rs`, `src/phone.html`, `dock/phone.rs` |
| La pantalla en el celular: imágenes y toques | `dock/cast.rs` |
| Panel, avisos y calendario | `dock/panel.rs`, `src/quick.rs`, `dock/toast.rs`, `dock/calendar.rs`, `src/agenda.rs` |
| Fondos, widgets y la tarjeta de la semana | `dock/wall.rs`, `src/live.rs`, `src/cut.rs`, `dock/desktop.rs`, `dock/gadget.rs` |
| La letra como fondo: dónde va cada palabra y de qué color, en `src/poster.rs`; las ventanas y el dibujo, en `src/verse.rs` | `src/poster.rs`, `src/verse.rs` |
| Estilos y modos; las reglas de los modos automáticos, en `Auto` | `src/style.rs`, `dock/styles.rs`, `dock/modes.rs`, `src/config.rs` |
| Ventana flotante | `dock/float.rs` |
| Windows: aspecto y limpieza | `src/theme.rs`, `src/icons.rs`, `src/cursor.rs`, `src/tune.rs`, `src/lean.rs`, `src/ram.rs`, `src/space.rs` |
| Clic derecho del escritorio | `dock/deskmenu.rs`, `dock/pop.rs` |
| Transformación en un minuto | `dock/change.rs` |
| Mensajes con botones | `dock/notice.rs` |
| Semáforo en las demás apps | `dock/lights.rs` |
| Bienvenida y salvapantallas | `dock/welcome.rs`, `src/saver.rs` |
| Comunidad: errores e ideas | `dock/community.rs`, `.github/ISSUE_TEMPLATE` |
| Dockito-Z: lo que cuentan la BIOS, el procesador, la gráfica y los discos | `src/specs.rs`, `dock/control.rs` |
| Sonido, y los avisos de volumen, brillo y mayúsculas | `src/boost.rs`, `dock/volume.rs`, `src/pods.rs` |
| Video y captura | `dock/cinema.rs`, `src/film.rs`, `dock/shot.rs`, `src/reel.rs` |
| Ajustes, manual y novedades | `dock/settings.rs`, `dock/control.rs`, `dock/guide.rs`, `dock/bulletin.rs`, `src/config.rs` |
| Instalar y actualizar | `src/install.rs`, `src/update.rs` |
| Todo lo que se le pide a Windows | `src/shell.rs` |

Cada archivo empieza con un comentario que explica para qué existe. Los que dicen «Sin Win32» se prueban en cualquier
sistema.

### Dependencias

Fuera de los paquetes de Microsoft para llamar a Windows, solo dos: `qrcodegen` (el QR) y `chacha20poly1305` (el
cifrado de Drop, del control universal y del celular).

### Datos

Todo queda en `%APPDATA%\Dockito`: los ajustes en `config.ini`, y aparte las notas, los eventos y los estilos.
El historial del PC, si se enciende, va en `historial`: un archivo de texto por día, que se borra a los 30.
Lo que se abre de un RAR, 7z o TAR se saca a `%LOCALAPPDATA%\Dockito\abiertos`. Pasado un día, el
Finder lo borra la próxima vez que se abre, salvo lo que se haya cambiado.

## 5. Consumo y velocidad medidos

En las máquinas de prueba (Windows Server 2022 y 2025). En un PC normal los números cambian.

| Qué | Resultado |
|---|---|
| RAM del dock en reposo | 9–11 MB |
| RAM de la ventana del Finder en espera | 17–18 MB |
| Abrir una carpeta a través del Explorador, como antes | 0,6–2,6 s hasta verse |
| Abrir el Finder con la ventana lista | 0,01–0,05 s hasta verse; 0,15–0,27 s completo |
| «Sin pasar por el Explorador» | de 0,3–2,4 s a 0,04–0,15 s |
| Copiar 10.000 archivos pequeños | Windows 19–32 s; Dockito 4–12 s |
| Buscar por nombre entre 40.000 archivos | Windows 1,3–2,3 s; Dockito 0,6–0,9 s |

## 6. Seguridad y privacidad

- Funciona sin permisos de administrador. Las pocas opciones que los necesitan los piden con la ventana de Windows.
- La limpieza a fondo usa una tarea que corre como sistema. Su programa está en Archivos de programa, donde solo escribe un
  administrador, y no recibe nada de fuera. Se quita al apagarla o al desinstalar.
- Una actualización solo se instala si su SHA-256 es el publicado. Desde la 0.32, cada versión lleva una constancia
  firmada de qué código salió.
- Drop cifra con XChaCha20-Poly1305. La clave solo está en el QR, y el PC escucha únicamente mientras se ve.
- El control universal viene apagado. Los dos PC se unen con un código que dura diez minutos y acuerdan una clave al
  azar, que Windows guarda para el usuario. Quien esté unido maneja el PC: es para PC propios.
- El control desde el celular viene apagado. Cada código QR sirve una vez, cada celular tiene su clave y se puede
  quitar, y solo hay órdenes fijas: nada de escribir ni abrir programas. Un enlace enviado espera un clic.
- Un comprimido nunca escribe fuera de su carpeta ni encima de otro archivo, y sus enlaces no se sacan. Si trae mucho más de lo que
  pesa, o más de 2 GB, pregunta antes, y se detiene si sale más de lo que decía. Lo que vino de internet conserva la marca de Windows.
- Lo descargado nunca se abre solo ni pisa otro archivo. El nombre que propone el sitio se limpia, solo se aceptan enlaces http y https,
  uno seguro no puede terminar en uno que no lo es, y el archivo queda con la marca de «bajado de internet» para que Windows avise.
- Sin cuentas ni telemetría. Con quién se conecta y cuándo está en [PRIVACY.md](../PRIVACY.md).
- Cómo comprobar una descarga o avisar de un problema está en [SECURITY.md](../SECURITY.md).

## 7. Cómo se prueba y se publica

1. El trabajo va en una rama. **Nada sin probar llega a `main`**, porque los docks instalados se actualizan desde ahí.
2. `cargo test` corre la parte que no depende de Windows.
3. Se prueba en Windows Server 2022 en inglés y 2025 en español: las pruebas del código, y recorridos con clics
   reales y capturas de pantalla.
4. Los videos del manual se graban en esas mismas máquinas y viven en la rama `videos`.
5. Se pone al día este documento: lo nuevo, la historia, los límites y el plan. Una prueba impide publicar una
   versión que no salga en la primera línea.
6. Se sube `version` en `Cargo.toml` y se pasa a `main`. GitHub compila, firma la constancia y publica.

## 8. Lo que se descartó, y por qué

| Qué | Por qué |
|---|---|
| Asistente de IA integrado | Decisión de producto. La búsqueda por frases funciona con reglas, sin IA |
| Widget de límites de ChatGPT, Claude y Gemini | No hay una vía permitida para leer el porcentaje. Se quitó en la 0.21 |
| Conectar la cuenta de Google | Se quitó en la 0.32. Quedan el calendario propio y los enlaces iCal |
| Limpiar la RAM sola cada tanto | Windows vuelve a cargar lo que se vació, y eso cuesta. Desde la 0.52 se hace solo al pedirlo o al abrir un juego |
| Apagar SysMain o las apps de la Store en segundo plano | Microsoft pide no apagar SysMain, y sin lo segundo WhatsApp y otras dejan de avisar |
| Apagar antivirus, firewall, actualizaciones o búsqueda | Deja el PC inseguro o roto |
| Reemplazar el Explorador como base de Windows | Si algo falla, el PC queda sin escritorio |

## 9. Límites conocidos

- Windows puede mostrar el aviso de SmartScreen al instalar. Publicarlo en la Microsoft Store lo resolvería; el paquete
  está preparado en `store/` y el trámite está **en pausa**.
- En tema oscuro, la barra de desplazamiento de los resultados de búsqueda del Finder sigue clara.
- La copia rápida del Finder no se deshace con Ctrl + Z. Las pequeñas tampoco, pero traen su botón, que las manda a la
  papelera; por eso vienen apagadas. Solo se hacen ahí en un disco fijo NTFS y sin nada que choque: lo demás, lo de siempre.
- Con la barra superior escondida, la isla queda encima del centro de las ventanas maximizadas: se aparta al acercar el
  mouse, pero lo que esté justo debajo no se ve hasta entonces.
- El dock que va a otro monitor usa la escala del principal: con escalas distintas se ve más grande o más chico. El notch y
  la barra superior se quedan en el principal.
- Los iconos junto al reloj salen en la ventanita de Windows, no en una de cristal: no hay forma pública de leerlos ni de
  pulsarlos. En Windows 11 los que estaban fijos en la barra pasan con los demás, y vuelven a su sitio al apagarlo; en
  Windows 10 esos no se ven con la barra escondida.
- Windows no deja acomodar ventanas de apps que corren como administrador. «Cuatro a la vez» toma las más recientes de ese monitor.
- Los iconos por tipo de archivo no cambian los que abre un navegador ni los de un tipo que una app usa para todo lo suyo.
  Si una app pasa a abrir ese tipo, el icono cambia la próxima vez que abra Dockito.
- El panel de emojis no trae banderas de países, que la letra de Windows no tiene, ni tonos de piel.
- En una app que corre como administrador no se puede escribir un emoji ni pegar desde el notch: lo copiado queda listo para Ctrl + V.
- El potenciador necesita Windows 11 y añade unas centésimas de segundo de retraso.
- El control universal une dos PC, no más. Windows no lo deja en la pantalla de bloqueo, en los avisos de permisos ni en
  ventanas de administrador, y con una tableta gráfica o una máquina virtual no se cruza por el borde. La primera vez,
  el firewall de Windows puede preguntar. Para tres o cuatro PC está
  [Mouse Without Borders](https://learn.microsoft.com/windows/powertoys/mouse-without-borders), gratis.
- Handoff es enviar con un toque, no automático como en Apple: ninguna página web puede ver qué hay abierto en el celular.
- La pantalla en el celular son fotos seguidas, no video: sirve para trabajar y mirar, no para juegos ni películas, y va sin sonido.
  Hacerlo automático exige una app propia en Android y en iPhone. Windows 11 trae algo parecido,
  [Reanudar](https://support.microsoft.com/en-us/windows/apps/phonelink/cross-device-resume-feature), que depende de cada app.
- El control desde el celular solo sirve en la misma red y no enciende un PC apagado. Las diapositivas van a la ventana
  que esté al frente. La primera vez, el firewall de Windows puede preguntar.
- El clic derecho de cristal es el del escritorio, no el del Explorador de Windows. Trae las opciones clásicas: las que Windows 11 solo ofrece
  a su propio menú nuevo no salen ahí, y para eso están Mayús y «Menú de Windows».
- La letra elegida cambia menús, avisos y ventanas clásicas. Las apps modernas de Windows 11 no le hacen caso, y los nombres de los iconos del
  escritorio se dejan igual a propósito, para no moverlos.
- El aviso de brillo depende de que la pantalla le cuente a Windows su brillo: pasa en portátiles, y casi nunca en monitores externos.
- En la vista de todas las ventanas no salen las minimizadas (siguen en el dock) ni se arrastra una a otro escritorio: Windows no deja
  moverlas a un programa ajeno. Los escritorios se ven por su nombre, sin foto.
- Steam, Firefox y otras apps que dibujan sus propios botones sin decirle a Windows dónde están se quedan con ellos, sin semáforo:
  puesto encima, un color quedaría sobre otro botón. Y en las miniaturas de las ventanas se ven los de Windows.
- El punto de la cámara y el micrófono es el mismo registro que usa Windows para su icono de privacidad, leído una vez por segundo:
  puede llegar hasta un segundo tarde, y no ve lo que Windows no anota (algunos servicios y controladores).
- En una llamada, el notch calla el micrófono de Windows (el de comunicaciones), para todas las apps a la vez, y no
  cuelga: colgar exige meterse en la app o mandarle atajos de teclado, así que el botón lleva a su ventana. El brillo al
  hablar sigue a ese mismo micrófono. La llamada se reconoce porque Discord, Teams o WhatsApp tienen el micrófono abierto:
  Discord cuenta todo el rato en un canal de voz, y una prueba de micrófono también. Al acabar la llamada, el micrófono
  que se calló desde el notch vuelve solo; si Dockito se cierra a mitad, hay que devolverlo a mano.
- En la isla solo saltan los avisos sencillos: los que traen respuesta, botones o una lista, o varios a la vez, siguen en su
  tarjeta de cristal. Con los avisos al estilo de Windows, solo saltan los propios: descargas, recordatorios y temporizador.
- Con la isla partida en dos, la burbuja muestra el icono y solo lo corto, como el tiempo del temporizador o el porcentaje
  de una descarga; el nombre del archivo se ve al abrirla.
- El cristal nítido se oscurece solo sobre fondos muy claros, para que la letra se lea, y se desenfoca si detrás hay una página con texto. El dock y la barra de arriba no llevan
  foto detrás: son transparentes con la misma línea de luz, sin doblar el fondo, para no gastar CPU todo el tiempo.
- Las letras son las que tiene LRCLIB, que las escribe su comunidad: faltan en canciones poco conocidas, y si el título trae añadidos
  («Remastered», «feat.») puede no encontrarlas. Sin duración (radios, directos, algunos navegadores) no hay sincronía, así que no salen.
- LRCLIB dice cuándo empieza cada verso, no cada palabra: dentro del verso es un cálculo, y las largas tardan más. Una palabra puede
  entrar un poco antes o después de cantarse; el verso sí va a tiempo.
- La letra como fondo lleva detrás los colores o la carátula. Con «Mi fondo» y un video puesto se ve su primer cuadro, no el video.
  El cristal de los paneles sigue mostrando el fondo quieto, no la letra.
- El Administrador de tareas no dice cuánto internet gasta cada app: Windows solo se lo cuenta a un administrador. En su lugar va cuántas
  conexiones tiene abiertas. El disco por app es lo que lee y escribe en archivos, que puede salir de la memoria sin tocar el disco.
- No puede cerrar lo que se abrió como administrador: no pide ese permiso, y para eso queda el de Windows. En un juego a pantalla completa
  Ctrl + Mayús + Esc también abre el de Windows.
- La salud sale de lo que Windows lee sin permisos ni controladores propios: la hoja de los NVMe, el aviso SMART de los SATA, la capacidad de la
  batería, el registro de eventos de 30 días y la última prueba de memoria. La temperatura del procesador, los ventiladores y la fuente no.
- El historial guarda promedios de un minuto: un pico de dos segundos se ve más bajo. En un juego o con batería anota cada cinco minutos, y en
  los juegos sin la gráfica, para no estorbar. Una app que abrió y cerró entre dos anotaciones no sale.
- Un RAR, 7z o TAR abierto en Finder es una copia: lo que se cambie adentro no vuelve al archivo. Los que tienen contraseña no se abren, y los
  tipos dependen de Windows: uno sin actualizar puede no conocer algunos. Si Windows ya lo muestra como carpeta (11 al día), se deja el suyo.
- Las descargas no llevan tus cuentas ni las cookies del navegador: lo que pide haber entrado se baja desde allá. Tampoco toman solas las
  descargas del navegador: eso pediría una extensión publicada en sus tiendas. No bajan torrents ni videos de una página.
- Si el sitio no deja partir el archivo, baja de corrido y una pausa lo empieza de cero. Se usa el `curl.exe` de Windows, que no lee el
  proxy puesto en la configuración de Windows.
- Con Finder en dos, las pestañas son de toda la ventana: cambiar de pestaña cambia la mitad que se está usando.
- Qué app usa un archivo lo dice Windows (el Administrador de reinicio). De una carpeta se miran los primeros 2.000 archivos, y no sale la
  terminal que solo está parada en ella. A una app abierta como administrador Dockito no la puede cerrar.
- El latido sigue cuánto suenan los altavoces, no el ritmo de la canción: brilla con cualquier golpe fuerte, también con un video.
  Mide todas las salidas a la vez. Una app que toma los audífonos solo para ella no deja medir: los ajustes lo dicen en vez de latir.
- Los modos automáticos miran las apps con ventana cada dos segundos: Steam escondido junto al reloj no cuenta. Vuelven al modo de antes
  al cerrar la app, salvo que se haya cambiado a mano en medio.
- La ventana flotante es una vista: para escribir o hacer clic en la app hay que ir a ella (doble clic). Windows no dibuja las ventanas
  minimizadas, así que minimizada se queda en negro; y un video protegido (Netflix en algunos navegadores) puede verse negro.
- La tarjeta de la semana cuenta desde que se enciende el tiempo en pantalla, y los días que Dockito estuvo cerrado no suman.
- La transformación fotografía solo la pantalla principal.
- La bienvenida sale solo en la pantalla principal, y no sale si al entrar ya hay una app abierta delante.
- Dockito-Z no muestra voltaje ni temperatura del procesador, latencias de la RAM, multiplicador ni BCLK. CPU-Z los lee con un controlador
  propio que corre con todos los permisos de Windows, y a esa clase de controlador la bloquean antivirus y juegos con antitrampas. La temperatura y el consumo de la
  gráfica salen solo si su controlador se los cuenta a Windows, y en un portátil sin RAM detallada en la BIOS faltan renglones.
- La limpieza a fondo baja lo que está en uso, pero Windows vuelve a llenar la caché con el uso: es normal. La caché ya contaba como libre,
  así que vaciarla no da memoria nueva. Justo después, algunas apps pueden tardar un poco en responder la primera vez.
- El permiso de administrador y lo que pregunta cada app se siguen viendo como en Windows: Dockito solo cambia sus propios mensajes.
- Las actividades en vivo no muestran el porcentaje de una descarga: los navegadores no comparten el total.
- No se puede probar en las máquinas de prueba, y depende de verlo en PC reales: dos PC unidos por la red, celulares, audífonos Bluetooth,
  paneles táctiles, batería, juegos, varios monitores y pantallas de alta frecuencia.

## 10. Lo que viene

### Que Windows parezca otro sistema

Seis ideas propuestas el 31 de diciembre de 2026, revisadas contra el código. Con la 0.47 quedaron hechas las seis, hasta donde Windows deja.

| Idea | Lo que ya existe | Lo que falta | ¿Se puede? |
|---|---|---|---|
| Arranque y bloqueo propios | Tu fondo en la pantalla de bloqueo (0.20), bienvenida y salvapantallas con widgets (0.47) | El logo de encendido y la pantalla de bloqueo | **Hecho lo posible.** Ver abajo |
| Semáforo y bordes de cristal en todas las apps | Todo (0.8, 0.20 y 0.46) | Las apps que dibujan sus propios botones | **Hecho lo posible**: va dibujado encima, sin meterse en las apps |
| Alt + Tab propio y Mission Control | Todo (0.8, 0.24, 0.35 y 0.45) | Pasar una ventana de un escritorio a otro | **Hecho lo posible.** Windows no deja mover ventanas de otras apps entre escritorios |
| Volumen, brillo y mayúsculas de cristal | Todo (0.20 y 0.44) | Nada | **Hecho** |
| Clic derecho de cristal | En el dock, el menú Inicio y Finder (0.15), y en el escritorio (0.44) | El Explorador de Windows | **Hecho lo posible.** En el Explorador, no sin meterse en él; para eso está Finder |
| Tema completo de un clic | Todo (0.44): sigue al estilo puesto, y al apagarlo vuelve lo que cada quien tenía. La letra se elige aparte | Nada | **Hecho** |

Lo que no se va a hacer, aunque exista la forma:

- **Cambiar el logo de encendido.** Obliga a modificar el arranque del PC. [HackBGRT](https://github.com/Metabolix/HackBGRT),
  que lo hace, pide apagar BitLocker antes y choca con el arranque seguro. Un fallo ahí deja el PC sin encender.
- **Reemplazar la pantalla de bloqueo.** Windows no ofrece a las apps una forma de hacerlo. Lo que sí permite es
  [agregar maneras de iniciar sesión](https://learn.microsoft.com/windows/configuration/custom-logon), y un error ahí puede dejar a alguien fuera de su PC.
- **Meter código en las demás apps** para cambiarles la barra. Los antivirus y los juegos pueden tomarlo por un ataque.

De los escritorios virtuales, Windows [solo deja saber en cuál está una ventana y moverla](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager).
Y moverla, solo si es de la propia app. Listarlos o cambiar entre ellos usa partes internas que varían con cada versión,
así que Dockito lee la lista que Windows anota en su registro y cambia con los atajos de siempre (Windows + Ctrl + flechas).

### Transformación en un minuto

Un asistente para quien abre Dockito por primera vez, y para cualquiera desde Ajustes > Apariencia. **Hecho en la 0.50.**

| Paso | Qué pasa |
|---|---|
| 1. Bienvenida | Aparta las ventanas y toma la foto del antes; al estrenarlo, con la barra de Windows todavía puesta |
| 2. Uno de los 12 estilos | Un dibujo grande muestra cómo quedaría. Nada cambia todavía |
| 3. Los detalles | Apps del dock, barra completa, solo notch o ninguna, y si también cambia Windows |
| 4. Todo a la vez | El velo se quita y entran el estilo con su fondo, el dock con la barra, y Windows. El avance va en el notch, o en una píldora si no hay |
| 5. Antes y después | Las dos fotos, compartirlas en una sola imagen, y volver atrás. Al cerrar vuelven las ventanas |

Quien ya tiene Dockito no pierde nada: al actualizar ve una sola vez el aviso «Prueba la transformación», que se puede
saltar, y en los ajustes queda un botón para abrirla cuando quiera. Nada cambia sin que la persona lo acepte.

Dos condiciones: las fotos se quedan en el PC y solo salen si la persona las comparte, y volver atrás deja todo como estaba, no solo la apariencia.
Su límite: si el fondo era «Contenido destacado» de Windows, vuelve la foto de ese día, y hay que encenderlo otra vez en Windows.

### Un monitor extra de verdad

Desde la 0.43 el celular o la tablet muestra lo que ya hay en el PC. Que Windows lo vea como otro monitor es otra cosa:

| | Ver una ventana o la pantalla en el celular | Un monitor extra de verdad |
|---|---|---|
| Cómo | Se transmite lo que ya se dibuja y se devuelven los toques | Windows tiene que creer que hay otro monitor |
| Controlador | No | Sí, un controlador de pantalla virtual |
| Costo | Ninguno en dinero | [Firmarlo con Microsoft](https://learn.microsoft.com/en-ca/windows-hardware/drivers/dashboard/code-signing-reqs) exige un certificado EV, de pago |
| Riesgo | Bajo | Si el controlador falla puede dejar el PC sin imagen, y pide permiso de administrador |

Lo segundo queda para cuando valga la pena el certificado. Mientras tanto, un adaptador HDMI que simula un monitor (vale
poco) crea la pantalla extra, y Dockito la muestra en la tablet eligiendo «Pantalla 2».

### El camino a la 1.0

La 1.0 no es una cantidad de funciones: es poder decirle a cualquiera «instálalo» sin advertencias. **No tiene fecha**,
porque lo que falta depende de usarlo en PC reales. Propuesta:

| Versión | Qué trae |
|---|---|
| 0.48 | Tres pedidos más: Dockito-Z, las novedades con video y los mensajes de cristal |
| 0.49 | Comunidad: un espacio para que quienes lo usan cuenten errores e ideas |
| 0.50 | Transformación en un minuto: el asistente de la primera vez. **Es la última función grande antes de la 1.0** |
| 0.51 | Seis mascotas nuevas, con el búho con gafas |
| 0.52 | Dos pedidos más: usar Dockito sin el estilo Mac, y dejarle la memoria libre a los juegos |
| 0.53 | Otro pedido: bajar la RAM a fondo, como RAMMap y Windows IoT LTSC |
| 0.53.1 | Otro pedido: fijar con clic derecho, y arreglar el semáforo en Steam y la captura que se congelaba |
| 0.53.2 | Otro pedido: que la tecla Windows y Ctrl + Esc saquen el dock escondido |
| 0.54 | Otros pedidos: una foto de fondo en Finder, el notch que no estorba y un solo cuadro de brillo |
| 0.54.1 | Otro pedido: el analizador de espacio usa el motor de búsqueda de Finder, con varios hilos |
| 0.55 | Otro pedido: la barra con la ruta completa en Finder |
| 0.56 | Otro pedido: la isla, una forma del notch que flota como una píldora |
| 0.57 | Otro pedido: la isla cuenta más, como en el iPhone: cámara y micrófono, llamadas, carga y avisos |
| 0.58 | Otro pedido: el cristal nítido, casi transparente y con una línea de luz en el borde |
| 0.59 | Otro pedido: el menú Inicio en mosaico, con cada app en su ficha de cristal, que pasa a ser el de fábrica |
| 0.60 | Otro pedido: la isla chica en reposo, letras en el notch, modos que cambian solos, el dock que late, ventana flotante y tu semana |
| 0.61 | Otro pedido: diez partes de Windows que faltaban: otros monitores, atención, iconos junto al reloj, iconos por tipo, USB, Windows + P, V, Z y punto, y Finder |
| 0.62 | Otro pedido, de dos videos: la letra de la canción como fondo, el Administrador de tareas rediseñado con la salud del PC y su historial, qué app usa un archivo, vista doble y comprimidos como carpetas en Finder, y descargas |
| Después | Arreglos de lo que aparezca al usarlo, y detalles pequeños |
| **1.0** | Cuando se cumpla la lista de abajo |

Para llamarla 1.0:

- [ ] Dos semanas seguidas de uso diario en tres PC distintos, uno de ellos portátil, sin cierres inesperados ni
      escritorio desordenado.
- [ ] Probado con lo que las máquinas de prueba no tienen: dos PC unidos, celular, audífonos Bluetooth, panel táctil, dos monitores,
      batería y juegos.
- [ ] Instalar, actualizar y desinstalar en un PC limpio deja Windows como estaba.
- [ ] Sin errores conocidos que hagan perder archivos o ajustes.
- [ ] Manual, videos, privacidad y seguridad al día en los dos idiomas.

La Microsoft Store no es requisito: sigue en pausa y puede llegar antes o después.

### También pendiente

- Microsoft Store: en pausa.

### Cómo se sabrá que cada una está lista

- Se enciende y se apaga en los ajustes, y apagada no gasta nada.
- Probada en los dos Windows y con dos aparatos de verdad, que es lo que las máquinas de prueba no pueden dar.
- En español y en inglés, con su parte del manual y su video.
- `PRIVACY.md` y `SECURITY.md` al día, porque abren el PC a otros aparatos de la red.
