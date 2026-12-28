package com.renueva.aligerar.core

/**
 * El motor de «Aligerar» en el propio celular. Hace lo mismo que el modo Aligerar de la app de
 * Windows, pero sin PC: usa un [Ejecutor] (Shizuku o root) para los comandos de nivel adb.
 *
 * Reglas que no se relajan:
 *  - Solo desactiva paquetes de la lista cerrada [APPS]; nunca borra nada.
 *  - Comprueba otra vez que el paquete no sea esencial antes de tocarlo ([esEsencial]).
 *  - Anota cada cambio en el [Registro] ANTES de hacerlo, para poder deshacerlo aunque se cierre la app.
 *  - No graba particiones ni toca el arranque: solo `pm` y `settings`.
 */
class Aligerar(
    private val ejecutor: Ejecutor,
    private val store: RegistroStore,
) {
    /** Solo deja pasar nombres de paquete con letras, números, punto y guion bajo. */
    private fun paqueteSeguro(paquete: String): Boolean =
        paquete.isNotEmpty() && paquete.all { it.isLetterOrDigit() || it == '.' || it == '_' }

    // ---- Lectura del estado del celular ----

    /** Paquetes instalados para el usuario principal. */
    fun instaladas(): Set<String> =
        paquetes(ejecutor.ejecutar("pm list packages").salida)

    /** Paquetes ya desactivados. */
    fun desactivadasEnSistema(): Set<String> =
        paquetes(ejecutor.ejecutar("pm list packages -d").salida)

    /** ¿Están las animaciones ya a media velocidad? */
    fun animacionesRapidas(): Boolean =
        ANIMACIONES.all { clave ->
            escala(ejecutor.ejecutar("settings get global $clave").salida).getOrNull() == ANIMACION_RAPIDA
        }

    fun memoriaBytes(): Long? =
        memoria(ejecutor.ejecutar("cat /proc/meminfo").salida)

    fun espacioData(): Espacio? =
        espacio(ejecutor.ejecutar("df -k /data").salida)

    // ---- Desactivar y restaurar aplicaciones ----

    /**
     * Desactiva un paquete de la lista. Devuelve `true` si quedó desactivado.
     * Se niega si el paquete no está en [APPS] o si [esEsencial] lo marca.
     */
    fun desactivar(paquete: String, log: (String) -> Unit = {}): Boolean {
        if (app(paquete) == null || esEsencial(paquete) || !paqueteSeguro(paquete)) {
            log("Rechazado (no está en la lista o es esencial): $paquete")
            return false
        }
        // Anota ANTES de actuar.
        val registro = store.cargar()
        registro.desactivadas.add(paquete)
        store.guardar(registro)

        log("Desactivando $paquete…")
        val r = ejecutor.ejecutar("pm disable-user --user 0 $paquete")
        if (!r.ok) {
            // No se pudo: deshaz la anotación para que el registro siga siendo fiel.
            registro.desactivadas.remove(paquete)
            store.guardar(registro)
            log("  no se pudo: ${r.error.ifEmpty { "código ${r.codigo}" }}")
            return false
        }
        log("  hecho.")
        return true
    }

    /** Vuelve a activar un paquete que la app había desactivado. */
    fun restaurar(paquete: String, log: (String) -> Unit = {}): Boolean {
        if (!paqueteSeguro(paquete)) return false
        log("Reactivando $paquete…")
        val r = ejecutor.ejecutar("pm enable $paquete")
        val registro = store.cargar()
        registro.desactivadas.remove(paquete)
        store.guardar(registro)
        if (!r.ok) {
            log("  aviso: ${r.error.ifEmpty { "código ${r.codigo}" }}")
            return false
        }
        log("  hecho.")
        return true
    }

    // ---- Animaciones ----

    /** Pone las tres animaciones a la mitad, guardando antes el valor anterior de cada una. */
    fun acelerarAnimaciones(log: (String) -> Unit = {}): Boolean {
        val registro = store.cargar()
        for (clave in ANIMACIONES) {
            val actual = escala(ejecutor.ejecutar("settings get global $clave").salida).getOrNull()
            // Guarda el valor anterior solo la primera vez, para no perder el original.
            if (!registro.animaciones.containsKey(clave)) {
                registro.animaciones[clave] = actual
            }
        }
        store.guardar(registro) // Anota ANTES de cambiar.

        var ok = true
        for (clave in ANIMACIONES) {
            log("Acelerando $clave…")
            val r = ejecutor.ejecutar("settings put global $clave $ANIMACION_RAPIDA")
            if (!r.ok) {
                ok = false
                log("  no se pudo: ${r.error.ifEmpty { "código ${r.codigo}" }}")
            }
        }
        if (ok) log("Animaciones a media velocidad.")
        return ok
    }

    /** Devuelve las animaciones al valor que tenían antes. */
    fun restaurarAnimaciones(log: (String) -> Unit = {}): Boolean {
        val registro = store.cargar()
        if (registro.animaciones.isEmpty()) return true
        var ok = true
        for ((clave, anterior) in registro.animaciones) {
            if (anterior == null) {
                log("Quitando el valor de $clave…")
                if (!ejecutor.ejecutar("settings delete global $clave").ok) ok = false
            } else {
                log("Devolviendo $clave a $anterior…")
                if (!ejecutor.ejecutar("settings put global $clave $anterior").ok) ok = false
            }
        }
        registro.animaciones.clear()
        store.guardar(registro)
        if (ok) log("Animaciones como estaban.")
        return ok
    }

    // ---- Vaciar cachés y optimizar (no se anotan: no borran ni desactivan nada) ----

    /** Vacía cachés de las aplicaciones. No se anota porque no hay nada que deshacer. */
    fun vaciarCaches(log: (String) -> Unit = {}): Boolean {
        log("Vaciando cachés…")
        // Un número enorme pide liberar todo lo posible.
        val r = ejecutor.ejecutar("pm trim-caches 9999999999999")
        if (r.ok) log("  hecho.") else log("  aviso: ${r.error.ifEmpty { "código ${r.codigo}" }}")
        return r.ok
    }

    /**
     * Recompila con `pm compile -m speed` SOLO el núcleo del sistema ([NUCLEO]). No desactiva ni
     * borra nada; por eso tampoco se anota. Hace que el arranque y el uso diario vayan más ligeros.
     */
    fun optimizarNucleo(log: (String) -> Unit = {}): Int {
        val nucleo = instaladas().filter { esNucleo(it) && paqueteSeguro(it) }
        log("Optimizando ${nucleo.size} partes del sistema…")
        var hechas = 0
        for (paquete in nucleo) {
            log("  $paquete…")
            if (ejecutor.ejecutar("pm compile -m speed -f $paquete").ok) hechas++
        }
        log("Optimizadas $hechas de ${nucleo.size}.")
        return hechas
    }
}

// ---- Lectura de memoria y espacio (igual que en la app de Windows) ----

/** Lee `df -k /data`: … bloques, usados, disponibles, porcentaje, ruta. */
fun espacio(df: String): Espacio? {
    val campos = df.lineSequence().drop(1).flatMap { it.trim().split(Regex("\\s+")).asSequence() }.toList()
    val i = campos.indexOfFirst { it.endsWith("%") }
    if (i < 0) return null
    fun kb(n: Int): Long? = campos.getOrNull(i - n)?.toLongOrNull()
    val total = kb(3) ?: return null
    val libre = kb(1) ?: return null
    return Espacio(total * 1024, libre * 1024)
}

/** Lee `MemTotal` de `/proc/meminfo`, en bytes. */
fun memoria(meminfo: String): Long? {
    val kb = meminfo.lineSequence()
        .firstOrNull { it.startsWith("MemTotal:") }
        ?.removePrefix("MemTotal:")?.trim()
        ?.split(Regex("\\s+"))?.firstOrNull()
        ?.toLongOrNull() ?: return null
    return kb * 1024
}

/** Memoria y espacio del almacenamiento de datos, en bytes. */
data class Espacio(val total: Long, val libre: Long)
