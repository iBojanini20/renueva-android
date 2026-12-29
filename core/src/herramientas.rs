//! Ejecución de `adb` y `fastboot`, y su descarga desde Google.

use crate::error::{aviso, Error, Result};
use crate::red;
use sha1::{Digest, Sha1};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct Salida {
    pub ok: bool,
    /// stdout y stderr juntos: fastboot escribe casi todo en stderr.
    pub texto: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programa {
    Adb,
    Fastboot,
}

impl Programa {
    pub fn nombre(self) -> &'static str {
        match self {
            Programa::Adb => "adb",
            Programa::Fastboot => "fastboot",
        }
    }
}

/// Única puerta hacia el celular. El simulador implementa este mismo contrato,
/// así que el flujo que se prueba es el mismo que se usa con un equipo real.
pub trait Herramientas: Send + Sync {
    /// `limite: None` significa sin límite: se usa mientras se escribe en el celular,
    /// porque cortar una escritura a la mitad es peor que esperar.
    fn ejecutar(
        &self,
        programa: Programa,
        args: &[&str],
        limite: Option<Duration>,
        linea: &mut dyn FnMut(&str),
    ) -> Result<Salida>;

    /// Dispositivos USB que ve Windows, para diagnosticar los controladores.
    /// Una línea por dispositivo: el estado y el nombre, separados por un tabulador.
    /// Vacío cuando no se puede averiguar (por ejemplo, fuera de Windows).
    fn aparatos_usb(&self) -> Result<String> {
        Ok(String::new())
    }
}

/// Herramientas vacías para una sesión que solo consulta la wiki (buscar por modelo) cuando
/// todavía no están instalados adb ni fastboot. No puede hablar con ningún celular.
pub struct SinConexion;

impl Herramientas for SinConexion {
    fn ejecutar(&self, programa: Programa, _: &[&str], _: Option<Duration>, _: &mut dyn FnMut(&str)) -> Result<Salida> {
        Err(Error::Programa {
            programa: programa.nombre().into(),
            detalle: "todavía no están instaladas las herramientas de Google".into(),
        })
    }
}

pub struct Reales {
    carpeta: PathBuf,
}

fn exe(nombre: &str) -> String {
    if cfg!(windows) { format!("{nombre}.exe") } else { nombre.to_string() }
}

fn comando(ruta: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(ruta);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

impl Reales {
    /// `carpeta` contiene adb y fastboot. Devuelve `None` si faltan.
    pub fn en(carpeta: &Path) -> Option<Self> {
        let completas = ["adb", "fastboot"].iter().all(|n| carpeta.join(exe(n)).is_file());
        completas.then(|| Self { carpeta: carpeta.to_path_buf() })
    }

    /// Arranca el servidor de adb con la salida cerrada: si heredara nuestras
    /// tuberías, la primera lectura no terminaría nunca.
    pub fn iniciar_servidor(&self) -> Result<()> {
        comando(&self.carpeta.join(exe("adb")))
            .arg("start-server")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| Error::Programa { programa: "adb".into(), detalle: e.to_string() })?;
        Ok(())
    }
}

/// Separa por `\n` y `\r`, porque adb y fastboot reescriben la línea de progreso.
fn leer_lineas(mut origen: impl Read, tx: mpsc::Sender<String>) {
    let mut bloque = [0u8; 4096];
    let mut actual = Vec::new();
    while let Ok(n) = origen.read(&mut bloque) {
        if n == 0 {
            break;
        }
        for &b in &bloque[..n] {
            if b == b'\n' || b == b'\r' {
                if !actual.is_empty() {
                    let _ = tx.send(String::from_utf8_lossy(&actual).into_owned());
                    actual.clear();
                }
            } else {
                actual.push(b);
            }
        }
    }
    if !actual.is_empty() {
        let _ = tx.send(String::from_utf8_lossy(&actual).into_owned());
    }
}

impl Herramientas for Reales {
    fn ejecutar(
        &self,
        programa: Programa,
        args: &[&str],
        limite: Option<Duration>,
        linea: &mut dyn FnMut(&str),
    ) -> Result<Salida> {
        let nombre = programa.nombre();
        let fallo = |e: std::io::Error| Error::Programa { programa: nombre.into(), detalle: e.to_string() };
        let mut hijo = comando(&self.carpeta.join(exe(nombre)))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(fallo)?;
        let (tx, rx) = mpsc::channel();
        if let Some(s) = hijo.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || leer_lineas(s, tx));
        }
        if let Some(s) = hijo.stderr.take() {
            std::thread::spawn(move || leer_lineas(s, tx));
        }
        let inicio = Instant::now();
        let mut texto = String::new();
        let mut anotar = |l: String| {
            linea(&l);
            texto.push_str(&l);
            texto.push('\n');
        };
        let estado = loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(l) => anotar(l),
                Err(RecvTimeoutError::Disconnected) => break hijo.wait().map_err(fallo)?,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(e) = hijo.try_wait().map_err(fallo)? {
                        // Terminó: recoger lo que quedara en las tuberías.
                        while let Ok(l) = rx.recv_timeout(Duration::from_millis(200)) {
                            anotar(l);
                        }
                        break e;
                    }
                }
            }
            if limite.is_some_and(|m| inicio.elapsed() > m) {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return Err(Error::Tiempo(nombre.into()));
            }
        };
        Ok(Salida { ok: estado.success(), texto })
    }

    #[cfg(windows)]
    fn aparatos_usb(&self) -> Result<String> {
        let guion = "Get-PnpDevice -PresentOnly | Where-Object { $_.FriendlyName -match 'Android|ADB|Bootloader|Fastboot|Samsung|Pixel|Nexus|Motorola|Xiaomi|OnePlus|Mobile' -or ($_.Class -eq 'USB' -and $_.Status -ne 'OK') } | ForEach-Object { $_.Status + [char]9 + $_.FriendlyName }";
        let utf16: Vec<u8> = guion.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let salida = comando(Path::new("powershell"))
            .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &base64(&utf16)])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error::Programa { programa: "powershell".into(), detalle: e.to_string() })?;
        Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
    }
}

/// Base64 estándar, para pasarle el guion a PowerShell con -EncodedCommand sin problemas de comillas.
#[cfg(windows)]
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18 & 63) as usize] as char);
        s.push(T[(n >> 12 & 63) as usize] as char);
        s.push(if c.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        s.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    s
}

// --- Descarga de las herramientas oficiales de Google ---------------------------------

const REPOSITORIO: &str = "https://dl.google.com/android/repository/";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Paquete {
    archivo: String,
    sha1: String,
    bytes: u64,
}

fn entre<'a>(texto: &'a str, desde: &str, hasta: &str) -> Option<&'a str> {
    let i = texto.find(desde)? + desde.len();
    let j = texto[i..].find(hasta)? + i;
    Some(texto[i..j].trim())
}

/// Busca en el índice de Google la versión estable (channel-0) para Windows.
fn paquete_estable(indice: &str) -> Result<Paquete> {
    indice
        .split("<remotePackage ")
        .filter(|b| b.starts_with("path=\"platform-tools\"") && b.contains("ref=\"channel-0\""))
        .flat_map(|b| b.split("<archive>").skip(1))
        .find(|a| entre(a, "<host-os>", "</host-os>") == Some("windows"))
        .and_then(|a| {
            Some(Paquete {
                archivo: entre(a, "<url>", "</url>")?.to_string(),
                sha1: entre(a, "<checksum type=\"sha1\">", "</checksum>")?.to_string(),
                bytes: entre(a, "<size>", "</size>")?.parse().ok()?,
            })
        })
        .filter(|p| red::nombre_seguro(&p.archivo))
        .ok_or_else(|| Error::Formato("no aparece platform-tools para Windows".into()))
}

/// Descarga adb y fastboot en `destino/platform-tools` y devuelve esa carpeta.
pub fn instalar(destino: &Path, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<PathBuf> {
    let paquete = paquete_estable(&red::texto(&format!("{REPOSITORIO}repository2-3.xml"))?)?;
    std::fs::create_dir_all(destino)?;
    let zip = destino.join("platform-tools.zip");
    red::bajar(&format!("{REPOSITORIO}{}", paquete.archivo), &zip, paquete.bytes, progreso)?;
    let suma = format!("{:x}", Sha1::digest(std::fs::read(&zip)?));
    if suma != paquete.sha1 {
        std::fs::remove_file(&zip)?;
        return aviso("Las herramientas de Google llegaron dañadas. Vuelve a descargarlas.");
    }
    let mut archivo = zip::ZipArchive::new(std::fs::File::open(&zip)?)
        .map_err(|e| Error::Formato(e.to_string()))?;
    archivo.extract(destino).map_err(|e| Error::Formato(e.to_string()))?;
    drop(archivo);
    std::fs::remove_file(&zip)?;
    Ok(destino.join("platform-tools"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elige_la_version_estable_de_windows() {
        let xml = r#"
<remotePackage path="platform-tools"><channelRef ref="channel-2"/><archives><archive><complete><size>1</size><checksum type="sha1">beta</checksum><url>beta-win.zip</url></complete><host-os>windows</host-os></archive></archives></remotePackage>
<remotePackage path="platform-tools"><channelRef ref="channel-0"/><archives>
<archive><complete><size>2</size><checksum type="sha1">lin</checksum><url>linux.zip</url></complete><host-os>linux</host-os></archive>
<archive><complete><size>3</size><checksum type="sha1">win</checksum><url>win.zip</url></complete><host-os>windows</host-os></archive></archives></remotePackage>"#;
        let p = paquete_estable(xml).unwrap();
        assert_eq!((p.archivo.as_str(), p.sha1.as_str(), p.bytes), ("win.zip", "win", 3));
    }

    #[test]
    fn separa_lineas_con_retorno_de_carro() {
        let (tx, rx) = mpsc::channel();
        leer_lineas(&b"(~1%)\r(~2%)\r\nfin"[..], tx);
        assert_eq!(rx.iter().collect::<Vec<_>>(), ["(~1%)", "(~2%)", "fin"]);
    }
}
