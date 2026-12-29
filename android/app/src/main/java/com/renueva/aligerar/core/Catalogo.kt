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
    // Xiaomi, Redmi y POCO
    rec("com.miui.msa.global", "Anuncios de Xiaomi (MSA)", "Muestra publicidad dentro del sistema."),
    rec("com.miui.analytics", "Estadísticas de Xiaomi", "Recoge datos de uso y los envía a Xiaomi."),
    rec("com.miui.bugreport", "Comentarios a Xiaomi", "Envía informes de errores."),
    opc("com.miui.hybrid", "Quick Apps (Xiaomi)", "Aplicaciones sin instalar, con publicidad."),
    opc("com.miui.android.fashiongallery", "Carrusel de fondos (Xiaomi)", "Cambia la foto de la pantalla de bloqueo."),
    opc("com.xiaomi.mipicks", "GetApps", "La tienda de aplicaciones de Xiaomi. Puedes usar Google Play."),
    opc("com.mi.globalbrowser", "Mi Browser", "El navegador de Xiaomi. Quítalo solo si tienes otro, como Chrome."),
    opc("com.miui.videoplayer", "Mi Video", "Videos de Xiaomi, con publicidad."),
    opc("com.miui.player", "Mi Music", "Música de Xiaomi."),
    opc("com.miui.yellowpage", "Páginas amarillas (Xiaomi)", "Teléfonos de empresas y servicios."),
    opc("com.xiaomi.glgm", "Juegos de Xiaomi", "Catálogo de juegos."),
    opc("com.xiaomi.midrop", "ShareMe", "Pasa archivos a otro celular sin internet."),
    // Motorola
    rec("com.motorola.ccc.notification", "Avisos de Motorola", "Envía novedades, encuestas y promociones de Motorola."),
    rec("com.motorola.demo", "Modo demostración (Motorola)", "Solo sirve para exhibir el celular en tiendas."),
    rec("com.motorola.help", "Comentarios a Motorola", "Envía opiniones sobre el celular."),
    opc("com.motorola.genie", "Ayuda del dispositivo (Motorola)", "Soporte y revisión del celular."),
    opc("com.motorola.brapps", "App Box (Motorola)", "Recomienda aplicaciones."),
    opc("com.motorola.gamemode", "Gametime (Motorola)", "Barra de ajustes que aparece mientras juegas."),
    opc("com.motorola.mototour", "Moto Tour", "Recorrido que enseña a usar el celular."),
    // Oppo, Realme y OnePlus
    opc("com.heytap.browser", "Navegador de Oppo / Realme", "Tiene publicidad. Quítalo solo si tienes otro, como Chrome."),
    opc("com.heytap.market", "App Market (Oppo / Realme)", "La tienda de aplicaciones de la marca. Puedes usar Google Play."),
    opc("com.oppo.market", "App Market (Oppo)", "La tienda de aplicaciones de la marca. Puedes usar Google Play."),
    opc("com.heytap.pictorial", "Revista de la pantalla de bloqueo (Oppo / Realme)", "Cambia la foto de la pantalla de bloqueo."),
    opc("com.heytap.cloud", "HeyTap Cloud", "Copia de datos en la nube de Oppo. No la quites si guardas ahí tus cosas."),
    opc("com.heytap.music", "Música de Oppo / Realme", "El reproductor de la marca."),
    opc("com.coloros.operationtips", "Consejos (Oppo / Realme)", "Trucos de uso."),
    // Vivo
    rec("com.vivo.feedback", "Comentarios a Vivo", "Envía opiniones sobre el celular."),
    opc("com.vivo.browser", "Navegador de Vivo", "Quítalo solo si tienes otro, como Chrome."),
    opc("com.vivo.appstore", "V-Appstore", "La tienda de aplicaciones de Vivo. Puedes usar Google Play."),
    opc("com.vivo.magazine", "Revista de la pantalla de bloqueo (Vivo)", "Cambia la foto de la pantalla de bloqueo."),
    opc("com.vivo.assistant", "Asistente de Vivo", "Sugerencias y tarjetas de la marca."),
    // Tecno, Infinix e itel
    rec("com.transsion.statisticalsales", "Estadísticas de ventas (Tecno / Infinix)", "Informa a la marca de que el celular se vendió."),
    opc("com.transsnet.store", "Palm Store", "Tienda de aplicaciones con mucha publicidad. Puedes usar Google Play."),
    opc("com.transsion.magazineservice.hios", "Revista de la pantalla de bloqueo (Tecno)", "Noticias y fotos en la pantalla de bloqueo."),
    opc("com.transsion.magazineservice.xos", "Revista de la pantalla de bloqueo (Infinix)", "Noticias y fotos en la pantalla de bloqueo."),
    opc("com.transsion.aivoiceassistant", "Folax", "El asistente de voz de Tecno e Infinix."),
    opc("com.transsion.carlcare", "Carlcare", "Garantía y servicio técnico de Tecno e Infinix."),
    opc("com.transsion.tips", "Consejos (Tecno / Infinix)", "Trucos de uso."),
    // Huawei. AppGallery no entra: en los modelos sin Google es la única tienda.
    opc("com.huawei.browser", "Navegador de Huawei", "Quítalo solo si tienes otro: en los modelos sin Google puede ser el único."),
    opc("com.huawei.tips", "Consejos (Huawei)", "Trucos de uso."),
    opc("com.huawei.android.tips", "Consejos (Huawei, versión anterior)", "Trucos de uso."),
    opc("com.huawei.magazine", "Revista de la pantalla de bloqueo (Huawei)", "Cambia la foto de la pantalla de bloqueo."),
    opc("com.huawei.music", "Huawei Music", "El reproductor de Huawei."),
    opc("com.huawei.videoeditor", "Petal Clip", "El editor de video de Huawei."),
    opc("com.huawei.hiassistantoversea", "Asistente de Huawei", "El asistente de voz de la marca."),
    opc("com.huawei.hicloud", "Huawei Cloud", "Copia de datos en la nube de Huawei. No la quites si guardas ahí tus cosas."),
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
