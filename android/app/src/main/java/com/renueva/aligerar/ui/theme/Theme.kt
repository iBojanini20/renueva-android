package com.renueva.aligerar.ui.theme

import android.app.Activity
import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

private val Verde = Color(0xFF2E7D32)
private val VerdeClaro = Color(0xFFA5D6A7)

private val ColoresClaros = lightColorScheme(
    primary = Verde,
    secondary = Color(0xFF00695C),
)

private val ColoresOscuros = darkColorScheme(
    primary = VerdeClaro,
    secondary = Color(0xFF80CBC4),
)

@Composable
fun RenuevaAligerarTheme(
    oscuro: Boolean = isSystemInDarkTheme(),
    colorDinamico: Boolean = true,
    content: @Composable () -> Unit,
) {
    val esquema = when {
        colorDinamico && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val ctx = LocalContext.current
            if (oscuro) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
        }
        oscuro -> ColoresOscuros
        else -> ColoresClaros
    }
    MaterialTheme(
        colorScheme = esquema,
        typography = Typography(),
        content = content,
    )
}
