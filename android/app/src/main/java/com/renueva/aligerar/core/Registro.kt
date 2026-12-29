package com.renueva.aligerar.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException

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
}

/**
 * Guarda y lee el [Registro]. La carpeta debe ser `noBackupFilesDir`: así una copia de seguridad no
 * lleva el registro a otro celular, donde no correspondería a nada.
 */
class RegistroStore(carpeta: File) {
    private val json = Json {
        prettyPrint = true
        ignoreUnknownKeys = true
        encodeDefaults = true
    }
    private val archivo = File(carpeta, "registro.json")

    /**
     * Lee el registro, o uno vacío si aún no existe. Si el archivo existe pero no se entiende, falla:
     * tomarlo por vacío haría perder lo necesario para deshacer.
     */
    fun cargar(): Registro {
        if (!archivo.exists()) return Registro()
        return try {
            json.decodeFromString(archivo.readText())
        } catch (e: Exception) {
            throw IOException("No se pudo leer el registro de cambios. No se cambió nada.", e)
        }
    }

    /** Escribe aparte y reemplaza al final, para que un corte no deje el archivo a medias. */
    fun guardar(registro: Registro) = guardarEntero(archivo, json.encodeToString(registro))
}

/** Reemplaza un archivo de una sola vez. */
internal fun guardarEntero(archivo: File, texto: String) {
    val nuevo = File(archivo.path + ".nuevo")
    nuevo.outputStream().use {
        it.write(texto.toByteArray())
        it.fd.sync()
    }
    java.nio.file.Files.move(
        nuevo.toPath(), archivo.toPath(),
        java.nio.file.StandardCopyOption.REPLACE_EXISTING, java.nio.file.StandardCopyOption.ATOMIC_MOVE,
    )
}
