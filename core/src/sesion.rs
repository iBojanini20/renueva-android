//! El proceso completo y sus bloqueos de seguridad.
//!
//! Las comprobaciones viven aquí y no en la interfaz: aunque un botón apareciera por error,
//! ninguna orden que borre o escriba sale sin haber pasado por ellas.

use crate::catalogo::{self, Archivo, Compatibilidad, Desbloqueo, EntradaRecovery, Ficha, Fuente, Nivel, Version};
use crate::dispositivo::{self as disp, Conexion, Dispositivo, Modo};
use crate::drivers::{self, Diagnostico};
use crate::error::{aviso, Error, Result};
use crate::herramientas::{Herramientas, Programa, Salida};
use crate::ligero::{self, Analisis, Informe, Registro};
use crate::propio::{self, Examen};
use crate::puente::{self, AppMovil, Movil, Puente};
use crate::salud::{self, Pantalla, Poder, Salud};
use crate::sistemas::{self, Busqueda, Opcion};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const BATERIA_MINIMA: u8 = 60;
pub const FRASE_BORRAR: &str = "BORRAR";
pub const FRASE_INSTALAR: &str = "INSTALAR";
const CORTO: Option<Duration> = Some(Duration::from_secs(15));
const GRABAR: Option<Duration> = Some(Duration::from_secs(600));
const MARGEN_DISCO: u64 = 1 << 30;

/// Lo que solo la persona puede asegurar.
pub const CONFIRMACIONES: [&str; 3] = ["respaldo", "cuentas", "cable"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Estado {
    dispositivo: Option<Dispositivo>,
    compat: Option<Compatibilidad>,
    modelo_elegido: Option<String>,
    #[serde(default)]
    opciones: Vec<Opcion>,
    /// Sin elección se instala LineageOS.
    elegido: Option<Elegido>,
    confirmadas: BTreeSet<String>,
    descargado: bool,
    desbloqueado: bool,
    recovery_lista: bool,
    instalado: bool,
}

/// El sistema que se va a instalar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Elegido {
    pub id: String,
    pub nombre: String,
    pub version: Version,
}

const PROPIO: &str = "propio";

#[derive(Debug, Clone, Serialize)]
pub struct Deteccion {
    pub situacion: Situacion,
    pub dispositivo: Option<Dispositivo>,
    /// Hay un proceso anterior a medias con este mismo celular.
    pub reanudar: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacion {
    Ninguno,
    Varios,
    NoAutorizado,
    SinRespuesta,
    Listo,
    /// Está en un modo especial y no se sabe qué celular es.
    ModoEspecial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resultado {
    Bien,
    Mal,
    /// La persona tiene que confirmarlo.
    Confirmar,
}

#[derive(Debug, Clone, Serialize)]
pub struct Revision {
    pub id: &'static str,
    pub titulo: String,
    pub detalle: String,
    pub resultado: Resultado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoDesbloqueo {
    Abierto,
    Cerrado,
    /// El celular está conectado pero no lo informa en este modo.
    Desconocido,
    NoConectado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinInstalacion {
    Completa,
    /// adb terminó con un aviso que suele ser normal: lo confirma la pantalla del celular.
    MirarCelular,
}

pub type Progreso<'a> = &'a mut dyn FnMut(&str, u64, u64);

/// Resultado de probar una app del núcleo después de optimizar.
#[derive(Debug, Clone, Serialize)]
pub struct PruebaApp {
    pub nombre: String,
    /// Milisegundos que tarda en abrir; `None` si no se pudo medir.
    pub ms: Option<u64>,
    /// Está compilada en modo rápido.
    pub optimizada: bool,
}

/// Lo que se sabe de un modelo buscado sin conectarlo: su compatibilidad y qué otros
/// sistemas existen para él.
#[derive(Debug, Clone, Serialize)]
pub struct Consulta {
    pub modelo: catalogo::Modelo,
    pub compat: Compatibilidad,
    pub sistemas: Busqueda,
}

pub struct Sesion {
    h: Box<dyn Herramientas>,
    fuente: Box<dyn Fuente>,
    carpeta: PathBuf,
    estado: Mutex<Estado>,
    /// Índice de modelos de la wiki, leído una sola vez (pesa varios MB).
    indice: Mutex<Option<Vec<catalogo::Modelo>>>,
    ocupado: Mutex<()>,
    cancelar: AtomicBool,
    espera: Duration,
}

impl Sesion {
    pub fn nueva(h: Box<dyn Herramientas>, fuente: Box<dyn Fuente>, carpeta: PathBuf, espera: Duration) -> Result<Self> {
        std::fs::create_dir_all(&carpeta)?;
        let estado = std::fs::read(carpeta.join("sesion.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Ok(Self {
            h,
            fuente,
            carpeta,
            estado: Mutex::new(estado),
            indice: Mutex::new(None),
            ocupado: Mutex::new(()),
            cancelar: AtomicBool::new(false),
            espera,
        })
    }

    fn estado(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Guarda el avance para poder continuar si se cierra la app con el celular a medias.
    fn cambiar(&self, f: impl FnOnce(&mut Estado)) -> Result<()> {
        let mut e = self.estado();
        f(&mut e);
        let datos = serde_json::to_vec_pretty(&*e).map_err(|e| Error::Formato(e.to_string()))?;
        std::fs::write(self.carpeta.join("sesion.json"), datos)?;
        Ok(())
    }

    fn turno(&self) -> Result<MutexGuard<'_, ()>> {
        match self.ocupado.try_lock() {
            Ok(g) => Ok(g),
            Err(std::sync::TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => aviso("Ya hay una operación en curso. Espera a que termine."),
        }
    }

    pub fn cancelar_descarga(&self) {
        self.cancelar.store(true, Ordering::SeqCst);
    }

    // --- Órdenes ------------------------------------------------------------------------

    fn orden(&self, p: Programa, args: &[&str], limite: Option<Duration>) -> Result<Salida> {
        self.h.ejecutar(p, args, limite, &mut |_| {})
    }

    /// Orden dirigida siempre al celular que se identificó al principio.
    fn dirigida(&self, p: Programa, serie: &str, args: &[&str], limite: Option<Duration>) -> Result<Salida> {
        let mut todos = vec!["-s", serie];
        todos.extend_from_slice(args);
        self.orden(p, &todos, limite)
    }

    fn exigir_ok(s: Salida, que: &str) -> Result<Salida> {
        if s.ok {
            return Ok(s);
        }
        let detalle = s.texto.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("sin detalles").trim();
        aviso(format!("{que} El celular respondió: {detalle}"))
    }

    fn conexiones(&self) -> Result<Vec<Conexion>> {
        let mut c = disp::conexiones_adb(&self.orden(Programa::Adb, &["devices"], CORTO)?.texto);
        c.extend(disp::conexiones_fastboot(&self.orden(Programa::Fastboot, &["devices"], CORTO)?.texto));
        Ok(c)
    }

    /// Modo actual del celular elegido. Falla si hay otro conectado, para no confundirlos.
    fn modo(&self, serie: &str) -> Result<Option<Modo>> {
        let c = self.conexiones()?;
        if c.iter().any(|x| x.serie != serie) {
            return aviso("Hay otro celular conectado, o este cambió de identificador. Deja solo el que estás preparando.");
        }
        Ok(c.first().map(|x| x.modo))
    }

    fn esperar_modo(&self, serie: &str, modo: Modo, maximo: Duration) -> Result<()> {
        let inicio = Instant::now();
        loop {
            if self.modo(serie)? == Some(modo) {
                return Ok(());
            }
            if inicio.elapsed() > maximo {
                return aviso("El celular no apareció en el modo esperado. Si Windows no lo reconoce, puede faltar su controlador USB; prueba también otro cable u otro puerto.");
            }
            std::thread::sleep(self.espera);
        }
    }

    fn a_fastboot(&self, serie: &str) -> Result<()> {
        match self.modo(serie)? {
            Some(Modo::Fastboot) => return Ok(()),
            Some(Modo::Android | Modo::Recovery) => {
                Self::exigir_ok(self.dirigida(Programa::Adb, serie, &["reboot", "bootloader"], CORTO)?, "No se pudo reiniciar.")?;
            }
            Some(Modo::NoAutorizado) => {
                return aviso("Falta aceptar la depuración USB en el celular, o entra al modo fastboot con los botones.")
            }
            Some(Modo::Sideload | Modo::SinRespuesta) | None => {
                return aviso("Conecta el celular y ponlo en modo fastboot con los botones.")
            }
        }
        self.esperar_modo(serie, Modo::Fastboot, Duration::from_secs(60))
    }

    // --- 1. Detectar --------------------------------------------------------------------

    pub fn detectar(&self) -> Result<Deteccion> {
        let _t = self.turno()?;
        let c = self.conexiones()?;
        let vacia = |situacion| Deteccion { situacion, dispositivo: None, reanudar: false };
        let unica = match c.as_slice() {
            [] => return Ok(vacia(Situacion::Ninguno)),
            [u] => u,
            _ => return Ok(vacia(Situacion::Varios)),
        };
        let previo = self.estado().clone();
        let mismo = previo.dispositivo.as_ref().is_some_and(|d| d.serie == unica.serie);
        let a_medias = mismo && previo.descargado && !previo.instalado;
        match unica.modo {
            Modo::SinRespuesta => Ok(vacia(Situacion::SinRespuesta)),
            Modo::NoAutorizado => Ok(Deteccion { reanudar: a_medias, ..vacia(Situacion::NoAutorizado) }),
            Modo::Fastboot | Modo::Recovery | Modo::Sideload if a_medias => {
                Ok(Deteccion { situacion: Situacion::Listo, dispositivo: previo.dispositivo, reanudar: true })
            }
            Modo::Fastboot | Modo::Recovery | Modo::Sideload => Ok(vacia(Situacion::ModoEspecial)),
            Modo::Android => {
                let d = self.leer(&unica.serie)?;
                // Tras el borrado del desbloqueo sigue siendo el mismo proceso.
                let sigue = a_medias && previo.dispositivo.as_ref().is_some_and(|p| p.codigo == d.codigo);
                self.cambiar(|e| {
                    if sigue {
                        e.desbloqueado = d.desbloqueado == Some(true);
                    } else {
                        *e = Estado { dispositivo: Some(d.clone()), ..Estado::default() };
                    }
                })?;
                Ok(Deteccion { situacion: Situacion::Listo, dispositivo: Some(d), reanudar: sigue })
            }
        }
    }

    /// Diagnóstico de la conexión USB: qué ven adb y fastboot, y qué ve Windows, para guiar los controladores.
    pub fn diagnostico_usb(&self) -> Result<Diagnostico> {
        let _t = self.turno()?;
        let c = self.conexiones()?;
        let adb_ok = c.iter().any(|x| matches!(x.modo, Modo::Android | Modo::Recovery | Modo::Sideload));
        let fastboot_ok = c.iter().any(|x| x.modo == Modo::Fastboot);
        let no_autorizado = c.iter().any(|x| x.modo == Modo::NoAutorizado);
        let aparatos = drivers::leer_aparatos(&self.h.aparatos_usb()?);
        Ok(drivers::diagnosticar(adb_ok, no_autorizado, fastboot_ok, aparatos))
    }

    fn leer(&self, serie: &str) -> Result<Dispositivo> {
        let p = Self::exigir_ok(self.dirigida(Programa::Adb, serie, &["shell", "getprop"], CORTO)?, "No se pudo leer el modelo.")?;
        let b = self.dirigida(Programa::Adb, serie, &["shell", "dumpsys", "battery"], CORTO)?;
        let d = Dispositivo::desde(serie, &disp::propiedades(&p.texto), disp::bateria(&b.texto));
        if d.codigo.is_empty() {
            return aviso("El celular está conectado, pero no informó su modelo. Desbloquea la pantalla y vuelve a intentarlo.");
        }
        Ok(d)
    }

    // --- 2. Compatibilidad --------------------------------------------------------------

    pub fn compatibilidad(&self) -> Result<Compatibilidad> {
        let _t = self.turno()?;
        let d = self.dispositivo()?;
        let c = catalogo::comprobar(self.fuente.as_ref(), &d)?;
        self.cambiar(|e| {
            if e.compat.as_ref() != Some(&c) {
                // Una versión nueva de LineageOS no cambia nada si se eligió otro sistema.
                let igual = c.nivel == Nivel::Automatico && e.compat.as_ref().is_some_and(|p| p.ficha == c.ficha);
                if !(igual && e.elegido.is_some()) {
                    e.descargado = false;
                    e.modelo_elegido = None;
                    e.elegido = None;
                }
                e.compat = Some(c.clone());
            }
        })?;
        Ok(c)
    }

    fn dispositivo(&self) -> Result<Dispositivo> {
        self.estado().dispositivo.clone().ok_or_else(|| Error::Aviso("Primero conecta un celular.".into()))
    }

    fn plan(&self) -> Result<(Dispositivo, Ficha, Version)> {
        let e = self.estado();
        match (&e.dispositivo, &e.compat) {
            (Some(d), Some(Compatibilidad { nivel: Nivel::Automatico, ficha: Some(f), version: Some(v), .. })) => {
                Ok((d.clone(), f.clone(), e.elegido.as_ref().map_or(v, |x| &x.version).clone()))
            }
            _ => aviso("Este celular no está aprobado para la instalación automática."),
        }
    }

    // --- Buscar por modelo, sin conectar el celular ------------------------------------

    /// El índice de modelos de la wiki, leído una sola vez y guardado en memoria.
    fn indice(&self) -> Result<Vec<catalogo::Modelo>> {
        if let Some(v) = self.indice.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(v);
        }
        let texto = self
            .fuente
            .indice()?
            .ok_or_else(|| Error::Red("No se pudo leer la lista de modelos de la wiki.".into()))?;
        let v = catalogo::leer_indice(&texto)?;
        *self.indice.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.clone());
        Ok(v)
    }

    /// Modelos que concuerdan con lo que la persona escribió (código, número o nombre).
    pub fn buscar_modelo(&self, consulta: &str) -> Result<Vec<catalogo::Modelo>> {
        let _t = self.turno()?;
        Ok(catalogo::buscar_modelos(&self.indice()?, consulta))
    }

    /// Compatibilidad y otros sistemas de un modelo elegido de la búsqueda, sin conectarlo.
    pub fn consultar_modelo(&self, codigo: &str) -> Result<Consulta> {
        let _t = self.turno()?;
        if !crate::red::nombre_seguro(codigo) {
            return aviso("Ese código de modelo no es válido.");
        }
        let d = Dispositivo {
            serie: String::new(),
            marca: String::new(),
            modelo: String::new(),
            codigo: codigo.to_string(),
            android: String::new(),
            nombres: vec![codigo.to_string()],
            bateria: None,
            desbloqueado: None,
            permite_desbloqueo: None,
            sistema_modificado: false,
        };
        let compat = catalogo::comprobar(self.fuente.as_ref(), &d)?;
        let sistemas = sistemas::buscar(self.fuente.as_ref(), codigo, &compat);
        // Datos para mostrar: del índice si está; si no, de la ficha oficial.
        let modelo = self
            .indice()
            .ok()
            .and_then(|i| i.into_iter().find(|m| m.codigo == codigo))
            .or_else(|| {
                compat.ficha.as_ref().map(|f| catalogo::Modelo {
                    codigo: f.codigo.clone(),
                    nombre: f.nombre.clone(),
                    marca: f.marca.clone(),
                    modelos: f.modelos.clone(),
                })
            })
            .unwrap_or_else(|| catalogo::Modelo {
                codigo: codigo.to_string(),
                nombre: String::new(),
                marca: String::new(),
                modelos: Vec::new(),
            });
        Ok(Consulta { modelo, compat, sistemas })
    }

    /// Busca otros sistemas para el mismo modelo. Que uno no responda no impide usar los demás.
    pub fn sistemas(&self) -> Result<Busqueda> {
        let _t = self.turno()?;
        let d = self.dispositivo()?;
        let Some(c) = self.estado().compat.clone() else { return aviso("Primero comprueba la compatibilidad.") };
        let b = sistemas::buscar(self.fuente.as_ref(), &d.codigo, &c);
        self.cambiar(|e| e.opciones = b.opciones.clone())?;
        Ok(b)
    }

    /// El sistema que se instalaría ahora.
    pub fn elegido(&self) -> Result<Elegido> {
        let (_, _, version) = self.plan()?;
        Ok(self.estado().elegido.clone().unwrap_or(Elegido { id: "lineage".into(), nombre: "LineageOS".into(), version }))
    }

    pub fn elegir_sistema(&self, id: &str) -> Result<Elegido> {
        let _t = self.turno()?;
        self.plan()?;
        let opcion = self.estado().opciones.iter().find(|o| o.id == id).cloned();
        let Some(Opcion { nombre, nivel: Nivel::Automatico, version: Some(version), .. }) = opcion else {
            return aviso("Ese sistema no se puede instalar desde Renueva. Sigue su guía oficial.");
        };
        self.poner_elegido(Elegido { id: id.into(), nombre, version })
    }

    fn poner_elegido(&self, nuevo: Elegido) -> Result<Elegido> {
        self.cambiar(|e| {
            if e.elegido.as_ref() != Some(&nuevo) {
                e.descargado = false;
                e.recovery_lista = false;
                e.instalado = false;
                e.elegido = Some(nuevo.clone());
            }
        })?;
        Ok(nuevo)
    }

    /// Mira un ZIP de la persona sin copiarlo ni usarlo todavía.
    pub fn examinar_propio(&self, ruta: &Path) -> Result<Examen> {
        let (_, f, _) = self.plan()?;
        propio::examinar(std::fs::File::open(ruta)?, &f.codigo)
    }

    /// Copia el ZIP comprobando la suma que publicó su autor, y lo deja elegido. La copia es la
    /// que se instala: así da igual que después cambien o muevan el original.
    pub fn usar_propio(&self, ruta: &Path, suma_publicada: &str, progreso: Progreso) -> Result<Elegido> {
        let _t = self.turno()?;
        self.cancelar.store(false, Ordering::SeqCst);
        // Los demás archivos (arranque y recuperación) siguen siendo los oficiales de LineageOS.
        let (_, f, _) = self.plan()?;
        let Some(base) = self.estado().compat.as_ref().and_then(|c| c.version.clone()) else {
            return aviso("Primero comprueba la compatibilidad.");
        };
        let Some(esperada) = propio::leer_suma(suma_publicada) else {
            return aviso("Pega la suma SHA-256 que publica el autor: son 64 letras y números. Sin ella no se puede saber si el archivo está completo.");
        };
        let mut origen = std::fs::File::open(ruta)?;
        propio::examinar(&origen, &f.codigo)?;
        std::io::Seek::rewind(&mut origen)?;
        let bytes = origen.metadata()?.len();
        std::fs::create_dir_all(self.carpeta.join("descargas"))?;
        if fs4::available_space(&self.carpeta)? < bytes + MARGEN_DISCO {
            return aviso("No hay espacio en el computador para preparar el archivo.");
        }
        let sistema = Archivo { nombre: format!("propio-{}.zip", &esperada[..12]), url: String::new(), sha256: esperada, bytes };
        let version = Version { numero: String::new(), sistema, ..base };
        let destino = self.ruta_local(&f, &version, &version.sistema.nombre);
        let temporal = crate::red::parcial(&destino);
        let r = self.copiar_comprobando(&mut origen, &temporal, &version.sistema, progreso).and_then(|()| {
            propio::examinar(std::fs::File::open(&temporal)?, &f.codigo)?;
            Ok(std::fs::rename(&temporal, &destino)?)
        });
        if let Err(e) = r {
            // Es nuestra copia a medias; el archivo de la persona no se toca.
            let _ = std::fs::remove_file(&temporal);
            return Err(e);
        }
        let nombre = ruta.file_stem().map_or_else(|| "Mi sistema".into(), |n| n.to_string_lossy().into_owned());
        self.poner_elegido(Elegido { id: PROPIO.into(), nombre, version })
    }

    fn copiar_comprobando(&self, origen: &mut impl Read, destino: &Path, a: &Archivo, progreso: Progreso) -> Result<()> {
        let mut f = std::fs::File::create(destino)?;
        let mut h = Sha256::new();
        let mut bloque = vec![0u8; 1 << 20];
        let mut hecho = 0;
        loop {
            let n = origen.read(&mut bloque)?;
            if n == 0 {
                break;
            }
            h.update(&bloque[..n]);
            f.write_all(&bloque[..n])?;
            hecho += n as u64;
            progreso("Comprobando tu archivo", hecho, a.bytes);
            if self.cancelar.load(Ordering::SeqCst) {
                return Err(Error::Cancelado);
            }
        }
        f.sync_all()?;
        if format!("{:x}", h.finalize()) != a.sha256 {
            return aviso("La suma no coincide: el archivo está dañado, incompleto o no es el que publicó el autor. No se va a usar.");
        }
        Ok(())
    }

    // --- 3. Revisiones ------------------------------------------------------------------

    pub fn elegir_modelo(&self, modelo: &str) -> Result<()> {
        let (_, f, _) = self.plan()?;
        if !f.modelos.iter().any(|m| m == modelo) {
            return aviso("Ese modelo no está en la lista. Si el tuyo no aparece, no continúes: el sistema no es para tu celular.");
        }
        self.cambiar(|e| e.modelo_elegido = Some(modelo.into()))
    }

    pub fn confirmar(&self, id: &str, valor: bool) -> Result<()> {
        if !CONFIRMACIONES.contains(&id) {
            return aviso("Confirmación desconocida.");
        }
        self.cambiar(|e| {
            if valor {
                e.confirmadas.insert(id.into());
            } else {
                e.confirmadas.remove(id);
            }
        })
    }

    pub fn revisar(&self) -> Result<Vec<Revision>> {
        let _t = self.turno()?;
        self.revisar_interno()
    }

    fn revisar_interno(&self) -> Result<Vec<Revision>> {
        let (previo, f, v) = self.plan()?;
        if self.modo(&previo.serie)? != Some(Modo::Android) {
            return aviso("Enciende el celular con normalidad y conéctalo para revisarlo.");
        }
        let d = self.leer(&previo.serie)?;
        if d.codigo != previo.codigo {
            return aviso("El celular conectado no es el que se detectó al principio. Empieza de nuevo.");
        }
        self.cambiar(|e| e.dispositivo = Some(d.clone()))?;
        let e = self.estado().clone();
        let mut r = Vec::new();
        let mut poner = |id, titulo: &str, resultado, detalle: String| r.push(Revision { id, titulo: titulo.into(), detalle, resultado });

        let reconocido = catalogo::modelo_coincide(&f, &d);
        poner("modelo", "Modelo exacto", match (reconocido, f.modelos.is_empty(), &e.modelo_elegido) {
            (true, ..) | (_, _, Some(_)) => Resultado::Bien,
            (_, true, _) => Resultado::Mal,
            _ => Resultado::Confirmar,
        }, match (&e.modelo_elegido, f.modelos.is_empty()) {
            (Some(m), _) if !reconocido => format!("Elegiste {m}."),
            (_, true) if !reconocido => "La ficha oficial no dice qué modelos sirven, así que no se puede comprobar.".into(),
            _ if reconocido => format!("{} {} coincide con la ficha oficial.", d.marca, d.modelo),
            _ => "Busca el número de modelo en Ajustes → Acerca del teléfono y elígelo en la lista.".into(),
        });
        poner("bateria", "Batería", if d.bateria.is_some_and(|b| b >= BATERIA_MINIMA) { Resultado::Bien } else { Resultado::Mal }, match d.bateria {
            Some(b) if b >= BATERIA_MINIMA => format!("{b} %."),
            Some(b) => format!("{b} %. Cárgalo al menos hasta {BATERIA_MINIMA} %."),
            None => "El celular no informó cuánta batería tiene.".into(),
        });
        if let Some(pedido) = &f.android_requerido {
            let coincide = d.android == *pedido || d.android.starts_with(&format!("{pedido}."));
            let (res, det) = if d.sistema_modificado {
                (Resultado::Mal, format!("Ya tiene un sistema modificado y no se puede saber si su base es Android {pedido}. Vuelve primero al sistema de fábrica."))
            } else if coincide {
                (Resultado::Bien, format!("Tiene Android {}, el que hace falta.", d.android))
            } else {
                (Resultado::Mal, format!("Tiene Android {} y hace falta Android {pedido} de fábrica. Instalar así puede dañarlo.", d.android))
            };
            poner("android", "Versión de Android", res, det);
        }
        if d.desbloqueado != Some(true) && f.desbloqueo != Some(Desbloqueo::YaAbierto) && !f.sin_interruptor_oem {
            let (res, det) = match d.permite_desbloqueo {
                Some(false) => (Resultado::Mal, "Actívalo en Ajustes → Opciones de desarrollador → Desbloqueo OEM. Si aparece en gris, el operador lo impide o falta conectarse a internet."),
                Some(true) => (Resultado::Bien, "Está activado."),
                None => (Resultado::Bien, "El celular no lo informa. Comprueba que esté activado en Opciones de desarrollador."),
            };
            poner("oem", "Desbloqueo OEM", res, det.into());
        }
        let libre = fs4::available_space(&self.carpeta)?;
        let falta = v.bytes() + MARGEN_DISCO;
        poner("disco", "Espacio en el computador", if libre >= falta { Resultado::Bien } else { Resultado::Mal },
            format!("{:.1} GB libres; hacen falta {:.1} GB.", libre as f64 / 1e9, falta as f64 / 1e9));
        for (id, titulo, detalle) in [
            ("respaldo", "Copia de seguridad", "Guardé lo que quiero conservar. Entiendo que se borrará todo el celular."),
            ("cuentas", "Cuentas de Google", "Quité mis cuentas de Google del celular (Ajustes → Cuentas). Si no, puede quedar bloqueado."),
            ("cable", "Cable y energía", "El cable está firme y el computador no se va a apagar ni a suspender."),
        ] {
            poner(id, titulo, if e.confirmadas.contains(id) { Resultado::Bien } else { Resultado::Confirmar }, detalle.into());
        }
        Ok(r)
    }

    /// Copia fotos y documentos al computador. No sustituye una copia completa.
    pub fn respaldar(&self, destino: &Path, progreso: Progreso) -> Result<Vec<String>> {
        let _t = self.turno()?;
        let d = self.dispositivo()?;
        if self.modo(&d.serie)? != Some(Modo::Android) {
            return aviso("Enciende el celular con normalidad para copiar sus archivos.");
        }
        std::fs::create_dir_all(destino)?;
        let destino = destino.to_string_lossy().into_owned();
        let mut carpetas: Vec<(String, String)> = ["DCIM", "Pictures", "Movies", "Documents", "Download", "Music", "Recordings", "Voice Recorder"]
            .iter()
            .map(|c| (format!("/sdcard/{c}"), c.to_string()))
            .collect();
        // Hasta Android 10, WhatsApp guarda en la raíz; después, junto a las demás apps en Android/media.
        carpetas.extend(["WhatsApp", "WhatsApp Business"].map(|c| (format!("/sdcard/{c}"), c.to_string())));
        const MEDIA: &str = "/sdcard/Android/media";
        let media = self.dirigida(Programa::Adb, &d.serie, &["shell", "ls", MEDIA], CORTO)?;
        if media.ok {
            for p in media.texto.lines().map(str::trim).filter(|p| crate::red::nombre_seguro(p)) {
                let nombre = match p {
                    "com.whatsapp" => "WhatsApp".into(),
                    "com.whatsapp.w4b" => "WhatsApp Business".into(),
                    _ => ligero::nombre_paquete(p),
                };
                carpetas.push((format!("{MEDIA}/{p}"), nombre));
            }
        }
        let mut copiadas: Vec<String> = Vec::new();
        for (i, (ruta, nombre)) in carpetas.iter().enumerate() {
            progreso(nombre, i as u64, carpetas.len() as u64);
            // El celular vuelve a separar la orden por espacios: la ruta va entre comillas.
            if !self.dirigida(Programa::Adb, &d.serie, &["shell", "ls", "-d", &format!("'{ruta}'")], CORTO)?.ok {
                continue;
            }
            let s = self.dirigida(Programa::Adb, &d.serie, &["pull", "-a", ruta, &destino], None)?;
            Self::exigir_ok(s, &format!("La copia de {nombre} quedó incompleta."))?;
            if !copiadas.contains(nombre) {
                copiadas.push(nombre.clone());
            }
        }
        progreso("Listo", 1, 1);
        Ok(copiadas)
    }

    // --- 4. Descargar (antes de borrar nada) -------------------------------------------

    fn ruta(&self, nombre: &str) -> PathBuf {
        self.carpeta.join("descargas").join(nombre)
    }

    /// Las imágenes se llaman igual en todos los modelos: se separan por código y fecha.
    fn ruta_local(&self, f: &Ficha, v: &Version, nombre: &str) -> PathBuf {
        self.ruta(&format!("{}-{}-{}", f.codigo, v.fecha, nombre))
    }

    pub fn descargar(&self, progreso: Progreso) -> Result<()> {
        let _t = self.turno()?;
        self.cancelar.store(false, Ordering::SeqCst);
        let (_, f, v) = self.plan()?;
        std::fs::create_dir_all(self.carpeta.join("descargas"))?;
        let total = v.bytes();
        let mut base = 0;
        for a in v.archivos() {
            let ruta = self.ruta_local(&f, &v, &a.nombre);
            if !(ruta.is_file() && suma(&ruta)? == a.sha256) {
                if a.url.is_empty() {
                    return aviso("La copia de tu archivo falta o cambió. Vuelve a elegirlo.");
                }
                self.fuente.bajar(&a.url, &ruta, a.bytes, &mut |h, _| {
                    progreso("Descargando", base + h, total);
                    !self.cancelar.load(Ordering::SeqCst)
                })?;
                progreso("Comprobando", base + a.bytes, total);
                if suma(&ruta)? != a.sha256 {
                    std::fs::remove_file(&ruta)?;
                    return aviso(format!("El archivo {} llegó dañado y se descartó. Vuelve a descargarlo. No se ha tocado el celular.", a.nombre));
                }
            }
            base += a.bytes;
            progreso("Descargando", base, total);
        }
        self.cambiar(|e| e.descargado = true)
    }

    /// Repite la comprobación justo antes de usar los archivos.
    fn verificar_archivos(&self, f: &Ficha, v: &Version) -> Result<()> {
        for a in v.archivos() {
            let ruta = self.ruta_local(f, v, &a.nombre);
            if !ruta.is_file() || suma(&ruta)? != a.sha256 {
                self.cambiar(|e| e.descargado = false)?;
                return aviso("Falta la descarga o cambió desde que se comprobó. Vuelve a descargarla antes de seguir.");
            }
        }
        Ok(())
    }

    // --- 5. Desbloquear -----------------------------------------------------------------

    pub fn desbloquear(&self, frase: &str) -> Result<EstadoDesbloqueo> {
        let _t = self.turno()?;
        if frase != FRASE_BORRAR {
            return aviso(format!("Escribe {FRASE_BORRAR} para confirmar que se borrará todo el celular."));
        }
        let (d, f, v) = self.plan()?;
        if f.desbloqueo != Some(Desbloqueo::Comando) {
            return aviso("Este modelo se desbloquea con la herramienta oficial de su fabricante.");
        }
        self.verificar_archivos(&f, &v)?;
        let pendientes: Vec<_> = self.revisar_interno()?.into_iter().filter(|r| r.resultado != Resultado::Bien).map(|r| r.titulo).collect();
        if !pendientes.is_empty() {
            return aviso(format!("Todavía falta resolver: {}.", pendientes.join(", ")));
        }
        self.a_fastboot(&d.serie)?;
        if self.leer_bootloader(&d.serie)? == EstadoDesbloqueo::Abierto {
            self.cambiar(|e| e.desbloqueado = true)?;
            return Ok(EstadoDesbloqueo::Abierto);
        }
        let args: Vec<&str> = f.comando_desbloqueo.iter().map(String::as_str).collect();
        // Algunos celulares no responden hasta que la persona confirma en la pantalla.
        let s = self.dirigida(Programa::Fastboot, &d.serie, &args, Some(Duration::from_secs(180)))?;
        Self::exigir_ok(s, "El celular rechazó el desbloqueo.")?;
        Ok(EstadoDesbloqueo::Desconocido)
    }

    fn leer_bootloader(&self, serie: &str) -> Result<EstadoDesbloqueo> {
        for variable in ["unlocked", "securestate"] {
            let s = self.dirigida(Programa::Fastboot, serie, &["getvar", variable], CORTO)?;
            match disp::bootloader_abierto(&s.texto) {
                Some(true) => return Ok(EstadoDesbloqueo::Abierto),
                Some(false) => return Ok(EstadoDesbloqueo::Cerrado),
                None => {}
            }
        }
        Ok(EstadoDesbloqueo::Desconocido)
    }

    pub fn verificar_desbloqueo(&self) -> Result<EstadoDesbloqueo> {
        let _t = self.turno()?;
        let d = self.dispositivo()?;
        let estado = match self.modo(&d.serie)? {
            Some(Modo::Fastboot) => self.leer_bootloader(&d.serie)?,
            Some(Modo::Android) => match self.leer(&d.serie)?.desbloqueado {
                Some(true) => EstadoDesbloqueo::Abierto,
                Some(false) => EstadoDesbloqueo::Cerrado,
                None => EstadoDesbloqueo::Desconocido,
            },
            Some(_) => EstadoDesbloqueo::Desconocido,
            None => EstadoDesbloqueo::NoConectado,
        };
        if matches!(estado, EstadoDesbloqueo::Abierto | EstadoDesbloqueo::Cerrado) {
            self.cambiar(|e| e.desbloqueado = estado == EstadoDesbloqueo::Abierto)?;
        }
        Ok(estado)
    }

    // --- 6. Instalar --------------------------------------------------------------------

    pub fn preparar_recovery(&self, frase: &str, progreso: Progreso) -> Result<EntradaRecovery> {
        let _t = self.turno()?;
        if frase != FRASE_INSTALAR {
            return aviso(format!("Escribe {FRASE_INSTALAR} para confirmar que se reemplazará el sistema."));
        }
        let (d, f, v) = self.plan()?;
        {
            // Al desbloquear en este mismo proceso ya se exigió todo esto; en los modelos que
            // se desbloquean fuera de la app, este es el primer punto donde se puede exigir.
            let e = self.estado();
            if CONFIRMACIONES.iter().any(|c| !e.confirmadas.contains(*c)) {
                return aviso("Faltan confirmaciones en la lista de revisión.");
            }
            if !catalogo::modelo_coincide(&f, &d) && e.modelo_elegido.is_none() {
                return aviso("Falta confirmar el modelo exacto.");
            }
        }
        if d.bateria.is_none_or(|b| b < BATERIA_MINIMA) {
            return aviso("La última lectura de batería era demasiado baja. Cárgalo y repite la revisión.");
        }
        progreso("Comprobando los archivos", 0, 4);
        self.verificar_archivos(&f, &v)?;
        progreso("Entrando al modo fastboot", 1, 4);
        self.a_fastboot(&d.serie)?;
        if self.leer_bootloader(&d.serie)? != EstadoDesbloqueo::Abierto {
            self.cambiar(|e| e.desbloqueado = false)?;
            return aviso("El celular no confirma que esté desbloqueado, así que no se escribió nada.");
        }
        self.cambiar(|e| e.desbloqueado = true)?;
        if !v.previas.is_empty() {
            progreso("Escribiendo el arranque", 2, 4);
            for (particion, a) in f.particiones_previas.iter().zip(&v.previas) {
                let img = self.ruta_local(&f, &v, &a.nombre).to_string_lossy().into_owned();
                Self::exigir_ok(
                    self.dirigida(Programa::Fastboot, &d.serie, &["flash", particion, &img], GRABAR)?,
                    &format!("No se pudo escribir {particion}. No lo desconectes y vuelve a intentarlo."),
                )?;
            }
            Self::exigir_ok(self.dirigida(Programa::Fastboot, &d.serie, &["reboot", "bootloader"], CORTO)?, "No se pudo reiniciar.")?;
            // Dar tiempo a que se desconecte: si no, se vería todavía la conexión anterior.
            std::thread::sleep(self.espera * 5);
            self.esperar_modo(&d.serie, Modo::Fastboot, Duration::from_secs(60))?;
        }
        if let Some(a) = &v.vaciar_super {
            progreso("Preparando el espacio del sistema", 2, 4);
            let img = self.ruta_local(&f, &v, &a.nombre).to_string_lossy().into_owned();
            Self::exigir_ok(self.dirigida(Programa::Fastboot, &d.serie, &["wipe-super", "--slot=all", &img], GRABAR)?, "No se pudo preparar el espacio.")?;
        }
        progreso("Enviando el modo de recuperación", 3, 4);
        let img = self.ruta_local(&f, &v, &v.recovery.nombre).to_string_lossy().into_owned();
        let args: Vec<&str> = match f.entrada_recovery {
            EntradaRecovery::Arrancar => vec!["boot", &img],
            EntradaRecovery::Comando | EntradaRecovery::Manual => vec!["flash", &f.particion_recovery, &img],
        };
        Self::exigir_ok(self.dirigida(Programa::Fastboot, &d.serie, &args, GRABAR)?, "No se pudo escribir el modo de recuperación. No lo desconectes y vuelve a intentarlo.")?;
        self.cambiar(|e| e.recovery_lista = true)?;
        if f.entrada_recovery == EntradaRecovery::Comando {
            Self::exigir_ok(self.dirigida(Programa::Fastboot, &d.serie, &["reboot", "recovery"], CORTO)?, "El modo de recuperación quedó escrito, pero no se pudo reiniciar.")?;
        }
        progreso("Listo", 4, 4);
        Ok(f.entrada_recovery)
    }

    /// Dónde está el celular ahora mismo; la interfaz lo consulta mientras espera.
    pub fn modo_actual(&self) -> Result<Option<Modo>> {
        let _t = self.turno()?;
        self.modo(&self.dispositivo()?.serie)
    }

    pub fn instalar_sistema(&self, progreso: Progreso) -> Result<FinInstalacion> {
        let _t = self.turno()?;
        let (d, f, v) = self.plan()?;
        if !self.estado().recovery_lista {
            return aviso("Primero hay que preparar el modo de recuperación.");
        }
        if self.modo(&d.serie)? != Some(Modo::Sideload) {
            return aviso("En el celular elige «Apply update» y luego «Apply from ADB».");
        }
        progreso("Comprobando los archivos", 0, 100);
        self.verificar_archivos(&f, &v)?;
        let zip = self.ruta_local(&f, &v, &v.sistema.nombre).to_string_lossy().into_owned();
        let mut ultimo = 0;
        // Sin límite de tiempo: cortar aquí dejaría el sistema a medias.
        let s = self.h.ejecutar(Programa::Adb, &["-s", &d.serie, "sideload", &zip], None, &mut |l| {
            if let Some(p) = disp::porcentaje(l) {
                ultimo = p;
                progreso("Instalando el sistema", p.into(), 100);
            }
        })?;
        let fin = resultado_sideload(&s, ultimo)?;
        progreso("Listo", 100, 100);
        if fin == FinInstalacion::Completa {
            self.terminar()?;
        }
        Ok(fin)
    }

    /// La persona confirma que el celular muestra la instalación como correcta.
    pub fn terminar(&self) -> Result<()> {
        if !self.estado().recovery_lista {
            return aviso("Todavía no se ha instalado nada.");
        }
        self.cambiar(|e| e.instalado = true)
    }
}

// --- Aligerar sin cambiar el sistema ----------------------------------------------------

impl Sesion {
    fn encendido(&self) -> Result<Dispositivo> {
        let d = self.dispositivo()?;
        if self.modo(&d.serie)? != Some(Modo::Android) {
            return aviso("Enciende el celular con normalidad, conéctalo y acepta la depuración USB.");
        }
        Ok(d)
    }

    fn shell(&self, serie: &str, args: &[&str]) -> Result<Salida> {
        self.shell_con(serie, args, Some(Duration::from_secs(60)))
    }

    /// Igual que `shell`, pero con un límite propio: optimizar una aplicación puede tardar más.
    fn shell_con(&self, serie: &str, args: &[&str], limite: Option<Duration>) -> Result<Salida> {
        let mut todos = vec!["shell"];
        todos.extend_from_slice(args);
        self.dirigida(Programa::Adb, serie, &todos, limite)
    }

    /// Un registro por celular. La serie se resume para que sirva como nombre de archivo.
    fn ruta_registro(&self, serie: &str) -> PathBuf {
        let h = format!("{:x}", Sha256::digest(serie.as_bytes()));
        self.carpeta.join(format!("aligerado-{}.json", &h[..16]))
    }

    fn leer_registro(&self, serie: &str) -> Result<Registro> {
        match std::fs::read(self.ruta_registro(serie)) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| Error::Formato(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registro::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn guardar_registro(&self, serie: &str, r: &Registro) -> Result<()> {
        let datos = serde_json::to_vec_pretty(r).map_err(|e| Error::Formato(e.to_string()))?;
        let ruta = self.ruta_registro(serie);
        let nueva = ruta.with_extension("nuevo");
        std::fs::write(&nueva, datos)?;
        std::fs::rename(nueva, ruta)?;
        // Además, una hoja de recuperación legible junto al registro (no bloquea si falla).
        let _ = std::fs::write(self.ruta_respaldo(serie), ligero::respaldo_texto(serie, r));
        Ok(())
    }

    fn ruta_respaldo(&self, serie: &str) -> PathBuf {
        self.ruta_registro(serie).with_extension("txt")
    }

    /// Guarda en `destino` una hoja de recuperación legible: cómo deshacer «Aligerar» a mano.
    pub fn exportar_respaldo(&self, destino: &Path) -> Result<PathBuf> {
        let _t = self.turno()?;
        let d = self.encendido()?;
        let r = self.leer_registro(&d.serie)?;
        if r.cambios() == 0 {
            return aviso("Todavía no hay cambios de «Aligerar» que respaldar.");
        }
        std::fs::create_dir_all(destino)?;
        let ruta = destino.join("respaldo-aligerar.txt");
        std::fs::write(&ruta, ligero::respaldo_texto(&d.serie, &r))?;
        Ok(ruta)
    }

    /// Paquetes instalados o, con `-d` y `-e`, solo los desactivados o activos.
    fn paquetes(&self, serie: &str, filtro: &str) -> Result<BTreeSet<String>> {
        let s = self.shell(serie, &["pm", "list", "packages", filtro, "--user", "0"])?;
        Ok(ligero::paquetes(&Self::exigir_ok(s, "No se pudo leer la lista de aplicaciones.")?.texto))
    }

    fn espacio(&self, serie: &str) -> Result<Option<ligero::Espacio>> {
        Ok(ligero::espacio(&self.shell(serie, &["df", "-k", "/data"])?.texto))
    }

    fn escala(&self, serie: &str, clave: &str) -> Result<Option<String>> {
        let s = Self::exigir_ok(self.shell(serie, &["settings", "get", "global", clave])?, "No se pudieron leer las animaciones.")?;
        ligero::escala(&s.texto).map_err(|()| Error::Formato("valor de animación desconocido".into()))
    }

    /// El día de hoy según el reloj del propio celular, para comparar con las fechas de uso.
    fn hoy_celular(&self, serie: &str) -> Result<i64> {
        let s = self.shell(serie, &["date", "+%Y-%m-%d"])?;
        ligero::fecha_a_dia(&s.texto).ok_or_else(|| Error::Formato("no se pudo leer la fecha del celular".into()))
    }

    /// Cuáles de `terceros` no se deben desactivar aunque nunca se abran, porque trabajan sin abrirse:
    /// teclado, lanzador, accesibilidad, avisos (relojes), contraseñas, VPN, administradores del
    /// celular, funciones asignadas (mensajes, teléfono…), widgets puestos y servicios en marcha.
    /// Si algo de esto no se puede leer, falla: no se da por segura una app sin comprobarla.
    fn protegidas(&self, serie: &str, terceros: &BTreeSet<String>) -> Result<BTreeSet<String>> {
        const AJUSTES: [&str; 11] = [
            "default_input_method",
            "enabled_input_methods",
            "enabled_accessibility_services",
            "enabled_notification_listeners",
            "autofill_service",
            "credential_service",
            "always_on_vpn_app",
            "voice_interaction_service",
            "assistant",
            "sms_default_application",
            "dialer_default_application",
        ];
        const FALLO: &str = "No se pudo comprobar qué aplicaciones están trabajando. No se cambió nada.";
        let mut s = BTreeSet::new();
        for clave in AJUSTES {
            let t = Self::exigir_ok(self.shell(serie, &["settings", "get", "secure", clave])?, FALLO)?.texto;
            s.extend(ligero::mencionadas(&t, terceros));
        }
        let leer = |args: &[&str]| -> Result<String> { Ok(Self::exigir_ok(self.shell(serie, args)?, FALLO)?.texto) };
        s.extend(ligero::mencionadas(&leer(&["cmd", "package", "resolve-activity", "--brief", "-c", "android.intent.category.HOME", "-a", "android.intent.action.MAIN"])?, terceros));
        s.extend(ligero::mencionadas(&leer(&["dumpsys", "device_policy"])?, terceros));
        s.extend(ligero::mencionadas(ligero::widgets_puestos(&leer(&["dumpsys", "appwidget"])?), terceros));
        s.extend(ligero::en_marcha(&leer(&["dumpsys", "activity", "services"])?).intersection(terceros).cloned());
        // Estos dos no existen en todas las versiones de Android.
        for args in [&["dumpsys", "role"][..], &["cmd", "companiondevice", "list", "0"][..]] {
            s.extend(ligero::mencionadas(&self.shell(serie, args)?.texto, terceros));
        }
        Ok(s)
    }

    /// Apps tuyas (de terceros) sin abrir desde hace al menos 3 meses. Nunca incluye las que
    /// trabajan sin abrirse. Si el celular no da datos, lista vacía.
    fn apps_sin_uso(&self, serie: &str) -> Result<Vec<ligero::SinUso>> {
        // `-3` trae también las que ya están desactivadas: esas no hay que ofrecerlas.
        let activas = self.paquetes(serie, "-e")?;
        let terceros: BTreeSet<String> = self.paquetes(serie, "-3")?.intersection(&activas).cloned().collect();
        if terceros.is_empty() {
            return Ok(Vec::new());
        }
        let usos = ligero::ultimos_usos(&self.shell(serie, &["dumpsys", "usagestats"])?.texto);
        let instaladas = ligero::instalaciones(&self.shell(serie, &["dumpsys", "package", "packages"])?.texto);
        let hoy = self.hoy_celular(serie)?;
        let excluir = self.protegidas(serie, &terceros)?;
        Ok(ligero::sin_uso(&terceros, &usos, &instaladas, hoy, ligero::TRES_MESES, &excluir))
    }

    pub fn analizar(&self) -> Result<Analisis> {
        let _t = self.turno()?;
        let d = self.encendido()?;
        let activos = self.paquetes(&d.serie, "-e")?;
        let mut rapidas = true;
        for c in ligero::ANIMACIONES {
            let lenta = self.escala(&d.serie, c)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0) > 0.5;
            rapidas &= !lenta;
        }
        Ok(Analisis {
            memoria: ligero::memoria(&self.shell(&d.serie, &["cat", "/proc/meminfo"])?.texto),
            espacio: self.espacio(&d.serie)?,
            apps: ligero::APPS.iter().filter(|a| activos.contains(a.paquete)).copied().collect(),
            sin_uso: self.apps_sin_uso(&d.serie).unwrap_or_default(),
            animaciones_rapidas: rapidas,
            por_deshacer: self.leer_registro(&d.serie)?.cambios(),
        })
    }

    /// Desactiva las aplicaciones elegidas (sin borrarlas), agiliza animaciones y vacía cachés.
    /// `sin_uso` son apps tuyas (de terceros) que la persona marcó por no usarlas; se revalidan
    /// aquí: solo se desactivan si siguen siendo de terceros y no están en `protegidas`.
    pub fn aligerar(&self, elegidas: &[String], sin_uso: &[String], animaciones: bool, caches: bool, optimizar: bool, progreso: Progreso) -> Result<Informe> {
        let _t = self.turno()?;
        let apps = elegidas
            .iter()
            .map(|p| ligero::app(p).ok_or_else(|| Error::Aviso("Una de las aplicaciones no está en la lista segura. No se cambió nada.".into())))
            .collect::<Result<Vec<_>>>()?;
        let d = self.encendido()?;
        // Revalidación de seguridad de las apps sin uso: tienen que seguir siendo tuyas (de
        // terceros) y no pueden estar trabajando sin abrirse. Lo que no cumpla se ignora.
        let sin_uso: Vec<String> = if sin_uso.is_empty() {
            Vec::new()
        } else {
            let terceros = self.paquetes(&d.serie, "-3")?;
            let protegidas = self.protegidas(&d.serie, &terceros)?;
            sin_uso
                .iter()
                .filter(|p| crate::red::nombre_seguro(p) && terceros.contains(p.as_str()) && !protegidas.contains(p.as_str()) && ligero::app(p).is_none())
                .cloned()
                .collect()
        };
        let mut registro = self.leer_registro(&d.serie)?;
        let mut informe = Informe::default();
        let activos = self.paquetes(&d.serie, "-e")?;
        // Se optimizan las que se quedan, no las que acabamos de desactivar.
        let mut intentadas: BTreeSet<&str> = apps.iter().map(|a| a.paquete).collect();
        intentadas.extend(sin_uso.iter().map(String::as_str));
        let optimizar_lista: Vec<String> = if optimizar {
            activos.iter().filter(|p| !intentadas.contains(p.as_str()) && ligero::es_nucleo(p)).cloned().collect()
        } else {
            Vec::new()
        };
        let fijos = (apps.len() + sin_uso.len()) as u64;
        let total = fijos + 2 + optimizar_lista.len() as u64;
        let mut hechas_opt = 0u64;
        for (i, a) in apps.iter().enumerate() {
            progreso(a.nombre, i as u64, total);
            // Lo que ya estaba desactivado no es cosa nuestra: tampoco se reactivará.
            if !activos.contains(a.paquete) {
                continue;
            }
            registro.desactivadas.insert(a.paquete.into());
            self.guardar_registro(&d.serie, &registro)?;
            self.shell(&d.serie, &["pm", "disable-user", "--user", "0", a.paquete])?;
        }
        for (j, p) in sin_uso.iter().enumerate() {
            progreso(&ligero::nombre_paquete(p), (apps.len() + j) as u64, total);
            if !activos.contains(p) {
                continue;
            }
            registro.sin_uso.insert(p.clone());
            self.guardar_registro(&d.serie, &registro)?;
            self.shell(&d.serie, &["pm", "disable-user", "--user", "0", p])?;
        }
        // Se cree a la lista del celular, no a la respuesta de cada orden.
        let desactivados = self.paquetes(&d.serie, "-d")?;
        for a in apps.iter().filter(|a| activos.contains(a.paquete)) {
            if desactivados.contains(a.paquete) {
                informe.hechas.push(a.nombre.into());
            } else {
                registro.desactivadas.remove(a.paquete);
                informe.fallidas.push(a.nombre.into());
            }
        }
        for p in sin_uso.iter().filter(|p| activos.contains(p.as_str())) {
            let nombre = ligero::nombre_paquete(p);
            if desactivados.contains(p) {
                informe.hechas.push(nombre);
            } else {
                registro.sin_uso.remove(p);
                informe.fallidas.push(nombre);
            }
        }
        self.guardar_registro(&d.serie, &registro)?;

        if animaciones {
            progreso("Animaciones", fijos, total);
            let mut bien = true;
            for c in ligero::ANIMACIONES {
                let actual = self.escala(&d.serie, c)?;
                registro.animaciones.entry(c.into()).or_insert(actual);
                self.guardar_registro(&d.serie, &registro)?;
                bien &= self.shell(&d.serie, &["settings", "put", "global", c, ligero::ANIMACION_RAPIDA])?.ok;
            }
            if bien { &mut informe.hechas } else { &mut informe.fallidas }.push("Animaciones más rápidas".into());
        }
        if caches {
            progreso("Archivos temporales", fijos + 1, total);
            let antes = self.espacio(&d.serie)?;
            let ok = self.shell(&d.serie, &["pm", "trim-caches", "999999999999"])?.ok;
            if ok { &mut informe.hechas } else { &mut informe.fallidas }.push("Vaciar archivos temporales".into());
            if let (Some(a), Some(b)) = (antes, self.espacio(&d.serie)?) {
                informe.liberado = b.libre.saturating_sub(a.libre);
            }
        }
        // Recompila las aplicaciones para que arranquen más rápido. No borra ni cambia nada;
        // el sistema la rehace poco a poco, así que no hace falta deshacerla.
        for (i, p) in optimizar_lista.iter().enumerate() {
            progreso("Optimizando aplicaciones", fijos + 2 + i as u64, total);
            let r = self.shell_con(&d.serie, &["pm", "compile", "-m", "speed", "-f", p], Some(Duration::from_secs(300)))?;
            // Android puede responder «Failure» sin devolver un error.
            if r.ok && !r.texto.contains("Failure") {
                hechas_opt += 1;
            }
        }
        if hechas_opt > 0 {
            informe.hechas.push(format!("Aplicaciones optimizadas ({hechas_opt})"));
        }
        progreso("Listo", total, total);
        Ok(informe)
    }

    /// Devuelve el celular a como estaba. Lo que no se pueda deshacer queda anotado para reintentar.
    pub fn deshacer(&self, progreso: Progreso) -> Result<Informe> {
        let _t = self.turno()?;
        let d = self.encendido()?;
        let mut registro = self.leer_registro(&d.serie)?;
        let mut informe = Informe::default();
        // Apps de la lista segura y apps tuyas sin uso: ambas se reactivan igual.
        let pendientes: Vec<_> = registro.desactivadas.iter().chain(registro.sin_uso.iter()).cloned().collect();
        let total = pendientes.len() as u64 + 1;
        for (i, p) in pendientes.iter().enumerate() {
            // El registro es un archivo y pudo cambiar: solo se tocan nombres de paquete válidos.
            if !crate::red::nombre_seguro(p) {
                continue;
            }
            let nombre = ligero::app(p).map_or_else(|| ligero::nombre_paquete(p), |a| a.nombre.into());
            progreso(&nombre, i as u64, total);
            self.shell(&d.serie, &["pm", "enable", "--user", "0", p])?;
        }
        let desactivados = self.paquetes(&d.serie, "-d")?;
        for p in pendientes {
            let nombre = ligero::app(&p).map_or_else(|| ligero::nombre_paquete(&p), |a| a.nombre.into());
            if desactivados.contains(&p) {
                informe.fallidas.push(nombre);
            } else {
                registro.desactivadas.remove(&p);
                registro.sin_uso.remove(&p);
                informe.hechas.push(nombre);
            }
        }
        if !registro.animaciones.is_empty() {
            progreso("Animaciones", total - 1, total);
            for (c, valor) in registro.animaciones.clone() {
                if !ligero::ANIMACIONES.contains(&c.as_str()) {
                    continue;
                }
                let valor = valor.map(|v| ligero::escala(&v)).transpose().ok().flatten().flatten();
                let s = match &valor {
                    Some(v) => self.shell(&d.serie, &["settings", "put", "global", &c, v])?,
                    None => self.shell(&d.serie, &["settings", "delete", "global", &c])?,
                };
                if s.ok {
                    registro.animaciones.remove(&c);
                }
            }
            if registro.animaciones.is_empty() { &mut informe.hechas } else { &mut informe.fallidas }.push("Animaciones originales".into());
        }
        self.guardar_registro(&d.serie, &registro)?;
        progreso("Listo", total, total);
        Ok(informe)
    }

    /// Revisa cómo está el celular y qué apps tienen permisos delicados. Solo lee.
    pub fn revisar_salud(&self) -> Result<Salud> {
        let _t = self.turno()?;
        let serie = self.encendido()?.serie;
        // Se vuelve a leer: el estado guardado puede ser de otro día.
        let d = self.leer(&serie)?;
        let texto = |args: &[&str]| -> Result<Salida> { self.shell(&serie, args) };
        let parche = texto(&["getprop", "ro.build.version.security_patch"])?.texto;
        let global = |clave: &str| -> Result<String> { Ok(texto(&["settings", "get", "global", clave])?.texto) };
        let medidas = vec![
            salud::parches(Some(parche.trim()), self.hoy_celular(&serie)?),
            salud::play_protect(&global("package_verifier_user_consent")?, &global("package_verifier_enable")?),
            salud::bateria(&texto(&["dumpsys", "battery"])?.texto),
            salud::espacio(self.espacio(&serie)?),
            salud::memoria(ligero::memoria(&texto(&["cat", "/proc/meminfo"])?.texto)),
            salud::sistema(d.desbloqueado, d.sistema_modificado),
        ];

        let instaladas = salud::instaladores(&Self::exigir_ok(texto(&["pm", "list", "packages", "-i", "-3", "-e", "--user", "0"])?, "No se pudo leer la lista de aplicaciones.")?.texto);
        let mut poderes: BTreeMap<Poder, BTreeSet<String>> = BTreeMap::new();
        let mut sin_comprobar = Vec::new();
        let mut anotar = |poder, que, hallado: Option<BTreeSet<String>>| match hallado {
            Some(s) => {
                poderes.insert(poder, s);
            }
            None => sin_comprobar.push(que),
        };
        // `None` cuando la orden falla: se avisa, en vez de darlo por limpio.
        let leer = |args: &[&str], f: fn(&str) -> BTreeSet<String>| -> Result<Option<BTreeSet<String>>> {
            let s = texto(args)?;
            Ok(s.ok.then(|| f(&s.texto)))
        };
        anotar(Poder::Accesibilidad, "Qué apps pueden leer la pantalla", leer(&["settings", "get", "secure", "enabled_accessibility_services"], salud::componentes)?);
        anotar(Poder::Avisos, "Qué apps pueden leer tus notificaciones", leer(&["settings", "get", "secure", "enabled_notification_listeners"], salud::componentes)?);
        anotar(Poder::Administrador, "Qué apps administran el celular", leer(&["dumpsys", "device_policy"], salud::administradores)?);
        // Las funciones asignadas existen desde Android 10; antes la app de mensajes era un ajuste.
        let mut sms = salud::mensajeria(&texto(&["dumpsys", "role"])?.texto);
        if sms.is_empty() {
            sms.insert(texto(&["settings", "get", "secure", "sms_default_application"])?.texto.trim().to_string());
        }
        anotar(Poder::Mensajes, "", Some(sms));
        for (poder, op, que) in [
            (Poder::Superpuesta, "SYSTEM_ALERT_WINDOW", "Qué apps pueden mostrarse encima de otras"),
            (Poder::Instalar, "REQUEST_INSTALL_PACKAGES", "Qué apps pueden instalar otras"),
        ] {
            let s = texto(&["cmd", "appops", "query-op", op, "allow"])?;
            anotar(poder, que, salud::con_permiso(&s.texto).filter(|_| s.ok));
        }
        let iconos = salud::con_icono(&texto(&["cmd", "package", "query-activities", "--brief", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER"])?.texto);
        if iconos.is_empty() {
            sin_comprobar.push("Qué apps se esconden del menú");
        }
        let apps = salud::apps(&instaladas, &poderes, (!iconos.is_empty()).then_some(&iconos));
        Ok(salud::concluir(medidas, apps, sin_comprobar))
    }

    /// Abre una pantalla de ajustes en el celular para que la persona decida allí. No cambia nada.
    pub fn abrir_ajuste(&self, pantalla: Pantalla, paquete: Option<&str>) -> Result<()> {
        let _t = self.turno()?;
        let serie = self.encendido()?.serie;
        let mut args = vec!["am", "start", "-a", pantalla.accion()];
        let destino;
        if pantalla == Pantalla::App {
            let p = paquete.filter(|p| crate::red::nombre_seguro(p));
            let Some(p) = p.filter(|p| self.paquetes(&serie, "-3").is_ok_and(|t| t.contains(*p))) else {
                return aviso("Esa aplicación ya no está en el celular.");
            };
            destino = format!("package:{p}");
            args.extend(["-d", &destino]);
        }
        let s = self.shell(&serie, &args)?;
        // `am` responde «Error:» sin devolver un error.
        if !s.ok || s.texto.contains("Error") {
            return aviso("Este celular no deja abrir esa pantalla desde el computador. Búscala en Ajustes.");
        }
        Ok(())
    }

    /// Abre las apps del núcleo para medir su arranque y confirma que están en modo rápido.
    pub fn probar_optimizacion(&self, progreso: Progreso) -> Result<Vec<PruebaApp>> {
        let _t = self.turno()?;
        let d = self.encendido()?;
        let activos = self.paquetes(&d.serie, "-e")?;
        // Muchas partes del núcleo (temas, servicios) no tienen pantalla que abrir: no se pueden medir.
        let mut nucleo = Vec::new();
        for p in activos.into_iter().filter(|p| ligero::es_nucleo(p)) {
            let t = self.shell(&d.serie, &["cmd", "package", "resolve-activity", "--brief", &p])?.texto;
            if let Some(c) = t.lines().rev().map(str::trim).find(|l| l.contains('/')) {
                nucleo.push((p, c.to_owned()));
            }
            if nucleo.len() == 8 {
                break;
            }
        }
        let total = nucleo.len() as u64;
        let mut salida = Vec::new();
        for (i, (p, pantalla)) in nucleo.iter().enumerate() {
            let nombre = ligero::rol(p).unwrap_or("App del sistema");
            progreso(nombre, i as u64, total);
            let dump = self.shell_con(&d.serie, &["dumpsys", "package", p], Some(Duration::from_secs(30)))?;
            let optimizada = ligero::modo_rapido(&dump.texto);
            self.shell(&d.serie, &["am", "force-stop", p])?;
            let s = self.shell_con(&d.serie, &["am", "start", "-W", "-S", "-n", pantalla], Some(Duration::from_secs(30)))?;
            let ms = s.texto.lines().find_map(|l| l.trim().strip_prefix("TotalTime:")?.trim().parse().ok());
            salida.push(PruebaApp { nombre: nombre.into(), ms, optimizada });
        }
        progreso("Listo", total, total);
        Ok(salida)
    }
}

// --- Llevar Renueva al celular ----------------------------------------------------------

impl Sesion {
    /// Dónde está instalada una aplicación y su versión. `None` si no está.
    fn instalada(&self, serie: &str, paquete: &str) -> Result<Option<(String, u64)>> {
        let ruta = self.shell(serie, &["pm", "path", "--user", "0", paquete])?;
        if !ruta.texto.contains("package:") {
            return Ok(None);
        }
        let version = puente::codigo_version(&self.shell(serie, &["dumpsys", "package", paquete])?.texto);
        match version {
            Some(v) => Ok(Some((ruta.texto, v))),
            None => aviso("No se pudo leer qué versión tiene instalada el celular."),
        }
    }

    fn vino_de_google_play(&self, serie: &str, paquete: &str) -> Result<bool> {
        let t = self.shell(serie, &["pm", "list", "packages", "-i", "--user", "0", paquete])?.texto;
        Ok(salud::instaladores(&t).get(paquete).is_some_and(|i| i == "com.android.vending"))
    }

    fn situacion(&self, serie: &str, m: &Movil) -> Result<puente::Situacion> {
        Ok(match self.instalada(serie, m.paquete)? {
            None => puente::Situacion::Falta,
            // Las de Google Play se actualizan solas: no se reemplazan.
            Some((_, v)) if v < m.codigo && !self.vino_de_google_play(serie, m.paquete)? => puente::Situacion::Vieja,
            Some(_) => puente::Situacion::AlDia,
        })
    }

    fn shizuku_activo(&self, serie: &str) -> Result<bool> {
        Ok(self.shell(serie, &["ps", "-A"])?.texto.contains("shizuku_server"))
    }

    fn leer_puente(&self, serie: &str) -> Result<Puente> {
        let sdk = self.shell(serie, &["getprop", "ro.build.version.sdk"])?.texto.trim().parse::<u32>();
        let Ok(sdk) = sdk else { return aviso("No se pudo leer la versión de Android del celular.") };
        let mut apps = Vec::new();
        for m in self.fuente.moviles() {
            apps.push(AppMovil { nombre: m.nombre, version: m.version, bytes: m.bytes, situacion: self.situacion(serie, &m)? });
        }
        Ok(Puente { sirve: sdk >= puente::ANDROID_MINIMO, apps, activo: self.shizuku_activo(serie)? })
    }

    /// Mira qué falta para usar Renueva sin computador. Solo lee.
    pub fn puente(&self) -> Result<Puente> {
        let _t = self.turno()?;
        let serie = self.encendido()?.serie;
        self.leer_puente(&serie)
    }

    /// Instala lo que falte, enciende Shizuku y abre Renueva Aligerar. No desinstala nada ni
    /// concede permisos: esos los acepta la persona en su celular.
    pub fn llevar_al_celular(&self, progreso: Progreso) -> Result<Puente> {
        let _t = self.turno()?;
        self.cancelar.store(false, Ordering::SeqCst);
        let serie = self.encendido()?.serie;
        if self.conexiones()?.len() != 1 {
            return aviso("Hay más de un celular conectado. Deja solo el que quieres preparar.");
        }
        if !self.leer_puente(&serie)?.sirve {
            return aviso("Renueva Aligerar necesita Android 8 o más nuevo. Puedes aligerar este celular desde el computador.");
        }
        let mut faltan = Vec::new();
        for m in self.fuente.moviles() {
            if self.situacion(&serie, &m)? != puente::Situacion::AlDia {
                faltan.push(m);
            }
        }
        // Primero se baja y se comprueba todo; después se toca el celular.
        for m in &faltan {
            self.bajar_movil(m, progreso)?;
        }
        for (i, m) in faltan.iter().enumerate() {
            progreso(&format!("Instalando {}", m.nombre), i as u64, faltan.len() as u64);
            let ruta = self.ruta(m.archivo);
            if suma(&ruta)? != m.sha256 {
                return aviso("El archivo cambió después de descargarlo. Vuelve a intentarlo.");
            }
            let s = self.dirigida(Programa::Adb, &serie, &["install", "-r", &ruta.to_string_lossy()], GRABAR)?;
            if !s.ok || s.texto.contains("Failure") {
                return aviso(format!("{}: {}", m.nombre, puente::motivo(&s.texto)));
            }
        }
        progreso("Encendiendo Shizuku", 0, 1);
        self.encender_shizuku(&serie)?;
        // Si no se abre sola, la persona la abre desde el menú: no es un fallo.
        self.shell(&serie, &["am", "start", "-n", &format!("{}/.MainActivity", puente::ALIGERAR)])?;
        progreso("Listo", 1, 1);
        self.leer_puente(&serie)
    }

    fn bajar_movil(&self, m: &Movil, progreso: Progreso) -> Result<()> {
        std::fs::create_dir_all(self.carpeta.join("descargas"))?;
        let ruta = self.ruta(m.archivo);
        if ruta.is_file() && suma(&ruta)? == m.sha256 {
            return Ok(());
        }
        let texto = format!("Descargando {}", m.nombre);
        self.fuente.bajar(&m.url, &ruta, m.bytes, &mut |h, t| {
            progreso(&texto, h, t);
            !self.cancelar.load(Ordering::SeqCst)
        })?;
        if suma(&ruta)? != m.sha256 {
            std::fs::remove_file(&ruta)?;
            return aviso(format!("{} llegó dañado y se descartó. Vuelve a intentarlo. No se ha tocado el celular.", m.nombre));
        }
        Ok(())
    }

    /// Ejecuta el arranque de Shizuku, que recibe los permisos del computador (adb). Por eso solo
    /// se hace con el archivo oficial comprobado o con el que instaló Google Play.
    fn encender_shizuku(&self, serie: &str) -> Result<()> {
        if self.shizuku_activo(serie)? {
            return Ok(());
        }
        const A_MANO: &str = "No se pudo encender Shizuku desde el computador. Abre Shizuku en el celular y sigue sus pasos.";
        let Some((ruta, _)) = self.instalada(serie, puente::SHIZUKU)? else { return aviso(A_MANO) };
        let Some(carpeta) = puente::carpeta(&ruta) else { return aviso(A_MANO) };
        let resumen = self.shell(serie, &["sha256sum", &format!("{carpeta}/base.apk")])?.texto;
        let oficial = self.fuente.moviles().iter().any(|m| m.paquete == puente::SHIZUKU && resumen.split_whitespace().next() == Some(m.sha256.as_str()));
        if !oficial && !self.vino_de_google_play(serie, puente::SHIZUKU)? {
            return aviso("El Shizuku de este celular no es el oficial que Renueva conoce, así que no se encendió. Si lo instalaste tú, ábrelo en el celular y enciéndelo allí.");
        }
        let lib = self.shell(serie, &["ls", &format!("{carpeta}/lib")])?;
        let Some(abi) = puente::procesador(&lib.texto).filter(|_| lib.ok) else { return aviso(A_MANO) };
        self.shell(serie, &[&format!("{carpeta}/lib/{abi}/libshizuku.so")])?;
        // Lo que cuenta es que el servicio siga vivo, no lo que diga el arranque.
        for _ in 0..10 {
            if self.shizuku_activo(serie)? {
                return Ok(());
            }
            std::thread::sleep(self.espera);
        }
        aviso(A_MANO)
    }
}

/// Según la guía oficial, adb puede acabar en 47 % con un error de lectura aunque todo
/// saliera bien. En ese caso no se afirma nada: decide la pantalla del celular.
fn resultado_sideload(s: &Salida, ultimo: u8) -> Result<FinInstalacion> {
    if s.texto.contains("Total xfer:") {
        return Ok(FinInstalacion::Completa);
    }
    let normal = ["Success", "No error", "Undefined error: 0"].iter().any(|m| s.texto.contains(&format!("failed to read command: {m}")));
    if s.ok || (normal && ultimo >= 40) {
        return Ok(FinInstalacion::MirarCelular);
    }
    aviso("La instalación se interrumpió. No apagues el celular: vuelve a elegir «Apply from ADB» y repítela.")
}

pub fn suma(ruta: &Path) -> Result<String> {
    let mut f = std::fs::File::open(ruta)?;
    let mut h = Sha256::new();
    let mut bloque = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut bloque)?;
        if n == 0 {
            break;
        }
        h.update(&bloque[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpreta_el_final_de_la_instalacion() {
        let s = |ok, t: &str| Salida { ok, texto: t.into() };
        assert_eq!(resultado_sideload(&s(true, "Total xfer: 1.00x"), 94).unwrap(), FinInstalacion::Completa);
        assert_eq!(resultado_sideload(&s(false, "adb: failed to read command: Success"), 47).unwrap(), FinInstalacion::MirarCelular);
        assert!(resultado_sideload(&s(false, "adb: failed to read command: No error"), 3).is_err());
        assert!(resultado_sideload(&s(false, "error: closed"), 47).is_err());
    }
}
