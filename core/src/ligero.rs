//! Aligerar un celular sin cambiarle el sistema. No necesita desbloqueo ni borra nada,
//! y todo lo que cambia queda anotado para poder devolverlo a como estaba.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Grupo {
    /// Trabaja a escondidas (publicidad, instaladores): nadie la echa de menos.
    Recomendada,
    /// Tiene una función visible: decide la persona.
    Opcional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct App {
    pub paquete: &'static str,
    pub nombre: &'static str,
    pub detalle: &'static str,
    pub grupo: Grupo,
}

const fn rec(paquete: &'static str, nombre: &'static str, detalle: &'static str) -> App {
    App { paquete, nombre, detalle, grupo: Grupo::Recomendada }
}
const fn opc(paquete: &'static str, nombre: &'static str, detalle: &'static str) -> App {
    App { paquete, nombre, detalle, grupo: Grupo::Opcional }
}

/// Lista cerrada: la app nunca desactiva un paquete que no esté aquí. Solo entran paquetes
/// de los que no dependen llamadas, mensajes, contactos, pantalla de inicio ni ajustes.
pub const APPS: &[App] = &[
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
];

pub fn app(paquete: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.paquete == paquete)
}

/// Partes del sistema que más se notan en el arranque y el uso diario. «Optimizar» recompila solo
/// estas, para que tarde poco y mejore justo lo que la persona siente. Se busca por fragmento del
/// nombre porque cambia según el fabricante; nunca desactiva nada, solo recompila.
pub const NUCLEO: &[(&str, &str)] = &[
    ("systemui", "Interfaz del sistema"), ("launcher", "Pantalla de inicio"),
    ("settings", "Ajustes"), ("dialer", "Teléfono"), ("incallui", "Teléfono"),
    ("contacts", "Contactos"), ("mms", "Mensajes"), ("messaging", "Mensajes"),
    ("inputmethod", "Teclado"), ("honeyboard", "Teclado"), ("camera", "Cámara"),
    ("gallery", "Galería"), ("webview", "Navegador integrado"),
];

/// ¿Vale la pena optimizar este paquete por su efecto en el rendimiento?
pub fn es_nucleo(paquete: &str) -> bool {
    NUCLEO.iter().any(|(k, _)| paquete.contains(k))
}

/// Nombre entendible del componente del sistema al que pertenece el paquete.
pub fn rol(paquete: &str) -> Option<&'static str> {
    NUCLEO.iter().find(|(k, _)| paquete.contains(k)).map(|(_, n)| *n)
}

pub const ANIMACIONES: [&str; 3] = ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"];
/// La mitad de lo normal: se siente más ágil sin que nada aparezca de golpe.
pub const ANIMACION_RAPIDA: &str = "0.5";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Espacio {
    pub total: u64,
    pub libre: u64,
}

/// Una app de la persona (de terceros) que lleva tiempo sin abrirse en primer plano.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SinUso {
    pub paquete: String,
    pub nombre: String,
    /// Días sin abrirla; `None` si el celular no guarda ningún registro de uso suyo.
    pub dias: Option<u32>,
}

/// 90 días ≈ 3 meses; 180 ≈ 6 meses.
pub const TRES_MESES: u32 = 90;
pub const SEIS_MESES: u32 = 180;

/// Día absoluto (días desde 1970-01-01) de una fecha civil. Algoritmo de H. Hinnant; sirve para
/// restar fechas sin librerías externas.
fn dias_civiles(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Convierte una fecha «YYYY-MM-DD…» (como la de `usagestats` o `date`) en día absoluto.
/// `None` si el año es anterior a 2008: la wiki de Android usa 1969 para «sin registro».
pub fn fecha_a_dia(s: &str) -> Option<i64> {
    let s = s.trim().trim_start_matches('"');
    let mut p = s.splitn(3, '-');
    let y: i64 = p.next()?.parse().ok()?;
    let m: i64 = p.next()?.parse().ok()?;
    let d: i64 = p.next()?.get(..2)?.parse().ok()?;
    if y < 2008 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(dias_civiles(y, m, d))
}

/// Último uso en primer plano (máximo `lastTimeUsed`) por paquete, leído de `dumpsys usagestats`.
/// Las filas de eventos empiezan por `time=`, no por `package=`, así que se saltan solas.
pub fn ultimos_usos(texto: &str) -> BTreeMap<String, i64> {
    let mut m = BTreeMap::new();
    for l in texto.lines() {
        let l = l.trim();
        let Some(resto) = l.strip_prefix("package=") else { continue };
        let Some(pkg) = resto.split_whitespace().next() else { continue };
        let Some(i) = l.find("lastTimeUsed=\"") else { continue };
        if let Some(dia) = fecha_a_dia(&l[i + "lastTimeUsed=\"".len()..]) {
            let e = m.entry(pkg.to_string()).or_insert(dia);
            *e = (*e).max(dia);
        }
    }
    m
}

/// Nombre legible a partir del identificador del paquete: el último trozo, con mayúscula inicial.
pub fn nombre_paquete(pkg: &str) -> String {
    let seg = pkg.rsplit('.').find(|s| !s.is_empty()).unwrap_or(pkg);
    let mut c = seg.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => pkg.to_string(),
    }
}

/// Apps de terceros sin abrir desde hace al menos `umbral` días (o sin registro de uso), de más
/// a menos tiempo sin uso. Excluye las que nunca deben tocarse (las de `excluir`: teclado y
/// lanzador actuales).
pub fn sin_uso(terceros: &BTreeSet<String>, usos: &BTreeMap<String, i64>, hoy: i64, umbral: u32, excluir: &BTreeSet<String>) -> Vec<SinUso> {
    let mut v: Vec<SinUso> = terceros
        .iter()
        .filter(|p| !excluir.contains(p.as_str()))
        .filter_map(|p| {
            let dias = usos.get(p).map(|u| (hoy - u).max(0) as u32);
            match dias {
                Some(d) if d < umbral => None,
                _ => Some(SinUso { paquete: p.clone(), nombre: nombre_paquete(p), dias }),
            }
        })
        .collect();
    // Sin registro cuenta como «mucho tiempo»: va primero.
    v.sort_by_key(|s| std::cmp::Reverse(s.dias.unwrap_or(u32::MAX)));
    v
}

#[derive(Debug, Clone, Serialize)]
pub struct Analisis {
    pub memoria: Option<u64>,
    pub espacio: Option<Espacio>,
    pub apps: Vec<App>,
    /// Apps tuyas (de terceros) que llevas tiempo sin abrir. La interfaz filtra por 3 o 6 meses.
    pub sin_uso: Vec<SinUso>,
    pub animaciones_rapidas: bool,
    /// Cambios hechos por Renueva que se pueden deshacer.
    pub por_deshacer: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Informe {
    pub hechas: Vec<String>,
    pub fallidas: Vec<String>,
    pub liberado: u64,
}

/// Lo que Renueva cambió en un celular. Se anota antes de cada cambio.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registro {
    pub desactivadas: BTreeSet<String>,
    /// Apps tuyas (de terceros) desactivadas por no usarlas. Se deshacen igual, pero no están
    /// en la lista cerrada, así que se guardan aparte.
    #[serde(default)]
    pub sin_uso: BTreeSet<String>,
    /// Valor anterior; `None` si el celular no tenía ninguno.
    pub animaciones: BTreeMap<String, Option<String>>,
}

impl Registro {
    pub fn cambios(&self) -> usize {
        self.desactivadas.len() + self.sin_uso.len() + usize::from(!self.animaciones.is_empty())
    }
}

/// Hoja de recuperación legible: qué cambió «Aligerar» y los comandos exactos para deshacerlo a mano,
/// por si Renueva ya no está. Pensada para abrirse con el Bloc de notas.
pub fn respaldo_texto(serie: &str, r: &Registro) -> String {
    let mut s = String::new();
    s.push_str("Hoja de recuperación de «Aligerar» (Renueva)\n");
    s.push_str(&format!("Celular: {serie}\n"));
    s.push_str("Guarda este archivo: te dice cómo dejar el celular como estaba, aunque Renueva ya no esté.\n");
    if r.cambios() == 0 {
        s.push_str("\nNo hay cambios que deshacer.\n");
        return s;
    }
    if !r.desactivadas.is_empty() {
        s.push_str("\nAplicaciones desactivadas. Para reactivarlas, conecta el celular por USB con la\n");
        s.push_str("depuración activada y ejecuta cada línea con adb:\n\n");
        for p in &r.desactivadas {
            let nombre = app(p).map_or(p.as_str(), |a| a.nombre);
            s.push_str(&format!("  {nombre} ({p})\n    adb shell pm enable --user 0 {p}\n"));
        }
    }
    if !r.sin_uso.is_empty() {
        s.push_str("\nApps tuyas desactivadas por no usarlas. Para reactivar cualquiera:\n\n");
        for p in &r.sin_uso {
            s.push_str(&format!("  {} ({p})\n    adb shell pm enable --user 0 {p}\n", nombre_paquete(p)));
        }
    }
    if !r.animaciones.is_empty() {
        s.push_str("\nAnimaciones cambiadas. Para restaurarlas:\n\n");
        for (clave, valor) in &r.animaciones {
            match valor {
                Some(v) => s.push_str(&format!("  {clave}: antes {v}\n    adb shell settings put global {clave} {v}\n")),
                None => s.push_str(&format!("  {clave}: antes no tenía valor\n    adb shell settings delete global {clave}\n")),
            }
        }
    }
    s
}

pub fn paquetes(texto: &str) -> BTreeSet<String> {
    texto.lines().filter_map(|l| l.trim().strip_prefix("package:")).map(|p| p.trim().to_string()).collect()
}

/// Lee `df -k /data`: … bloques, usados, disponibles, porcentaje, ruta.
pub fn espacio(df: &str) -> Option<Espacio> {
    let campos: Vec<&str> = df.lines().skip(1).flat_map(str::split_whitespace).collect();
    let i = campos.iter().position(|c| c.ends_with('%'))?;
    let kb = |n: usize| campos.get(i.checked_sub(n)?)?.parse::<u64>().ok();
    Some(Espacio { total: kb(3)? * 1024, libre: kb(1)? * 1024 })
}

pub fn memoria(meminfo: &str) -> Option<u64> {
    let kb: u64 = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"))?.split_whitespace().next()?.parse().ok()?;
    Some(kb * 1024)
}

/// Un valor de escala tal como lo devuelve `settings get`: vacío o `null` es «sin valor».
/// Un texto que no sea un número no se acepta, porque después se vuelve a escribir.
pub fn escala(texto: &str) -> Result<Option<String>, ()> {
    match texto.trim() {
        "" | "null" => Ok(None),
        v if v.parse::<f32>().is_ok_and(|n| (0.0..=10.0).contains(&n)) => Ok(Some(v.to_string())),
        _ => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_lista_no_toca_lo_esencial() {
        let mut vistos = BTreeSet::new();
        for a in APPS {
            assert!(vistos.insert(a.paquete), "repetido: {}", a.paquete);
            assert!(a.paquete.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_'));
            for p in ["com.android.", "com.google.android.gms", "com.google.android.gsf", "launcher", "dialer", "telephony", "messaging", "contacts", "inputmethod", "honeyboard", "systemui", "settings", "knox"] {
                assert!(!a.paquete.contains(p), "{} es esencial", a.paquete);
            }
        }
    }

    #[test]
    fn la_hoja_de_recuperacion_dice_como_restaurar() {
        let mut r = Registro::default();
        r.desactivadas.insert("com.facebook.system".into());
        r.animaciones.insert("window_animation_scale".into(), Some("1.0".into()));
        r.animaciones.insert("animator_duration_scale".into(), None);
        let t = respaldo_texto("SERIE123", &r);
        assert!(t.contains("adb shell pm enable --user 0 com.facebook.system"));
        assert!(t.contains("Instalador de Facebook"));
        assert!(t.contains("adb shell settings put global window_animation_scale 1.0"));
        assert!(t.contains("adb shell settings delete global animator_duration_scale"));
    }

    #[test]
    fn el_nucleo_son_partes_del_sistema() {
        for p in ["com.android.systemui", "com.sec.android.app.launcher", "com.samsung.android.dialer", "com.android.settings", "com.google.android.inputmethod.latin", "com.sec.android.app.camera"] {
            assert!(es_nucleo(p), "{p} debería ser núcleo");
        }
        for p in ["com.facebook.katana", "com.microsoft.skydrive", "com.netflix.mediaclient", "com.samsung.android.bixby.agent"] {
            assert!(!es_nucleo(p), "{p} no es núcleo");
        }
    }

    #[test]
    fn detecta_las_apps_sin_usar() {
        let usagestats = "\
            Last 24 hours:\n\
              time=\"2026-12-28 10:00:00\" type=ACTIVITY_RESUMED package=com.ejemplo.banco flags=0x0\n\
              package=com.ejemplo.banco totalTimeUsed=\"00:10\" lastTimeUsed=\"2026-12-20 10:00:00\" appLaunchCount=3\n\
              package=com.ejemplo.juego totalTimeUsed=\"00:00\" lastTimeUsed=\"2026-05-01 09:00:00\" appLaunchCount=0\n\
              package=com.ejemplo.juego totalTimeUsed=\"00:00\" lastTimeUsed=\"2026-03-01 09:00:00\" appLaunchCount=0\n\
              package=com.ejemplo.linterna totalTimeUsed=\"00:00\" lastTimeUsed=\"2026-09-10 09:00:00\" appLaunchCount=1\n\
              package=com.teclado.mio totalTimeUsed=\"00:00\" lastTimeUsed=\"2026-02-01 09:00:00\" appLaunchCount=0\n";
        let hoy = fecha_a_dia("2026-12-29").unwrap();
        let usos = ultimos_usos(usagestats);
        // De dos filas del mismo paquete se queda con la más reciente.
        assert_eq!(usos["com.ejemplo.juego"], fecha_a_dia("2026-05-01").unwrap());
        let terceros: BTreeSet<String> = ["com.ejemplo.banco", "com.ejemplo.juego", "com.ejemplo.linterna", "com.teclado.mio", "com.ejemplo.sinregistro"]
            .iter().map(|s| s.to_string()).collect();
        let excluir: BTreeSet<String> = ["com.teclado.mio".to_string()].into();
        let codigos = |u| sin_uso(&terceros, &usos, hoy, u, &excluir).into_iter().map(|s| s.paquete).collect::<Vec<_>>();
        // A 3 meses: juego, linterna y la sin registro; no el banco (reciente) ni el teclado (excluido).
        let tres = codigos(TRES_MESES);
        assert!(tres.contains(&"com.ejemplo.juego".to_string()) && tres.contains(&"com.ejemplo.linterna".to_string()) && tres.contains(&"com.ejemplo.sinregistro".to_string()));
        assert!(!tres.contains(&"com.ejemplo.banco".to_string()) && !tres.contains(&"com.teclado.mio".to_string()));
        // A 6 meses: la linterna (110 días) ya no entra.
        let seis = codigos(SEIS_MESES);
        assert!(seis.contains(&"com.ejemplo.juego".to_string()) && !seis.contains(&"com.ejemplo.linterna".to_string()));
        assert_eq!(nombre_paquete("com.alibaba.aliexpresshd"), "Aliexpresshd");
    }

    #[test]
    fn lee_espacio_memoria_y_escalas() {
        let e = espacio("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/dm-5 24000000 20000000 3900000 84% /data\n").unwrap();
        assert_eq!((e.total, e.libre), (24_000_000 * 1024, 3_900_000 * 1024));
        // Algunos celulares parten la línea cuando el nombre es largo.
        assert!(espacio("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/largo\n 10 5 5 50% /data").is_some());
        assert_eq!(espacio("df: error"), None);
        assert_eq!(memoria("MemTotal:        2806464 kB\nMemFree: 1 kB"), Some(2806464 * 1024));
        assert_eq!(escala("null\n"), Ok(None));
        assert_eq!(escala("1.0\n"), Ok(Some("1.0".into())));
        assert_eq!(escala("1; reboot"), Err(()));
    }
}
