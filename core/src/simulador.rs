//! Celular de mentira. Responde a las mismas órdenes que uno real, así que recorre
//! el flujo verdadero sin conectar nada.

use crate::catalogo::Fuente;
use crate::dispositivo::Modo;
use crate::error::{Error, Result};
use crate::herramientas::{Herramientas, Programa, Salida};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub const SERIE: &str = "SIMULADO01";
const HOST: &str = "https://mirrorbits.lineageos.org/simulacion/";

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
    pub desactivadas: BTreeSet<String>,
    pub ajustes: BTreeMap<String, String>,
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

const ZIP: &str = "lineage-22.2-20261226-nightly-sargo-signed.zip";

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
                activas: INSTALADAS.iter().map(|p| p.to_string()).collect(),
                desactivadas: ["com.google.android.videos".to_string()].into(),
                ajustes: [("window_animation_scale".to_string(), "1.0".to_string())].into(),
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
            (Programa::Adb, ["shell", "dumpsys", "battery"]) => {
                bien(if c.escenario == Escenario::BateriaBaja { "  level: 23\n" } else { "  level: 88\n" })
            }
            (Programa::Adb, ["shell", "cat", "/proc/meminfo"]) => bien("MemTotal:        2806464 kB\n"),
            (Programa::Adb, ["shell", "df", "-k", "/data"]) => bien(&format!(
                "Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/dm-5 24000000 1 {} 84% /data\n",
                4_900_000 - c.temporales_kb
            )),
            (Programa::Adb, ["shell", "pm", "list", "packages", filtro, "--user", "0"]) => {
                let l = if *filtro == "-d" { &c.desactivadas } else { &c.activas };
                bien(&l.iter().map(|p| format!("package:{p}\n")).collect::<String>())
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
            (Programa::Adb, ["shell", "ls", ..]) => bien(""),
            (Programa::Adb, ["pull", ..]) => {
                drop(c);
                std::thread::sleep(self.pausa * 4);
                bien("1 file pulled")
            }
            (Programa::Adb, ["reboot", "bootloader"]) => {
                c.modo = Modo::Fastboot;
                bien("")
            }
            (Programa::Adb, ["sideload", zip]) if c.modo == Modo::Sideload => {
                let correcto = std::fs::read(zip)? == contenido(ZIP);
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

    fn bajar(&self, url: &str, destino: &Path, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
        let nombre = url.strip_prefix(HOST).ok_or_else(|| Error::Red("dirección no simulada".into()))?;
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
