# Cómo ayudar

No hace falta saber programar. Lo que más sirve ahora es probar Renueva con celulares distintos.

## Probar un celular

1. Empieza por la simulación, que no necesita ningún celular.
2. Con uno real, prueba primero la detección, la compatibilidad y «Aligerar».
3. Cuéntalo en **Issues → New issue → Probé un celular**, aunque no haya funcionado.

Instalar un sistema borra el celular y puede dejarlo inservible. Hazlo solo con uno tuyo que puedas perder.
No publiques el IMEI, el número de serie ni datos de tus cuentas.

## Cambiar el código

Abre primero un issue si el cambio es grande. Antes de enviar un pull request ejecuta `cargo test`.
La interfaz y los mensajes van en español sencillo.

No se aceptan cambios que:

- quiten o rodeen una comprobación de seguridad;
- sirvan para saltarse bloqueos de cuenta, de robo o de operador;
- escriban en el celular sin una prueba con el simulador;
- añadan una aplicación a la lista de «Aligerar» sin explicar qué hace y qué depende de ella.

Las reglas completas están en [CLAUDE.md](CLAUDE.md). Al colaborar aceptas que tu aporte se publique
con la licencia GPL-3.0 del proyecto.
