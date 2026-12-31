# Seguridad

## Avisar de un problema

Usa **Security > Report a vulnerability** en este repositorio si está disponible. Si no, abre un issue
que diga solo que encontraste un problema de seguridad, sin los detalles.

## Cómo comprobar tu descarga

Descarga Dockito solo desde [Releases](https://github.com/jcv47/dockito/releases). Cada versión la compila
GitHub desde el código público, con una constancia firmada de qué cambio salió (desde la 0.32.0):

    gh attestation verify dockito.exe --repo jcv47/dockito

O compara `Get-FileHash dockito.exe` con el archivo `dockito.exe.sha256` de la misma versión.

## Qué hace Dockito para protegerte

- No pide permisos de administrador para funcionar. Algunas opciones de Windows sí, y lo pregunta Windows.
- La limpieza de memoria a fondo viene apagada. Al activarla, con tu permiso, queda una copia de Dockito en Archivos de
  programa, donde solo escribe un administrador, y una tarea de Windows que la corre como sistema. Solo corre cuando
  se la pide quien usa el PC, no recibe nada de fuera, limpia la memoria y se cierra. Al apagarla o desinstalar, se borra.
- Las actualizaciones bajan solo por HTTPS y se instalan si su huella SHA-256 es la publicada.
- El programa carga sus DLL solo desde System32.
- Para su menú del escritorio, Dockito mira los clics derechos: se queda solo con los que caen en el escritorio y no
  guarda ninguno. Con las teclas igual: solo le importan las de sus atajos, el volumen y Bloq Mayús, y no anota nada.
- Dockito Drop cifra todo y solo escucha mientras se ve el código QR.
- Control universal está apagado hasta que unes dos PC. Quien esté unido puede manejar tu PC como si estuviera
  sentado frente a él: une solo PC tuyos. El código dura diez minutos y solo sirve para acordar otra clave, al
  azar, que Windows guarda para tu usuario. Sin ella, nadie en la red puede conectarse.
- El control desde el celular está apagado hasta que unes uno. Solo escucha en la red de la casa, cada código QR
  sirve una vez y dura cinco minutos, y cada celular tiene su clave, que puedes quitar. Solo entiende órdenes fijas:
  música, volumen, cuatro teclas para diapositivas, pasar texto, y bloquear, suspender, reiniciar o apagar. Un
  enlace enviado no se abre solo: espera un clic. Quien tenga ese celular desbloqueado puede usarlas.
  Con «Ver y tocar la pantalla», que se activa aparte, ese celular ve y usa el PC como si estuviera sentado frente a él;
  el notch avisa mientras alguien mira. Windows no le deja tocar ventanas de administrador ni la pantalla de bloqueo.
  Las órdenes van cifradas, pero la página en sí llega por http, sin certificado: úsalo en la red de tu casa y no en un
  Wi-Fi público, donde alguien podría hacerse pasar por tu PC.

---

# Security

**Report a problem:** use **Security > Report a vulnerability** in this repository if available. Otherwise
open an issue that only says you found a security problem, without details.

**Check your download:** get Dockito only from [Releases](https://github.com/jcv47/dockito/releases). GitHub
builds every version from the public code and, since 0.32.0, signs a statement of which commit it came from:
`gh attestation verify dockito.exe --repo jcv47/dockito`. You can also compare `Get-FileHash dockito.exe` with
the `dockito.exe.sha256` file of the same version.

**What Dockito does:** it runs without administrator rights (a few Windows options need them, and Windows asks);
deep memory clean is off by default, and turning it on, with your permission, leaves a copy of Dockito in Program Files,
where only an administrator can write, plus a Windows task that runs it as the system: only when the person using the PC asks,
taking no input, cleaning memory and closing (turning it off or uninstalling removes both);
updates come over HTTPS only and install only if their SHA-256 matches the published one; its DLLs load from
System32 only; for its desktop menu it looks at right-clicks, takes only the ones on the desktop and records none, and
of the keys it only cares about its own shortcuts, volume and Caps Lock, recording nothing; and Dockito Drop encrypts everything and listens only while the QR code is on screen. Universal
control is off until you link two PCs. A linked PC can use yours as if someone sat in front of it, so link only PCs
you own. The code lasts ten minutes and is only used to agree on another, random key, which Windows keeps for your
user. Without it, nobody on the network can connect. The phone remote is off until you link a phone. It listens on the
home network only, each QR code works once and lasts five minutes, and each phone has its own key, which you can remove.
It only understands fixed orders: music, volume, four keys for slides, passing text, and lock, sleep, restart or shut down. A
link sent from the phone never opens by itself: it waits for a click. Anyone
holding that phone unlocked can use them. With “See and touch the screen”, a separate switch, that phone sees and uses the
PC as if sitting in front of it; the notch says so while someone watches. Windows does not let it touch administrator
windows or the lock screen. Commands are encrypted, but the page itself arrives over http, with no
certificate: use it on your home network and not on public Wi-Fi, where someone could pose as your PC.
