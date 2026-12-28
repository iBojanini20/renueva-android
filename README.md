# Renueva

App de Windows que guía paso a paso para instalar LineageOS en celulares Android viejos.
Está hecha con Rust y Tauri, y toda la interfaz está en español.

## Qué hace

1. **Conectar:** detecta el celular y su modelo por USB.
2. **Compatibilidad:** consulta las fichas oficiales de LineageOS.
3. **Revisión:** batería, versión de Android, modelo exacto, espacio y copia de archivos.
4. **Descarga:** baja el sistema y comprueba que esté íntegro, antes de borrar nada.
5. **Desbloqueo:** lo hace la app o guía con la herramienta oficial del fabricante.
6. **Instalación:** escribe el modo de recuperación y envía el sistema.

Incluye una simulación para recorrer todo sin conectar un celular.

> El proceso borra el celular y puede dejarlo inservible. Todavía no se ha probado con un equipo real.

## Usarla y desarrollarla

Necesita Rust y las Build Tools de C++ de Microsoft. El recorrido automático usa además Node.

```powershell
cargo run -p renueva
cargo test
cargo build --release -p renueva --features custom-protocol
node pruebas/recorrido.mjs target/debug/renueva.exe target/fotos 9341
```

El ejecutable queda en `target/release/renueva.exe`. `Renueva.exe`, en la raíz, es una copia lista para abrir que no entra en Git.
Si el enlazador falla con `LNK1104`, la ruta de la carpeta es demasiado larga: define `CARGO_TARGET_DIR` con una más corta.

## Datos de terceros

Las fichas de modelos vienen de la [wiki de LineageOS](https://wiki.lineageos.org), incluida la copia
de ejemplo `core/src/sargo.yml`. Antes de publicar la app hay que revisar su licencia.
Renueva no está afiliada a LineageOS ni a Google.
