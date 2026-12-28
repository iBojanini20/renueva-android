package com.renueva.aligerar

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.viewmodel.compose.viewModel
import com.renueva.aligerar.ui.AligerarViewModel
import com.renueva.aligerar.ui.PantallaAligerar
import com.renueva.aligerar.ui.theme.RenuevaAligerarTheme
import rikka.shizuku.Shizuku

/**
 * Única pantalla de la app. Escucha a Shizuku (cuando se conecta, se desconecta o responde al
 * permiso) y, en cada caso, vuelve a mirar el estado del celular.
 */
class MainActivity : ComponentActivity() {

    private lateinit var vm: AligerarViewModel

    private val alConectar = Shizuku.OnBinderReceivedListener { vm.refrescar() }
    private val alDesconectar = Shizuku.OnBinderDeadListener { vm.refrescar() }
    private val alResponderPermiso =
        Shizuku.OnRequestPermissionResultListener { _, _ -> vm.refrescar() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            vm = viewModel()
            RenuevaAligerarTheme {
                PantallaAligerar(vm)
            }
        }

        runCatching {
            Shizuku.addBinderReceivedListenerSticky(alConectar)
            Shizuku.addBinderDeadListener(alDesconectar)
            Shizuku.addRequestPermissionResultListener(alResponderPermiso)
        }
    }

    override fun onResume() {
        super.onResume()
        if (::vm.isInitialized) {
            vm.comprobarRoot()
            vm.refrescar()
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        runCatching {
            Shizuku.removeBinderReceivedListener(alConectar)
            Shizuku.removeBinderDeadListener(alDesconectar)
            Shizuku.removeRequestPermissionResultListener(alResponderPermiso)
        }
    }
}
