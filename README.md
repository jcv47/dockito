# Dockito

Dock estilo macOS para Windows 10/11, en Rust y Win32 puro: sin navegador
embebido ni GPU. En reposo duerme; solo dibuja cuando algo se mueve.

- **Clic**: abrir, enfocar o minimizar. Con varias ventanas, rota entre ellas.
- **Clic central**: ventana nueva.
- **Clic derecho**: ventanas de la app, fijar/quitar y **Ajustes…**
- **Esquina inferior derecha**: mostrar el escritorio.
- **Barra superior**: menú Inicio, app activa, Wi-Fi, ajustes rápidos y reloj. El notch del
  centro muestra lo que suena; al pasar el mouse crece con los controles, y la rueda
  cambia el volumen. Al abrir un juego la barra se quita sola y vuelve al cerrarlo.
- **Lupa** de la barra superior o **Alt + Espacio**: busca apps y archivos, hace cuentas
  y, si no hay nada, busca en la web. Flechas y Enter para abrir, Esc para cerrar.
- **Archivos**: en la misma búsqueda, `pdf de ayer`, `videos más grandes en descargas`,
  `fotos de marzo`, `word de más de 5 mb`, `documentos que digan factura`,
  `cuántas fotos tengo` o `cuánto espacio me queda`. Ctrl + Enter lo muestra en su
  carpeta y el clic derecho abre el menú de Windows. `ordenar descargas` (o escritorio, o
  documentos) reparte los archivos sueltos en carpetas por tipo, después de preguntar;
  `deshacer` los devuelve. Son reglas, no IA: nada sale del computador.
- **Arrastrar** un icono fijado lo reordena; soltar un archivo o app en el dock lo fija.

Los ajustes también se abren desde el menú Inicio con Dockito ya abierto. Se guardan en
`%APPDATA%\Dockito\config.ini`.

## Instalar

Ejecuta `dockito.exe` y acepta: queda en el menú Inicio y arranca con Windows.
Se actualiza solo (Ajustes > Actualizaciones) y se desinstala desde
Configuración > Aplicaciones.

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
