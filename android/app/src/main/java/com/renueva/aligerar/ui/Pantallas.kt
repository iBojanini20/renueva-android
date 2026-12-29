package com.renueva.aligerar.ui

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Divider
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.renueva.aligerar.core.Disponibilidad
import com.renueva.aligerar.core.Grupo
import java.text.DateFormat
import java.util.Date

private fun gigas(bytes: Long?): String =
    if (bytes == null) "—" else String.format("%.1f GB", bytes / 1_000_000_000.0)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PantallaAligerar(vm: AligerarViewModel) {
    val estado by vm.estado.collectAsStateWithLifecycle()

    Scaffold(
        topBar = { TopAppBar(title = { Text("Renueva Aligerar") }) },
    ) { relleno ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(relleno)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                "Deja tu celular más ligero sin PC y sin borrar nada. Todo se puede deshacer.",
                style = MaterialTheme.typography.bodyMedium,
            )

            estado.mensaje?.let { Text(it, color = MaterialTheme.colorScheme.error) }

            // Se pregunta antes de enviar nada, y solo si hay a dónde enviarlo.
            if (estado.envioDisponible && estado.aceptaInformes == null) TarjetaPregunta(vm)

            if (!estado.listo) {
                TarjetaActivar(estado, vm)
                TarjetaInformes(estado, vm)
                return@Column
            }

            TarjetaResumen(estado)

            if (estado.porDeshacer > 0) {
                Button(
                    onClick = { vm.deshacerTodo() },
                    enabled = !estado.trabajando,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Deshacer los cambios (${estado.porDeshacer})") }
            }

            TarjetaAcciones(estado, vm)
            if (estado.terminal.isNotEmpty() || estado.trabajando) {
                TarjetaTerminal(estado)
            }
            TarjetaApps(estado, vm)
            TarjetaInformes(estado, vm)
        }
    }
}

private const val QUE_SE_ENVIA =
    "Se envía: marca y modelo, versión de Android y de la app, memoria y espacio libre, qué acciones " +
        "salieron bien o mal, el último error y cuáles aplicaciones de la lista desactivaste. No se envía " +
        "tu nombre, número, cuentas, número de serie, ubicación ni tus otras aplicaciones."

@Composable
private fun TarjetaPregunta(vm: AligerarViewModel) {
    Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("¿Nos ayudas a saber si funciona?", style = MaterialTheme.typography.titleMedium)
            Text(
                "La app puede enviar un informe a los responsables de Renueva, que lo guardan en una hoja de " +
                    "Google. $QUE_SE_ENVIA Si dices que no, la app funciona igual.",
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { vm.responderInformes(false) }) { Text("No enviar") }
                OutlinedButton(onClick = { vm.responderInformes(true) }) { Text("Sí, enviar") }
            }
        }
    }
}

@Composable
private fun TarjetaInformes(estado: EstadoUi, vm: AligerarViewModel) {
    val contexto = LocalContext.current
    var detalle by remember { mutableStateOf<String?>(null) }
    Card {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Informes de funcionamiento", style = MaterialTheme.typography.titleMedium)
            if (estado.envioDisponible) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Switch(checked = estado.aceptaInformes == true, onCheckedChange = { vm.responderInformes(it) })
                    Spacer(Modifier.padding(6.dp))
                    Text("Enviar informes a Renueva")
                }
                if (estado.ultimoEnvio > 0) {
                    Text(
                        "Último envío: " + DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(estado.ultimoEnvio)),
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            } else {
                Text("Esta versión no envía nada sola. Puedes compartir el informe tú.", style = MaterialTheme.typography.bodySmall)
            }
            Text(QUE_SE_ENVIA, style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = { detalle = if (detalle == null) vm.textoInforme() else null }) {
                Text(if (detalle == null) "Ver el informe" else "Ocultar el informe")
            }
            detalle?.let { Text(it, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall) }
            TextButton(onClick = {
                val envio = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, vm.textoInforme())
                contexto.startActivity(Intent.createChooser(envio, "Compartir informe"))
            }) { Text("Compartir el informe") }
            if (estado.envioDisponible && estado.ultimoEnvio > 0) {
                TextButton(onClick = { vm.borrarEnviado() }) { Text("Borrar lo que envié") }
            }
        }
    }
}

@Composable
private fun TarjetaActivar(estado: EstadoUi, vm: AligerarViewModel) {
    Card {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            when (estado.disponibilidad) {
                Disponibilidad.NO_INSTALADO -> {
                    Text("Falta Shizuku", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Para aligerar sin PC, esta app usa Shizuku. Instálalo desde Google Play o " +
                            "F-Droid (busca «Shizuku»). Luego ábrelo y sigue sus pasos para iniciarlo.",
                    )
                }
                Disponibilidad.NO_ACTIVO -> {
                    Text("Shizuku no está iniciado", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Se apaga cada vez que reinicias el celular. Para volver a iniciarlo, conéctalo al PC y en " +
                            "Renueva pulsa «Llevar Renueva al celular». Sin PC, desde Android 11 puedes abrir " +
                            "Shizuku y usar la depuración inalámbrica.",
                    )
                }
                Disponibilidad.SIN_PERMISO -> {
                    Text("Falta el permiso", style = MaterialTheme.typography.titleMedium)
                    Text("Shizuku está activo. Pulsa el botón y acepta en la ventana de Shizuku.")
                    Button(onClick = { vm.pedirPermisoShizuku() }) { Text("Pedir permiso a Shizuku") }
                }
                Disponibilidad.LISTO -> {}
            }

            Divider()
            Text("¿Tu celular tiene root?", style = MaterialTheme.typography.titleSmall)
            Text(
                "Si tienes root, puedes usarlo en lugar de Shizuku. No es necesario; es una alternativa.",
                style = MaterialTheme.typography.bodySmall,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = estado.usandoRoot, onCheckedChange = { vm.usarRoot(it) })
                Spacer(Modifier.padding(6.dp))
                Text(if (estado.usandoRoot) "Usando root" else "Usar root")
            }
            TextButton(onClick = { vm.refrescar() }) { Text("Volver a comprobar") }
        }
    }
}

@Composable
private fun TarjetaResumen(estado: EstadoUi) {
    Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val via = if (estado.usandoRoot) "root" else "Shizuku"
            Text("Listo para aligerar (vía $via)", style = MaterialTheme.typography.titleMedium)
            Text("Memoria del celular: ${gigas(estado.memoria)}")
            estado.espacio?.let { Text("Almacenamiento libre: ${gigas(it.libre)} de ${gigas(it.total)}") }
            Text("Animaciones: " + if (estado.animacionesRapidas) "rápidas" else "normales")
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TarjetaAcciones(estado: EstadoUi, vm: AligerarViewModel) {
    Card {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Mejoras rápidas", style = MaterialTheme.typography.titleMedium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (estado.animacionesRapidas) {
                    OutlinedButton(onClick = { vm.animacionesNormales() }, enabled = !estado.trabajando) {
                        Text("Animaciones normales")
                    }
                } else {
                    FilledTonalButton(onClick = { vm.acelerarAnimaciones() }, enabled = !estado.trabajando) {
                        Text("Acelerar animaciones")
                    }
                }
                FilledTonalButton(onClick = { vm.vaciarCaches() }, enabled = !estado.trabajando) {
                    Text("Vaciar cachés")
                }
                FilledTonalButton(onClick = { vm.optimizar() }, enabled = !estado.trabajando) {
                    Text("Optimizar el sistema")
                }
            }
            Text(
                "«Optimizar» recompila solo las partes clave del sistema para que arranque más ligero. " +
                    "No borra ni desactiva nada.",
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
private fun TarjetaApps(estado: EstadoUi, vm: AligerarViewModel) {
    val instaladas = estado.apps.filter { it.instalada }
    Card {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Aplicaciones de relleno", style = MaterialTheme.typography.titleMedium)
            if (instaladas.isEmpty()) {
                Text("No se encontró ninguna de la lista en este celular.")
                return@Column
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onClick = { vm.marcarRecomendadas() }, enabled = !estado.trabajando) { Text("Marcar las recomendadas") }
            }
            instaladas.forEach { FilaApp(it, vm, !estado.trabajando) }

            val marcadas = instaladas.count { it.seleccionada }
            Button(
                onClick = { vm.desactivarSeleccionadas() },
                enabled = !estado.trabajando && marcadas > 0,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Desactivar las marcadas ($marcadas)") }
        }
    }
}

@Composable
private fun FilaApp(a: AppUi, vm: AligerarViewModel, libre: Boolean) {
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
        if (a.desactivada) {
            Column(Modifier.weight(1f)) {
                Text(a.app.nombre, fontWeight = FontWeight.Medium)
                Text("Desactivada", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
            }
            TextButton(onClick = { vm.restaurar(a.app.paquete) }, enabled = libre) { Text("Reactivar") }
        } else {
            Checkbox(checked = a.seleccionada, enabled = libre, onCheckedChange = { vm.alternarSeleccion(a.app.paquete) })
            Column(Modifier.weight(1f)) {
                Row {
                    Text(a.app.nombre, fontWeight = FontWeight.Medium)
                    if (a.app.grupo == Grupo.RECOMENDADA) {
                        Text("  · recomendada", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
                    }
                }
                Text(a.app.detalle, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
    Divider()
}

@Composable
private fun TarjetaTerminal(estado: EstadoUi) {
    val avance = rememberScrollState()
    LaunchedEffect(estado.terminal.size, avance.maxValue) { avance.scrollTo(avance.maxValue) }
    Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant)) {
        Column(Modifier.padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Detalle", style = MaterialTheme.typography.titleSmall)
                if (estado.trabajando) {
                    Spacer(Modifier.padding(8.dp))
                    CircularProgressIndicator(Modifier.padding(2.dp))
                }
            }
            Spacer(Modifier.padding(4.dp))
            Column(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 220.dp)
                    .verticalScroll(avance),
            ) {
                estado.terminal.takeLast(200).forEach {
                    Text(it, fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
