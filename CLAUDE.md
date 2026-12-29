# Renueva: guía de trabajo

App de Windows (Rust + Tauri) para instalar LineageOS en Android viejos. La persona que dirige
el proyecto da las ideas; Claude desarrolla. Responder y escribir la interfaz en español sencillo.

## Al empezar y al terminar cada día

- Al empezar: leer `PLAN.md` y proponer el siguiente paso.
- Al terminar: mover lo hecho, ajustar «Siguiente» y añadir una línea a «Diario» en `PLAN.md`.

## Dónde está cada cosa

- `core/`: el motor, sin interfaz. `sesion.rs` es el flujo y sus bloqueos; `catalogo.rs`, la
  compatibilidad; `dispositivo.rs`, la lectura de adb y fastboot; `simulador.rs`, el celular de mentira.
  `salud.rs` juzga el estado del celular y los permisos peligrosos de las apps.
  `ligero.rs` tiene la lista cerrada de aplicaciones que se pueden desactivar.
  `sistemas.rs` busca en la lista cerrada de otros proyectos; `propio.rs` examina el ZIP de la persona.
  `puente.rs` tiene las dos apps que se instalan en el celular (Shizuku y Renueva Aligerar) y su suma.
- `android/`: la app Renueva Aligerar, que aligera desde el propio celular.
- `app/`: órdenes de Tauri que conectan el motor con la interfaz.
- `ui/`: HTML, CSS y JavaScript sin dependencias.
- `pruebas/recorrido.mjs`: conduce la app real por todos los casos simulados y toma capturas.

## Reglas de seguridad que no se relajan

- Los bloqueos van en `core/src/sesion.rs`, nunca solo en la interfaz.
- Una clave desconocida en una ficha impide la instalación automática. Para admitir un paso nuevo,
  leer primero su plantilla oficial en el repositorio `LineageOS/lineage_wiki`.
- Nada se borra ni se escribe sin archivos comprobados por SHA-256, bootloader abierto confirmado
  por el celular, un solo equipo conectado y la frase escrita por la persona.
- No grabar particiones del cargador (`lk` y similares).
- No añadir formas de saltarse bloqueos de cuenta de Google, de robo o de operador.
- Cada caso nuevo que escriba en el celular necesita su prueba con el simulador.

- Aligerar nunca borra: solo desactiva (reversible) y anota cada cambio antes de hacerlo. Desactiva
  paquetes de `ligero::APPS` (no añadir uno sin saber qué función tiene y qué depende de él) y, aparte,
  apps de terceros que la persona marque por no usarlas. Esas últimas se revalidan al aplicar: solo si
  siguen siendo de terceros (`pm list packages -3`) y no trabajan sin abrirse (`Sesion::protegidas`: teclado,
  lanzador, accesibilidad, avisos, VPN, administradores, widgets…); nunca paquetes del sistema. Se guardan en `Registro::sin_uso` y se deshacen igual que las demás.
- «Optimizar» recompila solo el núcleo del sistema (`ligero::NUCLEO`) con `pm compile -m speed`, para que
  tarde poco; no desactiva ni borra nada y, como vaciar cachés, no se anota para deshacer. Para ampliar o
  reducir qué se optimiza, editar `NUCLEO`, nunca compilar paquetes al azar.

- «Revisar cómo está» solo lee; lo único que hace en el celular es abrir pantallas de ajustes cuando la
  persona lo pide. Nunca afirma que una app sea un virus, y lo que no se pudo leer se dice: no cuenta como bueno.

- «Llevar Renueva al celular» solo instala las dos apps de `puente.rs`, con SHA-256 fijo. Nunca desinstala,
  no concede permisos por la persona ni enciende un Shizuku que no sea el oficial o el de Google Play.
- Si cambia `ligero::APPS`, copiarla a `Catalogo.kt` (una prueba de `android/` las compara), compilar, publicar
  el APK con `gh release create aligerar-vX.Y.Z --latest=false` y actualizar `puente.rs` con sus datos.

- Un proyecto nuevo en `sistemas.rs` necesita servidor propio y estable. Solo es automático si publica
  SHA-256 y se instala igual que LineageOS; si no, se enlaza su guía. No buscar sistemas al azar en GitHub.
- Un ZIP propio solo se usa con su SHA-256, para el modelo exacto y sin particiones fuera de la lista de
  `propio.rs`. El arranque y la recuperación siguen siendo los oficiales de LineageOS.

## Publicar

Cambiar la versión en `Cargo.toml` y `app/tauri.conf.json`, escribir `docs/notas/vX.Y.Z.md` y, con permiso de la
persona, subir la etiqueta `vX.Y.Z`: GitHub compila y publica el ejecutable con esas notas.

## Comprobar

`cargo test`, y `node pruebas/recorrido.mjs <exe> <carpeta absoluta> 9341` si cambió la interfaz.
Pruebas opcionales: `RENUEVA_RED=1` consulta los servidores reales y `RENUEVA_FICHAS=<carpeta>`
lee todas las fichas de `_data/devices` de la wiki.
