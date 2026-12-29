package com.renueva.aligerar

import com.renueva.aligerar.core.*
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Un celular de mentira que entiende las órdenes del motor. */
private class Simulador(val activas: MutableSet<String>, val desactivadas: MutableSet<String> = mutableSetOf()) : Ejecutor {
    override val nombre = "simulador"
    val ajustes = mutableMapOf<String, String>()
    val ordenes = mutableListOf<String>()
    /** Órdenes que contienen esto fallan sin hacer nada. */
    var falla: String? = null
    var antes: (String) -> Unit = {}

    override fun ejecutar(comando: String): Salida {
        ordenes += comando
        antes(comando)
        falla?.let { if (it in comando) return Salida(1, "", "Error: no permitido") }
        val p = comando.split(" ")
        val lista = { s: Set<String> -> s.joinToString("\n") { "package:$it" } }
        return Salida(0, when {
            comando.startsWith("pm list packages -e") -> lista(activas)
            comando.startsWith("pm list packages -d") -> lista(desactivadas)
            comando.startsWith("pm disable-user") -> { if (activas.remove(p.last())) desactivadas += p.last(); "" }
            comando.startsWith("pm enable") -> { if (desactivadas.remove(p.last())) activas += p.last(); "" }
            comando.startsWith("settings get") -> ajustes[p[3]] ?: "null"
            comando.startsWith("settings put") -> { ajustes[p[3]] = p[4]; "" }
            comando.startsWith("settings delete") -> { ajustes.remove(p[3]); "" }
            else -> ""
        }, "")
    }
}

class MotorTest {
    @get:Rule val carpeta = TemporaryFolder()
    private val fb = "com.facebook.system"
    private val katana = "com.facebook.katana"
    private val store by lazy { RegistroStore(carpeta.root) }

    @Test
    fun anota_antes_de_desactivar_y_deshace() {
        val c = Simulador(mutableSetOf(fb, "com.android.systemui"))
        c.antes = { if (it.startsWith("pm disable-user")) assertTrue(fb in store.cargar().desactivadas) }
        val m = Aligerar(c, store)
        assertEquals(Resultado(1, 0), m.desactivar(listOf(fb)))
        assertTrue(fb in c.desactivadas)
        assertEquals(0, m.deshacer().mal)
        assertTrue(fb in c.activas)
        assertEquals(0, store.cargar().cambios())
    }

    @Test
    fun lo_que_no_esta_en_la_lista_no_cambia_nada() {
        val c = Simulador(mutableSetOf(fb, "com.android.systemui"))
        val r = runCatching { Aligerar(c, store).desactivar(listOf(fb, "com.android.systemui")) }
        assertTrue(r.isFailure)
        assertTrue(c.ordenes.isEmpty())
    }

    @Test
    fun lo_que_ya_estaba_desactivado_no_se_anota() {
        val c = Simulador(mutableSetOf(), mutableSetOf(fb))
        Aligerar(c, store).desactivar(listOf(fb))
        assertEquals(0, store.cargar().cambios())
    }

    @Test
    fun si_no_se_puede_reactivar_sigue_anotado() {
        val c = Simulador(mutableSetOf(fb, katana))
        val m = Aligerar(c, store)
        m.desactivar(listOf(fb, katana))
        c.falla = "pm enable --user 0 $fb"
        val r = m.deshacer()
        assertEquals(1, r.mal)
        assertEquals("Error: no permitido", r.error)
        assertEquals(setOf(fb), store.cargar().desactivadas.toSet())
    }

    @Test
    fun las_animaciones_vuelven_a_su_valor() {
        val c = Simulador(mutableSetOf())
        c.ajustes[ANIMACIONES[0]] = "1.5"
        val m = Aligerar(c, store)
        m.acelerarAnimaciones()
        m.acelerarAnimaciones() // La segunda vez no pisa el valor original.
        assertTrue(m.animacionesRapidas())
        c.falla = ANIMACIONES[0]
        assertEquals(1, m.restaurarAnimaciones().mal)
        assertEquals(setOf(ANIMACIONES[0]), store.cargar().animaciones.keys)
        c.falla = null
        m.restaurarAnimaciones()
        assertEquals(mapOf(ANIMACIONES[0] to "1.5"), c.ajustes)
    }

    @Test
    fun si_no_se_leen_las_animaciones_no_se_tocan() {
        val c = Simulador(mutableSetOf()).apply { falla = "settings get" }
        assertTrue(runCatching { Aligerar(c, store).acelerarAnimaciones() }.isFailure)
        assertTrue(c.ordenes.none { "put" in it })
    }

    @Test
    fun un_registro_danado_detiene_los_cambios() {
        File(carpeta.root, "registro.json").writeText("{roto")
        val c = Simulador(mutableSetOf(fb))
        assertTrue(runCatching { Aligerar(c, store).desactivar(listOf(fb)) }.isFailure)
        assertTrue(fb in c.activas)
    }

    @Test
    fun optimizar_solo_recompila_el_nucleo() {
        val c = Simulador(mutableSetOf("com.android.systemui", "com.whatsapp"))
        Aligerar(c, store).optimizarNucleo()
        assertEquals(listOf("pm compile -m speed -f com.android.systemui"), c.ordenes.filter { "compile" in it })
    }

    @Test
    fun sin_respuesta_no_hay_permiso_y_el_informe_lleva_solo_lo_dicho() {
        val s = InformesStore(carpeta.root)
        assertNull(s.cargar().acepta)
        assertEquals(s.cargar().id, s.cargar().id)
        val e = s.cambiar { it.con("optimizar", false, "x").con("optimizar", true, null) }
        assertEquals(Conteo(1, 1), e.acciones["optimizar"])
        assertEquals("optimizar: x", e.ultimoError)
        File(carpeta.root, "informes.json").writeText("{roto")
        assertNull(s.cargar().acepta)

        val texto = Informe(e.id, "0.2", "samsung", "SM-A205U", "10", "shizuku").json()
        val campos = Regex("\"(\\w+)\":").findAll(texto).map { it.groupValues[1] }.toSet()
        assertEquals(
            setOf("id", "app", "marca", "modelo", "android", "permiso", "memoriaMb", "libreMb", "acciones", "desactivadas", "ultimoError"),
            campos,
        )
        assertFalse(Enviador("").configurado)
        assertFalse(Enviador("http://ejemplo.test").configurado)
    }

    /** Opcional, con RENUEVA_INFORMES=1: manda un informe inventado al receptor real y lo borra. */
    @Test
    fun el_receptor_real_recibe_y_borra() {
        assumeTrue(System.getenv("RENUEVA_INFORMES") == "1")
        val enviador = Enviador(BuildConfig.INFORMES_URL)
        assertTrue("falta informes.url", enviador.configurado)
        val id = "00000000-0000-4000-8000-000000000002"
        try {
            assertTrue(enviador.enviar(Informe(id, "prueba", "prueba", "PRUEBA-2", "10", "shizuku")))
            assertFalse(enviador.enviar(Informe("x", "prueba", "prueba", "PRUEBA-2", "10", "shizuku")))
        } finally {
            assertTrue(enviador.borrar(id))
        }
    }

    /** La lista de Android y la de Windows deben ser la misma. */
    @Test
    fun la_lista_es_la_del_motor_de_windows() {
        val rust = File("../../core/src/ligero.rs")
        assumeTrue(rust.exists())
        val deWindows = Regex("^    (rec|opc)\\(\"([^\"]+)\"", RegexOption.MULTILINE).findAll(rust.readText())
            .map { it.groupValues[2] to (it.groupValues[1] == "rec") }.toList()
        assertEquals(deWindows, APPS.map { it.paquete to (it.grupo == Grupo.RECOMENDADA) })
    }
}
