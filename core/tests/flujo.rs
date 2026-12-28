use renueva_core::catalogo::{EntradaRecovery, Nivel};
use renueva_core::dispositivo::Modo;
use renueva_core::sesion::*;
use renueva_core::simulador::{Escenario, Simulador};
use std::time::Duration;

struct Banco {
    s: Sesion,
    sim: Simulador,
    dir: tempfile::TempDir,
}

fn banco(e: Escenario) -> Banco {
    let sim = Simulador::nuevo(e, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    Banco { s, sim, dir }
}

fn abrir(sim: &Simulador, dir: &std::path::Path) -> Sesion {
    Sesion::nueva(Box::new(sim.clone()), Box::new(sim.clone()), dir.to_path_buf(), Duration::ZERO).unwrap()
}

fn hasta_revision(b: &Banco) {
    assert_eq!(b.s.detectar().unwrap().situacion, Situacion::NoAutorizado);
    b.sim.tocar();
    assert_eq!(b.s.detectar().unwrap().situacion, Situacion::Listo);
    assert_eq!(b.s.compatibilidad().unwrap().nivel, Nivel::Automatico);
    for c in CONFIRMACIONES {
        b.s.confirmar(c, true).unwrap();
    }
}

fn hasta_desbloqueado(b: &Banco) {
    hasta_revision(b);
    b.s.descargar(&mut |_, _, _| {}).unwrap();
    b.s.desbloquear(FRASE_BORRAR).unwrap();
    assert_eq!(b.s.verificar_desbloqueo().unwrap(), EstadoDesbloqueo::Cerrado);
    b.sim.tocar();
    assert_eq!(b.s.verificar_desbloqueo().unwrap(), EstadoDesbloqueo::Abierto);
}

#[test]
fn instalacion_completa() {
    let b = banco(Escenario::Normal);
    hasta_desbloqueado(&b);
    assert_eq!(b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).unwrap(), EntradaRecovery::Manual);
    assert!(b.s.instalar_sistema(&mut |_, _, _| {}).is_err(), "aún no está esperando el archivo");
    b.sim.tocar();
    assert_eq!(b.s.modo_actual().unwrap(), Some(Modo::Recovery));
    b.sim.tocar();
    assert_eq!(b.s.instalar_sistema(&mut |_, _, _| {}).unwrap(), FinInstalacion::Completa);
    assert_eq!(b.sim.ver().escrituras, ["unlock", "flash boot", "sideload"]);
}

#[test]
fn las_particiones_previas_van_primero_y_en_orden() {
    let b = banco(Escenario::ConParticiones);
    hasta_desbloqueado(&b);
    b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).unwrap();
    assert_eq!(b.sim.ver().escrituras, ["unlock", "flash dtbo", "flash vbmeta", "flash boot"]);
}

#[test]
fn nada_se_escribe_sin_confirmar() {
    let b = banco(Escenario::Normal);
    hasta_revision(&b);
    assert!(b.s.desbloquear(FRASE_BORRAR).is_err(), "falta la descarga");
    b.s.descargar(&mut |_, _, _| {}).unwrap();
    assert!(b.s.desbloquear("borrar").is_err());
    b.s.confirmar("respaldo", false).unwrap();
    assert!(b.s.desbloquear(FRASE_BORRAR).is_err());
    assert!(b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).is_err());
    b.s.confirmar("respaldo", true).unwrap();
    assert!(b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).is_err(), "sigue bloqueado");
    assert!(b.sim.ver().escrituras.is_empty());
}

#[test]
fn los_escenarios_con_problemas_no_tocan_el_celular() {
    for e in [Escenario::BateriaBaja, Escenario::AndroidEquivocado, Escenario::DesbloqueoRechazado] {
        let b = banco(e);
        hasta_revision(&b);
        b.s.descargar(&mut |_, _, _| {}).unwrap();
        assert!(b.s.desbloquear(FRASE_BORRAR).is_err(), "{e:?}");
        assert!(b.sim.ver().escrituras.is_empty(), "{e:?}");
    }
    let b = banco(Escenario::DescargaDanada);
    hasta_revision(&b);
    assert!(b.s.descargar(&mut |_, _, _| {}).unwrap_err().to_string().contains("dañado"));
    assert!(b.s.desbloquear(FRASE_BORRAR).is_err());
}

#[test]
fn modelos_sin_instalacion_automatica() {
    for (e, nivel) in [(Escenario::Samsung, Nivel::Guia), (Escenario::SinSistema, Nivel::No)] {
        let b = banco(e);
        b.sim.tocar();
        b.s.detectar().unwrap();
        let c = b.s.compatibilidad().unwrap();
        assert_eq!(c.nivel, nivel);
        assert!(!c.motivos.is_empty());
        assert!(b.s.descargar(&mut |_, _, _| {}).is_err());
        assert!(b.s.desbloquear(FRASE_BORRAR).is_err());
    }
}

#[test]
fn un_archivo_alterado_despues_de_bajar_detiene_todo() {
    let b = banco(Escenario::Normal);
    hasta_desbloqueado(&b);
    let boot = std::fs::read_dir(b.dir.path().join("descargas"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("boot.img"))
        .unwrap();
    std::fs::write(boot, b"otro").unwrap();
    assert!(b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).is_err());
    assert_eq!(b.sim.ver().escrituras, ["unlock"]);
}

#[test]
fn se_puede_continuar_despues_de_cerrar_la_app() {
    let b = banco(Escenario::Normal);
    hasta_desbloqueado(&b);
    let otra = abrir(&b.sim, b.dir.path());
    let d = otra.detectar().unwrap();
    assert!(d.reanudar);
    assert_eq!(d.dispositivo.unwrap().codigo, "sargo");
    otra.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).unwrap();
}

/// Lee todas las fichas reales. Se activa indicando la carpeta en RENUEVA_FICHAS.
#[test]
fn todas_las_fichas_reales() {
    let Ok(dir) = std::env::var("RENUEVA_FICHAS") else { return };
    let (mut total, mut auto, mut fallos) = (0, vec![], vec![]);
    for f in std::fs::read_dir(dir).unwrap() {
        let p = f.unwrap().path();
        total += 1;
        match renueva_core::catalogo::leer_ficha(&std::fs::read_to_string(&p).unwrap()) {
            Ok(f) if f.impedimentos.is_empty() => auto.push(format!("{} | {} {} | {} | {:?}", f.codigo, f.marca, f.nombre, f.lanzamiento, f.desbloqueo.unwrap())),
            Ok(_) => {}
            Err(e) => fallos.push(format!("{}: {e}", p.display())),
        }
    }
    auto.sort();
    println!("fichas: {total}, automáticas: {}\n{}", auto.len(), auto.join("\n"));
    assert!(fallos.is_empty(), "{fallos:#?}");
}

/// Consulta los servidores reales. Se activa con RENUEVA_RED=1.
#[test]
fn servidores_oficiales() {
    use renueva_core::catalogo::{comprobar, Oficial};
    use renueva_core::dispositivo::{propiedades, Dispositivo};
    if std::env::var("RENUEVA_RED").is_err() {
        return;
    }
    let ver = |codigo: &str, modelo: &str| {
        let p = propiedades(&format!("[ro.product.device]: [{codigo}]\n[ro.product.model]: [{modelo}]\n"));
        comprobar(&Oficial, &Dispositivo::desde("X", &p, None)).unwrap()
    };
    let c = ver("walleye", "Pixel 2");
    println!("{:?} {:?} {:?}", c.nivel, c.motivos, c.version);
    assert_eq!(c.nivel, Nivel::Automatico);
    let v = ver("apollon", "M2007J3SG");
    println!("{:?} {:?} {:?}", v.nivel, v.motivos, v.ficha.map(|f| f.nombre));
    assert_eq!(ver("no_existe_este_modelo", "X").nivel, Nivel::No);

    // Continuar una descarga a medias.
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("sargo.yml");
    let esperado = include_bytes!("../src/sargo.yml");
    std::fs::write(renueva_core::red::parcial(&destino), &esperado[..700]).unwrap();
    let mut primero = None;
    let url = "https://raw.githubusercontent.com/LineageOS/lineage_wiki/main/_data/devices/sargo.yml";
    renueva_core::red::bajar(url, &destino, esperado.len() as u64, &mut |h, _| {
        primero.get_or_insert(h);
        true
    })
    .unwrap();
    assert_eq!(std::fs::read(&destino).unwrap(), esperado);
    assert!(primero.unwrap() > 700);
}
