# Plan de Renueva

## Estado

Versión 0.1: los 6 pasos funcionan en simulación. **Falta probarla con un celular real.**
El 27 de diciembre de 2026, 155 de las 812 fichas de LineageOS permitían la instalación automática.

## Siguiente

1. Probar «Aligerar» con el Galaxy A20 (SM-A205U) y comprobar que deshacer lo deja igual.
2. Conseguir un celular compatible y probar los pasos 1 a 4, que no borran nada.
3. Traducir las instrucciones de botones de cada modelo, que llegan en inglés.
4. Hacer la primera instalación completa en un celular que se pueda arriesgar.

## Después

- Admitir modelos que necesitan `copy-partitions`; comprobar cuántos suma.
- Admitir Samsung, que usa otro método.
- Ofrecer las aplicaciones de Google antes del primer arranque.
- Ayuda con los controladores USB de Windows.
- Buscar un modelo por nombre sin conectarlo.
- Ejecutable para descargar, generado por GitHub (el local contiene rutas de este equipo), y luego
  instalador, firma y actualizaciones. Esperar a que «Aligerar» funcione en un celular real.

## Sin comprobar

- La descarga de adb y fastboot desde Google dentro de la app.
- La descarga de un sistema completo (cerca de 1 GB); sí se probó reanudar un archivo pequeño.
- Todo lo que dependa de un celular real: controladores, tiempos y mensajes de cada fabricante.

## Celulares de prueba

- **Galaxy A20 SM-A205U** (Estados Unidos): sin LineageOS oficial y, según reportes de usuarios, sin
  desbloqueo. Solo sirve para probar la detección y «Aligerar».

## Decisiones

- La descarga va antes del desbloqueo: si falla, el celular sigue como estaba.
- La compatibilidad se consulta en la wiki de LineageOS, no en una lista propia.
- Motorola y Xiaomi se desbloquean con su herramienta oficial; la app guía y comprueba.
- Código abierto con GPL-3.0 en `iBojanini20/renueva-android`. Los commits usan el correo oculto de GitHub.

## Diario

- **2026-12-27:** idea, alcance y versión 0.1 con motor, interfaz, simulador y pruebas.
- **2026-12-27:** modo «Aligerar», reversible, para celulares que no admiten otro sistema.
