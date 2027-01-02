# Privacidad

Dockito no tiene cuentas, anuncios, telemetría ni servidor propio. Nadie recibe datos de uso.

## Qué se queda en tu PC

Ajustes, notas, recordatorios, eventos, la lista de la bandeja y los enlaces iCal se guardan en tu
carpeta de usuario (`%APPDATA%\Dockito`), igual que los últimos emojis usados. El historial del portapapeles, con sus imágenes, solo vive en la memoria: se
pierde al cerrar Dockito y omite lo que un gestor marca como contraseña. Los avisos de otras apps se
leen para mostrarlos con otro diseño; no se guardan ni se envían. Las capturas y grabaciones se guardan
solo en tus carpetas de Imágenes y Videos, y el micrófono solo se graba si lo enciendes para grabar.

**El punto de cámara y micrófono** y **las llamadas en el notch** leen qué app los está usando, de lo que Windows ya anota para su
icono de privacidad. Durante una llamada de Discord, Teams o WhatsApp miran cuánto suena tu micrófono, nunca lo que dice. Nada de eso
se guarda ni se envía, y se apaga en Ajustes > Elementos > Notch e isla.

**El latido con la música** mira cuánto suenan tus altavoces, nunca lo que suena, y solo mientras hay música. **Tu semana en Dockito**
usa el tiempo en pantalla que se cuenta en este PC; la tarjeta se guarda en tus Capturas de pantalla y solo sale si tú la compartes.

**La transformación** toma dos fotos de tu escritorio, antes y después. Viven en la memoria y se borran al cerrarla. Solo si tocas
«Compartir imagen» se guardan juntas en tus Capturas de pantalla y en el portapapeles; Dockito no las envía a nadie.

**Dockito-Z** lee qué componentes tiene el PC solo mientras miras esa página. No lee números de serie, no guarda nada ni lo envía:
«Copiar todo» lo pone en tu portapapeles y tú decides dónde pegarlo.

**El historial del PC** viene apagado. Si lo enciendes, anota cada minuto cuánto se usaron el procesador, la memoria, el disco, internet
y la gráfica, y el nombre de las cinco apps que más gastaron. Ni títulos de ventanas, ni archivos, ni páginas. Queda 30 días en
`%APPDATA%\Dockito\historial`, se borra solo, y no se envía. «Borrar todo», en el Administrador de tareas, lo borra ya.

**Las descargas** se piden al sitio de cada enlace, como lo haría tu navegador pero sin tus cuentas ni sus cookies. La lista, con los
enlaces y dónde quedó cada archivo, está en `%APPDATA%\Dockito\descargas.txt`; «Quitar terminadas», o la X de cada una, los saca de ahí.

**Comunidad** no envía nada por su cuenta. Lo que escribes, la versión de Dockito y la de Windows se ponen en la dirección de un
formulario de GitHub que se abre en tu navegador, y solo se publica si allí tocas enviar. Desde ese momento es público.

## Con quién se conecta

| Con quién | Para qué | Cuándo |
|---|---|---|
| github.com y raw.githubusercontent.com | Buscar y bajar versiones, y los videos del manual | Cada 6 horas si las actualizaciones están encendidas; los videos, al abrirlos |
| open-meteo.com | El clima. Recibe la ciudad que escribiste y sus coordenadas | Si pones el widget del clima, y en el salvapantallas si escribiste una ciudad |
| La dirección de tu enlace iCal | Leer ese calendario | Si agregas un enlace |
| cdn.jsdelivr.net o currency-api.pages.dev | La lista con el cambio del día. No reciben cuánto ni qué moneda conviertes | Si conviertes monedas en la lupa, una vez cada 12 horas |
| google.com | Buscar en internet, en tu navegador | Si eliges esa opción en la lupa |
| lrclib.net | La letra de la canción que suena. Recibe solo el título y el artista | Si enciendes «Letras de la canción» o «La letra de la canción, de fondo», una vez por canción en cada una |
| El sitio de cada enlace que mandas a Descargas | Bajar ese archivo | Al tocar Descargar, y al seguir una que quedó a medias |

Todas reciben tu dirección IP, como cualquier página que visitas.

Al conectar unos audífonos Bluetooth, la tarjeta lee su batería. Con unos AirPods, y solo mientras se ve,
escucha el anuncio Bluetooth que ellos emiten a su alrededor. Nada de eso se guarda ni se envía.

**Dockito Drop** pasa archivos entre el PC y el celular por la red de la casa, cifrados con una clave
que solo está en el código QR. No pasan por internet.

**Control universal** viene apagado. Al unir dos PC, el mouse, las teclas, lo que copias y los archivos que
arrastras al borde van directo de uno a otro por tu red, cifrados con una clave que solo tienen los dos. Lo
copiado viaja solo al cruzar, y no si un gestor lo marca como contraseña. Nada de eso se guarda, salvo los
archivos que envías. «Olvidar» borra la clave.

**Celular como control remoto** viene apagado. El celular recibe el nombre del PC, la canción que suena y el
volumen, solo mientras tiene la página abierta, y manda lo que tocas. Todo va directo por tu red, cifrado con una
clave que solo tienen los dos. Dockito guarda el modelo del celular y su clave; «Quitar» los borra.
Lo copiado en el PC solo va al celular si allí se toca «Traer lo copiado», y no si un gestor lo marca como contraseña.
**Ver la pantalla en el celular** se activa aparte y viene apagado. Las imágenes van cifradas de tu PC a tu celular, sin
pasar por internet, solo mientras las miras, y no se guardan en ninguno de los dos.

## Borrar todo

Desinstala Dockito desde Configuración > Aplicaciones y borra la carpeta `%APPDATA%\Dockito`.

---

# Privacy

Dockito has no accounts, ads, telemetry or server of its own. Nobody receives usage data.

**On your PC:** settings, notes, reminders, events, the shelf list and iCal links are kept in your user
folder (`%APPDATA%\Dockito`), and so are the last emoji used. Clipboard history, images included, lives in memory only: it is lost when Dockito closes and
skips anything a password manager marks as a password. Notifications from other apps are read to show them
with another design; they are not stored or sent.

**The camera and microphone dot** and **calls on the notch** read which app is using them, from what Windows already notes for its own
privacy icon. During a Discord, Teams or WhatsApp call they check how loud your microphone is, never what it says. None of that is
stored or sent, and it can be turned off in Settings > Items > Notch & Island.

**Pulsing with the music** checks how loud your speakers are, never what is playing, and only while music plays. **Your week in
Dockito** uses the screen time counted on this PC; the card is saved in your Screenshots and only leaves if you share it.

**Connections:** GitHub (updates every 6 hours if turned on, and the manual videos when you open them),
open-meteo.com (weather widget, and the screen saver if you typed a city; it receives the city you typed and its coordinates), the address of
any iCal link you add, cdn.jsdelivr.net or currency-api.pages.dev (the daily exchange rate list, at most
every 12 hours and only if you convert currencies in the search; they do not receive what you convert), google.com in your own browser if you choose to search the web, and lrclib.net (the lyrics of the song that is playing, once per song and only if
you turn on Song lyrics or the lyrics wallpaper; it only receives the title and artist), and the site of each link
you send to Downloads. Each of them
sees your IP address, like any page you visit.

**The PC history** is off by default. If you turn it on, every minute it notes how much the processor, memory, disk, internet and
graphics were used, and the names of the five apps that used most. No window titles, files or pages. It stays for 30 days in
`%APPDATA%\Dockito\historial`, deletes itself, and is never sent. “Erase all”, in the Task Manager, deletes it right away.

**Downloads** are asked from the site in each link, as your browser would but without your accounts or its cookies. The list, with the
links and where each file went, is in `%APPDATA%\Dockito\descargas.txt`; “Clear finished”, or the X on each one, takes them out.

**Community** sends nothing by itself. What you type, the Dockito version and the Windows version go into the address of a GitHub form
that opens in your browser, and it is only published if you submit it there. From then on it is public.

When Bluetooth headphones connect, the card reads their battery. For AirPods, and only while the card shows,
it listens to the Bluetooth announcement they broadcast nearby. None of that is stored or sent.

**Dockito Drop** moves files between the PC and the phone over your home network, encrypted with a key that
is only in the QR code. They never go through the internet.

**Universal control** is off by default. When you link two PCs, the mouse, the keys, what you copy and the files
you drag to the edge go straight from one to the other over your network, encrypted with a key only those two
have. What you copy travels only when you cross, and not if a password manager marks it as a password. None of it
is stored, except the files you send. “Forget” deletes the key.

**Your phone as a remote control** is off by default. The phone receives the name of the PC, the song that is playing
and the volume, only while its page is open, and sends what you tap. It all goes straight over your network, encrypted
with a key only those two have. Dockito stores the phone's model and its key; “Remove” deletes them.
What you copy on the PC goes to the phone only when you tap “Get what the PC copied” there, and not if a password
manager marks it as a password.
**Seeing the screen on the phone** is a separate switch, off by default. The pictures travel encrypted from your PC to your
phone, never through the internet, only while you watch, and neither of them keeps any.

**Delete everything:** uninstall Dockito from Settings > Apps and delete the `%APPDATA%\Dockito` folder.
