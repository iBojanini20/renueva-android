//! Diagnóstico de la conexión USB en Windows, para ayudar cuando no se reconoce el celular.
//!
//! No toca nada: solo lee qué ve adb/fastboot y qué dispositivos Android ve Windows, y a partir
//! de eso decide qué guía mostrar. Instalar los controladores lo hace la persona, guiada por la app.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Ok,
    Problema,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Aparato {
    pub nombre: String,
    pub estado: Estado,
}

/// Qué pasa con la conexión, para decidir qué guía mostrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacion {
    /// adb o fastboot ya ven el celular: está reconocido.
    Reconocido,
    /// Está conectado, pero falta aceptar la depuración USB en el celular.
    NoAutorizado,
    /// Windows ve un dispositivo Android, pero sin el controlador adecuado.
    SinControlador,
    /// No se ve ningún celular.
    Ninguno,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostico {
    pub situacion: Situacion,
    /// El dispositivo sin controlador parece estar en modo fastboot/bootloader.
    pub en_fastboot: bool,
    pub aparatos: Vec<Aparato>,
}

/// Lee la salida de `Get-PnpDevice`: una línea por dispositivo, con el estado y el nombre
/// separados por un tabulador.
pub fn leer_aparatos(texto: &str) -> Vec<Aparato> {
    texto
        .lines()
        .filter_map(|l| {
            let (estado, nombre) = l.split_once('\t')?;
            let nombre = nombre.trim();
            (!nombre.is_empty()).then(|| Aparato {
                nombre: nombre.to_string(),
                estado: if estado.trim().eq_ignore_ascii_case("ok") { Estado::Ok } else { Estado::Problema },
            })
        })
        .collect()
}

fn parece_fastboot(nombre: &str) -> bool {
    let n = nombre.to_ascii_lowercase();
    ["bootloader", "fastboot", "download"].iter().any(|k| n.contains(k))
}

/// Decide la situación a partir de lo que ven adb/fastboot y los dispositivos de Windows.
pub fn diagnosticar(adb_ok: bool, no_autorizado: bool, fastboot_ok: bool, aparatos: Vec<Aparato>) -> Diagnostico {
    let con_problema: Vec<&Aparato> = aparatos.iter().filter(|a| a.estado == Estado::Problema).collect();
    let situacion = if adb_ok || fastboot_ok {
        Situacion::Reconocido
    } else if no_autorizado {
        Situacion::NoAutorizado
    } else if !con_problema.is_empty() {
        Situacion::SinControlador
    } else {
        Situacion::Ninguno
    };
    let en_fastboot = fastboot_ok || con_problema.iter().any(|a| parece_fastboot(&a.nombre));
    Diagnostico { situacion, en_fastboot, aparatos }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_aparatos_de_windows() {
        let a = leer_aparatos("OK\tSAMSUNG Android ADB Interface\nError\tAndroid Bootloader Interface\n  \n");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0], Aparato { nombre: "SAMSUNG Android ADB Interface".into(), estado: Estado::Ok });
        assert_eq!(a[1].estado, Estado::Problema);
    }

    #[test]
    fn decide_la_situacion() {
        assert_eq!(diagnosticar(true, false, false, vec![]).situacion, Situacion::Reconocido);
        assert_eq!(diagnosticar(false, true, false, vec![]).situacion, Situacion::NoAutorizado);
        let prob = vec![Aparato { nombre: "Android Bootloader Interface".into(), estado: Estado::Problema }];
        let d = diagnosticar(false, false, false, prob);
        assert_eq!(d.situacion, Situacion::SinControlador);
        assert!(d.en_fastboot, "reconoce que es el modo fastboot por el nombre");
        assert_eq!(diagnosticar(false, false, false, vec![]).situacion, Situacion::Ninguno);
    }
}
