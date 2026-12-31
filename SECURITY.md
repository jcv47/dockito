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
- Las actualizaciones bajan solo por HTTPS y se instalan si su huella SHA-256 es la publicada.
- El programa carga sus DLL solo desde System32.
- Dockito Drop cifra todo y solo escucha mientras se ve el código QR.
- Control universal está apagado hasta que unes dos PC. Quien esté unido puede manejar tu PC como si estuviera
  sentado frente a él: une solo PC tuyos. El código dura diez minutos y solo sirve para acordar otra clave, al
  azar, que Windows guarda para tu usuario. Sin ella, nadie en la red puede conectarse.

---

# Security

**Report a problem:** use **Security > Report a vulnerability** in this repository if available. Otherwise
open an issue that only says you found a security problem, without details.

**Check your download:** get Dockito only from [Releases](https://github.com/jcv47/dockito/releases). GitHub
builds every version from the public code and, since 0.32.0, signs a statement of which commit it came from:
`gh attestation verify dockito.exe --repo jcv47/dockito`. You can also compare `Get-FileHash dockito.exe` with
the `dockito.exe.sha256` file of the same version.

**What Dockito does:** it runs without administrator rights (a few Windows options need them, and Windows asks);
updates come over HTTPS only and install only if their SHA-256 matches the published one; its DLLs load from
System32 only; and Dockito Drop encrypts everything and listens only while the QR code is on screen. Universal
control is off until you link two PCs. A linked PC can use yours as if someone sat in front of it, so link only PCs
you own. The code lasts ten minutes and is only used to agree on another, random key, which Windows keeps for your
user. Without it, nobody on the network can connect.
