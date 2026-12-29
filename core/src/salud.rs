//! Revisión del celular: cómo está (batería, espacio, parches…) y qué aplicaciones tienen permisos
//! que usan los fraudes y los programas espía. Solo lee: no cambia nada.
//!
//! Nunca afirma que una app sea un virus, porque desde aquí no se puede saber: dice qué puede hacer
//! y de dónde vino, y la persona decide. Lo que no se pudo leer se dice, no se da por bueno.

use crate::ligero::{self, Espacio};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Luz {
    /// El celular no da el dato. No es ni bueno ni malo.
    SinDatos,
    Verde,
    Amarillo,
    Rojo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Medida {
    pub id: &'static str,
    pub titulo: &'static str,
    pub luz: Luz,
    pub valor: String,
    pub consejo: String,
}

fn medida(id: &'static str, titulo: &'static str, luz: Luz, valor: impl Into<String>, consejo: impl Into<String>) -> Medida {
    Medida { id, titulo, luz, valor: valor.into(), consejo: consejo.into() }
}

/// Lo que una app puede hacer y que los fraudes aprovechan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Poder {
    Accesibilidad,
    Administrador,
    Avisos,
    Mensajes,
    Superpuesta,
    Instalar,
}

impl Poder {
    /// Con uno solo de estos ya se puede manejar el celular o impedir que se quite la app.
    fn fuerte(self) -> bool {
        matches!(self, Poder::Accesibilidad | Poder::Administrador)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppConPoder {
    pub paquete: String,
    pub nombre: String,
    pub luz: Luz,
    pub poderes: Vec<Poder>,
    /// Nombre de la tienda; `None` si se instaló por fuera o el celular no lo sabe.
    pub tienda: Option<&'static str>,
    /// No aparece en el menú de aplicaciones.
    pub sin_icono: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Salud {
    pub luz: Luz,
    pub titulo: &'static str,
    pub medidas: Vec<Medida>,
    pub apps: Vec<AppConPoder>,
    /// Comprobaciones de seguridad que este celular no permitió hacer.
    pub sin_comprobar: Vec<&'static str>,
}

/// Pantallas de ajustes que Renueva puede abrir en el celular. Abrir no cambia nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pantalla {
    App,
    Accesibilidad,
    Avisos,
    PlayProtect,
    Actualizar,
}

impl Pantalla {
    pub fn accion(self) -> &'static str {
        match self {
            Pantalla::App => "android.settings.APPLICATION_DETAILS_SETTINGS",
            Pantalla::Accesibilidad => "android.settings.ACCESSIBILITY_SETTINGS",
            Pantalla::Avisos => "android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS",
            Pantalla::PlayProtect => "com.google.android.gms.settings.VERIFY_APPS_SETTINGS",
            Pantalla::Actualizar => "android.settings.SYSTEM_UPDATE_SETTINGS",
        }
    }
}

const TIENDAS: &[(&str, &str)] = &[
    ("com.android.vending", "Google Play"),
    ("com.sec.android.app.samsungapps", "Galaxy Store"),
    ("com.samsung.android.themestore", "Galaxy Themes"),
    // Viene de fábrica en muchos celulares y actualiza Facebook, Messenger e Instagram.
    ("com.facebook.system", "el instalador de Facebook"),
    ("com.xiaomi.mipicks", "GetApps"),
    ("com.huawei.appmarket", "AppGallery"),
    ("com.heytap.market", "App Market"),
    ("com.oppo.market", "App Market"),
    ("com.vivo.appstore", "V-Appstore"),
    ("com.amazon.venezia", "Amazon Appstore"),
    ("org.fdroid.fdroid", "F-Droid"),
];

// --- Lectura ------------------------------------------------------------------------------

fn numero(texto: &str, clave: &str) -> Option<i64> {
    texto.lines().find_map(|l| l.trim().strip_prefix(clave)?.trim().parse().ok())
}

/// `pm list packages -i`: cada paquete con quien lo instaló (`null` si no se sabe).
pub fn instaladores(texto: &str) -> BTreeMap<String, String> {
    texto
        .lines()
        .filter_map(|l| {
            let (p, i) = l.trim().strip_prefix("package:")?.split_once("installer=")?;
            Some((p.trim().to_string(), i.trim().to_string()))
        })
        .collect()
}

/// Paquetes de una lista de componentes: `paquete/clase:paquete/clase`.
pub fn componentes(texto: &str) -> BTreeSet<String> {
    texto.trim().split(':').filter_map(|c| c.split_once('/')).map(|(p, _)| p.trim().to_string()).collect()
}

/// Administradores activos en `dumpsys device_policy`. Aquí no basta con que se nombre el paquete:
/// se va a señalar la app, así que se leen solo los encabezados de cada administrador.
pub fn administradores(texto: &str) -> BTreeSet<String> {
    texto
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let c = l.strip_prefix("admin=").or_else(|| l.strip_suffix(':'))?;
            let c = c.strip_prefix("ComponentInfo{").unwrap_or(c);
            let (p, _) = c.split_once('/')?;
            (p.contains('.') && !p.contains(' ')).then(|| p.to_string())
        })
        .collect()
}

/// Quien tiene la función de mensajes en `dumpsys role`.
pub fn mensajeria(texto: &str) -> BTreeSet<String> {
    let Some(i) = texto.find("name=android.app.role.SMS\n") else { return BTreeSet::new() };
    texto[i..].lines().skip(1).map(str::trim).take_while(|l| !l.starts_with("name=")).filter_map(|l| l.strip_prefix("holders=")).map(str::to_string).collect()
}

/// `cmd appops query-op … allow`: un paquete por línea. `None` si el celular no conoce la orden.
pub fn con_permiso(texto: &str) -> Option<BTreeSet<String>> {
    let l: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if l == ["No operations."] {
        return Some(BTreeSet::new());
    }
    l.iter().all(|p| p.contains('.') && !p.contains(' ')).then(|| l.iter().map(|p| p.to_string()).collect())
}

/// Paquetes con icono en el menú, de `cmd package query-activities --brief`.
pub fn con_icono(texto: &str) -> BTreeSet<String> {
    texto.lines().map(str::trim).filter(|l| !l.contains(' ')).filter_map(|l| l.split_once('/')).map(|(p, _)| p.to_string()).collect()
}

// --- Cómo está ----------------------------------------------------------------------------

/// El desgaste solo lo cuentan los Samsung, y su porcentaje no es de fiar por sí solo: en un A20 con
/// unas 1 288 cargas sigue diciendo 99 %. Por eso las cargas pesan más, y nunca se promete salud.
pub fn bateria(dumpsys: &str) -> Medida {
    let m = |luz, v: String, c: &str| medida("bateria", "Batería", luz, v, c);
    match numero(dumpsys, "health:") {
        Some(4 | 5 | 6) => return m(Luz::Rojo, "El celular informa una falla".into(), "Cámbiala cuanto antes. Si está hinchada, no lo cargues ni lo uses."),
        Some(3) => return m(Luz::Amarillo, "Demasiado caliente ahora mismo".into(), "Desconéctalo, déjalo enfriar y revisa otra vez."),
        _ => {}
    }
    let salud = numero(dumpsys, "mSavedBatteryAsoc:").filter(|n| (1..=100).contains(n));
    let cargas = numero(dumpsys, "mSavedBatteryUsage:").map(|n| n / 100).filter(|n| *n > 0);
    let texto = match (cargas, salud) {
        (Some(c), _) => format!("Unas {c} cargas completas"),
        (None, Some(s)) => format!("El celular calcula {s} % de su capacidad original"),
        (None, None) => return m(Luz::SinDatos, "Este celular no informa el desgaste".into(), "Si se descarga muy rápido o se apaga con carga, probablemente toque cambiarla."),
    };
    if salud.is_some_and(|s| s < 60) {
        m(Luz::Rojo, texto, "Está muy gastada. Cambiarla es barato y se nota mucho.")
    } else if salud.is_some_and(|s| s < 80) || cargas.is_some_and(|c| c >= 800) {
        m(Luz::Amarillo, texto, "Ya trabajó bastante. Si te dura poco, una batería nueva sale más barata que otro celular.")
    } else {
        m(Luz::Verde, texto, "No hay señales de desgaste.")
    }
}

pub fn espacio(e: Option<Espacio>) -> Medida {
    let m = |luz, v: String, c: &str| medida("espacio", "Espacio", luz, v, c);
    let Some(e) = e.filter(|e| e.total > 0) else {
        return m(Luz::SinDatos, "No se pudo leer".into(), "Míralo en Ajustes → Almacenamiento.");
    };
    let por_ciento = e.libre * 100 / e.total;
    let valor = format!("{por_ciento} % libre ({:.1} GB)", e.libre as f64 / 1e9);
    if por_ciento < 5 || e.libre < 1_000_000_000 {
        m(Luz::Rojo, valor, "Está casi lleno: va lento y puede dejar de actualizarse. Copia tus fotos y videos a otro lado y bórralos del celular.")
    } else if por_ciento < 15 {
        m(Luz::Amarillo, valor, "Queda poco. «Aligerar» puede recuperar una parte.")
    } else {
        m(Luz::Verde, valor, "Tiene espacio de sobra para trabajar bien.")
    }
}

pub fn memoria(bytes: Option<u64>) -> Medida {
    let m = |luz, v: String, c: &str| medida("memoria", "Memoria", luz, v, c);
    let Some(b) = bytes else { return m(Luz::SinDatos, "No se pudo leer".into(), "") };
    // Android informa un poco menos de la que se compró, porque el sistema se reserva una parte.
    let gb = b.div_ceil(1 << 30);
    let valor = format!("{gb} GB");
    match gb {
        0..=2 => m(Luz::Rojo, valor, "Muy poca para las aplicaciones de hoy. Usa versiones «Lite» o la página web, y aligéralo."),
        3 => m(Luz::Amarillo, valor, "Justa. Aligerarlo ayuda, porque deja menos aplicaciones trabajando a la vez."),
        _ => m(Luz::Verde, valor, "Suficiente para el uso diario."),
    }
}

/// `parche` es AAAA-MM-DD; `hoy`, el día según el celular.
pub fn parches(parche: Option<&str>, hoy: i64) -> Medida {
    let m = |luz, v: String, c: &str| medida("parches", "Parches de seguridad", luz, v, c);
    let Some(dia) = parche.and_then(ligero::fecha_a_dia) else {
        return m(Luz::SinDatos, "El celular no informa la fecha".into(), "Míralo en Ajustes → Acerca del teléfono.");
    };
    let meses = (hoy - dia).max(0) / 30;
    let valor = match meses {
        0 => "Al día".to_string(),
        1 => "Hace 1 mes".to_string(),
        2..=23 => format!("Hace {meses} meses"),
        _ => format!("Hace más de {} años", meses / 12),
    };
    if meses <= 6 {
        m(Luz::Verde, valor, "Recibe arreglos de seguridad.")
    } else if meses <= 18 {
        m(Luz::Amarillo, valor, "Se está quedando atrás. Mira si hay una actualización pendiente. Si tu celular dice que está actualizado, es que no hay nada más nuevo para él.")
    } else {
        m(Luz::Rojo, valor, "Lleva demasiado sin arreglos: para el banco y las compras, usa mejor otro celular. Si al buscar actualizaciones te dice que está actualizado, significa que ya no hay nada más nuevo para él, no que esté protegido. Un sistema nuevo, si existe para tu modelo, lo pone al día.")
    }
}

/// `consentimiento` y `activado` son los ajustes con los que Android guarda si Play Protect revisa apps.
pub fn play_protect(consentimiento: &str, activado: &str) -> Medida {
    let m = |luz, v: &str, c: &str| medida("play_protect", "Google Play Protect", luz, v, c);
    match (consentimiento.trim(), activado.trim()) {
        ("-1", _) | (_, "0") => m(Luz::Rojo, "Desactivado", "Es el antivirus de Google, y las estafas suelen pedir que lo apagues. Actívalo."),
        ("1", _) => m(Luz::Verde, "Activado", "Google revisa las aplicaciones que instalas."),
        _ => m(Luz::SinDatos, "Este celular no lo informa", "Compruébalo en Google Play → tu foto → Play Protect."),
    }
}

pub fn sistema(desbloqueado: Option<bool>, modificado: bool) -> Medida {
    let m = |luz, v: &str, c: &str| medida("sistema", "Sistema", luz, v, c);
    match (desbloqueado, modificado) {
        (_, true) => m(Luz::Amarillo, "No es el de fábrica", "Es normal si lo instalaste tú. Si lo compraste así, pregunta qué le pusieron: algunos bancos no funcionan."),
        (Some(true), _) => m(Luz::Amarillo, "Bootloader abierto", "Es normal si lo abriste tú. Si no, alguien pudo cambiar el sistema, y algunos bancos no funcionan."),
        (Some(false), _) => m(Luz::Verde, "Original y cerrado", "Nadie lo ha cambiado."),
        (None, _) => m(Luz::SinDatos, "Este celular no lo informa", ""),
    }
}

// --- Aplicaciones -------------------------------------------------------------------------

fn luz_app(poderes: &[Poder], de_tienda: bool, sin_icono: bool) -> Luz {
    let fuerte = poderes.iter().any(|p| p.fuerte());
    match de_tienda {
        // En las tiendas también se cuelan estafas: con un permiso fuerte conviene mirarla.
        true => if fuerte { Luz::Amarillo } else { Luz::Verde },
        false if fuerte || (sin_icono && !poderes.is_empty()) || poderes.len() >= 3 => Luz::Rojo,
        false if !poderes.is_empty() => Luz::Amarillo,
        // Sin permisos no es peligrosa aunque no tenga icono: temas, stickers y complementos son así.
        false => Luz::Verde,
    }
}

/// Apps de terceros que tienen algún poder o que no vinieron de una tienda, de más a menos urgente.
/// `iconos` es `None` si no se pudo saber cuáles tienen icono.
pub fn apps(instaladas: &BTreeMap<String, String>, poderes: &BTreeMap<Poder, BTreeSet<String>>, iconos: Option<&BTreeSet<String>>) -> Vec<AppConPoder> {
    let mut v: Vec<AppConPoder> = instaladas
        .iter()
        .filter_map(|(p, instalador)| {
            let suyos: Vec<Poder> = poderes.iter().filter(|(_, s)| s.contains(p)).map(|(k, _)| *k).collect();
            let tienda = TIENDAS.iter().find(|(t, _)| t == instalador).map(|(_, n)| *n);
            let sin_icono = iconos.is_some_and(|i| !i.contains(p));
            (!suyos.is_empty() || tienda.is_none()).then(|| AppConPoder {
                paquete: p.clone(),
                nombre: ligero::nombre_paquete(p),
                luz: luz_app(&suyos, tienda.is_some(), sin_icono),
                poderes: suyos,
                tienda,
                sin_icono,
            })
        })
        .collect();
    v.sort_by(|a, b| b.luz.cmp(&a.luz).then(b.poderes.len().cmp(&a.poderes.len())));
    v
}

/// Una sola frase para quien no quiera leer más. Manda lo que más daño puede hacer.
pub fn concluir(medidas: Vec<Medida>, apps: Vec<AppConPoder>, sin_comprobar: Vec<&'static str>) -> Salud {
    let de = |id: &str| medidas.iter().find(|m| m.id == id).map_or(Luz::SinDatos, |m| m.luz);
    let peor_app = apps.iter().map(|a| a.luz).max().unwrap_or(Luz::Verde);
    let casos = [
        (peor_app == Luz::Rojo, Luz::Rojo, "Hay aplicaciones que debes revisar ya"),
        (de("play_protect") == Luz::Rojo, Luz::Rojo, "Activa la protección de Google"),
        (de("bateria") == Luz::Rojo, Luz::Rojo, "Necesita una batería nueva"),
        (de("parches") == Luz::Rojo, Luz::Amarillo, "Sirve para el día a día, pero no para el banco"),
        (peor_app == Luz::Amarillo, Luz::Amarillo, "Revisa algunas aplicaciones"),
        (de("espacio") >= Luz::Amarillo || de("memoria") >= Luz::Amarillo, Luz::Amarillo, "Le vendría bien aligerarlo"),
        (de("bateria") == Luz::Amarillo, Luz::Amarillo, "Está bien, pero la batería ya trabajó bastante"),
        (medidas.iter().any(|m| m.luz == Luz::Amarillo), Luz::Amarillo, "Está bien, con un detalle por mirar"),
        (!sin_comprobar.is_empty(), Luz::Amarillo, "No se pudo comprobar todo"),
    ];
    let (luz, titulo) = casos.iter().find(|c| c.0).map_or((Luz::Verde, "Tu celular está en buena forma"), |c| (c.1, c.2));
    Salud { luz, titulo, medidas, apps, sin_comprobar }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conjunto(p: &[&str]) -> BTreeSet<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn la_bateria_no_promete_salud() {
        // Datos reales de un Galaxy A20.
        let a20 = bateria("  health: 2\n  mSavedBatteryAsoc: 99\n  mSavedBatteryUsage: 128820\n");
        assert_eq!((a20.luz, a20.valor.as_str()), (Luz::Amarillo, "Unas 1288 cargas completas"));
        assert_eq!(bateria("  health: 2\n  level: 80\n").luz, Luz::SinDatos, "sin desgaste informado no se dice que esté bien");
        assert_eq!(bateria("  health: 4\n").luz, Luz::Rojo);
        assert_eq!(bateria("  health: 2\n  mSavedBatteryAsoc: 55\n").luz, Luz::Rojo);
        assert_eq!(bateria("  health: 2\n  mSavedBatteryAsoc: -1\n  mSavedBatteryUsage: -1\n").luz, Luz::SinDatos);
        assert_eq!(bateria("  health: 2\n  mSavedBatteryAsoc: 95\n  mSavedBatteryUsage: 21000\n").luz, Luz::Verde);
    }

    #[test]
    fn mide_espacio_memoria_y_parches() {
        let e = |libre| espacio(Some(Espacio { total: 64_000_000_000, libre })).luz;
        assert_eq!([e(30_000_000_000), e(6_000_000_000), e(2_000_000_000)], [Luz::Verde, Luz::Amarillo, Luz::Rojo]);
        assert_eq!(espacio(None).luz, Luz::SinDatos);
        assert_eq!(memoria(Some(2_774_360 * 1024)).valor, "3 GB");
        assert_eq!(memoria(Some(7_600_000 * 1024)).luz, Luz::Verde);
        let hoy = ligero::fecha_a_dia("2026-12-29").unwrap();
        let p = |f| parches(Some(f), hoy).luz;
        assert_eq!([p("2026-11-01"), p("2025-12-01"), p("2023-02-01")], [Luz::Verde, Luz::Amarillo, Luz::Rojo]);
        assert!(parches(Some("2023-02-01"), hoy).consejo.contains("no que esté protegido"), "el celular dirá «actualizado» aunque lleve años sin arreglos");
        assert_eq!(parches(None, hoy).luz, Luz::SinDatos);
        assert_eq!(play_protect("1", "null").luz, Luz::Verde);
        assert_eq!(play_protect("-1", "1").luz, Luz::Rojo);
        assert_eq!(play_protect("null", "null").luz, Luz::SinDatos);
    }

    #[test]
    fn lee_los_formatos_del_celular() {
        let i = instaladores("package:com.waze  installer=com.android.vending\npackage:moe.shizuku  installer=null\n");
        assert_eq!((i["com.waze"].as_str(), i["moe.shizuku"].as_str()), ("com.android.vending", "null"));
        assert_eq!(componentes("com.a/com.a.S:com.b/.T\n"), conjunto(&["com.a", "com.b"]));
        assert!(componentes("null\n").is_empty());
        let dp = "  Enabled Device Admins (User 0, provisioningState: 0):\n    com.kg/.receiver.R:\n      uid=1\n      policies:\n  Device Owner: \n    admin=ComponentInfo{com.due/com.due.A}\n    com.nombrado/.X otra cosa\n";
        assert_eq!(administradores(dp), conjunto(&["com.kg", "com.due"]));
        let r = "      {\n        name=android.app.role.SMS\n        holders=com.sms\n      }\n      {\n        name=android.app.role.DIALER\n        holders=com.tel\n      }\n";
        assert_eq!(mensajeria(r), conjunto(&["com.sms"]));
        assert_eq!(con_permiso("com.a\ncom.b\n"), Some(conjunto(&["com.a", "com.b"])));
        assert_eq!(con_permiso("No operations.\n"), Some(BTreeSet::new()));
        assert_eq!(con_permiso("Error: Unknown operation string: X\n"), None);
        let q = "2 activities found:\n  Activity #0:\n    priority=0 match=0x108000\n    com.a/com.a.Main\n";
        assert_eq!(con_icono(q), conjunto(&["com.a"]));
    }

    #[test]
    fn senala_por_poder_y_origen_sin_exagerar() {
        let inst: BTreeMap<String, String> = [
            ("com.lector", "com.android.vending"),
            ("com.falsa", "com.google.android.packageinstaller"),
            ("com.oculta", "null"),
            ("com.burbuja", "com.android.vending"),
            ("com.manual", "null"),
            ("com.normal", "com.android.vending"),
            ("com.tema", "null"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into();
        let poderes = [(Poder::Accesibilidad, conjunto(&["com.lector", "com.falsa"])), (Poder::Superpuesta, conjunto(&["com.oculta", "com.burbuja"]))].into();
        let iconos = conjunto(&["com.lector", "com.falsa", "com.burbuja", "com.manual"]);
        let v = apps(&inst, &poderes, Some(&iconos));
        let luz = |p: &str| v.iter().find(|a| a.paquete == p).map(|a| a.luz);
        assert_eq!(luz("com.falsa"), Some(Luz::Rojo), "maneja la pantalla y no vino de una tienda");
        assert_eq!(luz("com.oculta"), Some(Luz::Rojo), "sin icono, por fuera y encima de otras");
        assert_eq!(luz("com.lector"), Some(Luz::Amarillo));
        assert_eq!(luz("com.burbuja"), Some(Luz::Verde));
        assert_eq!(luz("com.manual"), Some(Luz::Verde), "instalar por fuera no es malo por sí solo");
        assert_eq!(luz("com.tema"), Some(Luz::Verde), "un tema no tiene icono ni permisos");
        assert_eq!(luz("com.normal"), None, "de tienda y sin poderes: ni se nombra");
        assert_eq!(v[0].luz, Luz::Rojo, "lo urgente primero");
        // Si no se sabe qué apps tienen icono, no se acusa a ninguna de esconderse.
        assert!(apps(&inst, &poderes, None).iter().all(|a| !a.sin_icono));
    }

    #[test]
    fn la_conclusion_es_lo_mas_grave() {
        let bien = || vec![medida("parches", "", Luz::Verde, "", ""), medida("bateria", "", Luz::Verde, "", "")];
        assert_eq!(concluir(bien(), vec![], vec![]).luz, Luz::Verde);
        assert_eq!(concluir(bien(), vec![], vec!["x"]).luz, Luz::Amarillo, "sin comprobarlo todo no se dice que está bien");
        let mut m = bien();
        m[0].luz = Luz::Rojo;
        assert!(concluir(m.clone(), vec![], vec![]).titulo.contains("banco"));
        let app = AppConPoder { paquete: "a.b".into(), nombre: "B".into(), luz: Luz::Rojo, poderes: vec![], tienda: None, sin_icono: true };
        assert!(concluir(m, vec![app], vec![]).titulo.contains("aplicaciones"));
    }
}
