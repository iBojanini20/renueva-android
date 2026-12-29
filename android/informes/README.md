# Recibir los informes

[`receptor.gs`](receptor.gs) guarda una fila por celular en una hoja de Google. Es gratis y no necesita
servidor. Qué se envía: [PRIVACIDAD.md](PRIVACIDAD.md).

## Ponerlo en marcha (una vez)

1. Crea una hoja en blanco en Google (<https://sheets.new>). **Archivo → Importar → Subir**, elige
   `Informes Renueva Aligerar.xlsx` y **Reemplazar hoja de cálculo**. Luego abre **Extensiones → Apps Script**.
   (Si solo subes el Excel a Drive, no aparece Apps Script. Sin el Excel también funciona, pero no hay «Resumen».)
2. Borra lo que haya, pega `receptor.gs` y guarda.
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

Prueba sin Google: `node android/informes/prueba.mjs`.
