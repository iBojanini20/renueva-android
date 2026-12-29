package com.renueva.aligerar.core

import android.content.Context
import android.content.pm.PackageManager
import rikka.shizuku.Shizuku

/** En qué situación está el permiso para aligerar sin PC. */
enum class Disponibilidad {
    /** Shizuku no está instalado en el celular. */
    NO_INSTALADO,

    /** Shizuku está instalado pero no se ha iniciado (hay que activarlo). */
    NO_ACTIVO,

    /** Shizuku está activo pero aún no nos ha dado permiso. */
    SIN_PERMISO,

    /** Todo listo: se puede aligerar. */
    LISTO,
}

/** Ayudas para saber si Shizuku está disponible y para pedirle permiso. */
object ShizukuEstado {

    const val PAQUETE_SHIZUKU = "moe.shizuku.privileged.api"
    const val CODIGO_PERMISO = 4001

    /** ¿Está instalada la app de Shizuku? */
    fun instalado(context: Context): Boolean =
        runCatching {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageInfo(PAQUETE_SHIZUKU, 0)
            true
        }.getOrDefault(false)

    /** ¿Está el servicio de Shizuku corriendo? */
    fun activo(): Boolean =
        runCatching { Shizuku.pingBinder() }.getOrDefault(false)

    /** ¿Nos ha dado Shizuku permiso de nivel adb? */
    fun tienePermiso(): Boolean =
        runCatching {
            activo() &&
                !Shizuku.isPreV11() &&
                Shizuku.checkSelfPermission() == PackageManager.PERMISSION_GRANTED
        }.getOrDefault(false)

    /** Resume en qué punto estamos. */
    fun disponibilidad(context: Context): Disponibilidad = when {
        !activo() && !instalado(context) -> Disponibilidad.NO_INSTALADO
        !activo() -> Disponibilidad.NO_ACTIVO
        tienePermiso() -> Disponibilidad.LISTO
        else -> Disponibilidad.SIN_PERMISO
    }

    /** Le pide permiso a Shizuku (abre su ventana de confirmación). */
    fun pedirPermiso() {
        runCatching {
            if (activo() && !Shizuku.isPreV11()) {
                Shizuku.requestPermission(CODIGO_PERMISO)
            }
        }
    }

    /** ¿El celular tiene root disponible (`su`)? Alternativa a Shizuku. */
    fun hayRoot(): Boolean =
        runCatching {
            val p = ProcessBuilder("su", "-c", "id").start()
            val ok = p.waitFor() == 0
            ok
        }.getOrDefault(false)
}
