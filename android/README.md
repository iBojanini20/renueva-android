# Renueva Aligerar (app de Android)

Versión móvil del modo **«Aligerar»** de Renueva: deja más ligero el **mismo celular** donde corre,
**sin PC**. Usa [Shizuku](https://shizuku.rikka.app/) para ejecutar comandos de nivel adb sin root
(con root como alternativa opcional).

Esta carpeta `android/` es un proyecto independiente. **No** instala sistemas (eso necesita el PC y
está en la app de Windows, en `core/`, `app/` y `ui/`). Aquí solo se aligera.

## Qué hace, todo reversible

- **Desactivar aplicaciones de relleno** de una lista cerrada, con `pm disable-user --user 0 <pkg>`.
  Nunca borra; se reactivan con `pm enable`.
- **Acelerar animaciones** (`settings put global window_animation_scale 0.5`, etc.), guardando antes
  el valor anterior de cada una.
- **Vaciar cachés** (`pm trim-caches`).
- **Optimizar el sistema**: `pm compile -m speed -f <pkg>` **solo** sobre el núcleo del sistema.
- **Deshacer**: un registro en JSON anota cada cambio **antes** de hacerlo, así se puede deshacer
  aunque se cierre la app o se apague el celular.

## Reglas de seguridad (igual que en `CLAUDE.md` del repositorio)

- Lista **cerrada** de paquetes, traducida de [`core/src/ligero.rs`](../core/src/ligero.rs)
  (`APPS` y `NUCLEO`). Ver [`core/Catalogo.kt`](app/src/main/java/com/renueva/aligerar/core/Catalogo.kt).
- **Nunca** se desactiva un paquete fuera de esa lista ni uno esencial (interfaz del sistema,
  teléfono, mensajes, contactos, pantalla de inicio, teclado, ajustes, Knox…). Hay una segunda
  comprobación (`esEsencial`) antes de actuar.
- **Nunca se borra nada** y no se graba ninguna partición del sistema: solo se usan `pm` y `settings`.
- No se tocan bloqueos de cuenta de Google, de robo ni de operador.
- «Optimizar» y «Vaciar cachés» no desactivan ni borran nada; por eso, como en la app de Windows,
  **no se anotan** para deshacer.

## Cómo se organiza

```
android/
  app/src/main/java/com/renueva/aligerar/
    core/
      Catalogo.kt      Lista cerrada APPS y NUCLEO, y lectura de memoria/espacio/escalas.
      Ejecutor.kt      Ejecuta comandos vía Shizuku o root.
      ShizukuEstado.kt Saber si Shizuku está instalado/activo/con permiso; pedir permiso.
      Registro.kt      Guarda en JSON lo cambiado, antes de cada cambio (para deshacer).
      Informe.kt       Informes de funcionamiento, solo con permiso de la persona.
      Aligerar.kt      El motor: desactivar, restaurar, animaciones, cachés, optimizar núcleo.
    ui/                Pantalla en Jetpack Compose, en español sencillo.
    MainActivity.kt    Escucha a Shizuku y muestra la pantalla.
  app/src/test/...     Pruebas (las mismas comprobaciones que el motor de Windows).
```

## Cadena de herramientas (por qué JDK 11 / AGP 7.4)

El proyecto está fijado a **AGP 7.4.2, Gradle 7.6.4, Kotlin 1.9.24** y compila con **JDK 11**.
En el equipo donde se desarrolla, JDK 17 falló al arrancar Gradle con *«Unable to establish loopback
connection»*: no puede crear su socket AF_UNIX en la carpeta temporal de siempre. No es un bloqueo general:
con `-Djdk.net.unixdomain.tmpdir` en una carpeta fuera de `AppData` sí funciona. No se ha probado Gradle así.

Si quieres, puedes subir a JDK 17 + AGP 8 sin tocar el código
(solo las versiones en `gradle/libs.versions.toml`, `gradle/wrapper/gradle-wrapper.properties` y
`jvmTarget`).

## Cómo compilar

Hace falta el **Android SDK** (API 34, build-tools 34.0.0, platform-tools) y un **JDK 11**.

1. Con Android Studio: *Open* esta carpeta `android/`, y en *Settings → Build Tools → Gradle*
   elige una **Gradle JDK 11**. Sincroniza y pulsa *Run*.
2. En terminal (define `JAVA_HOME` a tu JDK 11 y `ANDROID_HOME` al SDK):

   ```bash
   ./gradlew assembleDebug        # genera app/build/outputs/apk/debug/app-debug.apk
   ./gradlew testDebugUnitTest    # corre las pruebas de JVM
   ```

### Instalar el entorno desde cero (sin Android Studio)

- Un **JDK 11** (p. ej. Temurin 11).
- El **command-line tools** del SDK; define `ANDROID_HOME` y acepta las licencias:
  ```bash
  sdkmanager "platform-tools" "platforms;android-34" "build-tools;34.0.0"
  sdkmanager --licenses
  ```
- Crea `local.properties` con la ruta del SDK, por ejemplo:
  ```
  sdk.dir=C:/ruta/al/sdk
  ```
- El `gradle-wrapper.jar` ya está incluido, así que `./gradlew assembleDebug` funciona directamente.

> **Estado:** compila y las pruebas pasan sobre JDK 11 / AGP 7.4.2 / Gradle 7.6.4
> (`assembleRelease` + `testDebugUnitTest`, 17 pruebas en verde). El 2026-12-29 se probó con Shizuku en un Galaxy A20 (Android 10) y un Galaxy S23 (Android 15).

## Cómo se usa en el celular

1. Instala **Shizuku** (Google Play o F-Droid) y actívalo:
   - **Sin root:** con *Depuración inalámbrica* (Opciones de desarrollo, Android 11+) o conectándolo
     al PC y pulsando «Llevar Renueva al celular» en Renueva, que también instala las dos apps.
     Se apaga al reiniciar el celular: hay que repetirlo.
   - **Con root:** Shizuku se inicia con un toque.
2. Abre **Renueva Aligerar** y, cuando lo pida, concédele el permiso en la ventana de Shizuku.
   (Si tu celular tiene root, puedes activar «Usar root» y saltarte Shizuku.)
3. Marca las aplicaciones de relleno que quieras desactivar, o usa las mejoras rápidas. Todo queda
   anotado y se puede deshacer desde el botón **«Deshacer los cambios»**.

## Repartir la app e informes

- **APK firmado:** en `local.properties`, `firma=` apunta a un `.properties` con `storeFile`, `storePassword`,
  `keyAlias` y `keyPassword`. Luego `./gradlew assembleRelease`. La firma nunca va en el repositorio; si se
  pierde, no se podrán publicar actualizaciones que se instalen encima.
- **Informes:** la app puede contar si funciona en cada celular, solo si la persona acepta. Cómo recibirlos:
  [informes/README.md](informes/README.md). Qué se envía: [informes/PRIVACIDAD.md](informes/PRIVACIDAD.md).
- El registro para deshacer se pierde al desinstalar: primero «Deshacer los cambios».

## Licencia

GPL-3.0, igual que el resto del proyecto Renueva.
