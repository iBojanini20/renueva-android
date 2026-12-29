package com.renueva.aligerar.ui

import android.app.Application
import android.os.Build
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.renueva.aligerar.BuildConfig
import com.renueva.aligerar.core.APPS
import com.renueva.aligerar.core.Aligerar
import com.renueva.aligerar.core.App
import com.renueva.aligerar.core.Disponibilidad
import com.renueva.aligerar.core.EjecutorRoot
import com.renueva.aligerar.core.EjecutorShizuku
import com.renueva.aligerar.core.Enviador
import com.renueva.aligerar.core.Espacio
import com.renueva.aligerar.core.EstadoInformes
import com.renueva.aligerar.core.Grupo
import com.renueva.aligerar.core.Informe
import com.renueva.aligerar.core.InformesStore
import com.renueva.aligerar.core.RegistroStore
import com.renueva.aligerar.core.Resultado
import com.renueva.aligerar.core.ShizukuEstado
import com.renueva.aligerar.core.legible
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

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
    val apps: List<AppUi> = emptyList(),
    val animacionesRapidas: Boolean = false,
    val porDeshacer: Int = 0,
    val memoria: Long? = null,
    val espacio: Espacio? = null,
    val trabajando: Boolean = false,
    val terminal: List<String> = emptyList(),
    val mensaje: String? = null,
    /** ¿Tiene esta versión un receptor configurado? Si no, solo se puede compartir a mano. */
    val envioDisponible: Boolean = false,
    /** `null`: todavía no se ha preguntado. */
    val aceptaInformes: Boolean? = null,
    val ultimoEnvio: Long = 0,
) {
    val listo: Boolean get() = disponibilidad == Disponibilidad.LISTO || usandoRoot
}

class AligerarViewModel(app: Application) : AndroidViewModel(app) {

    private val store = RegistroStore(app.noBackupFilesDir)
    private val informes = InformesStore(app.noBackupFilesDir)
    private val enviador = Enviador(BuildConfig.INFORMES_URL)
    private val turnoEnvio = Mutex()
    private val _estado = MutableStateFlow(EstadoUi(envioDisponible = enviador.configurado))
    val estado: StateFlow<EstadoUi> = _estado.asStateFlow()

    init {
        viewModelScope.launch(Dispatchers.IO) { mostrarInformes(informes.cargar()) }
    }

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
        viewModelScope.launch(Dispatchers.IO) { leerEstado() }
    }

    private fun leerEstado() {
        _estado.update { it.copy(disponibilidad = ShizukuEstado.disponibilidad(getApplication())) }
        val aligerar = motor() ?: return
        runCatching {
            val activas = aligerar.activas()
            val desactivadas = aligerar.desactivadasEnSistema()
            val rapidas = aligerar.animacionesRapidas()
            val cambios = store.cargar().cambios()
            val memoria = aligerar.memoriaBytes()
            val espacio = aligerar.espacioData()
            _estado.update { e ->
                val marcadas = e.apps.filter { it.seleccionada }.map { it.app.paquete }.toSet()
                e.copy(
                    apps = APPS.map { a ->
                        AppUi(
                            app = a,
                            instalada = a.paquete in activas || a.paquete in desactivadas,
                            desactivada = a.paquete in desactivadas,
                            seleccionada = a.paquete in marcadas && a.paquete in activas,
                        )
                    },
                    animacionesRapidas = rapidas,
                    porDeshacer = cambios,
                    memoria = memoria,
                    espacio = espacio,
                )
            }
        }.onFailure { f -> _estado.update { it.copy(mensaje = f.message ?: "No se pudo leer el celular.") } }
    }

    fun pedirPermisoShizuku() = ShizukuEstado.pedirPermiso()

    fun usarRoot(usar: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            val hay = usar && ShizukuEstado.hayRoot()
            _estado.update {
                it.copy(usandoRoot = hay, mensaje = if (usar && !hay) "Este celular no tiene root, o no dio el permiso." else null)
            }
            leerEstado()
        }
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

    /** Hace una acción a la vez y apunta si salió bien. `nombre` es el que aparece en el informe. */
    private fun trabajo(nombre: String, bloque: (Aligerar) -> Resultado) {
        if (_estado.value.trabajando) return
        val aligerar = motor() ?: run {
            _estado.update { it.copy(mensaje = "Primero hay que activar Shizuku o el root.") }
            return
        }
        _estado.update { it.copy(trabajando = true, terminal = emptyList(), mensaje = null) }
        viewModelScope.launch(Dispatchers.IO) {
            val r = runCatching { bloque(aligerar) }.getOrElse {
                registrar("Error: ${it.message}")
                Resultado(0, 1, it.message)
            }
            // Contar en el celular no envía nada; eso depende del permiso de la persona.
            runCatching { informes.cambiar { it.con(nombre, r.mal == 0, r.error) } }
            leerEstado()
            _estado.update { it.copy(trabajando = false) }
            enviarInforme()
        }
    }

    fun desactivarSeleccionadas() {
        val elegidas = _estado.value.apps.filter { it.seleccionada }.map { it.app.paquete }
        if (elegidas.isNotEmpty()) trabajo("desactivar") { it.desactivar(elegidas, ::registrar) }
    }

    fun restaurar(paquete: String) = trabajo("reactivar") { it.restaurar(listOf(paquete), ::registrar) }

    fun acelerarAnimaciones() = trabajo("animaciones") { it.acelerarAnimaciones(::registrar) }

    fun animacionesNormales() = trabajo("animaciones_normales") { it.animacionesNormales(::registrar) }

    fun vaciarCaches() = trabajo("caches") { it.vaciarCaches(::registrar) }

    fun optimizar() = trabajo("optimizar") { it.optimizarNucleo(::registrar) }

    fun deshacerTodo() = trabajo("deshacer") { it.deshacer(::registrar) }

    // ---- Informes ----

    private fun mostrarInformes(e: EstadoInformes) =
        _estado.update { it.copy(aceptaInformes = e.acepta, ultimoEnvio = e.ultimoEnvio) }

    private fun informe(e: EstadoInformes): Informe {
        val ui = _estado.value
        return Informe(
            id = e.id,
            app = BuildConfig.VERSION_NAME,
            marca = Build.MANUFACTURER,
            modelo = Build.MODEL,
            android = Build.VERSION.RELEASE,
            permiso = when {
                ui.usandoRoot -> "root"
                ui.disponibilidad == Disponibilidad.LISTO -> "shizuku"
                else -> ui.disponibilidad.name.lowercase()
            },
            memoriaMb = ui.memoria?.div(1_000_000),
            libreMb = ui.espacio?.libre?.div(1_000_000),
            acciones = e.acciones,
            desactivadas = runCatching { store.cargar().desactivadas.toList() }.getOrDefault(emptyList()),
            ultimoError = e.ultimoError,
        )
    }

    /** El texto exacto que se enviaría o se comparte a mano. */
    fun textoInforme(): String = informe(informes.cargar()).legible()

    private suspend fun enviarInforme() = turnoEnvio.withLock {
        val e = informes.cargar()
        if (e.acepta != true) return@withLock
        // Sin internet no pasa nada: el siguiente informe lleva las cuentas completas.
        if (runCatching { enviador.enviar(informe(e)) }.getOrDefault(false)) {
            mostrarInformes(informes.cambiar { it.copy(ultimoEnvio = System.currentTimeMillis()) })
        }
    }

    /** Al abrir, como mucho una vez al día: permite saber que la app sigue en uso. */
    fun informeDelDia() {
        viewModelScope.launch(Dispatchers.IO) {
            if (System.currentTimeMillis() - informes.cargar().ultimoEnvio < 24 * 3600_000L) return@launch
            leerEstado()
            enviarInforme()
        }
    }

    fun responderInformes(acepta: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            mostrarInformes(informes.cambiar { it.copy(acepta = acepta) })
            if (acepta) enviarInforme()
        }
    }

    /** Borra del receptor lo que envió este celular y deja de enviar. */
    fun borrarEnviado() {
        viewModelScope.launch(Dispatchers.IO) {
            turnoEnvio.withLock {
                mostrarInformes(informes.cambiar { it.copy(acepta = false) })
                val ok = runCatching { enviador.borrar(informes.cargar().id) }.getOrDefault(false)
                if (ok) {
                    informes.guardar(EstadoInformes(acepta = false))
                    mostrarInformes(informes.cargar())
                }
                _estado.update {
                    it.copy(mensaje = if (ok) "Se borró lo enviado y no se enviará nada más."
                    else "Ya no se envía nada, pero no se pudo borrar lo anterior. Revisa el internet y vuelve a intentarlo.")
                }
            }
        }
    }
}
