//! Examen de un sistema que trae la persona en un archivo ZIP.
//!
//! El propio archivo declara para qué modelo es y qué particiones escribe. Solo se acepta si
//! es para este celular, si es un sistema completo y si no toca el cargador de arranque.

use crate::error::{aviso, Error, Result};
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::{Read, Seek};

type Zip<R> = zip::ZipArchive<R>;

/// Particiones que forman parte del sistema. Las del cargador, la radio y la seguridad
/// (`lk`, `abl`, `xbl`, `tz`, `modem`…) no están: un error ahí puede no tener arreglo.
const PARTICIONES: &[&str] = &[
    "boot", "cache", "dtb", "dtbo", "init_boot", "odm", "odm_dlkm", "product", "recovery", "system", "system_dlkm",
    "system_ext", "vbmeta", "vbmeta_system", "vbmeta_vendor", "vendor", "vendor_boot", "vendor_dlkm", "vendor_kernel_boot",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Examen {
    pub android: Option<String>,
    pub fecha_parche: Option<String>,
    pub particiones: BTreeSet<String>,
}

/// Lee una entrada pequeña del ZIP. El límite evita que un archivo tramposo llene la memoria.
fn entrada<R: Read + Seek>(z: &mut Zip<R>, nombre: &str, maximo: u64) -> Result<Option<Vec<u8>>> {
    let f = match z.by_name(nombre) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(Error::Formato(e.to_string())),
    };
    let mut b = Vec::new();
    f.take(maximo + 1).read_to_end(&mut b)?;
    if b.len() as u64 > maximo {
        return aviso("El archivo tiene una estructura extraña y no se puede comprobar.");
    }
    Ok(Some(b))
}

pub fn examinar<R: Read + Seek>(archivo: R, codigo: &str) -> Result<Examen> {
    let Ok(mut z) = Zip::new(archivo) else {
        return aviso("No es un ZIP válido o está incompleto. Elige el archivo ZIP del sistema, sin descomprimir.");
    };
    let Some(m) = entrada(&mut z, "META-INF/com/android/metadata", 1 << 20)? else {
        return aviso("Este ZIP no dice para qué celular es, así que no se puede comprobar. Puede ser un complemento o una imagen de fábrica, no un sistema instalable.");
    };
    let m = String::from_utf8_lossy(&m).into_owned();
    let dato = |k: &str| m.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix('=')).map(str::trim).filter(|v| !v.is_empty());

    let modelos: Vec<&str> = dato("pre-device").unwrap_or_default().split([',', '|']).map(str::trim).filter(|x| !x.is_empty()).collect();
    if modelos.is_empty() {
        return aviso("Este ZIP no dice para qué celular es, así que no se puede comprobar.");
    }
    if !modelos.contains(&codigo) {
        return aviso(format!("Este sistema es para otro celular ({}) y el tuyo es {codigo}. Instalarlo podría dañarlo.", modelos.join(", ")));
    }
    if ["pre-build", "pre-build-incremental"].iter().any(|k| dato(k).is_some()) {
        return aviso("Es una actualización parcial, no un sistema completo. Busca la versión completa.");
    }

    let particiones = match dato("ota-type") {
        Some("AB") => {
            let mut f = z.by_name("payload.bin").map_err(|_| Error::Aviso("Al ZIP le falta el sistema (payload.bin).".into()))?;
            leer_payload(&mut f)?
        }
        Some("BLOCK") => {
            let programa = entrada(&mut z, "META-INF/com/google/android/update-binary", 32 << 20)?;
            if !programa.is_some_and(|b| b.starts_with(b"\x7fELF")) {
                return aviso("El instalador de este ZIP no es el habitual de Android y no se puede comprobar.");
            }
            let guion = entrada(&mut z, "META-INF/com/google/android/updater-script", 4 << 20)?.unwrap_or_default();
            leer_guion(&String::from_utf8_lossy(&guion))?
        }
        // Existen otros tipos, incluso uno hecho para inutilizar el celular.
        _ => return aviso("Este tipo de paquete no es un sistema que Renueva pueda comprobar."),
    };
    let ajenas: Vec<&str> = particiones.iter().map(String::as_str).filter(|p| !PARTICIONES.contains(p)).collect();
    if !ajenas.is_empty() {
        return aviso(format!("Este ZIP también cambia partes delicadas del celular ({}). Renueva no las toca porque un error ahí puede no tener arreglo.", ajenas.join(", ")));
    }
    if !particiones.contains("system") {
        return aviso("Este ZIP no contiene un sistema completo.");
    }
    Ok(Examen {
        android: dato("post-sdk-level").and_then(|s| s.parse().ok()).and_then(version_android),
        fecha_parche: dato("post-security-patch-level").map(Into::into),
        particiones,
    })
}

fn version_android(sdk: u32) -> Option<String> {
    Some(match sdk {
        26 | 27 => "8".into(),
        28 => "9".into(),
        29 => "10".into(),
        30 => "11".into(),
        31 | 32 => "12".into(),
        33..=99 => (sdk - 20).to_string(),
        _ => return None,
    })
}

/// Particiones de un `payload.bin`: cabecera «CrAU», versión, tamaños y un manifiesto protobuf.
pub fn leer_payload(f: &mut impl Read) -> Result<BTreeSet<String>> {
    let raro = || Error::Aviso("El sistema dentro del ZIP tiene un formato que Renueva no reconoce.".into());
    let mut c = [0u8; 24];
    f.read_exact(&mut c)?;
    let grande = |r: std::ops::Range<usize>| c[r].iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
    let largo = grande(12..20);
    if &c[..4] != b"CrAU" || grande(4..12) != 2 || largo > 64 << 20 {
        return Err(raro());
    }
    let mut m = vec![0; largo as usize];
    f.read_exact(&mut m)?;
    let mut nombres = BTreeSet::new();
    for (campo, v) in campos(&m).ok_or_else(raro)? {
        if campo == 13 {
            let nombre = campos(v).ok_or_else(raro)?.into_iter().find(|(n, _)| *n == 1).ok_or_else(raro)?.1;
            nombres.insert(String::from_utf8(nombre.to_vec()).map_err(|_| raro())?);
        }
    }
    Ok(nombres)
}

/// Campos con contenido de un mensaje protobuf. `None` si está mal formado: ante la duda no se
/// da por leído, porque podría esconder una partición.
fn campos(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    fn numero(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for i in 0..10 {
            let (x, resto) = b.split_first()?;
            *b = resto;
            n |= u64::from(x & 127) << (7 * i);
            if x & 128 == 0 {
                return Some(n);
            }
        }
        None
    }
    let mut salida = Vec::new();
    while !b.is_empty() {
        let clave = numero(&mut b)?;
        let largo = match clave & 7 {
            0 => {
                numero(&mut b)?;
                continue;
            }
            1 => 8,
            2 => usize::try_from(numero(&mut b)?).ok()?,
            5 => 4,
            _ => return None,
        };
        if largo > b.len() {
            return None;
        }
        let (v, resto) = b.split_at(largo);
        b = resto;
        if clave & 7 == 2 {
            salida.push((clave >> 3, v));
        }
    }
    Some(salida)
}

/// Particiones que nombra el guion de los sistemas antiguos.
fn leer_guion(g: &str) -> Result<BTreeSet<String>> {
    let mut nombres = BTreeSet::new();
    for resto in g.split("/dev/block/").skip(1) {
        let ruta: &str = resto.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | ':')).next().unwrap_or_default();
        let nombre = ruta.rsplit('/').next().unwrap_or_default();
        if !(ruta.contains("by-name/") || ruta.starts_with("mapper/")) || nombre.is_empty() {
            return aviso("El instalador de este ZIP escribe en un lugar que no se puede identificar.");
        }
        nombres.insert(nombre.into());
    }
    // En los equipos con particiones dinámicas el sistema se nombra sin ruta.
    if g.contains("map_partition(\"system\")") {
        nombres.insert("system".into());
    }
    Ok(nombres)
}

/// Busca una suma SHA-256 en lo que pegó la persona, que puede traer también el nombre del archivo.
pub fn leer_suma(texto: &str) -> Option<String> {
    let mut sumas = texto.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()));
    let s = sumas.next()?.to_ascii_lowercase();
    // Si hay varias no se adivina cuál es.
    sumas.next().is_none().then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulador::zip_propio;
    use std::io::{Cursor, Write};

    fn probar(meta: &str, entradas: &[(&str, &[u8])]) -> Result<Examen> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        for (n, d) in [("META-INF/com/android/metadata", meta.as_bytes())].iter().chain(entradas) {
            z.start_file(*n, o).unwrap();
            z.write_all(d).unwrap();
        }
        examinar(z.finish().unwrap(), "sargo")
    }

    #[test]
    fn acepta_un_sistema_completo_del_mismo_modelo() {
        let e = examinar(Cursor::new(zip_propio("sargo", &["boot", "system", "vendor"])), "sargo").unwrap();
        assert_eq!(e.particiones.len(), 3);
        assert_eq!(e.android.as_deref(), Some("15"));
    }

    #[test]
    fn rechaza_lo_que_puede_danar_el_celular() {
        for (codigo, particiones) in [("bonito", vec!["system"]), ("sargo2", vec!["system"]), ("sargo", vec!["system", "abl"]), ("sargo", vec!["boot"])] {
            assert!(examinar(Cursor::new(zip_propio(codigo, &particiones)), "sargo").is_err(), "{codigo} {particiones:?}");
        }
        assert!(examinar(Cursor::new(b"hola".to_vec()), "sargo").is_err());
        assert!(probar("pre-device=sargo\nota-type=BRICK\n", &[]).is_err());
        assert!(probar("pre-device=sargo\nota-type=AB\npre-build=x\n", &[]).is_err());
        assert!(probar("ota-type=AB\n", &[]).is_err());
        assert!(probar("pre-device=sargo\nota-type=AB\n", &[("payload.bin", b"CrAU\0\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\x02\0\0\0\0\x6a\x09")]).is_err());
    }

    #[test]
    fn comprueba_los_instaladores_antiguos() {
        let meta = "pre-device=sargo\nota-type=BLOCK\n";
        let con = |guion: &str, programa: &[u8]| {
            probar(meta, &[("META-INF/com/google/android/updater-script", guion.as_bytes()), ("META-INF/com/google/android/update-binary", programa)])
        };
        let bueno = r#"block_image_update("/dev/block/bootdevice/by-name/system", x); package_extract_file("boot.img", "/dev/block/bootdevice/by-name/boot");"#;
        assert!(con(bueno, b"\x7fELF").is_ok());
        assert!(con(bueno, b"#!/sbin/sh").is_err());
        assert!(con(&format!("{bueno} \"/dev/block/bootdevice/by-name/aboot\""), b"\x7fELF").is_err());
        assert!(con(&format!("{bueno} \"/dev/block/mmcblk0p5\""), b"\x7fELF").is_err());
    }

    #[test]
    fn reconoce_la_suma_pegada() {
        let s = "AB".repeat(32);
        assert_eq!(leer_suma(&format!(" {s}  rom.zip\n")), Some("ab".repeat(32)));
        assert_eq!(leer_suma(&format!("{s} {s}")), None);
        assert_eq!(leer_suma("abc"), None);
    }
}
