# Renueva: guía de trabajo

App de Windows (Rust + Tauri) para instalar LineageOS en Android viejos. La persona que dirige
el proyecto da las ideas; Claude desarrolla. Responder y escribir la interfaz en español sencillo.

## Al empezar y al terminar cada día

- Al empezar: leer `PLAN.md` y proponer el siguiente paso.
- Al terminar: mover lo hecho, ajustar «Siguiente» y añadir una línea a «Diario» en `PLAN.md`.

## Dónde está cada cosa

- `core/`: el motor, sin interfaz. `sesion.rs` es el flujo y sus bloqueos; `catalogo.rs`, la
  compatibilidad; `dispositivo.rs`, la lectura de adb y fastboot; `simulador.rs`, el celular de mentira.
  `ligero.rs` tiene la lista cerrada de aplicaciones que se pueden desactivar.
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

- Aligerar solo desactiva paquetes de `ligero::APPS`, nunca los borra, y anota cada cambio antes de
  hacerlo. No añadir un paquete sin saber qué función tiene y qué depende de él.

## Comprobar

`cargo test`, y `node pruebas/recorrido.mjs <exe> <carpeta absoluta> 9341` si cambió la interfaz.
Pruebas opcionales: `RENUEVA_RED=1` consulta los servidores reales y `RENUEVA_FICHAS=<carpeta>`
lee todas las fichas de `_data/devices` de la wiki.
