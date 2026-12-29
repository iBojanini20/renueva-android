//! El puente del computador al celular: qué aplicaciones se instalan y cómo se activa Shizuku.
//!
//! Lista cerrada: solo estas dos, con su suma SHA-256 fija. Para cambiar de versión hay que
//! actualizar aquí `codigo`, `bytes` y `sha256` con los del archivo publicado.

use serde::Serialize;

pub const SHIZUKU: &str = "moe.shizuku.privileged.api";
pub const ALIGERAR: &str = "com.renueva.aligerar";
/// Android 8: lo mínimo que admite Renueva Aligerar.
pub const ANDROID_MINIMO: u32 = 26;

/// Una aplicación que Renueva sabe instalar en el celular.
#[derive(Debug, Clone)]
pub struct Movil {
    pub paquete: &'static str,
    pub nombre: &'static str,
    pub version: &'static str,
    /// `versionCode`: el número con el que Android compara versiones.
    pub codigo: u64,
    pub archivo: &'static str,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}

/// Shizuku primero: la otra lo necesita.
pub fn oficiales() -> Vec<Movil> {
    vec![
        Movil {
            paquete: SHIZUKU,
            nombre: "Shizuku",
            version: "13.6.0",
            codigo: 1086,
            archivo: "shizuku-13.6.0.apk",
            url: "https://github.com/RikkaApps/Shizuku/releases/download/v13.6.0/shizuku-v13.6.0.r1086.2650830c-release.apk".into(),
            bytes: 2_571_773,
            sha256: "6e273ab0e991c4e79bc8b1bbb9b9dd739ccac1a8712a541a214078886b7b790f".into(),
        },
        Movil {
            paquete: ALIGERAR,
            nombre: "Renueva Aligerar",
            version: "0.3.0",
            codigo: 5,
            archivo: "renueva-aligerar-0.3.0.apk",
            url: "https://github.com/iBojanini20/renueva-android/releases/download/aligerar-v0.3.0/Renueva-Aligerar-0.3.0.apk".into(),
            bytes: 6_154_352,
            sha256: "0fd1936475cacd0a4f15dc25c0dcfff68c6a0744cba01b03f414642b5b4d1723".into(),
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacion {
    Falta,
    Vieja,
    AlDia,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppMovil {
    pub nombre: &'static str,
    pub version: &'static str,
    pub bytes: u64,
    pub situacion: Situacion,
}

#[derive(Debug, Clone, Serialize)]
pub struct Puente {
    /// El Android del celular es bastante nuevo.
    pub sirve: bool,
    pub apps: Vec<AppMovil>,
    /// Shizuku está funcionando ahora mismo.
    pub activo: bool,
}

/// `versionCode` en `dumpsys package <paquete>`. El primero es el de la aplicación instalada.
pub fn codigo_version(texto: &str) -> Option<u64> {
    let resto = texto.split("versionCode=").nth(1)?;
    resto.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Carpeta de una aplicación según `pm path`. La ruta se usa después en una orden, así que solo
/// se acepta la forma exacta que pone Android para las aplicaciones instaladas por la persona.
pub fn carpeta(texto: &str) -> Option<&str> {
    let c = texto.lines().find_map(|l| l.trim().strip_prefix("package:")?.strip_suffix("/base.apk"))?;
    let limpia = c.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-=~".contains(&b));
    (c.starts_with("/data/app/") && limpia && !c.contains("..")).then_some(c)
}

/// La carpeta del procesador cambia según el celular (arm64, arm, x86_64…).
pub fn procesador(texto: &str) -> Option<&str> {
    let mut l = texto.lines().map(str::trim).filter(|l| !l.is_empty());
    let uno = l.next()?;
    (l.next().is_none() && uno.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')).then_some(uno)
}

/// Explica por qué el celular no aceptó una instalación.
pub fn motivo(texto: &str) -> &'static str {
    let hay = |t: &str| texto.contains(t);
    if hay("INSTALL_FAILED_USER_RESTRICTED") {
        "El celular no permitió instalar por USB. Si es Xiaomi, activa «Instalar vía USB» en Opciones de desarrollador y acepta el aviso en su pantalla."
    } else if hay("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        "Ya hay una versión distinta, con otra firma. No la quites todavía: ábrela y pulsa antes «Deshacer los cambios», porque al quitarla se pierde esa lista."
    } else if hay("INSTALL_FAILED_INSUFFICIENT_STORAGE") {
        "No hay espacio en el celular. Libera un poco y vuelve a intentarlo."
    } else if hay("INSTALL_FAILED_VERIFICATION") || hay("INSTALL_FAILED_ABORTED") {
        "El celular rechazó la instalación. Mira su pantalla y, si estás de acuerdo, acéptala al volver a intentarlo."
    } else if hay("INSTALL_FAILED_VERSION_DOWNGRADE") {
        "El celular ya tiene una versión más nueva."
    } else {
        "El celular no aceptó la instalación. Desbloquea su pantalla y vuelve a intentarlo."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_lista_es_cerrada_y_con_suma() {
        let l = oficiales();
        assert_eq!(l.iter().map(|m| m.paquete).collect::<Vec<_>>(), [SHIZUKU, ALIGERAR]);
        for m in l {
            assert!(m.url.starts_with("https://github.com/"));
            assert!(m.url.contains(m.version), "{} apunta a otra versión", m.nombre);
            assert!(m.sha256.len() == 64 && m.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(crate::red::nombre_seguro(m.archivo));
        }
    }

    #[test]
    fn lee_lo_que_responde_el_celular() {
        assert_eq!(codigo_version("  Package [x] (1a):\n    versionCode=1086 minSdk=24 targetSdk=36\n  Hidden:\n versionCode=3 "), Some(1086));
        assert_eq!(codigo_version("Unable to find package: x"), None);
        assert_eq!(carpeta("package:/data/app/~~a1==/moe.x-b2==/base.apk\npackage:/data/app/~~a1==/moe.x-b2==/split.apk\n"), Some("/data/app/~~a1==/moe.x-b2=="));
        for malo in ["", "package:/system/app/x/base.apk", "package:/data/app/x;reboot/base.apk", "package:/data/app/../../sdcard/base.apk", "package:/data/app/$(id)/base.apk"] {
            assert_eq!(carpeta(malo), None, "{malo}");
        }
        assert_eq!(procesador("arm64\n"), Some("arm64"));
        for malo in ["", "arm\narm64\n", "ls: /data: Permission denied", "a;b"] {
            assert_eq!(procesador(malo), None, "{malo}");
        }
        assert!(motivo("Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: x]").contains("Deshacer los cambios"));
    }
}
