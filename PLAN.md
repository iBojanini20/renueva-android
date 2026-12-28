# Plan de Renueva

## Estado

Versión 0.1: los 6 pasos funcionan en simulación. **Falta probarla con un celular real.**
El 27 de diciembre de 2026, 155 de las 812 fichas de LineageOS permitían la instalación automática.

## Siguiente

1. Conseguir el modelo exacto de los celulares de prueba y mirar si son compatibles.
2. Probar con uno de ellos solo los pasos 1 a 4, que no borran nada.
3. Traducir las instrucciones de botones de cada modelo, que llegan en inglés.
4. Hacer la primera instalación completa en un celular que se pueda arriesgar.

## Después

- Admitir modelos que necesitan `copy-partitions`; comprobar cuántos suma.
- Admitir Samsung, que usa otro método.
- Ofrecer las aplicaciones de Google antes del primer arranque.
- Ayuda con los controladores USB de Windows.
- Buscar un modelo por nombre sin conectarlo.
- Instalador, firma del ejecutable y actualizaciones.

## Sin comprobar

- La descarga de adb y fastboot desde Google dentro de la app.
- La descarga de un sistema completo (cerca de 1 GB); sí se probó reanudar un archivo pequeño.
- Todo lo que dependa de un celular real: controladores, tiempos y mensajes de cada fabricante.

## Decisiones

- La descarga va antes del desbloqueo: si falla, el celular sigue como estaba.
- La compatibilidad se consulta en la wiki de LineageOS, no en una lista propia.
- Motorola y Xiaomi se desbloquean con su herramienta oficial; la app guía y comprueba.

## Diario

- **2026-12-27:** idea, alcance y versión 0.1 con motor, interfaz, simulador y pruebas.
