package com.renueva.aligerar.core

import android.content.Context
import android.os.Build
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File

/**
 * Lo que Renueva cambió en este celular. Se guarda en disco ANTES de cada cambio, para poder
 * deshacerlo aunque la app se cierre o el celular se apague.
 *
 * Igual que en la app de Windows, «Optimizar» y «Vaciar cachés» no se anotan: no desactivan ni
 * borran nada, así que no hay nada que deshacer.
 */
@Serializable
data class Registro(
    /** Paquetes que la app desactivó (se pueden volver a activar). */
    val desactivadas: MutableSet<String> = sortedSetOf(),
    /**
     * Escalas de animación cambiadas, con su valor anterior. `null` significa que el celular no
     * tenía ningún valor guardado (hay que borrarlo al deshacer, no escribir un número).
     */
    val animaciones: MutableMap<String, String?> = linkedMapOf(),
) {
    /** Cuántos cambios hay por deshacer. */
    fun cambios(): Int = desactivadas.size + if (animaciones.isEmpty()) 0 else 1

    fun hayAlgoQueDeshacer(): Boolean = cambios() > 0
}

/**
 * Guarda y lee el [Registro] en un archivo propio del celular. El nombre del archivo lleva la huella
 * del aparato: así, si alguien copia el registro a otro celular, no se aplica por error.
 */
class RegistroStore(context: Context) {

    private val json = Json {
        prettyPrint = true
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private val archivo: File =
        File(context.filesDir, "registro-${huellaAparato()}.json")

    /** Lee el registro guardado, o uno vacío si aún no hay nada. */
    fun cargar(): Registro =
        runCatching {
            if (archivo.exists()) json.decodeFromString<Registro>(archivo.readText())
            else Registro()
        }.getOrElse { Registro() }

    /** Escribe el registro en disco. Se llama ANTES de cada cambio en el sistema. */
    fun guardar(registro: Registro) {
        archivo.writeText(json.encodeToString(registro))
    }

    private fun huellaAparato(): String {
        val base = "${Build.MANUFACTURER}-${Build.MODEL}-${Build.FINGERPRINT}"
        // Un número estable y corto; no se necesita que sea secreto.
        return Integer.toHexString(base.hashCode())
    }
}
