# PixelPilot

Overlay para OBS que muestra en tiempo real las teclas, botones del mouse y
botones del joystick que presionas durante un directo.

Escrito en **Rust**. Solo funciona en **Windows** (la captura usa hooks de Windows).

## Probar la última versión

Descarga el `.exe` desde el enlace fijo, que se actualiza en cada cambio:

https://github.com/Alan286/PixelPilot/releases/download/latest/PixelPilot.exe

1. Abre `PixelPilot.exe`. Si Windows muestra "Windows protegió tu PC", haz clic en
   **Más información** → **Ejecutar de todas formas** (el archivo no tiene firma digital).
2. Verifica que la ventana diga "activo" en servidor y en teclado/mouse.

## La ventana de PixelPilot

- **Overlay activado / desactivado:** muestra u oculta el overlay en OBS al instante.
- **Tipo de overlay:** HUD Neón, Minimal, Mono, Pixel Retro, Cristal y Arcade.
- **Qué mostrar:** teclado, mouse, botones del joystick y encabezado (nombre y contador).
- **Teclas visibles:** todas, solo WASD, FPS o tecla por tecla. El teclado se compacta solo.
- **Colores, forma de las teclas, fondo, efecto al presionar, brillo, opacidad y tamaño.**
- **Vista previa en vivo** dentro de la app (aproximada) y botón para abrir la versión
  exacta en el navegador.

Las opciones se guardan en `%APPDATA%\PixelPilot\config.json` y OBS las toma sin recargar.

## Configurar en OBS

1. **Fuentes** → **+** → **Fuente de navegador**.
2. En **URL** pon `http://127.0.0.1:8765/`.
3. Ajusta **Ancho** y **Alto** a tu escena (por ejemplo 1920 × 1080).
4. Si ves una versión vieja, usa **Actualizar caché de navegador** en las propiedades.

## Desarrollo

Requisitos: [Rust](https://rustup.rs) (stable).

```bash
cargo run          # ejecutar en modo desarrollo
cargo test         # tests (no necesitan teclado ni joystick)
```

Cada `push` a `main` ejecuta los tests y genera el `.exe` nuevo en GitHub Actions.

## Archivos

- `src/main.rs`: ventana de control y arranque.
- `src/input.rs`: hooks de teclado y mouse (Windows).
- `src/joystick.rs`: joysticks y gamepads con `gilrs`.
- `src/server.rs`: servidor local que sirve la página y el estado (`/state`).
- `src/state.rs`: estado compartido entre hilos.
- `src/config.rs`: opciones del overlay, tipos y teclas.
- `src/preview.rs`: vista previa dentro de la app.
- `src/update.rs`: actualización automática.
- `src/keys.rs`: nombres de las teclas.
- `src/overlay.html`: diseño del overlay (HTML, CSS y JavaScript).

## Nota de privacidad

El overlay muestra **todas** las teclas que presionas, incluidas las que escribes
en pantalla. Evita escribir contraseñas mientras estás en directo.
