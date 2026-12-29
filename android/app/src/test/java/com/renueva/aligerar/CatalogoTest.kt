package com.renueva.aligerar

import com.renueva.aligerar.core.APPS
import com.renueva.aligerar.core.Grupo
import com.renueva.aligerar.core.Registro
import com.renueva.aligerar.core.escala
import com.renueva.aligerar.core.esEsencial
import com.renueva.aligerar.core.esNucleo
import com.renueva.aligerar.core.espacio
import com.renueva.aligerar.core.memoria
import com.renueva.aligerar.core.paquetes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Las mismas comprobaciones que hace la app de Windows en `core/src/ligero.rs`. */
class CatalogoTest {

    @Test
    fun la_lista_no_toca_lo_esencial() {
        val vistos = mutableSetOf<String>()
        for (a in APPS) {
            assertTrue("repetido: ${a.paquete}", vistos.add(a.paquete))
            assertTrue(a.paquete.all { it.isLetterOrDigit() || it == '.' || it == '_' })
            for (p in listOf(
                "com.android.", "com.google.android.gms", "com.google.android.gsf",
                "launcher", "dialer", "telephony", "messaging", "contacts",
                "inputmethod", "honeyboard", "systemui", "settings", "knox",
            )) {
                assertFalse("${a.paquete} es esencial", a.paquete.contains(p))
            }
            // El cinturón de seguridad extra también debe dejarla pasar.
            assertFalse("${a.paquete} marcado como esencial", esEsencial(a.paquete))
        }
    }

    /** Las dos listas deben decir lo mismo: si cambia una, esta prueba avisa. */
    @Test
    fun la_lista_es_la_misma_que_en_windows() {
        val rust = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "core/src/ligero.rs") }.first { it.isFile }.readText()
        val entrada = Regex("""^\s+(rec|opc)\("([^"]+)", "([^"]+)", "([^"]+)"\),""", RegexOption.MULTILINE)
        val windows = entrada.findAll(rust).map { it.groupValues.drop(1) }.toList()
        val aqui = APPS.map { listOf(if (it.grupo == Grupo.RECOMENDADA) "rec" else "opc", it.paquete, it.nombre, it.detalle) }
        assertEquals(windows, aqui)
    }

    @Test
    fun el_nucleo_son_partes_del_sistema() {
        for (p in listOf(
            "com.android.systemui", "com.sec.android.app.launcher", "com.samsung.android.dialer",
            "com.android.settings", "com.google.android.inputmethod.latin", "com.sec.android.app.camera",
        )) {
            assertTrue("$p debería ser núcleo", esNucleo(p))
        }
        for (p in listOf(
            "com.facebook.katana", "com.microsoft.skydrive",
            "com.netflix.mediaclient", "com.samsung.android.bixby.agent",
        )) {
            assertFalse("$p no es núcleo", esNucleo(p))
        }
    }

    @Test
    fun lee_espacio_memoria_y_escalas() {
        val e = espacio(
            "Filesystem 1K-blocks Used Available Use% Mounted on\n" +
                "/dev/block/dm-5 24000000 20000000 3900000 84% /data\n",
        )!!
        assertEquals(24_000_000L * 1024, e.total)
        assertEquals(3_900_000L * 1024, e.libre)

        // Algunos celulares parten la línea cuando el nombre es largo.
        assertTrue(
            espacio("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/largo\n 10 5 5 50% /data") != null,
        )
        assertNull(espacio("df: error"))

        assertEquals(2806464L * 1024, memoria("MemTotal:        2806464 kB\nMemFree: 1 kB"))

        assertEquals(null, escala("null\n").getOrThrow())
        assertEquals("1.0", escala("1.0\n").getOrThrow())
        assertTrue(escala("1; reboot").isFailure)
    }

    @Test
    fun lee_la_lista_de_paquetes() {
        val texto = "package:com.facebook.katana\npackage: com.netflix.mediaclient \nbasura\n"
        val set = paquetes(texto)
        assertTrue("com.facebook.katana" in set)
        assertTrue("com.netflix.mediaclient" in set)
        assertEquals(2, set.size)
    }

    @Test
    fun el_registro_cuenta_los_cambios() {
        val r = Registro()
        assertEquals(0, r.cambios())
        r.desactivadas.add("com.facebook.katana")
        r.desactivadas.add("com.netflix.mediaclient")
        assertEquals(2, r.cambios())
        r.animaciones["window_animation_scale"] = "1.0"
        // Las animaciones cuentan como un solo cambio por deshacer.
        assertEquals(3, r.cambios())
    }
}
