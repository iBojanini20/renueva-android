# Plan de Renueva

## Estado

Versión 0.1, **publicada en GitHub con ejecutable descargable**. Los 6 pasos funcionan en simulación; la
detección y «Aligerar» ya se usaron con un celular real. **Falta probar una instalación real.**
El 27 de diciembre de 2026, 155 de las 812 fichas de LineageOS permitían la instalación automática.

## Plan de la semana (desde el 28 de diciembre de 2026)

Lo que de verdad funciona hoy es «Aligerar»; la instalación falta probarla en un celular real. El plan
mejora primero lo seguro y prepara esa prueba real.

1. **(hoy) Ampliar «Aligerar»** — más paquetes de relleno en la lista cerrada (`ligero::APPS`), cada uno
   con su función, tomando UAD como referencia. Mantener «recomendada» (seguro) y «opcional» (tú decides).
2. **Asistente de controladores USB (Windows)** — comprobar si el celular se reconoce y guiar la
   instalación de los Google USB Drivers; en modo fastboot, explicar Zadig. Es la mayor fricción.
3. **Robustez ante interrupciones** — guías claras de recuperación si se corta un paso, y exportar el
   estado previo de «Aligerar» en un `.txt` legible, además del `.json`.
4. **Buscar el celular por modelo sin conectarlo** — que la persona sepa antes si su celular sirve y qué
   sistemas tiene.
5. **Traducir las instrucciones de botones** de cada modelo (llegan en inglés de la wiki).
6. **Preparar la prueba en hardware real** — elegir un celular compatible que se pueda arriesgar y una
   lista de comprobación del flujo completo (adb → fastboot → recovery → sideload). Es el objetivo.
7. **Multiplataforma y pulido** — evaluar Linux/macOS (adb/fastboot y rutas), mover `PLAN.md` a `docs/`,
   repasar la documentación y publicar la versión v0.2.0.

## Después

- ZIP propios que incluyen cargador y radio: hoy se rechazan. Pasa, por ejemplo, con el de microG para el
  Pixel 3a (`abl`, `xbl`, `modem`…). Idea: aceptarlos solo si esas partes tienen la misma suma que en el
  sistema oficial del mismo modelo, que el manifiesto de `payload.bin` ya publica.
- Instalar desde Renueva más proyectos (crDroid y /e/OS primero): estudiar sus pasos por modelo.
- Avisar cuando haya que añadir la rama de un Android nuevo de crDroid o Evolution X en `sistemas.rs`.
- Admitir modelos que necesitan `copy-partitions`; comprobar cuántos suma.
- Admitir Samsung, que usa otro método.
- Ofrecer las aplicaciones de Google antes del primer arranque.
- Instalador firmado y actualizaciones automáticas (hoy ya hay ejecutable descargable en Releases).
- Niveles de riesgo avanzados en «Aligerar» (estilo UAD), para quien quiera ir más allá de lo seguro.

## Sin comprobar

- La descarga de un sistema completo (cerca de 1 GB); sí se probó reanudar un archivo pequeño.
- Un ZIP propio en un celular real.
- La detección de una app espía de verdad.
- El puente en un celular sin Shizuku ni la app (en el A20 ya estaban), con Shizuku de Google Play y en Xiaomi.
- La lista de relleno en marcas que no sean Samsung, y la copia de WhatsApp con chats reales.
- Todo lo que dependa de un celular real: controladores, tiempos y mensajes de cada fabricante.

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

- **2026-12-29:** versión 0.2.0 preparada: número, README y notas en `docs/notas/`. Se publica al subir la etiqueta `v0.2.0`.
- **2026-12-29:** puente PC → celular: **«Llevar Renueva al celular»** instala Shizuku y Renueva Aligerar por USB, enciende Shizuku y abre la app. Probado en el A20: actualizó la app y encendió Shizuku en 17 segundos. La app Android pasa a la 0.3.0 con la misma lista de marcas que Windows. Su APK está publicado en la versión `aligerar-v0.3.0` y la descarga desde Renueva se comprobó.
- **2026-12-29:** app de Android «Renueva Aligerar» 0.2.2 (carpeta `android/`): APK firmado para repartir, informes de funcionamiento con permiso de la persona y arreglos en «Deshacer». El receptor ya funciona en una hoja de Google. Probada con Shizuku en un A20 (Android 10) y un S23 (Android 15); en el A20, vaciar cachés tardó 2 minutos y optimizar, 5; en el S23, optimizar tardó 2. Falta probarla con root, activando Shizuku por wifi y en otras marcas.
- **2026-12-29:** nueva pantalla **«Revisar cómo está»**: semáforo con parches, Play Protect, batería, espacio, memoria y sistema, y lista de apps con permisos que usan los fraudes (accesibilidad, notificaciones, administrador…), según de dónde vinieron. Solo lee y abre los ajustes del celular para que la persona decida. Los Samsung nuevos no informan el desgaste de la batería. Probada en el A20, con todos sus botones.
- **2026-12-29:** arreglos en «Aligerar» y en la copia, comprobados en el A20. «Apps que no usas» ya no ofrece las que trabajan sin abrirse (accesibilidad, relojes, VPN, administradores, widgets…), ni las recién instaladas, ni las ya desactivadas. La copia al computador incluye WhatsApp y las grabaciones. La prueba de velocidad no confunde `speed-profile` con el modo rápido y mide solo apps que se pueden abrir. Lista de relleno ampliada a Xiaomi, Motorola, Oppo/Realme, Vivo, Tecno/Infinix y Huawei, con UAD como referencia y **sin probar en esos celulares**.
- **2026-12-29:** «Aligerar» ahora ofrece **desactivar las apps tuyas sin usar en 3 o 6 meses** (lee las estadísticas de uso de Android). Reversible y anotado, nunca borra; solo apps de terceros (revalidadas al aplicar) y nunca el teclado ni el lanzador actuales. La hoja de recuperación y «Deshacer» las incluyen.
- **2026-12-29:** día 5 — instrucciones de botones de cada modelo **traducidas al español** (entrar en fastboot y en recuperación). Traductor propio por frases, sin servicios externos; cubre del todo ~87 % de los modelos y en el resto deja al menos las teclas en español. Se ven en el desbloqueo, la instalación y la nueva búsqueda por modelo.
- **2026-12-29:** día 4 — buscar el celular por su nombre, modelo o código **sin conectarlo**: dice si Renueva puede instalarle un sistema y qué otros proyectos existen. La lista de modelos sale del índice oficial de la wiki de LineageOS (no es una lista propia); se consulta sola, aunque falten adb y fastboot.
- **2026-12-28:** día 3 — hoja de recuperación de «Aligerar»: un `.txt` legible (junto al registro y exportable a Documentos) con los comandos adb para deshacerlo a mano, aunque Renueva no esté.
- **2026-12-28:** día 2 — asistente de controladores USB: diagnostica qué ve Windows (`Get-PnpDevice`) y guía con los controladores de Google, el Administrador de dispositivos y Zadig para fastboot.
- **2026-12-28:** plan de la semana en marcha; lista de «Aligerar» ampliada con más paquetes conocidos.
- **2026-12-28:** botón «Hacer prueba de velocidad» tras optimizar: mide el arranque de las apps del núcleo y confirma el modo rápido.
- **2026-12-28:** «Optimizar» ahora se enfoca en el núcleo del sistema (`ligero::NUCLEO`): mucho más rápido.
- **2026-12-28:** medido en el A20: «Optimizar» baja el arranque ~21 % (ver `docs/mediciones.md`). Pantalla de terminal en las operaciones largas.
- **2026-12-27:** idea, alcance y versión 0.1 con motor, interfaz, simulador y pruebas.
- **2026-12-27:** modo «Aligerar», reversible, para celulares que no admiten otro sistema.
- **2026-12-27:** proyecto publicado en GitHub; búsqueda de otros sistemas y uso de un ZIP propio.
- **2026-12-27:** «Aligerar» ahora también optimiza las aplicaciones (recompila) para acelerar el arranque.
