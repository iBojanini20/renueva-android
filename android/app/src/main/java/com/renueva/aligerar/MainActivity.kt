package com.renueva.aligerar

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import com.renueva.aligerar.ui.AligerarViewModel
import com.renueva.aligerar.ui.PantallaAligerar
import com.renueva.aligerar.ui.theme.RenuevaAligerarTheme
import rikka.shizuku.Shizuku

/**
 * Única pantalla de la app. Escucha a Shizuku (cuando se conecta, se desconecta o responde al
 * permiso) y, en cada caso, vuelve a mirar el estado del celular.
 */
class MainActivity : ComponentActivity() {

    private val vm: AligerarViewModel by viewModels()

    private val alConectar = Shizuku.OnBinderReceivedListener { vm.refrescar() }
    private val alDesconectar = Shizuku.OnBinderDeadListener { vm.refrescar() }
    private val alResponderPermiso =
        Shizuku.OnRequestPermissionResultListener { _, _ -> vm.refrescar() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            RenuevaAligerarTheme { PantallaAligerar(vm) }
        }
        Shizuku.addBinderReceivedListenerSticky(alConectar)
        Shizuku.addBinderDeadListener(alDesconectar)
        Shizuku.addRequestPermissionResultListener(alResponderPermiso)
    }

    override fun onResume() {
        super.onResume()
        vm.refrescar()
        vm.informeDelDia()
    }

    override fun onDestroy() {
        super.onDestroy()
        Shizuku.removeBinderReceivedListener(alConectar)
        Shizuku.removeBinderDeadListener(alDesconectar)
        Shizuku.removeRequestPermissionResultListener(alResponderPermiso)
    }
}
