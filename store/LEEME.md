# Dockito en la Microsoft Store

Es la única vía con la que Windows no muestra el aviso de «aplicación no reconocida»: la Store firma el paquete.

1. Crear la cuenta de desarrollador individual en https://storedeveloper.microsoft.com (es gratis).
2. En Partner Center: **Aplicaciones y juegos > Nuevo producto > Aplicación MSIX** y reservar el nombre «Dockito».
3. En **Administración del producto > Identidad del producto**, copiar `Package/Identity/Name`,
   `Package/Identity/Publisher` y `PublisherDisplayName` a `store/AppxManifest.xml`. No son secretos.
4. En GitHub: **Actions > Paquete para la Store > Run workflow**. Al terminar deja `Dockito-msix` para descargar.
5. Subir el `.msix` al envío. Política de privacidad: enlace a `PRIVACY.md`.

Texto para *Submission options > Restricted capabilities*:

- **runFullTrust**: Dockito is a desktop dock written with Win32. It lists, focuses and minimizes the user's
  windows, which needs a full trust process.
- **unvirtualizedResources**: Dockito lets the user restyle Windows (accent color, folder icons, wallpaper, taskbar)
  through per-user settings that Explorer must be able to read. Every change is chosen by the user in Settings, is
  recorded, and is undone with *Settings > Updates > Restore* before uninstalling.

Para las notas de la revisión (*Notes for certification*), porque «Windows ligero» pide permiso de administrador:

> *Settings > My PC > Optimize > Light Windows* can turn off optional Windows features (telemetry, widgets, Edge in the
> background, update sharing, offline maps, printing). It is off by default, the user starts it, Windows asks for consent,
> only the documented policies and Windows' own tools are used, and one button puts everything back. It never changes
> Defender, Windows Update or the firewall.

La Store revisa a mano estos permisos y puede pedir cambios o rechazarla.
