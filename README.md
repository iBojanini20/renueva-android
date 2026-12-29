# Renueva

App de Windows que le da vida nueva a un celular Android viejo: lo guía paso a paso para instalar
LineageOS u otro sistema, o para **aligerarlo** sin cambiarlo. Hecha con Rust y Tauri, toda en español.

> **Experimental.** «Aligerar», «Revisar cómo está» y «Llevar Renueva al celular» ya se probaron en un
> celular real (un Galaxy A20); la **instalación** de sistemas, por ahora, solo en el simulador. Instalar borra el celular y puede dejarlo inservible.
> Úsala bajo tu responsabilidad.

![Pantalla de inicio de Renueva](docs/inicio.png)

## Qué hace

1. **Conectar:** detecta el celular y su modelo por USB.
2. **Compatibilidad:** consulta las fichas oficiales de LineageOS.
3. **Revisión:** batería, versión de Android, modelo exacto, espacio y copia de archivos.
4. **Descarga:** baja el sistema y comprueba que esté íntegro, antes de borrar nada.
5. **Desbloqueo:** lo hace la app o guía con la herramienta oficial del fabricante.
6. **Instalación:** escribe el modo de recuperación y envía el sistema.

Además de LineageOS:

- **Instala LineageOS con microG**, que usa los mismos pasos.
- **Detecta otros sistemas** para el modelo conectado y enlaza su guía: /e/OS, crDroid, Evolution X,
  GrapheneOS y Ubuntu Touch.
- **Acepta un ZIP propio** en los modelos con instalación automática. Exige su suma SHA-256 y rechaza los
  que son para otro celular, están incompletos o cambian el cargador de arranque. No puede saber si un
  sistema es malicioso: usa solo los de alguien en quien confíes.

También puede **aligerar** un celular sin cambiarle el sistema, sirva o no para LineageOS: desactiva
aplicaciones de relleno, agiliza animaciones, vacía archivos temporales y optimiza el
núcleo del sistema (arranque, pantalla, teléfono…) para que vaya más ágil, con opción de deshacer.
Al terminar puedes **comprobar la mejora** con una prueba que mide el arranque de tus apps (ver
[mediciones reales en un Galaxy A20](docs/mediciones.md)).

**Revisar cómo está** da un semáforo del celular (parches de seguridad, Play Protect, batería, espacio, memoria
y sistema) y muestra las aplicaciones con permisos que usan los fraudes, como leer la pantalla o las
notificaciones. Solo lee: no puede saber si una aplicación es mala y no quita nada por su cuenta.

**Llevar Renueva al celular** instala por USB la app [Renueva Aligerar](android/README.md) y
[Shizuku](https://shizuku.rikka.app/), y lo enciende, para seguir aligerando sin el computador. Necesita
Android 8 o más nuevo, y hay que volver a encenderlo cada vez que el celular se reinicia.

También puedes **buscar tu celular por su nombre**, sin conectarlo, para saber si sirve.

Incluye una simulación para recorrer todo sin conectar un celular.

## Capturas

**Elige qué sistema instalar** — LineageOS, LineageOS con microG, u otro para tu modelo:

![Pantalla de compatibilidad con la lista de sistemas](docs/sistemas.png)

**Aligerar** — desactiva aplicaciones de relleno, agiliza y optimiza, todo reversible:

![Pantalla de aligerar](docs/aligerar.png)

**Revisa cómo está** — semáforo y aplicaciones con permisos peligrosos (celular simulado):

![Semáforo del celular y aplicaciones para revisar](docs/revisar.png)

**Llévala al celular** — para aligerar sin el computador:

![Pantalla para instalar la app en el celular](docs/llevar.png)

**Comprueba la mejora** — mide cuánto tardan en abrir tus apps principales:

![Prueba de velocidad](docs/prueba.png)

Mientras trabaja, la pantalla del celular imita un terminal:

![Descarga con la pantalla tipo terminal](docs/descarga.png)

## Ayuda a probarla

Cada modelo se comporta distinto y hacen falta pruebas. Si la usas, cuenta cómo te fue en **Issues**.
La [guía para colaborar](CONTRIBUTING.md) explica por dónde empezar.

## Usarla y desarrollarla

Descarga **Renueva.exe** desde la [última versión](https://github.com/iBojanini20/renueva-android/releases/latest) y ábrelo; necesita Windows 10 u 11 (con WebView2, que ya viene incluido). No está firmado, así que Windows puede avisar de que no lo conoce. Para compilarla tú mismo hacen falta Rust y las Build Tools de C++ de Microsoft; el recorrido automático usa además Node.

```powershell
cargo run -p renueva
cargo test
cargo build --release -p renueva --features custom-protocol
node pruebas/recorrido.mjs target/debug/renueva.exe target/fotos 9341
```

El ejecutable queda en `target/release/renueva.exe`.
Si el enlazador falla con `LNK1104`, la ruta de la carpeta es demasiado larga: define `CARGO_TARGET_DIR` con una más corta.

## Datos de terceros

Las fichas de modelos vienen de la [wiki de LineageOS](https://wiki.lineageos.org), publicada con licencia
[CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). `core/src/sargo.yml` es una copia sin cambios
de una de ellas y conserva esa licencia. `adb` y `fastboot` son de Google: la app los descarga de su
servidor cuando la persona acepta su licencia.

Renueva es un proyecto independiente, sin relación con LineageOS, Google ni los fabricantes.
Las marcas pertenecen a sus dueños.

## Licencia

[GPL-3.0](LICENSE), salvo lo indicado arriba. Se ofrece sin ninguna garantía.
