package com.renueva.aligerar.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.renueva.aligerar.core.Aligerar
import com.renueva.aligerar.core.App
import com.renueva.aligerar.core.APPS
import com.renueva.aligerar.core.Disponibilidad
import com.renueva.aligerar.core.EjecutorRoot
import com.renueva.aligerar.core.EjecutorShizuku
import com.renueva.aligerar.core.Espacio
import com.renueva.aligerar.core.Grupo
import com.renueva.aligerar.core.RegistroStore
import com.renueva.aligerar.core.ShizukuEstado
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Una aplicación de la lista, con su estado en este celular, para la pantalla. */
data class AppUi(
    val app: App,
    val instalada: Boolean,
    val desactivada: Boolean,
    val seleccionada: Boolean,
)

/** Todo lo que la pantalla necesita mostrar. */
data class EstadoUi(
    val disponibilidad: Disponibilidad = Disponibilidad.NO_ACTIVO,
    val usandoRoot: Boolean = false,
    val hayRoot: Boolean = false,
    val apps: List<AppUi> = emptyList(),
    val animacionesRapidas: Boolean = false,
    val porDeshacer: Int = 0,
    val memoria: Long? = null,
    val espacio: Espacio? = null,
    val trabajando: Boolean = false,
    val terminal: List<String> = emptyList(),
    val mensaje: String? = null,
) {
    val listo: Boolean get() = disponibilidad == Disponibilidad.LISTO || usandoRoot
}

class AligerarViewModel(app: Application) : AndroidViewModel(app) {

    private val store = RegistroStore(app)
    private val _estado = MutableStateFlow(EstadoUi())
    val estado: StateFlow<EstadoUi> = _estado.asStateFlow()

    private fun motor(): Aligerar? {
        val ejecutor = when {
            _estado.value.usandoRoot -> EjecutorRoot
            ShizukuEstado.tienePermiso() -> EjecutorShizuku
            else -> return null
        }
        return Aligerar(ejecutor, store)
    }

    /** Vuelve a mirar el estado del celular. Se llama al abrir y tras cada cambio. */
    fun refrescar() {
        viewModelScope.launch {
            val ctx = getApplication<Application>()
            val disponibilidad = ShizukuEstado.disponibilidad(ctx)
            val hayRoot = _estado.value.hayRoot
            _estado.update { it.copy(disponibilidad = disponibilidad, hayRoot = hayRoot) }

            val aligerar = motor() ?: run {
                _estado.update { it.copy(apps = appsSinSistema()) }
                return@launch
            }
            withContext(Dispatchers.IO) {
                val instaladas = runCatching { aligerar.instaladas() }.getOrDefault(emptySet())
                val desactivadas = runCatching { aligerar.desactivadasEnSistema() }.getOrDefault(emptySet())
                val rapidas = runCatching { aligerar.animacionesRapidas() }.getOrDefault(false)
                val registro = store.cargar()
                val memoria = runCatching { aligerar.memoriaBytes() }.getOrNull()
                val espacio = runCatching { aligerar.espacioData() }.getOrNull()

                val apps = APPS.map { a ->
                    AppUi(
                        app = a,
                        instalada = a.paquete in instaladas,
                        desactivada = a.paquete in desactivadas,
                        seleccionada = _estado.value.apps.firstOrNull { it.app.paquete == a.paquete }?.seleccionada ?: false,
                    )
                }
                _estado.update {
                    it.copy(
                        apps = apps,
                        animacionesRapidas = rapidas,
                        porDeshacer = registro.cambios(),
                        memoria = memoria,
                        espacio = espacio,
                    )
                }
            }
        }
    }

    private fun appsSinSistema(): List<AppUi> =
        APPS.map { AppUi(it, instalada = false, desactivada = false, seleccionada = false) }

    fun comprobarRoot() {
        viewModelScope.launch(Dispatchers.IO) {
            val hay = ShizukuEstado.hayRoot()
            _estado.update { it.copy(hayRoot = hay) }
        }
    }

    fun pedirPermisoShizuku() = ShizukuEstado.pedirPermiso()

    fun usarRoot(usar: Boolean) {
        _estado.update { it.copy(usandoRoot = usar) }
        refrescar()
    }

    fun alternarSeleccion(paquete: String) {
        _estado.update { e ->
            e.copy(apps = e.apps.map {
                if (it.app.paquete == paquete && it.instalada && !it.desactivada)
                    it.copy(seleccionada = !it.seleccionada) else it
            })
        }
    }

    /** Marca todas las recomendadas que están instaladas y activas. */
    fun marcarRecomendadas() {
        _estado.update { e ->
            e.copy(apps = e.apps.map {
                it.copy(seleccionada = it.app.grupo == Grupo.RECOMENDADA && it.instalada && !it.desactivada)
            })
        }
    }

    // ---- Acciones ----

    private fun registrar(linea: String) {
        _estado.update { it.copy(terminal = it.terminal + linea) }
    }

    private fun trabajo(bloque: (Aligerar) -> Unit) {
        val aligerar = motor() ?: run {
            _estado.update { it.copy(mensaje = "Primero hay que activar Shizuku o el root.") }
            return
        }
        _estado.update { it.copy(trabajando = true, terminal = emptyList(), mensaje = null) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { bloque(aligerar) }
                .onFailure { registrar("Error: ${it.message}") }
            _estado.update { it.copy(trabajando = false) }
            refrescar()
        }
    }

    fun desactivarSeleccionadas() = trabajo { aligerar ->
        val elegidas = _estado.value.apps.filter { it.seleccionada }
        if (elegidas.isEmpty()) { registrar("No hay ninguna marcada."); return@trabajo }
        for (a in elegidas) aligerar.desactivar(a.app.paquete) { registrar(it) }
        registrar("Listo.")
    }

    fun restaurar(paquete: String) = trabajo { aligerar ->
        aligerar.restaurar(paquete) { registrar(it) }
    }

    fun acelerarAnimaciones() = trabajo { it.acelerarAnimaciones { l -> registrar(l) } }

    fun restaurarAnimaciones() = trabajo { it.restaurarAnimaciones { l -> registrar(l) } }

    fun vaciarCaches() = trabajo { it.vaciarCaches { l -> registrar(l) } }

    fun optimizar() = trabajo { it.optimizarNucleo { l -> registrar(l) } }

    /** Deshace todo lo que la app cambió: reactiva paquetes y devuelve las animaciones. */
    fun deshacerTodo() = trabajo { aligerar ->
        val registro = store.cargar()
        for (paquete in registro.desactivadas.toList()) aligerar.restaurar(paquete) { registrar(it) }
        aligerar.restaurarAnimaciones { registrar(it) }
        registrar("Todo como estaba.")
    }
}
