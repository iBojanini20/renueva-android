//! Compatibilidad según las fichas oficiales de la wiki de LineageOS.
//!
//! Regla central: solo se automatiza lo que la app entiende por completo. Una clave
//! desconocida en la ficha significa un paso especial, y entonces se envía a la guía oficial.

use crate::botones;
use crate::dispositivo::Dispositivo;
use crate::error::{Error, Result};
use crate::red;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value};
use std::path::Path;

pub trait Fuente: Send + Sync {
    /// Ficha de la wiki por nombre de archivo, sin extensión. `None` si no existe.
    fn ficha(&self, nombre: &str) -> Result<Option<String>>;
    fn versiones(&self, codigo: &str) -> Result<Option<String>>;
    /// Página de otro proyecto. `None` si no existe.
    fn pagina(&self, url: &str) -> Result<Option<String>>;
    fn tamano(&self, url: &str) -> Result<u64>;
    fn bajar(&self, url: &str, destino: &Path, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()>;
    /// Lista de todos los modelos de la wiki en un solo JSON, para buscar sin conectar el
    /// celular. `None` si esta fuente no la ofrece.
    fn indice(&self) -> Result<Option<String>> {
        Ok(None)
    }
    /// Aplicaciones que Renueva instala en el celular, con su suma.
    fn moviles(&self) -> Vec<crate::puente::Movil> {
        crate::puente::oficiales()
    }
}

pub struct Oficial;

impl Fuente for Oficial {
    fn ficha(&self, nombre: &str) -> Result<Option<String>> {
        red::texto_opcional(&format!(
            "https://raw.githubusercontent.com/LineageOS/lineage_wiki/main/_data/devices/{nombre}.yml"
        ))
    }
    fn versiones(&self, codigo: &str) -> Result<Option<String>> {
        red::texto_opcional(&format!("https://download.lineageos.org/api/v2/devices/{codigo}/builds"))
    }
    fn pagina(&self, url: &str) -> Result<Option<String>> {
        red::texto_opcional(url)
    }
    fn tamano(&self, url: &str) -> Result<u64> {
        red::tamano(url)
    }
    fn bajar(&self, url: &str, destino: &Path, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
        red::bajar(url, destino, total, progreso)
    }
    fn indice(&self) -> Result<Option<String>> {
        // La página de dispositivos de la wiki trae un JSON con todos los modelos, metido en
        // una llamada `decodeURIComponent('…')`. Se extrae y se descodifica.
        let Some(pagina) = red::texto_opcional("https://wiki.lineageos.org/devices/")? else {
            return Ok(None);
        };
        // La página hace `decodeURIComponent('<datos>'.replaceAll('+', ' '))`. Los datos van
        // entre comillas simples; `encodeURIComponent` no deja comillas en ellos, así que la
        // primera comilla cierra el bloque. (El `)` sí aparece en los datos; no sirve de corte.)
        let marca = "decodeURIComponent('";
        let Some(i) = pagina.find(marca) else { return Ok(None) };
        let resto = &pagina[i + marca.len()..];
        let Some(j) = resto.find('\'') else { return Ok(None) };
        Ok(Some(red::descodificar_url(&resto[..j])))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Desbloqueo {
    /// La app envía la orden y la persona confirma en el celular.
    Comando,
    /// Hace falta un trámite en la web de Motorola.
    Motorola,
    /// Hace falta la herramienta de Xiaomi.
    Xiaomi,
    /// Este modelo viene abierto.
    YaAbierto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntradaRecovery {
    /// Se arranca desde el PC sin grabarlo.
    Arrancar,
    Comando,
    /// La persona usa el menú o los botones.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ficha {
    pub codigo: String,
    pub nombre: String,
    pub marca: String,
    pub lanzamiento: String,
    pub rama: String,
    pub modelos: Vec<String>,
    pub desbloqueo: Option<Desbloqueo>,
    pub comando_desbloqueo: Vec<String>,
    pub sin_interruptor_oem: bool,
    pub particion_recovery: String,
    pub entrada_recovery: EntradaRecovery,
    pub vaciar_super: bool,
    /// Particiones que se graban, en este orden, antes del modo de recuperación.
    pub particiones_previas: Vec<String>,
    /// Android de fábrica que debe tener instalado antes de empezar.
    pub android_requerido: Option<String>,
    pub botones_fastboot: Option<String>,
    pub botones_recovery: Option<String>,
    /// Razones por las que la app no puede automatizar este modelo.
    pub impedimentos: Vec<String>,
}

/// Particiones de arranque que se pueden volver a grabar si algo falla. Las del propio
/// cargador (como `lk`) quedan fuera: un error ahí puede dejar el celular sin arreglo.
const PARTICIONES: &[&str] = &["boot", "dtb", "dtbo", "init_boot", "vbmeta", "vendor_boot", "vendor_kernel_boot"];

/// Claves informativas o que esta app ya sabe manejar.
const CONOCIDAS: &[&str] = &[
    "architecture", "battery", "before_install", "before_recovery_install", "bluetooth", "cameras", "carrier", "codename", "cpu",
    "cpu_cores", "cpu_freq", "current_branch", "custom_unlock_cmd", "dimensions", "download_boot",
    "firmware_update", "format_on_upgrade", "gpu", "image", "install_method", "is_ab_device", "is_ab_rdap",
    "is_ab_rdap_version", "is_unlockable", "kernel", "maintainers", "models", "name", "needs_fastboot_boot",
    "network", "no_oem_unlock_switch", "peripherals", "quirks", "ram", "recovery_boot",
    "recovery_partition_name", "recovery_reboot", "release", "screen", "sdcard", "soc", "storage", "tree",
    "type", "uses_twrp", "variant", "vendor", "vendor_short", "versions", "wifi", "width",
];

fn escalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Quita el formato de la wiki para mostrar solo texto.
fn limpiar(s: &str) -> String {
    let mut salida = String::new();
    let mut etiqueta = false;
    for c in s.chars() {
        match c {
            '<' => etiqueta = true,
            '>' => etiqueta = false,
            '*' | '`' => {}
            c if !etiqueta => salida.push(c),
            _ => {}
        }
    }
    salida.trim().to_string()
}

pub fn leer_ficha(yaml: &str) -> Result<Ficha> {
    let m: Mapping = serde_yaml_ng::from_str(yaml).map_err(|e| Error::Formato(e.to_string()))?;
    let texto = |k: &str| m.get(k).and_then(escalar).filter(|s| !s.is_empty());
    let exigir = |k: &str| texto(k).ok_or_else(|| Error::Formato(format!("falta «{k}» en la ficha")));
    let si = |k: &str| matches!(m.get(k), Some(Value::Bool(true)));
    let lista = |k: &str| -> Vec<String> {
        m.get(k).and_then(Value::as_sequence).map(|s| s.iter().filter_map(escalar).collect()).unwrap_or_default()
    };

    let mut impedimentos = Vec::new();
    let metodo = exigir("install_method")?;
    let desbloqueo = match metodo.as_str() {
        "fastboot_nexus" => Some(Desbloqueo::Comando),
        "fastboot_motorola" => Some(Desbloqueo::Motorola),
        "fastboot_xiaomi" => Some(Desbloqueo::Xiaomi),
        "fastboot_unlocked" => Some(Desbloqueo::YaAbierto),
        "samloader_rs" => {
            impedimentos.push("Los Samsung usan un método propio que esta versión todavía no maneja.".into());
            None
        }
        _ => {
            impedimentos.push(format!("Su método de instalación ({metodo}) todavía no está en la app."));
            None
        }
    };
    if m.get("is_unlockable") == Some(&Value::Bool(false)) {
        impedimentos.push("El fabricante no permite desbloquear este modelo de forma oficial.".into());
    }
    if si("uses_twrp") {
        impedimentos.push("Necesita un programa de recuperación de terceros (TWRP).".into());
    }
    if m.get("maintainers").and_then(Value::as_sequence).is_none_or(|s| s.is_empty()) {
        impedimentos.push("LineageOS ya no publica versiones nuevas para este modelo.".into());
    }
    let tipo = texto("type").unwrap_or_default();
    if tipo != "phone" && tipo != "tablet" {
        impedimentos.push("No es un celular ni una tableta.".into());
    }
    let especiales: Vec<_> = m
        .keys()
        .filter_map(Value::as_str)
        .filter(|k| !CONOCIDAS.contains(k))
        .collect();
    if !especiales.is_empty() {
        impedimentos.push(format!("Requiere pasos especiales de su modelo ({}).", especiales.join(", ")));
    }

    let android_requerido = match m.get("before_install") {
        None => None,
        Some(b) => {
            let conocido = b.get("instructions").and_then(Value::as_str) == Some("needs_specific_android_fw");
            let version = b.get("version").and_then(escalar);
            if !conocido || version.is_none() {
                impedimentos.push("Requiere preparar el celular con una versión de fábrica concreta.".into());
            }
            version
        }
    };

    let mut particiones_previas = Vec::new();
    if let Some(b) = m.get("before_recovery_install") {
        let pasos = b.as_mapping().filter(|p| {
            p.keys().all(|k| matches!(k.as_str(), Some("instructions" | "partitions")))
                && p.get("instructions").and_then(Value::as_str) == Some("boot_stack")
        });
        let lista: Option<Vec<String>> = pasos
            .and_then(|p| p.get("partitions")?.as_sequence()?.iter().map(escalar).collect())
            .filter(|l: &Vec<String>| !l.is_empty() && l.iter().all(|x| PARTICIONES.contains(&x.as_str())));
        match lista {
            Some(l) => particiones_previas = l,
            None => impedimentos.push("Requiere una preparación especial antes de instalar.".into()),
        }
    }

    let comando_desbloqueo = match (desbloqueo, texto("custom_unlock_cmd").as_deref()) {
        (Some(Desbloqueo::Comando), None | Some("fastboot oem unlock")) => vec!["oem".into(), "unlock".into()],
        (Some(Desbloqueo::Comando), Some("fastboot flashing unlock")) => vec!["flashing".into(), "unlock".into()],
        (Some(Desbloqueo::Comando), Some(_)) => {
            impedimentos.push("Usa una orden de desbloqueo especial.".into());
            vec![]
        }
        _ => vec![],
    };

    let particion_recovery = exigir("recovery_partition_name")?;
    if !matches!(particion_recovery.as_str(), "boot" | "recovery" | "vendor_boot") {
        impedimentos.push("Usa una partición de recuperación desconocida.".into());
    }
    let entrada_recovery = match texto("recovery_reboot").as_deref() {
        _ if si("needs_fastboot_boot") => EntradaRecovery::Arrancar,
        Some("fastboot_boot") => EntradaRecovery::Arrancar,
        Some("fastboot_reboot") => EntradaRecovery::Comando,
        None | Some("fastboot_menu") => EntradaRecovery::Manual,
        Some(_) => {
            impedimentos.push("Entra al modo de recuperación de una forma especial.".into());
            EntradaRecovery::Manual
        }
    };

    let codigo = exigir("codename")?;
    if !red::nombre_seguro(&codigo) {
        return Err(Error::Formato("código de modelo no válido".into()));
    }
    Ok(Ficha {
        codigo,
        nombre: exigir("name")?,
        marca: exigir("vendor")?,
        lanzamiento: texto("release").unwrap_or_default(),
        rama: exigir("current_branch")?,
        modelos: lista("models"),
        desbloqueo,
        comando_desbloqueo,
        sin_interruptor_oem: si("no_oem_unlock_switch"),
        particion_recovery,
        entrada_recovery,
        vaciar_super: si("is_ab_rdap"),
        particiones_previas,
        android_requerido,
        botones_fastboot: texto("download_boot").map(|s| botones::traducir(&limpiar(&s))),
        botones_recovery: texto("recovery_boot").map(|s| botones::traducir(&limpiar(&s))),
        impedimentos,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archivo {
    pub nombre: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub numero: String,
    pub fecha: String,
    pub sistema: Archivo,
    pub recovery: Archivo,
    pub vaciar_super: Option<Archivo>,
    /// En el mismo orden que `Ficha::particiones_previas`.
    pub previas: Vec<Archivo>,
}

impl Version {
    pub fn archivos(&self) -> impl Iterator<Item = &Archivo> {
        [&self.sistema, &self.recovery].into_iter().chain(self.vaciar_super.as_ref()).chain(&self.previas)
    }
    pub fn bytes(&self) -> u64 {
        self.archivos().map(|a| a.bytes).sum()
    }
}

/// La versión más reciente que trae todo lo que este modelo necesita.
pub fn ultima_version(json: &str, ficha: &Ficha) -> Result<Option<Version>> {
    #[derive(Deserialize)]
    struct A {
        filename: String,
        url: String,
        sha256: String,
        size: u64,
    }
    #[derive(Deserialize)]
    struct V {
        date: String,
        datetime: u64,
        version: String,
        files: Vec<A>,
    }
    let mut todas: Vec<V> = serde_json::from_str(json).map_err(|e| Error::Formato(e.to_string()))?;
    todas.sort_by_key(|v| std::cmp::Reverse(v.datetime));
    let valido = |a: &A| {
        red::nombre_seguro(&a.filename)
            && a.url.starts_with("https://mirrorbits.lineageos.org/")
            && a.sha256.len() == 64
            && a.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && a.size > 0
    };
    let sufijo = format!("-{}-signed.zip", ficha.codigo);
    let imagen = format!("{}.img", ficha.particion_recovery);
    Ok(todas.into_iter().find_map(|v| {
        let buscar = |f: &dyn Fn(&str) -> bool| {
            v.files.iter().find(|a| valido(a) && f(&a.filename)).map(|a| Archivo {
                nombre: a.filename.clone(),
                url: a.url.clone(),
                sha256: a.sha256.to_ascii_lowercase(),
                bytes: a.size,
            })
        };
        let vaciar_super = buscar(&|n| n == "super_empty.img");
        if ficha.vaciar_super && vaciar_super.is_none() {
            return None;
        }
        let previas = ficha.particiones_previas.iter().map(|p| buscar(&|n| n == format!("{p}.img"))).collect::<Option<Vec<_>>>()?;
        Some(Version {
            previas,
            sistema: buscar(&|n| n.starts_with("lineage-") && n.ends_with(&sufijo))?,
            recovery: buscar(&|n| n == imagen)?,
            vaciar_super: vaciar_super.filter(|_| ficha.vaciar_super),
            numero: v.version.clone(),
            fecha: v.date.clone(),
        })
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nivel {
    /// La app puede hacer todo el proceso.
    Automatico,
    /// Existe un sistema, pero hay que seguir la guía oficial a mano.
    Guia,
    No,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compatibilidad {
    pub nivel: Nivel,
    pub motivos: Vec<String>,
    pub ficha: Option<Ficha>,
    pub version: Option<Version>,
    pub guia: Option<String>,
    pub modelo_reconocido: bool,
}

fn normal(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

/// Un modelo del índice de la wiki: lo justo para buscarlo y mostrarlo sin conectar el celular.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Modelo {
    pub codigo: String,
    pub nombre: String,
    pub marca: String,
    /// Números de modelo con que lo vende el fabricante (p. ej. «SM-A205U»).
    pub modelos: Vec<String>,
}

/// Lee el JSON de todos los modelos de la wiki. Tolera fichas incompletas: las salta.
pub fn leer_indice(json: &str) -> Result<Vec<Modelo>> {
    #[derive(Deserialize)]
    struct Entrada {
        codename: Option<String>,
        name: Option<String>,
        vendor: Option<String>,
        #[serde(default)]
        models: Vec<String>,
    }
    let mapa: std::collections::BTreeMap<String, Entrada> =
        serde_json::from_str(json).map_err(|e| Error::Formato(e.to_string()))?;
    let mut v: Vec<Modelo> = mapa
        .into_iter()
        .filter_map(|(archivo, e)| {
            // El código es el `codename`; si falta, el nombre del archivo (sin `_variantN`).
            let codigo = e
                .codename
                .filter(|c| !c.trim().is_empty())
                .unwrap_or_else(|| archivo.split("_variant").next().unwrap_or(&archivo).to_string());
            if !red::nombre_seguro(&codigo) {
                return None;
            }
            Some(Modelo {
                codigo,
                nombre: e.name.unwrap_or_default(),
                marca: e.vendor.unwrap_or_default(),
                modelos: e.models,
            })
        })
        .collect();
    // Las variantes de un mismo modelo comparten código: basta una.
    v.sort_by(|a, b| a.codigo.cmp(&b.codigo));
    v.dedup_by(|a, b| a.codigo == b.codigo);
    Ok(v)
}

/// Modelos que concuerdan con lo que la persona escribió, del más probable al menos (máx. 25).
/// Admite el código, el número de modelo o el nombre comercial, con o sin la marca.
pub fn buscar_modelos(indice: &[Modelo], consulta: &str) -> Vec<Modelo> {
    let q = normal(consulta);
    if q.len() < 2 {
        return Vec::new();
    }
    let mut con_puntaje: Vec<(u8, &Modelo)> = indice
        .iter()
        .filter_map(|m| {
            let codigo = normal(&m.codigo);
            let nombre = normal(&m.nombre);
            let marca_nombre = format!("{}{}", normal(&m.marca), nombre);
            let modelos: Vec<String> = m.modelos.iter().map(|x| normal(x)).collect();
            let punto = if codigo == q || modelos.iter().any(|x| *x == q) {
                0 // código o número de modelo exacto
            } else if nombre == q || marca_nombre == q {
                1
            } else if q.len() >= 3 && modelos.iter().any(|x| x.contains(&q)) {
                2
            } else if q.len() >= 3 && (nombre.contains(&q) || marca_nombre.contains(&q)) {
                3
            } else if q.len() >= 3 && codigo.contains(&q) {
                4
            } else {
                return None;
            };
            Some((punto, m))
        })
        .collect();
    con_puntaje.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.codigo.cmp(&b.1.codigo)));
    con_puntaje.into_iter().take(25).map(|(_, m)| m.clone()).collect()
}

pub fn modelo_coincide(ficha: &Ficha, d: &Dispositivo) -> bool {
    ficha.modelos.iter().any(|m| d.nombres.iter().any(|n| normal(m) == normal(n)))
}

pub fn comprobar(fuente: &dyn Fuente, d: &Dispositivo) -> Result<Compatibilidad> {
    let no = |motivo: &str| Compatibilidad {
        nivel: Nivel::No,
        motivos: vec![motivo.into()],
        ficha: None,
        version: None,
        guia: None,
        modelo_reconocido: false,
    };
    if !red::nombre_seguro(&d.codigo) {
        return Ok(no("El celular no informó su código de modelo."));
    }
    let mut fichas = Vec::new();
    if let Some(y) = fuente.ficha(&d.codigo)? {
        fichas.push(leer_ficha(&y)?);
    } else {
        // Algunos modelos tienen varias fichas numeradas: codigo_variant1, codigo_variant2…
        for n in 1..=8 {
            match fuente.ficha(&format!("{}_variant{n}", d.codigo))? {
                Some(y) => fichas.push(leer_ficha(&y)?),
                None => break,
            }
        }
    }
    if fichas.is_empty() {
        return Ok(no("LineageOS no tiene una versión oficial para este modelo."));
    }
    let guia = Some(format!("https://wiki.lineageos.org/devices/{}/", d.codigo));
    let varias = fichas.len() > 1;
    let mut candidatas: Vec<_> = fichas.iter().filter(|f| modelo_coincide(f, d)).cloned().collect();
    if varias && candidatas.len() != 1 {
        return Ok(Compatibilidad {
            nivel: Nivel::Guia,
            motivos: vec!["Hay varias versiones de este celular y no se pudo saber con certeza cuál es el tuyo.".into()],
            ficha: None,
            version: None,
            guia,
            modelo_reconocido: false,
        });
    }
    let modelo_reconocido = !candidatas.is_empty();
    let ficha = candidatas.pop().unwrap_or_else(|| fichas.remove(0));
    let mut motivos = ficha.impedimentos.clone();
    if ficha.codigo != d.codigo {
        motivos.push("El código del celular no coincide con la ficha.".into());
    }
    let version = if motivos.is_empty() {
        let v = match fuente.versiones(&ficha.codigo)? {
            Some(j) => ultima_version(&j, &ficha)?,
            None => None,
        };
        if v.is_none() {
            motivos.push("Ahora mismo no hay una descarga oficial completa para este modelo.".into());
        }
        v
    } else {
        None
    };
    Ok(Compatibilidad {
        nivel: if motivos.is_empty() { Nivel::Automatico } else { Nivel::Guia },
        motivos,
        ficha: Some(ficha),
        version,
        guia,
        modelo_reconocido,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SARGO: &str = include_str!("sargo.yml");

    #[test]
    fn lee_una_ficha_real() {
        let f = leer_ficha(SARGO).unwrap();
        assert_eq!(f.impedimentos, Vec::<String>::new());
        assert_eq!(f.comando_desbloqueo, ["flashing", "unlock"]);
        assert_eq!((f.rama.as_str(), f.particion_recovery.as_str()), ("22.2", "boot"));
        assert_eq!(f.android_requerido.as_deref(), Some("12"));
        assert!(!f.botones_fastboot.unwrap().contains('<'));
    }

    #[test]
    fn lo_desconocido_bloquea_la_automatizacion() {
        for extra in [
            "before_recovery_install: algo",
            "before_recovery_install: {instructions: boot_stack, partitions: [lk]}",
            "before_recovery_install: {instructions: boot_stack, partitions: [dtbo], reboot_fastbootd: true}",
            "clave_nueva: 1",
            "uses_twrp: true",
            "is_unlockable: false",
            "recovery_reboot_x: 1",
        ] {
            let f = leer_ficha(&format!("{SARGO}\n{extra}\n")).unwrap();
            assert!(!f.impedimentos.is_empty(), "{extra}");
        }
        let f = leer_ficha(&SARGO.replace("fastboot flashing unlock", "fastboot oem unlock-go")).unwrap();
        assert!(!f.impedimentos.is_empty());
    }

    const INDICE: &str = r#"{
        "sargo": {"codename": "sargo", "name": "Pixel 3a", "vendor": "Google", "models": ["G020F", "G020G"]},
        "sargo_variant1": {"codename": "sargo", "name": "Pixel 3a", "vendor": "Google", "models": ["G020H"]},
        "starlte": {"codename": "starlte", "name": "Galaxy S9", "vendor": "Samsung", "models": ["SM-G960F"]},
        "a20p": {"name": "Galaxy A20", "vendor": "Samsung", "models": ["SM-A205U"]}
    }"#;

    #[test]
    fn el_indice_se_lee_y_junta_las_variantes() {
        let v = leer_indice(INDICE).unwrap();
        // sargo y sargo_variant1 comparten código: queda uno.
        assert_eq!(v.len(), 3);
        // Sin «codename», el código sale del nombre del archivo.
        assert!(v.iter().any(|m| m.codigo == "a20p" && m.marca == "Samsung"));
    }

    #[test]
    fn la_busqueda_entiende_codigo_numero_y_nombre() {
        let v = leer_indice(INDICE).unwrap();
        let codigos = |q: &str| buscar_modelos(&v, q).into_iter().map(|m| m.codigo).collect::<Vec<_>>();
        assert_eq!(codigos("sargo").first().map(String::as_str), Some("sargo"));
        assert_eq!(codigos("SM-G960F").first().map(String::as_str), Some("starlte"));
        assert_eq!(codigos("Pixel 3a").first().map(String::as_str), Some("sargo"));
        assert_eq!(codigos("galaxy a20").first().map(String::as_str), Some("a20p"));
        // Un número parcial también encuentra.
        assert!(codigos("A205").iter().any(|c| c == "a20p"));
        // Lo muy corto o sin coincidencia no devuelve nada.
        assert!(codigos("z").is_empty());
        assert!(codigos("iphone").is_empty());
    }

    #[test]
    fn solo_acepta_descargas_del_servidor_oficial() {
        let f = leer_ficha(SARGO).unwrap();
        let json = |host: &str, recovery: &str| {
            let s = "a".repeat(64);
            format!(
                r#"[{{"date":"d","datetime":1,"version":"22.2","files":[
                {{"filename":"lineage-22.2-x-nightly-sargo-signed.zip","url":"https://{host}/a.zip","sha256":"{s}","size":5}},
                {{"filename":"{recovery}","url":"https://{host}/b","sha256":"{s}","size":5}}]}}]"#
            )
        };
        assert!(ultima_version(&json("mirrorbits.lineageos.org", "boot.img"), &f).unwrap().is_some());
        assert!(ultima_version(&json("otro.example", "boot.img"), &f).unwrap().is_none());
        assert!(ultima_version(&json("mirrorbits.lineageos.org", "recovery.img"), &f).unwrap().is_none());
    }
}
