//! Interpretación de lo que responden adb y fastboot.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    Android,
    Fastboot,
    Recovery,
    Sideload,
    NoAutorizado,
    SinRespuesta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conexion {
    pub serie: String,
    pub modo: Modo,
}

pub fn conexiones_adb(texto: &str) -> Vec<Conexion> {
    texto
        .lines()
        .filter(|l| !l.starts_with('*') && !l.starts_with("List of"))
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            let serie = p.next()?.to_string();
            let modo = match p.next()? {
                "device" => Modo::Android,
                "recovery" => Modo::Recovery,
                "sideload" => Modo::Sideload,
                "unauthorized" | "authorizing" => Modo::NoAutorizado,
                "offline" | "no" => Modo::SinRespuesta,
                _ => return None,
            };
            Some(Conexion { serie, modo })
        })
        .collect()
}

pub fn conexiones_fastboot(texto: &str) -> Vec<Conexion> {
    texto
        .lines()
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            let serie = p.next()?.to_string();
            (p.next()? == "fastboot").then_some(Conexion { serie, modo: Modo::Fastboot })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispositivo {
    pub serie: String,
    pub marca: String,
    pub modelo: String,
    pub codigo: String,
    pub android: String,
    /// Todos los nombres con que el fabricante identifica el modelo.
    pub nombres: Vec<String>,
    pub bateria: Option<u8>,
    /// `None` cuando el celular no lo informa.
    pub desbloqueado: Option<bool>,
    pub permite_desbloqueo: Option<bool>,
    pub sistema_modificado: bool,
}

pub fn propiedades(texto: &str) -> HashMap<String, String> {
    texto
        .lines()
        .filter_map(|l| {
            let (k, v) = l.trim().strip_prefix('[')?.split_once("]: [")?;
            Some((k.to_string(), v.strip_suffix(']')?.to_string()))
        })
        .collect()
}

pub fn bateria(dumpsys: &str) -> Option<u8> {
    dumpsys.lines().find_map(|l| l.trim().strip_prefix("level:")?.trim().parse().ok())
}

impl Dispositivo {
    pub fn desde(serie: &str, p: &HashMap<String, String>, bateria: Option<u8>) -> Self {
        let leer = |k: &str| p.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
        let primero = |ks: &[&str]| ks.iter().find_map(|k| leer(k)).unwrap_or_default().to_string();
        let mut nombres: Vec<String> = [
            "ro.product.model",
            "ro.product.vendor.model",
            "ro.product.odm.model",
            "ro.boot.hardware.sku",
            "ro.boot.product.model",
        ]
        .iter()
        .filter_map(|k| leer(k).map(String::from))
        .collect();
        nombres.sort();
        nombres.dedup();
        let desbloqueado = match (leer("ro.boot.flash.locked"), leer("ro.boot.verifiedbootstate")) {
            (Some("0"), _) => Some(true),
            (Some("1"), _) => Some(false),
            (_, Some("orange")) => Some(true),
            (_, Some("green" | "yellow")) => Some(false),
            _ => None,
        };
        Self {
            serie: serie.to_string(),
            marca: primero(&["ro.product.manufacturer", "ro.product.brand"]),
            modelo: primero(&["ro.product.model"]),
            codigo: primero(&["ro.product.device", "ro.build.product"]),
            android: primero(&["ro.build.version.release"]),
            nombres,
            bateria,
            desbloqueado,
            permite_desbloqueo: match leer("sys.oem_unlock_allowed") {
                Some("1") => Some(true),
                Some("0") => Some(false),
                _ => None,
            },
            sistema_modificado: p.keys().any(|k| k.starts_with("ro.lineage.") || k.starts_with("ro.modversion"))
                || leer("ro.build.tags").is_some_and(|t| t.contains("test-keys")),
        }
    }
}

/// Lee `fastboot getvar all/unlocked/securestate`. Solo afirma lo que el celular dice.
pub fn bootloader_abierto(texto: &str) -> Option<bool> {
    for l in texto.lines() {
        let l = l.trim().trim_start_matches("(bootloader)").trim();
        let Some((k, v)) = l.split_once(':') else { continue };
        match (k.trim(), v.trim()) {
            ("unlocked", "yes" | "true" | "1") => return Some(true),
            ("unlocked", "no" | "false" | "0") => return Some(false),
            ("securestate", "flashing_unlocked" | "unlocked") => return Some(true),
            ("securestate", v) if v.contains("locked") => return Some(false),
            _ => {}
        }
    }
    None
}

/// Porcentaje de una línea como `serving: 'x.zip'  (~47%)`.
pub fn porcentaje(linea: &str) -> Option<u8> {
    let i = linea.find("(~")? + 2;
    linea[i..].split('%').next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_lista_de_adb() {
        let c = conexiones_adb("* daemon started successfully\nList of devices attached\nABC\tdevice product:x\nDEF\tunauthorized\nGHI\tsideload\n\n");
        assert_eq!(c.iter().map(|c| c.modo).collect::<Vec<_>>(), [Modo::Android, Modo::NoAutorizado, Modo::Sideload]);
    }

    #[test]
    fn lee_propiedades_y_estado() {
        let p = propiedades("[ro.product.model]: [Pixel 3a]\n[ro.product.device]: [sargo]\n[ro.boot.flash.locked]: [1]\n[ro.boot.hardware.sku]: [G020G]\n[vacio]: []\n");
        let d = Dispositivo::desde("X", &p, Some(80));
        assert_eq!((d.codigo.as_str(), d.desbloqueado), ("sargo", Some(false)));
        assert!(d.nombres.contains(&"G020G".to_string()));
        assert!(!d.sistema_modificado);
    }

    #[test]
    fn el_estado_del_bootloader_no_se_supone() {
        assert_eq!(bootloader_abierto("unlocked: yes\nFinished"), Some(true));
        assert_eq!(bootloader_abierto("(bootloader) unlocked:no"), Some(false));
        assert_eq!(bootloader_abierto("securestate: flashing_unlocked"), Some(true));
        assert_eq!(bootloader_abierto("securestate: oem_locked"), Some(false));
        assert_eq!(bootloader_abierto("getvar:unlocked FAILED"), None);
    }

    #[test]
    fn lee_bateria_y_progreso() {
        assert_eq!(bateria("  AC powered: false\n  level: 83\n"), Some(83));
        assert_eq!(porcentaje("serving: 'a.zip'  (~47%)    "), Some(47));
        assert_eq!(porcentaje("Total xfer: 1.00x"), None);
    }
}
