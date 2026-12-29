package com.renueva.aligerar.core

/**
 * Lista cerrada de aplicaciones de relleno que se pueden desactivar, y partes del sistema que
 * vale la pena optimizar. Traducido de `core/src/ligero.rs` de Renueva (la app de Windows).
 *
 * Reglas que no se relajan (ver CLAUDE.md del repositorio):
 *  - La app NUNCA desactiva un paquete que no esté en [APPS].
 *  - Nada se borra: solo se desactiva (`pm disable-user`) y se puede volver a activar (`pm enable`).
 *  - No entra ningún paquete del que dependan llamadas, mensajes, contactos, pantalla de inicio,
 *    teclado, ajustes o la interfaz del sistema.
 */

/** A qué grupo pertenece una aplicación de la lista. */
enum class Grupo {
    /** Trabaja a escondidas (publicidad, instaladores): nadie la echa de menos. */
    RECOMENDADA,

    /** Tiene una función visible: decide la persona. */
    OPCIONAL,
}

/** Una aplicación de la lista cerrada. */
data class App(
    val paquete: String,
    val nombre: String,
    val detalle: String,
    val grupo: Grupo,
)

private fun rec(paquete: String, nombre: String, detalle: String) =
    App(paquete, nombre, detalle, Grupo.RECOMENDADA)

private fun opc(paquete: String, nombre: String, detalle: String) =
    App(paquete, nombre, detalle, Grupo.OPCIONAL)

/**
 * Lista cerrada: la app nunca desactiva un paquete que no esté aquí. Solo entran paquetes de los
 * que no dependen llamadas, mensajes, contactos, pantalla de inicio ni ajustes.
 */
val APPS: List<App> = listOf(
    rec("com.facebook.system", "Instalador de Facebook", "Instala y actualiza aplicaciones de Facebook sin preguntar."),
    rec("com.facebook.appmanager", "Gestor de Facebook", "Actualiza Facebook en segundo plano."),
    rec("com.facebook.services", "Servicios de Facebook", "Funciona aunque no uses Facebook."),
    rec("com.LogiaGroup.LogiaDeck", "DT Ignite", "Instala aplicaciones publicitarias del operador."),
    rec("com.dti.samsung", "DT Ignite (Samsung)", "Instala aplicaciones publicitarias del operador."),
    rec("com.dti.tracfone", "DT Ignite (Tracfone)", "Instala aplicaciones publicitarias del operador."),
    rec("com.ironsrc.aura.tmo", "AppCloud (T-Mobile)", "Recomienda e instala aplicaciones."),
    rec("com.aura.oobe.samsung", "AppCloud (Samsung)", "Recomienda e instala aplicaciones."),
    rec("com.netflix.partner.activation", "Activador de Netflix", "Solo sirve para promocionar Netflix."),
    rec("com.google.android.feedback", "Comentarios a Google", "Envía informes de errores."),
    rec("com.samsung.android.rubin.app", "Servicio de personalización", "Recoge datos de uso para personalizar sugerencias y anuncios."),
    rec("com.dti.att", "DT Ignite (AT&T)", "Instala aplicaciones publicitarias del operador."),
    rec("com.dti.cricket", "DT Ignite (Cricket)", "Instala aplicaciones publicitarias del operador."),
    rec("com.ironsource.appcloud.oobe.samsung", "AppCloud (configuración)", "Ofrece aplicaciones al configurar el celular."),
    rec("com.google.android.printservice.recommendation", "Sugerencias de impresión", "Recomienda servicios de impresión en la nube."),
    opc("com.facebook.katana", "Facebook", "La aplicación de Facebook."),
    opc("com.samsung.android.bixby.agent", "Bixby", "El asistente de voz de Samsung."),
    opc("com.samsung.android.bixby.wakeup", "Activación de Bixby", "Escucha para abrir Bixby con la voz."),
    opc("com.samsung.android.visionintelligence", "Bixby Vision", "Reconoce objetos con la cámara."),
    opc("com.samsung.android.app.spage", "Samsung Free / Bixby Home", "Noticias al deslizar la pantalla de inicio."),
    opc("com.samsung.android.arzone", "Zona RA", "Efectos de realidad aumentada."),
    opc("com.samsung.android.aremoji", "AR Emoji", "Muñecos animados con tu cara."),
    opc("com.samsung.android.game.gamehome", "Game Launcher", "Carpeta de juegos de Samsung."),
    opc("com.samsung.android.tvplus", "Samsung TV Plus", "Canales de televisión por internet."),
    opc("com.samsung.android.app.tips", "Consejos", "Trucos de uso de Samsung."),
    opc("com.samsung.sree", "Global Goals", "Donaciones y publicidad en la pantalla de bloqueo."),
    opc("com.sec.android.app.kidshome", "Modo niños", "Pantalla especial para niños."),
    opc("com.microsoft.skydrive", "OneDrive", "Copia de archivos en la nube de Microsoft. No la quites si guardas ahí tus fotos."),
    opc("com.linkedin.android", "LinkedIn", "La aplicación de LinkedIn."),
    opc("com.netflix.mediaclient", "Netflix", "La aplicación de Netflix."),
    opc("com.google.android.apps.tachyon", "Google Meet", "Videollamadas de Google."),
    opc("com.google.android.videos", "Google TV", "Películas y series de Google."),
    opc("com.google.android.apps.youtube.music", "YouTube Music", "Música de Google."),
    opc("com.google.android.apps.magazines", "Google Noticias", "Noticias de Google."),
    opc("com.att.dh", "Device Help (AT&T)", "Ayuda del operador AT&T."),
    opc("com.att.myWireless", "myAT&T", "Tu cuenta de AT&T."),
    opc("com.vzw.hss.myverizon", "My Verizon", "Tu cuenta de Verizon."),
    opc("com.sec.android.app.sbrowser", "Samsung Internet", "El navegador de Samsung. Puedes usar Chrome en su lugar."),
    opc("com.samsung.android.app.notes", "Samsung Notes", "La aplicación de notas de Samsung."),
    opc("com.samsung.android.scloud", "Samsung Cloud", "Copia de datos en la nube de Samsung. No la quites si guardas ahí tus cosas."),
    opc("com.samsung.android.email.provider", "Correo de Samsung", "La aplicación de correo de Samsung. Puedes usar Gmail."),
    opc("com.sec.android.app.samsungapps", "Galaxy Store", "La tienda de aplicaciones de Samsung."),
    opc("com.samsung.android.game.gametools", "Herramientas de juego", "Barra de ajustes que aparece mientras juegas."),
    opc("com.google.android.youtube", "YouTube", "La aplicación de YouTube."),
    opc("com.google.android.apps.docs", "Google Drive", "Archivos en la nube de Google. No la quites si guardas ahí tus documentos."),
)

/** Busca una aplicación de la lista por su nombre de paquete. */
fun app(paquete: String): App? = APPS.firstOrNull { it.paquete == paquete }

/**
 * Partes del sistema que más se notan en el arranque y el uso diario. «Optimizar el sistema»
 * recompila solo estas, para que tarde poco y mejore justo lo que la persona siente. Se busca por
 * fragmento del nombre porque cambia según el fabricante; nunca desactiva nada, solo recompila.
 */
val NUCLEO: List<String> = listOf(
    "systemui", "launcher", "settings", "dialer", "incallui", "contacts",
    "mms", "messaging", "inputmethod", "honeyboard", "camera", "gallery", "webview",
)

/** ¿Vale la pena optimizar este paquete por su efecto en el rendimiento? */
fun esNucleo(paquete: String): Boolean = NUCLEO.any { paquete.contains(it) }

/** Las tres escalas de animación de Android. */
val ANIMACIONES: List<String> =
    listOf("window_animation_scale", "transition_animation_scale", "animator_duration_scale")

/** La mitad de lo normal: se siente más ágil sin que nada aparezca de golpe. */
const val ANIMACION_RAPIDA: String = "0.5"

/**
 * Paquetes esenciales que la app se niega a desactivar aunque alguien los pida. Es un cinturón de
 * seguridad extra: la lista [APPS] ya los deja fuera, pero esto lo comprueba otra vez antes de actuar.
 */
val ESENCIALES: List<String> = listOf(
    "com.android.", "com.google.android.gms", "com.google.android.gsf",
    "launcher", "dialer", "telephony", "messaging", "contacts",
    "inputmethod", "honeyboard", "systemui", "settings", "knox",
)

/** ¿Es un paquete que no se puede tocar bajo ningún concepto? */
fun esEsencial(paquete: String): Boolean = ESENCIALES.any { paquete.contains(it) }

/**
 * Lee la salida de `pm list packages`: cada línea empieza por `package:`.
 */
fun paquetes(texto: String): Set<String> =
    texto.lineSequence()
        .mapNotNull { it.trim().removePrefix("package:").takeIf { p -> p != it.trim() } }
        .map { it.trim() }
        .filter { it.isNotEmpty() }
        .toSet()

/**
 * Un valor de escala tal como lo devuelve `settings get`: vacío o `null` es «sin valor». Un texto
 * que no sea un número entre 0 y 10 no se acepta, porque después se vuelve a escribir en el sistema.
 */
fun escala(texto: String): Result<String?> {
    val v = texto.trim()
    return when {
        v.isEmpty() || v == "null" -> Result.success(null)
        v.toFloatOrNull()?.let { it in 0.0f..10.0f } == true -> Result.success(v)
        else -> Result.failure(IllegalArgumentException("escala no válida: $v"))
    }
}
