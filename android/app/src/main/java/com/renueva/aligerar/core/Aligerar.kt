package com.renueva.aligerar.core

/** Cuántas cosas salieron bien y mal en una acción, y el primer error si lo hubo. */
data class Resultado(val bien: Int, val mal: Int, val error: String? = null)

/**
 * El motor de «Aligerar» en el propio celular. Hace lo mismo que el modo Aligerar de la app de
 * Windows, pero sin PC: usa un [Ejecutor] (Shizuku o root) para los comandos de nivel adb.
 *
 * Reglas que no se relajan:
 *  - Solo desactiva y reactiva paquetes de la lista cerrada [APPS]; nunca borra nada.
 *  - Comprueba otra vez que el paquete no sea esencial antes de tocarlo ([esEsencial]).
 *  - Anota cada cambio en el [Registro] ANTES de hacerlo, para poder deshacerlo aunque se cierre la app.
 *  - Se cree a la lista del celular, no a la respuesta de cada orden.
 *  - No graba particiones ni toca el arranque: solo `pm` y `settings`.
 */
class Aligerar(
    private val ejecutor: Ejecutor,
    private val store: RegistroStore,
) {
    private fun paqueteSeguro(paquete: String): Boolean =
        paquete.isNotEmpty() && paquete.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '.' || it == '_' }

    private fun Salida.motivo(): String =
        (error.ifEmpty { salida }).lineSequence().firstOrNull { it.isNotBlank() }?.trim()?.take(160) ?: "código $codigo"

    private fun exigir(comando: String, aviso: String): String {
        val r = ejecutor.ejecutar(comando)
        check(r.ok) { "$aviso (${r.motivo()})" }
        return r.salida
    }

    // ---- Lectura del estado del celular ----

    private fun lista(filtro: String): Set<String> =
        paquetes(exigir("pm list packages $filtro --user 0", "No se pudo leer la lista de aplicaciones."))

    fun activas(): Set<String> = lista("-e")

    fun desactivadasEnSistema(): Set<String> = lista("-d")

    private fun escalaActual(clave: String): String? =
        escala(exigir("settings get global $clave", "No se pudieron leer las animaciones.")).getOrThrow()

    /** ¿Van las tres animaciones a media velocidad o menos? */
    fun animacionesRapidas(): Boolean =
        ANIMACIONES.all { (escalaActual(it)?.toFloat() ?: 1f) <= 0.5f }

    fun memoriaBytes(): Long? = memoria(ejecutor.ejecutar("cat /proc/meminfo").salida)

    fun espacioData(): Espacio? = espacio(ejecutor.ejecutar("df -k /data").salida)

    // ---- Desactivar y restaurar aplicaciones ----

    /** Desactiva las elegidas. Si una sola no está en la lista segura, no cambia nada. */
    fun desactivar(elegidas: List<String>, log: (String) -> Unit = {}): Resultado {
        require(elegidas.all { app(it) != null && !esEsencial(it) && paqueteSeguro(it) }) {
            "Una de las aplicaciones no está en la lista segura. No se cambió nada."
        }
        val registro = store.cargar()
        val activas = activas()
        // Lo que ya estaba desactivado no es cosa nuestra: tampoco se reactivará al deshacer.
        val aplicar = elegidas.filter { it in activas }
        var error: String? = null
        for (paquete in aplicar) {
            registro.desactivadas.add(paquete)
            store.guardar(registro) // Anota ANTES de actuar.
            log("Desactivando ${app(paquete)!!.nombre}…")
            val r = ejecutor.ejecutar("pm disable-user --user 0 $paquete")
            if (!r.ok) error = error ?: r.motivo()
        }
        val quedaron = desactivadasEnSistema()
        val fallidas = aplicar.filter { it !in quedaron }
        registro.desactivadas.removeAll(fallidas.toSet())
        store.guardar(registro)
        fallidas.forEach { log("No se pudo desactivar ${app(it)!!.nombre}.") }
        log("Desactivadas: ${aplicar.size - fallidas.size} de ${aplicar.size}.")
        return Resultado(aplicar.size - fallidas.size, fallidas.size, error)
    }

    /** Vuelve a activar aplicaciones de la lista. Lo que falle sigue anotado para reintentar. */
    fun restaurar(elegidas: List<String>, log: (String) -> Unit = {}): Resultado {
        // El registro es un archivo y pudo cambiar: solo se usa lo que está en la lista segura.
        val seguras = elegidas.filter { app(it) != null && paqueteSeguro(it) }
        if (seguras.isEmpty()) return Resultado(0, 0)
        val registro = store.cargar()
        var error: String? = null
        for (paquete in seguras) {
            log("Reactivando ${app(paquete)!!.nombre}…")
            val r = ejecutor.ejecutar("pm enable --user 0 $paquete")
            if (!r.ok) error = error ?: r.motivo()
        }
        val siguen = desactivadasEnSistema()
        val fallidas = seguras.filter { it in siguen }
        registro.desactivadas.removeAll((seguras - fallidas.toSet()).toSet())
        store.guardar(registro)
        fallidas.forEach { log("No se pudo reactivar ${app(it)!!.nombre}.") }
        log("Reactivadas: ${seguras.size - fallidas.size} de ${seguras.size}.")
        return Resultado(seguras.size - fallidas.size, fallidas.size, error)
    }

    // ---- Animaciones ----

    /** Pone las tres animaciones a la mitad, guardando antes el valor anterior de cada una. */
    fun acelerarAnimaciones(log: (String) -> Unit = {}): Resultado {
        val registro = store.cargar()
        var bien = 0
        var error: String? = null
        for (clave in ANIMACIONES) {
            val actual = escalaActual(clave)
            // Solo la primera vez, para no perder el valor original.
            if (clave !in registro.animaciones) registro.animaciones[clave] = actual
            store.guardar(registro)
            val r = ejecutor.ejecutar("settings put global $clave $ANIMACION_RAPIDA")
            if (r.ok) bien++ else error = error ?: r.motivo()
        }
        log(if (bien == ANIMACIONES.size) "Animaciones a media velocidad." else "No se pudieron cambiar todas las animaciones.")
        return Resultado(bien, ANIMACIONES.size - bien, error)
    }

    /**
     * Devuelve las animaciones al valor anotado. Si estaban rápidas sin que esta app las cambiara
     * (por ejemplo, desde el PC), las deja en el valor normal de Android.
     */
    fun animacionesNormales(log: (String) -> Unit = {}): Resultado {
        val registro = store.cargar()
        if (registro.animaciones.isNotEmpty()) return restaurarAnimaciones(log)
        var bien = 0
        var error: String? = null
        for (clave in ANIMACIONES) {
            val r = ejecutor.ejecutar("settings put global $clave 1")
            if (r.ok) bien++ else error = error ?: r.motivo()
        }
        log(if (bien == ANIMACIONES.size) "Animaciones a velocidad normal." else "No se pudieron cambiar todas las animaciones.")
        return Resultado(bien, ANIMACIONES.size - bien, error)
    }

    fun restaurarAnimaciones(log: (String) -> Unit = {}): Resultado {
        val registro = store.cargar()
        val anotadas = registro.animaciones.filterKeys { it in ANIMACIONES }
        var bien = 0
        var error: String? = null
        for ((clave, anotado) in anotadas) {
            val anterior = anotado?.let { escala(it).getOrNull() }
            val r = ejecutor.ejecutar(
                if (anterior == null) "settings delete global $clave" else "settings put global $clave $anterior",
            )
            if (r.ok) {
                bien++
                registro.animaciones.remove(clave)
                store.guardar(registro)
            } else {
                error = error ?: r.motivo()
            }
        }
        if (anotadas.isNotEmpty()) {
            log(if (bien == anotadas.size) "Animaciones como estaban." else "Quedaron animaciones por restaurar; vuelve a intentarlo.")
        }
        return Resultado(bien, anotadas.size - bien, error)
    }

    /** Deshace todo lo que esta app cambió. Lo que no se pueda queda anotado para reintentar. */
    fun deshacer(log: (String) -> Unit = {}): Resultado {
        val a = restaurar(store.cargar().desactivadas.toList(), log)
        val b = restaurarAnimaciones(log)
        val r = Resultado(a.bien + b.bien, a.mal + b.mal, a.error ?: b.error)
        log(if (r.mal == 0) "Todo como estaba." else "Quedaron cambios por deshacer; vuelve a intentarlo.")
        return r
    }

    // ---- Vaciar cachés y optimizar (no se anotan: no desactivan nada) ----

    /** Vacía los archivos temporales de las aplicaciones. */
    fun vaciarCaches(log: (String) -> Unit = {}): Resultado {
        log("Vaciando archivos temporales… Puede tardar unos minutos.")
        val antes = espacioData()
        val r = ejecutor.ejecutar("pm trim-caches 999999999999")
        if (!r.ok) {
            log("No se pudo: ${r.motivo()}")
            return Resultado(0, 1, r.motivo())
        }
        val libres = ((espacioData()?.libre ?: 0) - (antes?.libre ?: 0)).coerceAtLeast(0)
        log("Listo. Espacio recuperado: ${libres / 1_000_000} MB.")
        return Resultado(1, 0)
    }

    /**
     * Recompila con `pm compile -m speed` SOLO el núcleo del sistema ([NUCLEO]) que esté activo. No
     * desactiva ni borra nada; por eso tampoco se anota.
     */
    fun optimizarNucleo(log: (String) -> Unit = {}): Resultado {
        val nucleo = activas().filter { esNucleo(it) && paqueteSeguro(it) }
        var bien = 0
        var error: String? = null
        nucleo.forEachIndexed { i, paquete ->
            log("(${i + 1} de ${nucleo.size}) $paquete")
            val r = ejecutor.ejecutar("pm compile -m speed -f $paquete")
            if (r.ok && !r.salida.contains("Failure")) bien++ else error = error ?: r.motivo()
        }
        log("Optimizadas $bien de ${nucleo.size} partes del sistema.")
        return Resultado(bien, nucleo.size - bien, error)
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

/** Espacio del almacenamiento de datos, en bytes. */
data class Espacio(val total: Long, val libre: Long)
