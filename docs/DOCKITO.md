# Dockito: lo que hay y lo que viene

Estado a la versión **0.39.1** (31 de diciembre de 2026). Para aprender a usarlo está el manual dentro de la app;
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
| Mascotas que pasean por el borde | 0.18 |
| Ver todas las ventanas de una app al dejar el mouse en su icono | 0.35 |

### Barra superior y notch

| Función | Desde |
|---|---|
| Música, y la barra que se quita sola en los juegos | 0.4 – 0.5 |
| Wi-Fi, volumen y salidas de audio, apps en segundo plano | 0.7 – 0.15 |
| Portapapeles con historial, bandeja de archivos, notas, temporizador y recordatorios | 0.25 |
| El portapapeles se une con el de Windows + V | 0.27 |
| Dockito Drop: archivos entre el PC y el celular con un QR | 0.30 |
| Actividades en vivo: copias, descargas e instalaciones | 0.31 |
| Modos: Estudio, Trabajo, Juego y Stream | 0.33 |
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
| Pilas en el escritorio, esquinas activas y gestos con tres dedos | 0.37 |

### Apariencia

| Función | Desde |
|---|---|
| Menú Inicio, panel de notificaciones y ajustes de cristal | 0.12 |
| Fondos: colores, fotos, retoques y cambio automático cada tantos minutos | 0.15 |
| Fondos en movimiento (doce escenas o un video) | 0.16 |
| Dar vida a una foto quieta | 0.17 |
| Widgets de cristal en el escritorio y reloj con profundidad | 0.19 |
| Windows al estilo Dockito: punteros, color, sonidos, bloqueo, oscuro de noche | 0.20 |
| Carpetas e iconos de sistema estilo Mac | 0.21 |
| Avisos de cristal, con respuesta y botones desde la 0.23 | 0.22 |
| Galería de estilos. «Lo tuyo» devuelve la apariencia propia desde la 0.39 | 0.36 |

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

### Lo que ya cubre ideas que se volvieron a proponer

| Idea | ¿Existe? | Detalle |
|---|---|---|
| Vista rápida con la barra espaciadora | **Sí**, 0.12 | En Finder, el escritorio y el Explorador: fotos, PDF, texto, video y música |
| Centro de control de cristal | **Sí**, 0.12 | Es el panel de la hora: Wi-Fi, Bluetooth, volumen y brillo. La concentración está en los Modos |
| Fondos dinámicos | **Casi todo** | En movimiento, y se cierran en los juegos (0.16). También cambian cada tantos minutos (0.15). No existe elegir uno según la hora |
| Portapapeles universal | **A medias** | Hay historial en el PC (0.25) y paso de archivos con el celular (0.30), pero no se pasa texto copiado |
| Atajos automáticos por reglas | **No** | Los Modos se cambian a mano. Lo único automático por hora es el modo oscuro |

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

El detalle de cada una está en [Releases](https://github.com/jcv47/dockito/releases) y en el historial de `main`.

## 4. Cómo está hecho

### Procesos

El mismo `dockito.exe` hace varios papeles. El dock siempre está; los demás nacen al usarse.

| Proceso | Qué hace | Cuánto dura |
|---|---|---|
| Dock | Dock, barra, notch, menús, búsqueda y ajustes | Siempre |
| `--fondo` | Fondos en movimiento | Mientras haya uno puesto; se cierra en los juegos |
| `--finder` | Ventanas del Finder y el selector de archivos | Hasta cerrarlas. Con «Siempre listo» queda una esperando |
| `--video` | Reproductor | Mientras se ve el video |
| `--captura` | Captura y grabación | Mientras se usa |
| `--sonido` | Potenciador de sonido | Mientras esté encendido |

### Dónde está cada cosa

| Parte | Archivos |
|---|---|
| Dock: estado, entrada, animación | `src/dock.rs`, `dock/motion.rs`, `dock/glance.rs`, `dock/pets.rs` |
| Dibujo y cristal | `src/draw.rs`, `src/glass.rs`, `dock/liquid.rs` |
| Barra superior y notch | `dock/top.rs`, `dock/tray.rs`, `src/jobs.rs`, `src/media.rs` |
| Búsqueda | `dock/spot.rs`, `dock/orders.rs`, `src/find.rs`, `src/query.rs`, `src/units.rs` |
| Finder y vista previa | `dock/finder.rs`, `src/swift.rs`, `dock/look.rs` |
| Dockito Drop | `src/beam.rs`, `src/beam.js` |
| Panel, avisos y calendario | `dock/panel.rs`, `src/quick.rs`, `dock/toast.rs`, `dock/calendar.rs`, `src/agenda.rs` |
| Fondos y widgets | `dock/wall.rs`, `src/live.rs`, `src/cut.rs`, `dock/desktop.rs`, `dock/gadget.rs` |
| Estilos y modos | `src/style.rs`, `dock/styles.rs`, `dock/modes.rs` |
| Windows: aspecto y limpieza | `src/theme.rs`, `src/icons.rs`, `src/cursor.rs`, `src/tune.rs`, `src/lean.rs`, `src/space.rs` |
| Sonido | `src/boost.rs`, `dock/volume.rs`, `src/pods.rs` |
| Video y captura | `dock/cinema.rs`, `src/film.rs`, `dock/shot.rs`, `src/reel.rs` |
| Ajustes, manual y novedades | `dock/settings.rs`, `dock/control.rs`, `dock/guide.rs`, `dock/bulletin.rs`, `src/config.rs` |
| Instalar y actualizar | `src/install.rs`, `src/update.rs` |
| Todo lo que se le pide a Windows | `src/shell.rs` |

Cada archivo empieza con un comentario que explica para qué existe. Los que dicen «Sin Win32» se prueban en cualquier
sistema.

### Dependencias

Fuera de los paquetes de Microsoft para llamar a Windows, solo dos: `qrcodegen` (el QR) y `chacha20poly1305` (el
cifrado de Drop).

### Datos

Todo queda en `%APPDATA%\Dockito`: los ajustes en `config.ini`, y aparte las notas, los eventos y los estilos.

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
- Una actualización solo se instala si su SHA-256 es el publicado. Desde la 0.32, cada versión lleva una constancia
  firmada de qué código salió.
- Drop cifra con XChaCha20-Poly1305. La clave solo está en el QR, y el PC escucha únicamente mientras se ve.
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
| «Limpiador» de RAM | Vacía memoria que Windows vuelve a cargar enseguida; no acelera nada |
| Apagar antivirus, firewall, actualizaciones o búsqueda | Deja el PC inseguro o roto |
| Reemplazar el Explorador como base de Windows | Si algo falla, el PC queda sin escritorio |

## 9. Límites conocidos

- Windows puede mostrar el aviso de SmartScreen al instalar. Publicarlo en la Microsoft Store lo resolvería; el paquete
  está preparado en `store/` y el trámite está **en pausa**.
- En tema oscuro, la barra de desplazamiento de los resultados de búsqueda del Finder sigue clara.
- La copia rápida del Finder no se deshace con Ctrl + Z.
- El potenciador necesita Windows 11 y añade unas centésimas de segundo de retraso.
- Las actividades en vivo no muestran el porcentaje de una descarga: los navegadores no comparten el total.
- No se puede probar en las máquinas de prueba, y depende de verlo en PC reales: celulares, audífonos Bluetooth,
  paneles táctiles, batería, juegos, varios monitores y pantallas de alta frecuencia.

## 10. Lo que viene

> Ninguna de las cuatro existe hoy en una versión publicada. **En marcha: el control universal.** Las otras tres son
> una propuesta y no están empezadas.

### 1.º Control universal

**Qué:** un mouse y un teclado para dos PC con Dockito, pasando el cursor por el borde, con portapapeles y archivos.

- **Ya está hecho:** el cifrado, el paso de archivos y el manejo del teclado y del mouse de Windows.
- **Falta:** enlazar los dos PC con un código, ubicar las pantallas, y enviar el mouse y el teclado sin que se sienta
  retraso.
- **Límite:** Windows no deja que un programa normal maneje ventanas de administrador, el aviso de permisos ni la
  pantalla de bloqueo. Siempre debe haber una tecla para volver, y tiene que quedarse quieto en los juegos.
- **Ya existe gratis:** [Mouse Without Borders](https://learn.microsoft.com/windows/powertoys/mouse-without-borders), de
  Microsoft, une hasta cuatro PC y pasa archivos de hasta 100 MB. Dockito tendría que ganar en facilidad, aspecto y
  tamaño de archivos.

### 2.º Celular como control remoto

**Qué:** desde el navegador del celular, manejar música, volumen y diapositivas, y apagar o bloquear el PC.

- **Ya está hecho:** el QR, el servidor y el cifrado de Drop. La música, el volumen y el apagado ya los hace el dock.
- **Falta:** la página del control y enlazar un celular de forma duradera. Hoy Drop deja de escuchar al esconder el QR.
- **Cuidado:** quien tenga el enlace manda en el PC. Hace falta aprobar cada celular, ver cuáles hay, poder quitarlos,
  y preguntar antes de apagar. Apagado de fábrica.
- **Límite:** misma red Wi-Fi, y no puede encender un PC apagado.

### 3.º Handoff: seguir en el PC

**Qué:** lo que se tenía en el celular aparece en el dock, para seguir con un toque.

- **Ya está hecho:** el paso de archivos. Usaría el celular enlazado del punto anterior.
- **Falta:** enviar enlaces y texto, y el icono en el dock. También resolvería el portapapeles universal, a mano.
- **Límite:** ninguna página web puede ver qué otra cosa hay abierta en el celular. Sería **enviar con un toque**, no
  automático como en Apple. Hacerlo automático exige una app propia en Android y en iPhone.
- **Ya existe algo parecido:** Windows 11 trae [Reanudar](https://support.microsoft.com/en-us/windows/apps/phonelink/cross-device-resume-feature),
  que depende de cada app y de cada teléfono.

### 4.º Celular o tablet como segunda pantalla

**Qué:** abrir una página en el celular y verlo como pantalla del PC. Son dos cosas de dificultad muy distinta:

| | Ver una ventana o la pantalla en el celular | Un monitor extra de verdad |
|---|---|---|
| Cómo | Se transmite lo que ya se dibuja y se devuelven los toques | Windows tiene que creer que hay otro monitor |
| Controlador | No | Sí, un controlador de pantalla virtual |
| Costo | Ninguno en dinero | [Firmarlo con Microsoft](https://learn.microsoft.com/en-ca/windows-hardware/drivers/dashboard/code-signing-reqs) exige un certificado EV, de pago |
| Riesgo | Bajo | Si el controlador falla puede dejar el PC sin imagen, y pide permiso de administrador |

La propuesta es hacer la primera y dejar la segunda para cuando valga la pena el certificado. Un adaptador HDMI que
simula un monitor daría el monitor extra sin controlador.

### El camino a la 1.0

La 1.0 no es una cantidad de funciones: es poder decirle a cualquiera «instálalo» sin advertencias. **No tiene fecha**,
porque lo que falta depende de usarlo en PC reales. Propuesta:

| Versión | Qué trae |
|---|---|
| 0.40 | Control universal |
| 0.41 | Celular como control remoto |
| 0.42 | Handoff, con enlaces y texto |
| 0.43 en adelante | Nada nuevo: solo arreglos de lo que aparezca al usarlo |
| **1.0** | Cuando se cumpla la lista de abajo |
| Después | Celular como segunda pantalla |

Para llamarla 1.0:

- [ ] Dos semanas seguidas de uso diario en tres PC distintos, uno de ellos portátil, sin cierres inesperados ni
      escritorio desordenado.
- [ ] Probado con lo que las máquinas de prueba no tienen: celular, audífonos Bluetooth, panel táctil, dos monitores,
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
- `PRIVACY.md` y `SECURITY.md` al día, porque las cuatro abren el PC a otros aparatos de la red.
