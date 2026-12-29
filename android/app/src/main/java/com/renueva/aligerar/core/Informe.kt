package com.renueva.aligerar.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID

/** Cuántas veces salió bien y mal una acción en este celular. */
@Serializable
data class Conteo(val bien: Int = 0, val mal: Int = 0)

/**
 * Lo ÚNICO que sale del celular, y solo si la persona dijo que sí. No lleva número de serie, cuentas,
 * teléfono, ubicación ni la lista de aplicaciones instaladas. `id` es un número al azar.
 * Si añades un campo, súmalo también al texto de la pantalla y a `informes/PRIVACIDAD.md`.
 */
@Serializable
data class Informe(
    val id: String,
    val app: String,
    val marca: String,
    val modelo: String,
    val android: String,
    /** `shizuku`, `root` o en qué punto se quedó: `no_instalado`, `no_activo`, `sin_permiso`. */
    val permiso: String,
    val memoriaMb: Long? = null,
    val libreMb: Long? = null,
    val acciones: Map<String, Conteo> = emptyMap(),
    /** Solo las de la lista cerrada que desactivó esta app. */
    val desactivadas: List<String> = emptyList(),
    val ultimoError: String? = null,
)

/** Lo que se recuerda en el celular para los informes. */
@Serializable
data class EstadoInformes(
    val id: String = UUID.randomUUID().toString(),
    /** `null`: todavía no se ha preguntado. Mientras no sea `true`, no se envía nada. */
    val acepta: Boolean? = null,
    val acciones: Map<String, Conteo> = emptyMap(),
    val ultimoError: String? = null,
    val ultimoEnvio: Long = 0,
) {
    fun con(accion: String, bien: Boolean, error: String?): EstadoInformes {
        val c = acciones[accion] ?: Conteo()
        return copy(
            acciones = acciones + (accion to if (bien) c.copy(bien = c.bien + 1) else c.copy(mal = c.mal + 1)),
            ultimoError = if (bien) ultimoError else "$accion: ${error ?: "sin detalle"}".take(200),
        )
    }
}

private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = true }
private val JSON_LEGIBLE = Json { prettyPrint = true; encodeDefaults = true }

fun Informe.json(): String = JSON.encodeToString(this)

fun Informe.legible(): String = JSON_LEGIBLE.encodeToString(this)

class InformesStore(carpeta: File) {
    private val archivo = File(carpeta, "informes.json")

    @Synchronized
    fun cargar(): EstadoInformes =
        // Si se daña, se empieza de cero y se vuelve a preguntar: nunca se da por aceptado.
        runCatching { JSON.decodeFromString<EstadoInformes>(archivo.readText()) }
            .getOrElse { EstadoInformes().also(::guardar) }

    @Synchronized
    fun guardar(e: EstadoInformes) = guardarEntero(archivo, JSON.encodeToString(e))

    @Synchronized
    fun cambiar(f: (EstadoInformes) -> EstadoInformes): EstadoInformes = f(cargar()).also(::guardar)
}

/** Envía por HTTPS al receptor de `android/informes/`. Devuelve si el receptor confirmó. */
class Enviador(private val url: String) {
    val configurado: Boolean get() = url.startsWith("https://")

    fun enviar(informe: Informe): Boolean = publicar(informe.json())

    fun borrar(id: String): Boolean = publicar("""{"borrar":"$id"}""")

    private fun publicar(cuerpo: String): Boolean {
        if (!configurado) return false
        val c = URL(url).openConnection() as HttpURLConnection
        return try {
            c.requestMethod = "POST"
            c.connectTimeout = 15_000
            c.readTimeout = 30_000
            c.doOutput = true
            c.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            c.outputStream.use { it.write(cuerpo.toByteArray()) }
            // Apps Script contesta con una redirección a la respuesta; se sigue sola.
            c.responseCode == 200 && c.inputStream.use { it.readBytes() }.decodeToString().contains("\"ok\":true")
        } finally {
            c.disconnect()
        }
    }
}
