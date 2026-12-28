# Plan de Renueva

## Estado

Versión 0.1: los 6 pasos funcionan en simulación. La detección y «Aligerar» ya
se usaron con un celular real; **falta una instalación real.**
El 27 de diciembre de 2026, 155 de las 812 fichas de LineageOS permitían la instalación automática.

## Siguiente

1. iPhone: probar con un equipo real. Instalar libimobiledevice en Windows y confirmar que la
   detección, el espacio y la copia de DCIM funcionan; revisar la orden exacta de `afcclient`.
2. Comprobar en el Galaxy A20 (SM-A205U) que «Deshacer los cambios» lo deja igual.
3. Conseguir un celular compatible y probar los pasos 1 a 4, que no borran nada.
4. Traducir las instrucciones de botones de cada modelo, que llegan en inglés.
5. Hacer la primera instalación completa en un celular que se pueda arriesgar.

## Después

- ZIP propios que incluyen cargador y radio: hoy se rechazan. Pasa, por ejemplo, con el de microG para el
  Pixel 3a (`abl`, `xbl`, `modem`…). Idea: aceptarlos solo si esas partes tienen la misma suma que en el
  sistema oficial del mismo modelo, que el manifiesto de `payload.bin` ya publica.
- Instalar desde Renueva más proyectos (crDroid y /e/OS primero): estudiar sus pasos por modelo.
- Avisar cuando haya que añadir la rama de un Android nuevo de crDroid o Evolution X en `sistemas.rs`.
- Admitir modelos que necesitan `copy-partitions`; comprobar cuántos suma.
- Admitir Samsung, que usa otro método.
- Ofrecer las aplicaciones de Google antes del primer arranque.
- Ayuda con los controladores USB de Windows.
- Buscar un modelo por nombre sin conectarlo.
- Ejecutable para descargar, generado por GitHub (el local contiene rutas de este equipo), y luego
  instalador, firma y actualizaciones. Esperar a que «Aligerar» funcione en un celular real.

## Sin comprobar

- La descarga de un sistema completo (cerca de 1 GB); sí se probó reanudar un archivo pequeño.
- Un ZIP propio en un celular real.
- Todo lo que dependa de un celular real: controladores, tiempos y mensajes de cada fabricante.
- iPhone: la detección, el espacio y la copia de DCIM solo se probaron en simulación. Falta un
  iPhone real con libimobiledevice instalado, y confirmar la orden de `afcclient` para traer DCIM.

## Celulares de prueba

- **Galaxy A20 SM-A205U** (Estados Unidos): sin LineageOS oficial y, según reportes de usuarios, sin
  desbloqueo. Código `a20p`, Android 10. El 2026-12-27 se le aligeraron 6 aplicaciones y las animaciones.
  Es de Metro (TMK) y tiene su última versión, A205USQSDBWC2 (cargador 13). Se estudió pasarlo al Android 11
  del SM-A205U1 y **no se recomienda**: exige un Odin modificado, borra todo y no promete más velocidad.
  Si algún día se intenta, A205U1UESDCWC1 comparte cargador 13; las de cargador 14 impiden volver atrás.

## Decisiones

- La descarga va antes del desbloqueo: si falla, el celular sigue como estaba.
- La compatibilidad se consulta en la wiki de LineageOS, no en una lista propia.
- Otros sistemas salen de una lista cerrada de proyectos conocidos, no de una búsqueda abierta: cualquiera
  puede subir a GitHub un sistema con programas espía.
- Motorola y Xiaomi se desbloquean con su herramienta oficial; la app guía y comprueba.
- Código abierto con GPL-3.0 en `iBojanini20/renueva-android`. Los commits usan el correo oculto de GitHub.

## Diario

- **2026-12-28:** sección de iPhone (`core/apple.rs`): dentro de lo que permite Apple, detecta el
  iPhone, muestra modelo, iOS y espacio, y copia las fotos (DCIM) al computador por AFC. No instala
  otro sistema ni aligera iOS (imposibles). Con libimobiledevice; simulador y pruebas incluidos.
- **2026-12-28:** «Optimizar» ahora se enfoca en el núcleo del sistema (`ligero::NUCLEO`): mucho más rápido.
- **2026-12-28:** medido en el A20: «Optimizar» baja el arranque ~21 % (ver `docs/mediciones.md`). Pantalla de terminal en las operaciones largas.
- **2026-12-27:** idea, alcance y versión 0.1 con motor, interfaz, simulador y pruebas.
- **2026-12-27:** modo «Aligerar», reversible, para celulares que no admiten otro sistema.
- **2026-12-27:** proyecto publicado en GitHub; búsqueda de otros sistemas y uso de un ZIP propio.
- **2026-12-27:** «Aligerar» ahora también optimiza las aplicaciones (recompila) para acelerar el arranque.
