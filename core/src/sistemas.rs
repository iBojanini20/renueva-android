//! Otros sistemas para un modelo, buscados en una lista cerrada de proyectos conocidos.
//!
//! No se busca «en todo internet» a propósito: cualquiera puede subir un sistema con programas
//! espía. Cada proyecto de aquí publica en un sitio propio y estable que se puede consultar.
//! Solo se automatiza el que se instala igual que LineageOS; los demás llevan a su guía.

use crate::catalogo::{Archivo, Compatibilidad, Ficha, Fuente, Nivel, Version};
use crate::error::{Error, Result};
use crate::red;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opcion {
    pub id: String,
    pub nombre: String,
    pub detalle: String,
    pub nivel: Nivel,
    pub numero: Option<String>,
    /// AAAA-MM-DD, si el proyecto la publica.
    pub fecha: Option<String>,
    pub guia: Option<String>,
    pub version: Option<Version>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Busqueda {
    pub opciones: Vec<Opcion>,
    /// Proyectos que no respondieron: no se puede decir que no tengan nada.
    pub sin_respuesta: Vec<String>,
    /// Se puede usar un archivo propio en este modelo.
    pub admite_propio: bool,
}

struct Proyecto {
    id: &'static str,
    nombre: &'static str,
    detalle: &'static str,
    buscar: fn(&dyn Fuente, &str) -> Result<Option<Hallazgo>>,
}

#[derive(Default)]
struct Hallazgo {
    numero: Option<String>,
    fecha: Option<String>,
    guia: String,
}

const PROYECTOS: &[Proyecto] = &[
    Proyecto { id: "eos", nombre: "/e/OS", detalle: "Privacidad y sin Google, con su propia tienda de aplicaciones.", buscar: eos },
    Proyecto { id: "crdroid", nombre: "crDroid", detalle: "Basado en LineageOS, con muchas opciones para personalizar.", buscar: crdroid },
    Proyecto { id: "evolution", nombre: "Evolution X", detalle: "Aspecto de los Pixel, con aplicaciones de Google.", buscar: evolution },
    Proyecto { id: "graphene", nombre: "GrapheneOS", detalle: "Seguridad reforzada. Solo para celulares Pixel.", buscar: graphene },
    Proyecto { id: "ubuntu", nombre: "Ubuntu Touch", detalle: "No es Android: no usa sus aplicaciones. Mira en su página qué funciona en tu modelo.", buscar: ubuntu },
];

const MICROG: &str = "https://download.lineage.microg.org";

pub fn buscar(fuente: &dyn Fuente, codigo: &str, compat: &Compatibilidad) -> Busqueda {
    let mut opciones = Vec::new();
    let mut sin_respuesta = Vec::new();
    if compat.nivel != Nivel::No {
        opciones.push(Opcion {
            id: "lineage".into(),
            nombre: "LineageOS".into(),
            detalle: "Android actualizado, sencillo y sin aplicaciones de relleno. No trae Google Play.".into(),
            nivel: compat.nivel,
            numero: compat.version.as_ref().map(|v| v.numero.clone()),
            fecha: compat.version.as_ref().map(|v| v.fecha.clone()),
            guia: compat.guia.clone(),
            version: compat.version.clone(),
        });
    }
    if !red::nombre_seguro(codigo) {
        return Busqueda { opciones, sin_respuesta, admite_propio: false };
    }
    // Un servidor lento no debe retrasar a los demás.
    let (microg, otros) = std::thread::scope(|s| {
        let m = s.spawn(|| microg(fuente, codigo, compat));
        let o: Vec<_> = PROYECTOS.iter().map(|p| s.spawn(move || (p.buscar)(fuente, codigo))).collect();
        let fallo = || Err(Error::Red("la consulta se interrumpió".into()));
        (m.join().unwrap_or_else(|_| fallo()), o.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(Error::Red("la consulta se interrumpió".into())))).collect::<Vec<_>>())
    });
    match microg {
        Ok(o) => opciones.extend(o),
        Err(_) => sin_respuesta.push("LineageOS con microG".into()),
    }
    for (p, r) in PROYECTOS.iter().zip(otros) {
        match r {
            Ok(Some(h)) => opciones.push(Opcion {
                id: p.id.into(),
                nombre: p.nombre.into(),
                detalle: p.detalle.into(),
                nivel: Nivel::Guia,
                numero: h.numero,
                fecha: h.fecha,
                guia: Some(h.guia),
                version: None,
            }),
            Ok(None) => {}
            Err(_) => sin_respuesta.push(p.nombre.into()),
        }
    }
    Busqueda { opciones, sin_respuesta, admite_propio: compat.nivel == Nivel::Automatico }
}

/// La primera fecha AAAAMMDD de un nombre de archivo.
fn fecha(nombre: &str) -> Option<String> {
    nombre
        .split(|c: char| !c.is_ascii_digit())
        .find(|t| t.len() == 8 && t.starts_with("20"))
        .map(|t| format!("{}-{}-{}", &t[..4], &t[4..6], &t[6..]))
}

// --- LineageOS con microG: mismos archivos y mismos pasos que LineageOS ------------------

fn microg(fuente: &dyn Fuente, codigo: &str, compat: &Compatibilidad) -> Result<Option<Opcion>> {
    let Some(ficha) = &compat.ficha else { return Ok(None) };
    let Some(pagina) = fuente.pagina(&format!("{MICROG}/{codigo}/"))? else { return Ok(None) };
    let Some(nombres) = elegir_microg(&pagina, ficha) else { return Ok(None) };
    let version = if compat.nivel == Nivel::Automatico {
        let mut archivos = Vec::new();
        for nombre in &nombres {
            archivos.push(archivo_microg(fuente, codigo, nombre)?);
        }
        let mut a = archivos.into_iter();
        let falta = || Error::Formato("faltan archivos".into());
        Some(Version {
            numero: ficha.rama.clone(),
            fecha: fecha(&nombres[0]).unwrap_or_default(),
            sistema: a.next().ok_or_else(falta)?,
            recovery: a.next().ok_or_else(falta)?,
            vaciar_super: if ficha.vaciar_super { Some(a.next().ok_or_else(falta)?) } else { None },
            previas: a.collect(),
        })
    } else {
        None
    };
    Ok(Some(Opcion {
        id: "microg".into(),
        nombre: "LineageOS con microG".into(),
        detalle: "LineageOS con un reemplazo libre de los servicios de Google: más aplicaciones reciben avisos y ubicación.".into(),
        nivel: compat.nivel,
        numero: Some(ficha.rama.clone()),
        fecha: fecha(&nombres[0]),
        guia: Some(format!("{MICROG}/{codigo}/")),
        version,
    }))
}

/// La versión más reciente que trae todo lo necesario: sistema, recuperación, super y previas.
fn elegir_microg(pagina: &str, f: &Ficha) -> Option<Vec<String>> {
    let nombres: Vec<&str> = pagina
        .split("href=\"")
        .skip(1)
        .filter_map(|t| t.split('"').next())
        .map(|n| n.trim_start_matches("./"))
        .filter(|n| red::nombre_seguro(n))
        .collect();
    let inicio = format!("lineage-{}-", f.rama);
    let fin = format!("-microG-{}.zip", f.codigo);
    let mut bases: Vec<&str> = nombres.iter().filter(|n| n.starts_with(&inicio) && n.ends_with(&fin)).filter_map(|n| n.strip_suffix(".zip")).collect();
    bases.sort_unstable();
    bases.into_iter().rev().find_map(|b| {
        let mut l = vec![format!("{b}.zip"), format!("{b}-{}.img", f.particion_recovery)];
        if f.vaciar_super {
            l.push(format!("{b}-super_empty.img"));
        }
        l.extend(f.particiones_previas.iter().map(|p| format!("{b}-{p}.img")));
        l.iter().all(|n| nombres.contains(&n.as_str()) && nombres.contains(&format!("{n}.sha256sum").as_str())).then_some(l)
    })
}

fn archivo_microg(fuente: &dyn Fuente, codigo: &str, nombre: &str) -> Result<Archivo> {
    let url = format!("{MICROG}/{codigo}/{nombre}");
    let texto = fuente.pagina(&format!("{url}.sha256sum"))?.unwrap_or_default();
    let mut partes = texto.split_whitespace();
    let suma = partes.next().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let (Some(suma), Some(true)) = (suma, partes.next().map(|n| n.trim_start_matches('*') == nombre)) else {
        return Err(Error::Formato("la suma publicada no es válida".into()));
    };
    let bytes = fuente.tamano(&url)?;
    Ok(Archivo { nombre: nombre.into(), sha256: suma.to_ascii_lowercase(), url, bytes })
}

// --- Proyectos que se instalan con su propia guía ----------------------------------------

/// crDroid y Evolution X publican el mismo formato en GitHub, con una rama por cada Android.
fn publicado(fuente: &dyn Fuente, urls: Vec<String>, guia: String) -> Result<Option<Hallazgo>> {
    #[derive(Deserialize)]
    struct V {
        filename: String,
        version: Option<String>,
        #[serde(default)]
        timestamp: u64,
    }
    #[derive(Deserialize)]
    struct R {
        response: Vec<V>,
    }
    let respuestas: Vec<_> = std::thread::scope(|s| {
        let h: Vec<_> = urls.iter().map(|u| s.spawn(move || fuente.pagina(u))).collect();
        h.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(Error::Red("la consulta se interrumpió".into())))).collect()
    });
    // De la rama más nueva a la más antigua.
    for r in respuestas {
        let Some(j) = r? else { continue };
        let r: R = serde_json::from_str(&j).map_err(|e| Error::Formato(e.to_string()))?;
        if let Some(v) = r.response.into_iter().max_by_key(|v| v.timestamp) {
            return Ok(Some(Hallazgo { numero: v.version, fecha: fecha(&v.filename), guia }));
        }
    }
    Ok(None)
}

fn crdroid(f: &dyn Fuente, c: &str) -> Result<Option<Hallazgo>> {
    let base = "https://raw.githubusercontent.com/crdroidandroid/android_vendor_crDroidOTA";
    publicado(f, (13..=19).rev().map(|n| format!("{base}/{n}.0/{c}.json")).collect(), format!("https://crdroid.net/downloads#{c}"))
}

fn evolution(f: &dyn Fuente, c: &str) -> Result<Option<Hallazgo>> {
    let base = "https://raw.githubusercontent.com/Evolution-X/OTA";
    publicado(f, ["cnb", "bka", "vic", "udc"].iter().map(|r| format!("{base}/{r}/builds/{c}.json")).collect(), format!("https://evolution-x.org/device/{c}"))
}

fn eos(f: &dyn Fuente, c: &str) -> Result<Option<Hallazgo>> {
    for canal in ["official", "community"] {
        if f.pagina(&format!("https://images.ecloud.global/{canal}/{c}/"))?.is_some() {
            return Ok(Some(Hallazgo { guia: format!("https://doc.e.foundation/devices/{c}/"), ..Hallazgo::default() }));
        }
    }
    Ok(None)
}

fn graphene(f: &dyn Fuente, c: &str) -> Result<Option<Hallazgo>> {
    Ok(f.pagina(&format!("https://releases.grapheneos.org/{c}-stable"))?.map(|t| {
        let numero = t.split_whitespace().next().filter(|n| n.len() == 10 && n.bytes().all(|b| b.is_ascii_digit()));
        Hallazgo { fecha: numero.and_then(|n| fecha(&n[..8])), numero: numero.map(Into::into), guia: "https://grapheneos.org/install/web".into() }
    }))
}

fn ubuntu(f: &dyn Fuente, c: &str) -> Result<Option<Hallazgo>> {
    let guia = format!("https://devices.ubuntu-touch.io/device/{c}/");
    Ok(f.pagina(&guia)?.map(|_| Hallazgo { guia, ..Hallazgo::default() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microg_exige_el_juego_completo_y_la_misma_rama() {
        let f = crate::catalogo::leer_ficha(include_str!("sargo.yml")).unwrap();
        let pagina = |l: &[&str]| l.iter().map(|n| format!("<a href=\"./{n}\">x</a><a href=\"./{n}.sha256sum\">x</a>")).collect::<String>();
        let viejo = ["lineage-22.2-20260917-microG-sargo.zip", "lineage-22.2-20260917-microG-sargo-boot.img"];
        let incompleto = ["lineage-22.2-20261114-microG-sargo.zip"];
        let otra = ["lineage-23.0-20261201-microG-sargo.zip", "lineage-23.0-20261201-microG-sargo-boot.img"];
        assert_eq!(elegir_microg(&pagina(&[&viejo[..], &incompleto, &otra].concat()), &f).unwrap(), viejo);
        assert_eq!(elegir_microg(&pagina(&incompleto), &f), None);
        assert_eq!(elegir_microg(&viejo.map(|n| format!("href=\"./{n}\"")).concat(), &f), None, "sin suma no sirve");
    }

    #[test]
    fn lee_fechas() {
        assert_eq!(fecha("crDroidAndroid-16.0-20260920-Pong-v12.12.zip").as_deref(), Some("2026-09-20"));
        assert_eq!(fecha("sin-fecha-123.zip"), None);
    }
}
