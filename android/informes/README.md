# Recibir los informes

[`receptor.gs`](receptor.gs) guarda una fila por celular en una hoja de Google. Es gratis y no necesita
servidor. Qué se envía: [PRIVACIDAD.md](PRIVACIDAD.md).

## Ponerlo en marcha (una vez)

1. Crea una hoja en blanco en <https://sheets.new> y abre **Extensiones → Apps Script**. También sirve un proyecto
   aparte de <https://script.google.com>: pon entonces el id de la hoja en `LIBRO`.
2. Borra lo que haya, pega `receptor.gs`, guarda y ejecuta `preparar` una vez: pide el permiso de Google y crea las
   pestañas «Resumen» y «Celulares». (El Excel de esta carpeta es ese mismo formato, por si se quiere ver sin Google.)
3. **Implementar → Nueva implementación → Aplicación web**. «Ejecutar como»: *Yo*. «Quién tiene acceso»:
   *Cualquier usuario*. Google pedirá permiso para que el código use la hoja.
4. Copia la dirección que termina en `/exec` y añádela a `android/local.properties`:

   ```
   informes.url=https://script.google.com/macros/s/…/exec
   ```
5. Sube `versionCode` y compila de nuevo. **Solo los APK compilados con esa línea envían informes.**

La hoja sigue siendo privada: «Cualquier usuario» solo permite *mandar* informes, no leerlos. La dirección se
puede sacar del APK, así que alguien podría mandar datos falsos; el receptor revisa el formato y tiene un tope.
Si cambias el código, usa **Gestionar implementaciones → Editar → Nueva versión** para conservar la dirección.

## Cómo leerla

- `permiso` en `no_instalado`, `no_activo` o `sin_permiso`: la persona no llegó a poder usar la app.
- `optimizar 3 / 1`: salió bien 3 veces y mal 1; el motivo está en `último error`.
- `último informe` antiguo: ya no la abre, no tiene internet o dejó de enviar.

Prueba sin Google: `node android/informes/prueba.mjs`. Con el receptor real: `RENUEVA_INFORMES=1 ./gradlew testDebugUnitTest`
manda un informe inventado y lo borra. La dirección y el id de la hoja no se guardan en el repositorio.
