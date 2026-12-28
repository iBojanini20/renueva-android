# Medición: «Optimizar las aplicaciones»

Prueba hecha el **28 de diciembre de 2026** en un **Samsung Galaxy A20 (SM-A205U)**, Android 10, 3 GB de
memoria. El celular no admite otro sistema, así que es un buen caso para medir solo el efecto de aligerar.

## Qué se midió

El tiempo de **arranque en frío** de seis aplicaciones (`TotalTime` de `am start -W`, en milisegundos;
menos es mejor), en dos estados:

- **Sin optimizar:** las aplicaciones compiladas con `pm compile -m verify` (como recién instaladas).
- **Optimizadas:** con `pm compile -m speed`, que es justo lo que hace «Aligerar».

Cada tiempo es el **mejor de tres arranques**, para reducir el ruido.

| Aplicación   | Sin optimizar | Optimizada | Mejora |
|--------------|--------------:|-----------:|-------:|
| Ajustes      |        314 ms |     297 ms |    5 % |
| Calculadora  |        436 ms |     410 ms |    6 % |
| Galería      |        364 ms |     323 ms |   11 % |
| Teléfono     |        862 ms |     648 ms |   25 % |
| Mis archivos |        573 ms |     422 ms |   26 % |
| Cámara       |       1030 ms |     713 ms |   31 % |

**En conjunto, el arranque bajó un ~21 %** (de 3,58 s a 2,81 s sumando las seis).

## Qué significa

- Las aplicaciones **pesadas** (Cámara, Teléfono, Mis archivos) son las que más mejoran.
- Las **ligeras** (Ajustes, Calculadora) casi no cambian: ya arrancaban rápido.
- No cambia la memoria ni el procesador; solo arrancan más rápido. No hace milagros, pero se nota.

## Cómo reproducirlo

Con el celular conectado y la depuración USB activada, por cada aplicación:

```sh
adb shell pm compile -m verify -f <paquete>   # estado "sin optimizar"
adb shell am force-stop <paquete>; adb shell am start -W -S -n <paquete>/<actividad>
adb shell pm compile -m speed  -f <paquete>   # lo que hace "Aligerar"
adb shell am force-stop <paquete>; adb shell am start -W -S -n <paquete>/<actividad>
```

Es una medición **aproximada**: pocas aplicaciones, cachés tibias y variación normal entre arranques.
Los números exactos dependen del modelo y de lo que tenga instalado.

> La medición de arriba es de seis apps para mostrar el efecto de `-m speed`. La versión que se instala
> optimiza solo el **núcleo del sistema** (ver `ligero::NUCLEO`), para que sea rápida.
