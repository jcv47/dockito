# Privacidad

Dockito no tiene cuentas, anuncios, telemetría ni servidor propio. Nadie recibe datos de uso.

## Qué se queda en tu PC

Ajustes, notas, recordatorios, eventos, la lista de la bandeja y los enlaces iCal se guardan en tu
carpeta de usuario (`%APPDATA%\Dockito`). El historial del portapapeles solo vive en la memoria: se
pierde al cerrar Dockito y omite lo que un gestor marca como contraseña. Los avisos de otras apps se
leen para mostrarlos con otro diseño; no se guardan ni se envían. Las capturas y grabaciones se guardan
solo en tus carpetas de Imágenes y Videos, y el micrófono se usa únicamente si lo enciendes para grabar.

## Con quién se conecta

| Con quién | Para qué | Cuándo |
|---|---|---|
| github.com y raw.githubusercontent.com | Buscar y bajar versiones, y los videos del manual | Cada 6 horas si las actualizaciones están encendidas; los videos, al abrirlos |
| open-meteo.com | El clima. Recibe la ciudad que escribiste y sus coordenadas | Si pones el widget del clima |
| La dirección de tu enlace iCal | Leer ese calendario | Si agregas un enlace |
| cdn.jsdelivr.net o currency-api.pages.dev | La lista con el cambio del día. No reciben cuánto ni qué moneda conviertes | Si conviertes monedas en la lupa, una vez cada 12 horas |
| google.com | Buscar en internet, en tu navegador | Si eliges esa opción en la lupa |

Todas reciben tu dirección IP, como cualquier página que visitas.

Al conectar unos audífonos Bluetooth, la tarjeta lee su batería. Con unos AirPods, y solo mientras se ve,
escucha el anuncio Bluetooth que ellos emiten a su alrededor. Nada de eso se guarda ni se envía.

**Dockito Drop** pasa archivos entre el PC y el celular por la red de la casa, cifrados con una clave
que solo está en el código QR. No pasan por internet.

## Borrar todo

Desinstala Dockito desde Configuración > Aplicaciones y borra la carpeta `%APPDATA%\Dockito`.

---

# Privacy

Dockito has no accounts, ads, telemetry or server of its own. Nobody receives usage data.

**On your PC:** settings, notes, reminders, events, the shelf list and iCal links are kept in your user
folder (`%APPDATA%\Dockito`). Clipboard history lives in memory only: it is lost when Dockito closes and
skips anything a password manager marks as a password. Notifications from other apps are read to show them
with another design; they are not stored or sent.

**Connections:** GitHub (updates every 6 hours if turned on, and the manual videos when you open them),
open-meteo.com (weather widget only; it receives the city you typed and its coordinates), the address of
any iCal link you add, cdn.jsdelivr.net or currency-api.pages.dev (the daily exchange rate list, at most
every 12 hours and only if you convert currencies in the search; they do not receive what you convert), and google.com in your own browser if you choose to search the web. Each of them
sees your IP address, like any page you visit.

When Bluetooth headphones connect, the card reads their battery. For AirPods, and only while the card shows,
it listens to the Bluetooth announcement they broadcast nearby. None of that is stored or sent.

**Dockito Drop** moves files between the PC and the phone over your home network, encrypted with a key that
is only in the QR code. They never go through the internet.

**Delete everything:** uninstall Dockito from Settings > Apps and delete the `%APPDATA%\Dockito` folder.
