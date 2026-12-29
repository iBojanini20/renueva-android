//! Celular de mentira. Responde a las mismas órdenes que uno real, así que recorre
//! el flujo verdadero sin conectar nada.

use crate::catalogo::Fuente;
use crate::dispositivo::Modo;
use crate::error::{Error, Result};
use crate::herramientas::{Herramientas, Programa, Salida};
use crate::puente::{Movil, SHIZUKU};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub const SERIE: &str = "SIMULADO01";
const HOST: &str = "https://mirrorbits.lineageos.org/simulacion/";
const MICROG: &str = "https://download.lineage.microg.org/sargo/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Escenario {
    Normal,
    BateriaBaja,
    AndroidEquivocado,
    DescargaDanada,
    DesbloqueoRechazado,
    Samsung,
    SinSistema,
    /// Modelo que además necesita grabar particiones de arranque.
    ConParticiones,
}

#[derive(Debug)]
pub struct Celular {
    pub modo: Modo,
    pub escenario: Escenario,
    pub autorizado: bool,
    pub abierto: bool,
    pub pide_desbloqueo: bool,
    pub recovery: bool,
    pub formateado: bool,
    pub instalado: bool,
    /// Órdenes que escriben o borran, en orden.
    pub escrituras: Vec<String>,
    pub activas: BTreeSet<String>,
    pub optimizadas: BTreeSet<String>,
    pub desactivadas: BTreeSet<String>,
    pub ajustes: BTreeMap<String, String>,
    /// Pantallas de ajustes abiertas desde el computador.
    pub abiertas: Vec<String>,
    /// Carpetas copiadas al computador.
    pub copiadas: Vec<String>,
    /// Aplicaciones de Renueva instaladas: versión y suma de su archivo.
    pub moviles: BTreeMap<String, (u64, String)>,
    pub shizuku: bool,
    pub sdk: u32,
    /// Lo que responde el celular si se niega a instalar.
    pub rechazo: Option<&'static str>,
    temporales_kb: u64,
}

#[derive(Clone)]
pub struct Simulador {
    celular: Arc<Mutex<Celular>>,
    pausa: Duration,
}

fn contenido(nombre: &str) -> Vec<u8> {
    let n = if nombre.ends_with(".zip") { 6_000_000 } else { 1_000_000 };
    let semilla = nombre.len() as u8;
    (0..n).map(|i: usize| (i as u8).wrapping_mul(31) ^ (i >> 8) as u8 ^ semilla).collect()
}

/// Aplicaciones del celular simulado, incluidas algunas esenciales que nunca deben tocarse.
const INSTALADAS: &[&str] = &[
    "com.android.systemui",
    "com.samsung.android.dialer",
    "com.facebook.system",
    "com.facebook.appmanager",
    "com.facebook.services",
    "com.ironsrc.aura.tmo",
    "com.facebook.katana",
    "com.samsung.android.bixby.agent",
    "com.samsung.android.arzone",
    "com.microsoft.skydrive",
];
/// El simulador se niega a desactivar esta, como hacen algunos fabricantes.
pub const PROTEGIDA: &str = "com.samsung.android.bixby.agent";

/// Apps de terceros («las tuyas») del celular simulado y su último uso (vacío = sin registro).
/// Hoy es 2026-12-29: el juego y «sin registro» entran a 3 y 6 meses; la linterna solo a 3;
/// el banco es reciente. Nunca salen: las que trabajan sin abrirse (el teclado actual y las de
/// `TRABAJAN`) ni «nueva», que no tiene registro porque se acaba de instalar.
const TERCEROS: &[(&str, &str)] = &[
    ("com.ejemplo.juego", "2026-05-01"),
    ("com.ejemplo.linterna", "2026-09-10"),
    ("com.ejemplo.banco", "2026-12-20"),
    ("com.teclado.mio", "2026-02-01"),
    ("com.ejemplo.sinregistro", ""),
    ("com.ejemplo.nueva", ""),
    ("com.ejemplo.lector", "2026-01-10"),
    ("com.ejemplo.reloj", "2026-01-10"),
    ("com.ejemplo.antirrobo", "2026-01-10"),
    ("com.ejemplo.clima", "2026-01-10"),
    ("com.ejemplo.vpn", "2026-01-10"),
    ("com.ejemplo.llamadas", "2026-01-10"),
];
/// Apps viejas que trabajan sin abrirse, cada una detectable por una vía distinta: accesibilidad,
/// avisos, administrador del celular, widget puesto, servicio en marcha y función asignada.
pub const TRABAJAN: [&str; 6] =
    ["com.ejemplo.lector", "com.ejemplo.reloj", "com.ejemplo.antirrobo", "com.ejemplo.clima", "com.ejemplo.vpn", "com.ejemplo.llamadas"];
/// Las que no vinieron de una tienda. El lector, además, no tiene icono y maneja la pantalla.
const POR_FUERA: &[&str] = &["com.ejemplo.lector", "com.ejemplo.linterna"];
/// Carpetas que tiene el celular simulado en `/sdcard`.
const CARPETAS: &[&str] = &["DCIM", "Download", "Voice Recorder", "Android/media/com.whatsapp", "Android/media/org.telegram.messenger"];
const TECLADO_SIM: &str = "com.teclado.mio";
const LANZADOR_SIM: &str = "com.sec.android.app.launcher";
const HOY_SIM: &str = "2026-12-29";

const ZIP: &str = "lineage-22.2-20261226-nightly-sargo-signed.zip";
const BASE_MICROG: &str = "lineage-22.2-20261114-microG-sargo";

fn moviles() -> Vec<Movil> {
    crate::puente::oficiales()
        .into_iter()
        .map(|m| {
            let d = contenido(m.archivo);
            Movil { url: format!("{HOST}{}", m.archivo), bytes: d.len() as u64, sha256: format!("{:x}", Sha256::digest(&d)), ..m }
        })
        .collect()
}

/// Un ZIP con la misma forma que uno real: a quién va dirigido y qué particiones escribe.
pub fn zip_propio(codigo: &str, particiones: &[&str]) -> Vec<u8> {
    let mut manifiesto = Vec::new();
    for p in particiones {
        manifiesto.extend([13 << 3 | 2, p.len() as u8 + 2, 1 << 3 | 2, p.len() as u8]);
        manifiesto.extend(p.as_bytes());
    }
    let mut payload = b"CrAU".to_vec();
    payload.extend(2u64.to_be_bytes());
    payload.extend((manifiesto.len() as u64).to_be_bytes());
    payload.extend([0; 4]);
    payload.extend(manifiesto);
    payload.extend(contenido("sistema.zip"));
    let meta = format!("ota-type=AB\npost-sdk-level=35\npost-security-patch-level=2026-11-01\npre-device={codigo}\n");
    let opciones = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let escrito = [("META-INF/com/android/metadata", meta.into_bytes()), ("payload.bin", payload)].iter().try_for_each(|(n, d)| {
        z.start_file(*n, opciones)?;
        std::io::Write::write_all(&mut z, d).map_err(zip::result::ZipError::Io)
    });
    match escrito.and_then(|()| z.finish()) {
        Ok(c) => c.into_inner(),
        Err(_) => Vec::new(),
    }
}

impl Simulador {
    /// `pausa` hace visible el progreso en la app; en las pruebas es cero.
    pub fn nuevo(escenario: Escenario, pausa: Duration) -> Self {
        Self {
            celular: Arc::new(Mutex::new(Celular {
                modo: Modo::Android,
                escenario,
                autorizado: false,
                abierto: false,
                pide_desbloqueo: false,
                recovery: false,
                formateado: false,
                instalado: false,
                escrituras: vec![],
                activas: INSTALADAS.iter().map(|p| p.to_string()).chain(TERCEROS.iter().map(|(p, _)| p.to_string())).collect(),
                optimizadas: BTreeSet::new(),
                desactivadas: ["com.google.android.videos".to_string()].into(),
                ajustes: [("window_animation_scale", "1.0"), ("package_verifier_user_consent", "1")].map(|(k, v)| (k.to_string(), v.to_string())).into(),
                abiertas: vec![],
                copiadas: vec![],
                moviles: BTreeMap::new(),
                shizuku: false,
                sdk: 31,
                rechazo: None,
                temporales_kb: 1_400_000,
            })),
            pausa,
        }
    }

    pub fn ver(&self) -> MutexGuard<'_, Celular> {
        self.celular.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hace lo que la persona haría en el celular en este momento, y lo cuenta.
    pub fn tocar(&self) -> &'static str {
        let mut c = self.ver();
        match c.modo {
            Modo::Android if !c.autorizado => {
                c.autorizado = true;
                "Aceptaste la depuración USB."
            }
            Modo::Fastboot if c.pide_desbloqueo => {
                c.pide_desbloqueo = false;
                c.abierto = true;
                c.autorizado = false;
                "Confirmaste el desbloqueo. El celular se borró."
            }
            Modo::Fastboot if c.recovery => {
                c.modo = Modo::Recovery;
                "Elegiste Recovery en el menú."
            }
            Modo::Recovery if c.instalado => {
                c.modo = Modo::Android;
                "Reiniciaste: el celular arranca con el sistema nuevo."
            }
            Modo::Recovery => {
                c.formateado = true;
                c.modo = Modo::Sideload;
                "Formateaste los datos y elegiste «Apply from ADB»."
            }
            _ => "No hay nada que tocar en el celular ahora mismo.",
        }
    }

    fn propiedades(c: &Celular) -> String {
        let (marca, modelo, codigo, sku) = match c.escenario {
            Escenario::Samsung => ("samsung", "SM-G960F", "starlte", "SM-G960F"),
            Escenario::SinSistema => ("Genérico", "Modelo X", "modelo_x", "X1"),
            _ => ("Google", "Pixel 3a", "sargo", "G020G"),
        };
        let android = if c.escenario == Escenario::AndroidEquivocado { "10" } else { "12" };
        format!(
            "[ro.product.manufacturer]: [{marca}]\n[ro.product.model]: [{modelo}]\n[ro.product.device]: [{codigo}]\n\
             [ro.boot.hardware.sku]: [{sku}]\n[ro.build.version.release]: [{android}]\n\
             [ro.boot.flash.locked]: [{}]\n[sys.oem_unlock_allowed]: [1]\n",
            u8::from(!c.abierto)
        )
    }
}

impl Herramientas for Simulador {
    fn aparatos_usb(&self) -> Result<String> {
        Ok(match self.ver().modo {
            Modo::Fastboot => "OK\tAndroid Bootloader Interface\n".into(),
            _ => "OK\tSAMSUNG Android ADB Interface\n".into(),
        })
    }

    fn ejecutar(&self, programa: Programa, args: &[&str], _: Option<Duration>, linea: &mut dyn FnMut(&str)) -> Result<Salida> {
        let bien = |t: &str| Ok(Salida { ok: true, texto: t.into() });
        let mal = |t: &str| Ok(Salida { ok: false, texto: t.into() });
        let args = match args {
            ["-s", s, resto @ ..] if *s == SERIE => resto,
            ["-s", ..] => return mal("error: device not found"),
            _ => args,
        };
        let mut c = self.ver();
        let en_fastboot = c.modo == Modo::Fastboot;
        match (programa, args) {
            (Programa::Adb, ["devices"]) => bien(&match c.modo {
                Modo::Android if c.autorizado => format!("List of devices attached\n{SERIE}\tdevice\n"),
                Modo::Android => format!("List of devices attached\n{SERIE}\tunauthorized\n"),
                Modo::Recovery => format!("List of devices attached\n{SERIE}\trecovery\n"),
                Modo::Sideload => format!("List of devices attached\n{SERIE}\tsideload\n"),
                _ => "List of devices attached\n".into(),
            }),
            (Programa::Fastboot, ["devices"]) => bien(&if en_fastboot { format!("{SERIE}\tfastboot\n") } else { String::new() }),
            (Programa::Adb, _) if c.modo == Modo::Android && !c.autorizado => mal("error: device unauthorized."),
            (Programa::Adb, ["shell", "getprop"]) => bien(&Self::propiedades(&c)),
            (Programa::Adb, ["shell", "dumpsys", "battery"]) => bien(match c.escenario {
                Escenario::BateriaBaja => "  health: 2\n  level: 23\n",
                Escenario::Samsung => "  health: 2\n  level: 88\n  mSavedBatteryAsoc: 99\n  mSavedBatteryUsage: 128820\n",
                _ => "  health: 2\n  level: 88\n",
            }),
            (Programa::Adb, ["shell", "getprop", "ro.build.version.security_patch"]) => {
                bien(if c.escenario == Escenario::Samsung { "2022-04-01\n" } else { "2026-10-05\n" })
            }
            (Programa::Adb, ["shell", "pm", "list", "packages", "-i", "-3", "-e", "--user", "0"]) => bien(
                &TERCEROS
                    .iter()
                    .filter(|(p, _)| c.activas.contains(*p))
                    .map(|(p, _)| format!("package:{p}  installer={}\n", if POR_FUERA.contains(p) { "com.google.android.packageinstaller" } else { "com.android.vending" }))
                    .collect::<String>(),
            ),
            (Programa::Adb, ["shell", "cmd", "appops", "query-op", op, "allow"]) => bien(match *op {
                "SYSTEM_ALERT_WINDOW" => "com.ejemplo.lector\ncom.ejemplo.juego\n",
                _ => "No operations.\n",
            }),
            (Programa::Adb, ["shell", "cmd", "package", "query-activities", "--brief", ..]) => bien(
                &TERCEROS.iter().filter(|(p, _)| *p != "com.ejemplo.lector").map(|(p, _)| format!("  Activity #0:\n    {p}/.Main\n")).collect::<String>(),
            ),
            (Programa::Adb, ["shell", "am", "start", "-a", accion, ..]) => {
                c.abiertas.push(args[4..].join(" "));
                bien(&format!("Starting: Intent {{ act={accion} }}\n"))
            }
            (Programa::Adb, ["shell", "getprop", "ro.build.version.sdk"]) => bien(&format!("{}\n", c.sdk)),
            (Programa::Adb, ["shell", "pm", "path", "--user", "0", p]) => {
                if c.moviles.contains_key(*p) { bien(&format!("package:/data/app/{p}-x1==/base.apk\n")) } else { mal("") }
            }
            (Programa::Adb, ["shell", "pm", "list", "packages", "-i", "--user", "0", p]) => bien(&format!("package:{p}  installer=null\n")),
            (Programa::Adb, ["shell", "dumpsys", "package", p]) if c.moviles.contains_key(*p) => bien(&format!("    versionCode={} minSdk=26\n", c.moviles[*p].0)),
            (Programa::Adb, ["install", "-r", ruta]) => {
                if let Some(r) = c.rechazo {
                    return mal(r);
                }
                let resumen = format!("{:x}", Sha256::digest(std::fs::read(ruta)?));
                let Some(m) = moviles().into_iter().find(|m| m.sha256 == resumen) else { return mal("Failure [INSTALL_PARSE_FAILED_NOT_APK]") };
                c.escrituras.push(format!("install {}", m.paquete));
                c.moviles.insert(m.paquete.into(), (m.codigo, resumen));
                drop(c);
                std::thread::sleep(self.pausa * 10);
                bien("Performing Streamed Install\nSuccess")
            }
            (Programa::Adb, ["shell", "sha256sum", ruta]) => match c.moviles.iter().find(|(p, _)| ruta.contains(p.as_str())) {
                Some((_, (_, s))) => bien(&format!("{s}  {ruta}\n")),
                None => mal("sha256sum: No such file or directory"),
            },
            (Programa::Adb, ["shell", "ls", ruta]) if ruta.starts_with("/data/app/") => bien("arm64\n"),
            (Programa::Adb, ["shell", ruta]) if ruta.ends_with("/lib/arm64/libshizuku.so") && c.moviles.contains_key(SHIZUKU) => {
                c.escrituras.push("shizuku".into());
                c.shizuku = true;
                bien("info: shizuku_starter exit with 0")
            }
            (Programa::Adb, ["shell", "ps", "-A"]) => bien(if c.shizuku { "shell 1 1 0 0 0 0 S shizuku_server\n" } else { "root 1 0 0 0 0 0 S init\n" }),
            (Programa::Adb, ["shell", "am", "start", "-n", comp]) => {
                c.abiertas.push(comp.to_string());
                bien("Starting: Intent\n")
            }
            (Programa::Adb, ["shell", "cat", "/proc/meminfo"]) => bien("MemTotal:        2806464 kB\n"),
            (Programa::Adb, ["shell", "df", "-k", "/data"]) => bien(&format!(
                "Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/dm-5 24000000 1 {} 84% /data\n",
                4_900_000 - c.temporales_kb
            )),
            (Programa::Adb, ["shell", "pm", "list", "packages", "-3", "--user", "0"]) => {
                let instaladas: BTreeSet<&str> = c.activas.iter().chain(c.desactivadas.iter()).map(String::as_str).collect();
                bien(&TERCEROS.iter().filter(|(p, _)| instaladas.contains(p)).map(|(p, _)| format!("package:{p}\n")).collect::<String>())
            }
            (Programa::Adb, ["shell", "pm", "list", "packages", filtro, "--user", "0"]) => {
                let l = if *filtro == "-d" { &c.desactivadas } else { &c.activas };
                bien(&l.iter().map(|p| format!("package:{p}\n")).collect::<String>())
            }
            (Programa::Adb, ["shell", "date", "+%Y-%m-%d"]) => bien(&format!("{HOY_SIM}\n")),
            (Programa::Adb, ["shell", "settings", "get", "secure", "default_input_method"]) => bien(&format!("{TECLADO_SIM}/.Servicio\n")),
            (Programa::Adb, ["shell", "settings", "get", "secure", clave]) => bien(match *clave {
                "enabled_accessibility_services" => "com.ejemplo.lector/com.ejemplo.lector.Servicio\n",
                "enabled_notification_listeners" => "com.google.android.projection.gearhead/.Avisos:com.ejemplo.reloj/.Avisos\n",
                _ => "null\n",
            }),
            (Programa::Adb, ["shell", "dumpsys", "device_policy"]) => bien(
                "Current Device Policy Manager state:\n  Enabled Device Admins (User 0, provisioningState: 0):\n    com.ejemplo.antirrobo/.Admin:\n      uid=10087\n",
            ),
            (Programa::Adb, ["shell", "dumpsys", "appwidget"]) => bien(
                "Providers:\n  [0] provider ProviderId{user:0, app:1, cmp:ComponentInfo{com.ejemplo.juego/.W}}\n \nWidgets:\n  [0] id=3\n    \
                 provider=ProviderId{user:0, app:2, cmp:ComponentInfo{com.ejemplo.clima/com.ejemplo.clima.W}}\n \nHosts:\n",
            ),
            (Programa::Adb, ["shell", "dumpsys", "activity", "services"]) => bien(
                "  * ServiceRecord{1a u0 com.ejemplo.vpn/.Tunel}\n    isForeground=true foregroundId=1\n  * ServiceRecord{2b u0 com.ejemplo.linterna/.S}\n    app=null\n",
            ),
            (Programa::Adb, ["shell", "dumpsys", "role"]) => {
                bien("      {\n        name=android.app.role.CALL_SCREENING\n        holders=com.ejemplo.llamadas\n      }\n")
            }
            (Programa::Adb, ["shell", "dumpsys", "package", "packages"]) => bien(
                &TERCEROS
                    .iter()
                    .map(|(p, _)| {
                        let dia = if *p == "com.ejemplo.nueva" { "2026-12-27" } else { "2025-02-01" };
                        format!("  Package [{p}] (1a):\n    firstInstallTime={dia} 10:00:00\n")
                    })
                    .collect::<String>(),
            ),
            (Programa::Adb, ["shell", "cmd", "package", "resolve-activity", "--brief", "-c", "android.intent.category.HOME", "-a", "android.intent.action.MAIN"]) => {
                bien(&format!("priority=0 preferredOrder=0\n{LANZADOR_SIM}/.Launcher\n"))
            }
            (Programa::Adb, ["shell", "dumpsys", "usagestats"]) => {
                let mut s = String::from("In-memory stats\n  time=\"2026-12-28 10:00:00\" type=ACTIVITY_RESUMED package=com.ejemplo.banco flags=0x0\n");
                for (p, fecha) in TERCEROS {
                    let f = if fecha.is_empty() { "1969-12-31 19:00:00" } else { fecha };
                    s.push_str(&format!("  package={p} totalTimeUsed=\"00:00\" lastTimeUsed=\"{f}\" totalTimeVisible=\"00:00\" appLaunchCount=0 \n"));
                }
                s.push_str("  package=com.android.systemui totalTimeUsed=\"10:00\" lastTimeUsed=\"2026-12-29 09:00:00\" appLaunchCount=9 \n");
                bien(&s)
            }
            (Programa::Adb, ["shell", "pm", "disable-user", "--user", "0", p]) => {
                drop(c);
                std::thread::sleep(self.pausa * 5);
                let mut c = self.ver();
                if *p == PROTEGIDA {
                    return mal("java.lang.SecurityException: Cannot disable a protected package");
                }
                if c.activas.remove(*p) {
                    c.desactivadas.insert(p.to_string());
                }
                bien("new state: disabled-user")
            }
            (Programa::Adb, ["shell", "pm", "enable", "--user", "0", p]) => {
                if c.desactivadas.remove(*p) {
                    c.activas.insert(p.to_string());
                }
                bien("new state: enabled")
            }
            (Programa::Adb, ["shell", "pm", "compile", "-m", "speed", "-f", p]) => {
                c.optimizadas.insert(p.to_string());
                bien("Success")
            }
            (Programa::Adb, ["shell", "pm", "trim-caches", _]) => {
                c.temporales_kb = 0;
                bien("")
            }
            (Programa::Adb, ["shell", "settings", "get", "global", k]) => bien(c.ajustes.get(*k).map_or("null", String::as_str)),
            (Programa::Adb, ["shell", "settings", "put", "global", k, v]) => {
                c.ajustes.insert(k.to_string(), v.to_string());
                bien("")
            }
            (Programa::Adb, ["shell", "settings", "delete", "global", k]) => {
                c.ajustes.remove(*k);
                bien("Deleted 1 rows")
            }
            (Programa::Adb, ["shell", "dumpsys", "package", p]) => {
                let estado = if c.optimizadas.contains(*p) { "speed" } else { "speed-profile" };
                bien(&format!("Dexopt state:\n  [{p}]\n    arm64: [status={estado}] [reason=cmdline]\n"))
            }
            // La interfaz del sistema no tiene pantalla propia que abrir, como en un celular real.
            (Programa::Adb, ["shell", "cmd", "package", "resolve-activity", "--brief", "com.android.systemui"]) => bien("No activity found\n"),
            (Programa::Adb, ["shell", "cmd", "package", "resolve-activity", "--brief", p]) => bien(&format!("{p}\n{p}/.Main\n")),
            (Programa::Adb, ["shell", "am", "force-stop", _]) => bien(""),
            (Programa::Adb, ["shell", "am", "start", "-W", "-S", "-n", comp]) => {
                let pkg = comp.split('/').next().unwrap_or("");
                let ms = if c.optimizadas.contains(pkg) { 300 } else { 460 };
                bien(&format!("Status: ok\nTotalTime: {ms}\n"))
            }
            (Programa::Adb, ["shell", "ls", "/sdcard/Android/media"]) => {
                bien(&CARPETAS.iter().filter_map(|c| c.strip_prefix("Android/media/")).map(|c| format!("{c}\n")).collect::<String>())
            }
            // Como el celular de verdad: sin comillas, una ruta con espacios no se encuentra.
            (Programa::Adb, ["shell", "ls", "-d", ruta]) => {
                match ruta.strip_prefix("'/sdcard/").and_then(|r| r.strip_suffix('\'')) {
                    Some(r) if CARPETAS.contains(&r) => bien(""),
                    _ => mal("ls: No such file or directory"),
                }
            }
            (Programa::Adb, ["pull", "-a", ruta, _]) => {
                c.copiadas.push(ruta.to_string());
                drop(c);
                std::thread::sleep(self.pausa * 4);
                bien("1 file pulled")
            }
            (Programa::Adb, ["reboot", "bootloader"]) => {
                c.modo = Modo::Fastboot;
                bien("")
            }
            (Programa::Adb, ["sideload", zip]) if c.modo == Modo::Sideload => {
                let datos = std::fs::read(zip)?;
                let correcto = [ZIP, &format!("{BASE_MICROG}.zip")].iter().any(|n| datos == contenido(n))
                    || crate::propio::examinar(std::io::Cursor::new(&datos), "sargo").is_ok();
                if !correcto || !c.formateado {
                    return mal("adb: failed to read command: No error");
                }
                c.escrituras.push("sideload".into());
                drop(c);
                for p in 1..=47 {
                    linea(&format!("serving: 'x.zip'  (~{}%)", p * 2));
                    std::thread::sleep(self.pausa);
                }
                let mut c = self.ver();
                c.instalado = true;
                c.modo = Modo::Recovery;
                bien("Total xfer: 1.00x")
            }
            (Programa::Fastboot, _) if !en_fastboot => mal("< waiting for any device >"),
            (Programa::Fastboot, ["getvar", "unlocked"]) => bien(if c.abierto { "unlocked: yes" } else { "unlocked: no" }),
            (Programa::Fastboot, ["getvar", _]) => bien(""),
            (Programa::Fastboot, ["flashing", "unlock"]) => {
                if c.escenario == Escenario::DesbloqueoRechazado {
                    return mal("FAILED (remote: 'flashing unlock is not allowed')");
                }
                c.escrituras.push("unlock".into());
                c.pide_desbloqueo = true;
                bien("OKAY")
            }
            (Programa::Fastboot, ["reboot", "bootloader"]) => bien("OKAY"),
            (Programa::Fastboot, ["flash", particion, _]) => {
                if !c.abierto {
                    return mal("FAILED (remote: 'device is locked')");
                }
                c.escrituras.push(format!("flash {particion}"));
                c.recovery |= *particion == "boot";
                drop(c);
                std::thread::sleep(self.pausa * 10);
                bien("OKAY")
            }
            _ => mal("orden no simulada"),
        }
    }
}

impl Fuente for Simulador {
    fn ficha(&self, nombre: &str) -> Result<Option<String>> {
        Ok(match nombre {
            "sargo" if self.ver().escenario == Escenario::ConParticiones => Some(format!(
                "{}\nbefore_recovery_install: {{instructions: boot_stack, partitions: [dtbo, vbmeta]}}\n",
                include_str!("sargo.yml")
            )),
            "sargo" => Some(include_str!("sargo.yml").into()),
            "starlte" => Some(
                "codename: starlte\nname: Galaxy S9\nvendor: Samsung\ntype: phone\nrelease: 2018-03\ncurrent_branch: 22.2\n\
                 install_method: samloader_rs\nrecovery_partition_name: recovery\nmaintainers: [x]\nmodels: [SM-G960F]\n"
                    .into(),
            ),
            _ => None,
        })
    }

    fn indice(&self) -> Result<Option<String>> {
        Ok(Some(
            serde_json::json!({
                "sargo": {"codename": "sargo", "name": "Pixel 3a", "vendor": "Google",
                    "models": ["G020F", "G020G", "G020H"]},
                "starlte": {"codename": "starlte", "name": "Galaxy S9", "vendor": "Samsung",
                    "models": ["SM-G960F"]}
            })
            .to_string(),
        ))
    }

    fn moviles(&self) -> Vec<Movil> {
        moviles()
    }

    fn versiones(&self, _: &str) -> Result<Option<String>> {
        let archivos: Vec<_> = [ZIP, "boot.img", "dtbo.img", "vbmeta.img"]
            .iter()
            .map(|n| {
                let d = contenido(n);
                serde_json::json!({"filename": n, "url": format!("{HOST}{n}"),
                    "sha256": format!("{:x}", Sha256::digest(&d)), "size": d.len()})
            })
            .collect();
        Ok(Some(serde_json::json!([{"date": "2026-12-26", "datetime": 1, "version": "22.2", "files": archivos}]).to_string()))
    }

    fn pagina(&self, url: &str) -> Result<Option<String>> {
        let sin_respuesta = || Err(Error::Red("simulación sin respuesta".into()));
        let escenario = self.ver().escenario;
        if let Some(n) = url.strip_prefix(MICROG) {
            let archivos = [".zip", "-boot.img", "-dtbo.img", "-vbmeta.img"].map(|x| format!("{BASE_MICROG}{x}"));
            return Ok(match n.strip_suffix(".sha256sum") {
                Some(a) => Some(format!("{:x}  {a}\n", Sha256::digest(contenido(a)))),
                None => Some(archivos.iter().map(|a| format!("<a href=\"./{a}\">a</a> <a href=\"./{a}.sha256sum\">s</a>\n")).collect()),
            });
        }
        if escenario == Escenario::SinSistema {
            return Ok(None);
        }
        if url.contains("evolution") || url.contains("Evolution") {
            return sin_respuesta();
        }
        Ok(if url.contains("/community/") || (url.contains("ubuntu-touch") && escenario != Escenario::Samsung) {
            Some("<html>".into())
        } else if url.contains("crDroidOTA/16.0") {
            Some(r#"{"response":[{"filename":"crDroidAndroid-16.0-20260920-x-v12.12.zip","timestamp":1789929231,"version":"12.12"}]}"#.into())
        } else {
            None
        })
    }

    fn tamano(&self, url: &str) -> Result<u64> {
        Ok(contenido(url.strip_prefix(MICROG).unwrap_or(url)).len() as u64)
    }

    fn bajar(&self, url: &str, destino: &Path, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
        let nombre = url.strip_prefix(HOST).or_else(|| url.strip_prefix(MICROG)).ok_or_else(|| Error::Red("dirección no simulada".into()))?;
        let mut datos = contenido(nombre);
        if self.ver().escenario == Escenario::DescargaDanada {
            datos[1000] ^= 1;
        }
        for i in 1..=40u64 {
            std::thread::sleep(self.pausa);
            if !progreso(total * i / 40, total) {
                return Err(Error::Cancelado);
            }
        }
        std::fs::write(destino, datos)?;
        Ok(())
    }
}
