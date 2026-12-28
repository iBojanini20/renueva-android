//! Ayuda modesta para iPhone: ver el espacio y copiar las fotos al computador.
//!
//! iOS está cerrado: no se puede instalar otro sistema ni desactivar aplicaciones del sistema,
//! así que aquí no se hace nada de eso. Lo único que se hace es LEER el iPhone (modelo, versión,
//! espacio) y COPIAR sus fotos y videos; nunca se borra ni se escribe nada en el iPhone. Para
//! liberar espacio, la persona borra en su propio iPhone una vez que la copia esté comprobada.
//!
//! Se apoya en libimobiledevice (software libre): `idevice_id`, `ideviceinfo` y `afcclient`.
//! Si no están, o faltan los controladores de Apple, la interfaz lo explica y enlaza la descarga.

use crate::error::{aviso, Error, Result};
use crate::herramientas::{comando, exe, leer_lineas, Salida};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const CORTO: Option<Duration> = Some(Duration::from_secs(20));

/// Los tres programas de libimobiledevice que hacen falta.
pub const PROGRAMAS: [&str; 3] = ["idevice_id", "ideviceinfo", "afcclient"];

/// Única puerta hacia el iPhone. El simulador implementa el mismo contrato, así que se prueba
/// el mismo flujo que se usa con un equipo real.
pub trait Apple: Send + Sync {
    /// Lista de iPhone conectados por USB: `idevice_id -l` (un identificador por línea).
    fn listar(&self) -> Result<String>;
    /// Datos del iPhone. `dominio` es `None` para lo general o un dominio como
    /// `com.apple.disk_usage` para el espacio: `ideviceinfo -u UDID [-q dominio]`.
    fn info(&self, udid: &str, dominio: Option<&str>) -> Result<String>;
    /// Copia una carpeta del iPhone (p. ej. `DCIM`) a `destino` por AFC. Solo lee el iPhone.
    /// Sin límite de tiempo: copiar muchas fotos puede tardar.
    fn copiar(&self, udid: &str, carpeta: &str, destino: &Path, linea: &mut dyn FnMut(&str)) -> Result<Salida>;
}

// --- Lectura de lo que responde libimobiledevice (funciones puras) ----------------------

/// Identificadores (UDID) de `idevice_id -l`. Se toma el primer campo de cada línea, porque
/// algunas versiones añaden «(USB)» o «(Network)» detrás.
pub fn udids(texto: &str) -> Vec<String> {
    texto
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// `ideviceinfo` imprime `Clave: valor` por línea. El valor puede llevar dos puntos, así que
/// solo se corta en el primero.
pub fn propiedades(texto: &str) -> HashMap<String, String> {
    texto
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

/// Nombre comercial a partir del identificador interno (`iPhone12,1`). Lista cerrada de modelos
/// viejos; si no aparece, se muestra el identificador tal cual, sin inventar nada.
pub fn modelo_bonito(product_type: &str) -> String {
    let tabla = [
        ("iPhone8,1", "iPhone 6s"),
        ("iPhone8,2", "iPhone 6s Plus"),
        ("iPhone8,4", "iPhone SE (2016)"),
        ("iPhone9,1", "iPhone 7"),
        ("iPhone9,3", "iPhone 7"),
        ("iPhone9,2", "iPhone 7 Plus"),
        ("iPhone9,4", "iPhone 7 Plus"),
        ("iPhone10,1", "iPhone 8"),
        ("iPhone10,4", "iPhone 8"),
        ("iPhone10,2", "iPhone 8 Plus"),
        ("iPhone10,5", "iPhone 8 Plus"),
        ("iPhone10,3", "iPhone X"),
        ("iPhone10,6", "iPhone X"),
        ("iPhone11,8", "iPhone XR"),
        ("iPhone11,2", "iPhone XS"),
        ("iPhone11,4", "iPhone XS Max"),
        ("iPhone11,6", "iPhone XS Max"),
        ("iPhone12,1", "iPhone 11"),
        ("iPhone12,3", "iPhone 11 Pro"),
        ("iPhone12,5", "iPhone 11 Pro Max"),
        ("iPhone12,8", "iPhone SE (2020)"),
        ("iPhone13,1", "iPhone 12 mini"),
        ("iPhone13,2", "iPhone 12"),
        ("iPhone13,3", "iPhone 12 Pro"),
        ("iPhone13,4", "iPhone 12 Pro Max"),
        ("iPhone14,4", "iPhone 13 mini"),
        ("iPhone14,5", "iPhone 13"),
        ("iPhone14,2", "iPhone 13 Pro"),
        ("iPhone14,3", "iPhone 13 Pro Max"),
    ];
    tabla
        .iter()
        .find(|(id, _)| *id == product_type)
        .map(|(_, n)| n.to_string())
        .unwrap_or_else(|| product_type.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IPhone {
    pub udid: String,
    /// Nombre comercial, p. ej. «iPhone 11».
    pub modelo: String,
    /// Identificador interno, p. ej. «iPhone12,1».
    pub product_type: String,
    /// Versión de iOS, p. ej. «15.7».
    pub ios: String,
    /// El nombre que la persona le puso al iPhone, si lo informa.
    pub nombre: Option<String>,
    /// Capacidad total y espacio libre en bytes, cuando el iPhone los informa.
    pub total: Option<u64>,
    pub libre: Option<u64>,
}

impl IPhone {
    pub fn desde(udid: &str, general: &HashMap<String, String>, disco: &HashMap<String, String>) -> Self {
        let bytes = |k: &str| disco.get(k).and_then(|v| v.parse::<u64>().ok());
        let product_type = general.get("ProductType").cloned().unwrap_or_default();
        IPhone {
            udid: udid.to_string(),
            modelo: modelo_bonito(&product_type),
            product_type,
            ios: general.get("ProductVersion").cloned().unwrap_or_default(),
            nombre: general.get("DeviceName").filter(|n| !n.is_empty()).cloned(),
            total: bytes("TotalDiskCapacity"),
            libre: bytes("TotalDataAvailable"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "situacion", rename_all = "snake_case")]
pub enum Deteccion {
    /// No se ve ningún iPhone.
    Ninguno,
    /// Hay más de uno: no se sabe cuál preparar.
    Varios,
    Listo { iphone: IPhone },
}

#[derive(Debug, Clone, Serialize)]
pub struct Respaldo {
    pub carpeta: String,
    /// Cuántos archivos quedaron en la copia.
    pub archivos: u64,
}

pub type Progreso<'a> = &'a mut dyn FnMut(&str, u64, u64);

pub struct SesionApple {
    a: Box<dyn Apple>,
}

impl SesionApple {
    pub fn nueva(a: Box<dyn Apple>) -> Self {
        Self { a }
    }

    fn unico(&self) -> Result<Deteccion> {
        let lista = udids(&self.a.listar()?);
        Ok(match lista.as_slice() {
            [] => Deteccion::Ninguno,
            [udid] => {
                let general = propiedades(&self.a.info(udid, None)?);
                let disco = propiedades(&self.a.info(udid, Some("com.apple.disk_usage"))?);
                Deteccion::Listo { iphone: IPhone::desde(udid, &general, &disco) }
            }
            _ => Deteccion::Varios,
        })
    }

    pub fn detectar(&self) -> Result<Deteccion> {
        self.unico()
    }

    /// Copia al computador las fotos y videos (carpeta DCIM) por AFC. Es solo lectura del iPhone:
    /// después la persona las borra en el propio iPhone para liberar espacio.
    pub fn respaldar(&self, destino: &Path, progreso: Progreso) -> Result<Respaldo> {
        let udid = match self.unico()? {
            Deteccion::Listo { iphone } => iphone.udid,
            Deteccion::Ninguno => return aviso("Conecta el iPhone por USB y desbloquéalo para copiar sus fotos."),
            Deteccion::Varios => return aviso("Hay más de un iPhone conectado. Deja solo el que quieres copiar."),
        };
        std::fs::create_dir_all(destino)?;
        progreso("Copiando fotos y videos (DCIM)", 0, 1);
        let s = self.a.copiar(&udid, "DCIM", destino, &mut |l| progreso(l, 0, 1))?;
        if !s.ok {
            let detalle = s.texto.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("sin detalles").trim();
            return aviso(format!(
                "No se pudieron copiar las fotos. Comprueba que el iPhone esté desbloqueado y que hayas tocado «Confiar» en su pantalla. El programa respondió: {detalle}"
            ));
        }
        let archivos = contar_archivos(destino);
        progreso("Listo", 1, 1);
        Ok(Respaldo { carpeta: destino.to_string_lossy().into_owned(), archivos })
    }
}

/// Cuenta los archivos de una carpeta, incluidas sus subcarpetas.
fn contar_archivos(carpeta: &Path) -> u64 {
    let Ok(entradas) = std::fs::read_dir(carpeta) else { return 0 };
    entradas
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => contar_archivos(&e.path()),
            Ok(_) => 1,
            Err(_) => 0,
        })
        .sum()
}

// --- Programas reales de libimobiledevice -----------------------------------------------

pub struct Reales {
    rutas: HashMap<&'static str, PathBuf>,
}

/// Busca el programa en `carpeta`; si no está, confía en que esté en el PATH del sistema.
fn localizar(carpeta: &Path, nombre: &str) -> Option<PathBuf> {
    let propia = carpeta.join(exe(nombre));
    if propia.is_file() {
        return Some(propia);
    }
    let rutas = std::env::var_os("PATH")?;
    std::env::split_paths(&rutas).map(|d| d.join(exe(nombre))).find(|p| p.is_file())
}

impl Reales {
    /// Devuelve `None` si falta alguno de los tres programas.
    pub fn en(carpeta: &Path) -> Option<Self> {
        let mut rutas = HashMap::new();
        for n in PROGRAMAS {
            rutas.insert(n, localizar(carpeta, n)?);
        }
        Some(Self { rutas })
    }

    fn correr(&self, programa: &str, args: &[&str], limite: Option<Duration>, linea: &mut dyn FnMut(&str)) -> Result<Salida> {
        let ruta = self.rutas.get(programa).ok_or_else(|| Error::Programa {
            programa: programa.into(),
            detalle: "no se encontró el programa".into(),
        })?;
        let fallo = |e: std::io::Error| Error::Programa { programa: programa.into(), detalle: e.to_string() };
        let mut hijo = comando(ruta)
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
                return Err(Error::Tiempo(programa.into()));
            }
        };
        Ok(Salida { ok: estado.success(), texto })
    }
}

impl Apple for Reales {
    fn listar(&self) -> Result<String> {
        Ok(self.correr("idevice_id", &["-l"], CORTO, &mut |_| {})?.texto)
    }

    fn info(&self, udid: &str, dominio: Option<&str>) -> Result<String> {
        let mut args = vec!["-u", udid];
        if let Some(d) = dominio {
            args.extend(["-q", d]);
        }
        Ok(self.correr("ideviceinfo", &args, CORTO, &mut |_| {})?.texto)
    }

    fn copiar(&self, udid: &str, carpeta: &str, destino: &Path, linea: &mut dyn FnMut(&str)) -> Result<Salida> {
        let destino = destino.to_string_lossy().into_owned();
        self.correr("afcclient", &["-u", udid, "get", carpeta, &destino], None, linea)
    }
}

// --- iPhone de mentira ------------------------------------------------------------------

/// Situaciones que se pueden practicar sin conectar nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EscenarioApple {
    /// Un iPhone con fotos que se copian bien.
    Normal,
    /// No hay ningún iPhone conectado.
    SinIphone,
    /// Dos iPhone conectados a la vez.
    Varios,
}

/// Responde a las mismas órdenes que libimobiledevice, así que recorre el flujo verdadero.
#[derive(Clone)]
pub struct AppleSimulado {
    escenario: EscenarioApple,
    pausa: Duration,
}

impl AppleSimulado {
    /// `pausa` hace visible el progreso en la app; en las pruebas es cero.
    pub fn nuevo(escenario: EscenarioApple, pausa: Duration) -> Self {
        Self { escenario, pausa }
    }
}

const UDID_SIM: &str = "SIMULADOIPHONE000000000000000000000000AA";

impl Apple for AppleSimulado {
    fn listar(&self) -> Result<String> {
        Ok(match self.escenario {
            EscenarioApple::SinIphone => String::new(),
            EscenarioApple::Varios => format!("{UDID_SIM}\n{UDID_SIM}BB\n"),
            EscenarioApple::Normal => format!("{UDID_SIM}\n"),
        })
    }

    fn info(&self, udid: &str, dominio: Option<&str>) -> Result<String> {
        if udid != UDID_SIM {
            return aviso("No such device");
        }
        Ok(match dominio {
            Some("com.apple.disk_usage") => {
                "TotalDiskCapacity: 64000000000\nTotalDataCapacity: 58000000000\nTotalDataAvailable: 4200000000\n".into()
            }
            Some(_) => String::new(),
            None => "DeviceName: iPhone de prueba\nProductType: iPhone10,4\nProductVersion: 15.7.9\n".into(),
        })
    }

    fn copiar(&self, udid: &str, carpeta: &str, destino: &Path, linea: &mut dyn FnMut(&str)) -> Result<Salida> {
        if udid != UDID_SIM {
            return Ok(Salida { ok: false, texto: "No such device".into() });
        }
        // Escribe unas fotos de mentira, como haría afcclient al traer la carpeta DCIM.
        let album = destino.join(carpeta).join("100APPLE");
        std::fs::create_dir_all(&album)?;
        for i in 1..=12 {
            linea(&format!("get {carpeta}/100APPLE/IMG_{i:04}.JPG"));
            std::fs::write(album.join(format!("IMG_{i:04}.JPG")), format!("foto {i}"))?;
            std::thread::sleep(self.pausa);
        }
        Ok(Salida { ok: true, texto: "12 archivos copiados".into() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_lista_de_iphones() {
        assert_eq!(udids("abc123\n"), ["abc123"]);
        assert_eq!(udids("abc123 (USB)\ndef456 (Network)\n"), ["abc123", "def456"]);
        assert!(udids("\n  \n").is_empty());
    }

    #[test]
    fn lee_datos_y_espacio() {
        let g = propiedades("DeviceName: iPhone de Ana\nProductType: iPhone12,1\nProductVersion: 15.7\n");
        let d = propiedades("TotalDiskCapacity: 64000000000\nTotalDataAvailable: 8000000000\n");
        let i = IPhone::desde("UDID1", &g, &d);
        assert_eq!((i.modelo.as_str(), i.ios.as_str()), ("iPhone 11", "15.7"));
        assert_eq!(i.nombre.as_deref(), Some("iPhone de Ana"));
        assert_eq!((i.total, i.libre), (Some(64000000000), Some(8000000000)));
    }

    #[test]
    fn un_modelo_desconocido_se_muestra_tal_cual() {
        assert_eq!(modelo_bonito("iPhone99,9"), "iPhone99,9");
        let i = IPhone::desde("U", &propiedades("ProductType: iPhone99,9\n"), &HashMap::new());
        assert_eq!(i.modelo, "iPhone99,9");
        assert_eq!((i.total, i.libre), (None, None));
    }
}
