package com.renueva.aligerar.core

import rikka.shizuku.Shizuku
import rikka.shizuku.ShizukuRemoteProcess
import java.io.InputStream
import kotlin.concurrent.thread

/** Lo que devuelve un comando del sistema. */
data class Salida(val codigo: Int, val salida: String, val error: String) {
    val ok: Boolean get() = codigo == 0
}

/**
 * Quien ejecuta comandos de nivel adb en el propio celular. Hay dos formas: Shizuku (sin root) y
 * root (`su`), como alternativa. La app no construye comandos a mano con datos de fuera: solo usa
 * los paquetes de la lista cerrada y valores comprobados (ver [Aligerar]).
 */
interface Ejecutor {
    val nombre: String

    fun ejecutar(comando: String): Salida
}

/** Lee del todo un flujo sin bloquear al otro: evita que un comando con mucha salida se quede pegado. */
private fun leer(flujo: InputStream): String {
    val sb = StringBuilder()
    flujo.bufferedReader().use { r ->
        var linea = r.readLine()
        while (linea != null) {
            sb.append(linea).append('\n')
            linea = r.readLine()
        }
    }
    return sb.toString().trim()
}

/** Ejecuta con permisos de nivel adb a través de Shizuku. No necesita root ni PC. */
object EjecutorShizuku : Ejecutor {
    override val nombre: String = "Shizuku"

    // `Shizuku.newProcess` es parte de la API oficial pero está marcado como oculto; se llama por
    // reflexión, que es la forma documentada por el propio proyecto Shizuku.
    private val metodoNuevoProceso by lazy {
        Shizuku::class.java.getDeclaredMethod(
            "newProcess",
            Array<String>::class.java,
            Array<String>::class.java,
            String::class.java,
        ).apply { isAccessible = true }
    }

    override fun ejecutar(comando: String): Salida {
        val proceso = metodoNuevoProceso.invoke(
            null,
            arrayOf("sh", "-c", comando),
            null,
            null,
        ) as ShizukuRemoteProcess

        var salida = ""
        val hilo = thread { salida = leer(proceso.inputStream) }
        val error = leer(proceso.errorStream)
        hilo.join()
        val codigo = proceso.waitFor()
        return Salida(codigo, salida, error)
    }
}

/** Ejecuta con `su` cuando el celular tiene root. Es la alternativa a Shizuku. */
object EjecutorRoot : Ejecutor {
    override val nombre: String = "root"

    override fun ejecutar(comando: String): Salida {
        val proceso = ProcessBuilder("su", "-c", comando).start()
        var salida = ""
        val hilo = thread { salida = leer(proceso.inputStream) }
        val error = leer(proceso.errorStream)
        hilo.join()
        val codigo = proceso.waitFor()
        return Salida(codigo, salida, error)
    }
}
