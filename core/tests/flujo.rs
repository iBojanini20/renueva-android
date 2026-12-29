use renueva_core::catalogo::{EntradaRecovery, Nivel};
use renueva_core::dispositivo::Modo;
use renueva_core::sesion::*;
use renueva_core::simulador::{zip_propio, Escenario, Simulador};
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
fn se_busca_el_celular_por_modelo_sin_conectarlo() {
    let b = banco(Escenario::Normal);
    // Por nombre comercial se llega al código correcto, sin haber conectado nada.
    let r = b.s.buscar_modelo("Pixel 3a").unwrap();
    assert_eq!(r.first().map(|m| m.codigo.as_str()), Some("sargo"));
    // Por número de modelo se encuentra el Samsung.
    assert_eq!(b.s.buscar_modelo("SM-G960F").unwrap().first().map(|m| m.codigo.clone()), Some("starlte".into()));
    // La consulta dice la compatibilidad y trae los datos del modelo.
    let c = b.s.consultar_modelo("sargo").unwrap();
    assert_eq!(c.compat.nivel, Nivel::Automatico);
    assert_eq!(c.modelo.nombre, "Pixel 3a");
    // Un Samsung existe pero no es automático: se envía a la guía.
    let s = b.s.consultar_modelo("starlte").unwrap();
    assert_eq!(s.compat.nivel, Nivel::Guia);
    // Consultar no inventa un celular conectado.
    assert!(b.s.compatibilidad().is_err());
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

/// Con el sistema ya elegido, llega hasta el final y devuelve lo que se escribió.
fn instalar_elegido(b: &Banco) -> Vec<String> {
    b.s.descargar(&mut |_, _, _| {}).unwrap();
    b.s.desbloquear(FRASE_BORRAR).unwrap();
    b.sim.tocar();
    b.s.preparar_recovery(FRASE_INSTALAR, &mut |_, _, _| {}).unwrap();
    b.sim.tocar();
    b.sim.tocar();
    assert_eq!(b.s.instalar_sistema(&mut |_, _, _| {}).unwrap(), FinInstalacion::Completa);
    b.sim.ver().escrituras.clone()
}

#[test]
fn instala_otro_sistema_de_confianza() {
    let b = banco(Escenario::Normal);
    hasta_revision(&b);
    let r = b.s.sistemas().unwrap();
    let ids: Vec<_> = r.opciones.iter().map(|o| (o.id.as_str(), o.nivel)).collect();
    use Nivel::{Automatico, Guia};
    assert_eq!(ids, [("lineage", Automatico), ("microg", Automatico), ("eos", Guia), ("crdroid", Guia), ("ubuntu", Guia)]);
    assert_eq!(r.sin_respuesta, ["Evolution X"]);
    assert_eq!(r.opciones[3].fecha.as_deref(), Some("2026-09-20"));
    assert!(b.s.elegir_sistema("crdroid").is_err(), "solo tiene guía");
    assert!(b.s.elegir_sistema("inventado").is_err());
    let e = b.s.elegir_sistema("microg").unwrap();
    assert!(e.version.archivos().all(|a| a.url.starts_with("https://download.lineage.microg.org/")));
    assert_eq!(instalar_elegido(&b), ["unlock", "flash boot", "sideload"]);
}

#[test]
fn cambiar_de_sistema_obliga_a_descargar_otra_vez() {
    let b = banco(Escenario::Normal);
    hasta_revision(&b);
    b.s.sistemas().unwrap();
    b.s.descargar(&mut |_, _, _| {}).unwrap();
    b.s.elegir_sistema("microg").unwrap();
    assert!(b.s.desbloquear(FRASE_BORRAR).is_err());
    assert!(b.sim.ver().escrituras.is_empty());
}

#[test]
fn instala_un_archivo_propio_comprobado() {
    let b = banco(Escenario::Normal);
    hasta_revision(&b);
    let ruta = b.dir.path().join("Mi sistema.zip");
    let datos = zip_propio("sargo", &["boot", "system"]);
    std::fs::write(&ruta, &datos).unwrap();
    let suma = suma(&ruta).unwrap();
    assert!(b.s.usar_propio(&ruta, "", &mut |_, _, _| {}).is_err(), "falta la suma");
    assert!(b.s.usar_propio(&ruta, &"0".repeat(64), &mut |_, _, _| {}).unwrap_err().to_string().contains("no coincide"));
    assert_eq!(std::fs::read_dir(b.dir.path().join("descargas")).unwrap().count(), 0, "no quedan copias a medias");
    assert_eq!(b.s.elegido().unwrap().id, "lineage");
    let e = b.s.usar_propio(&ruta, &format!("{suma}  Mi sistema.zip"), &mut |_, _, _| {}).unwrap();
    assert_eq!((e.id.as_str(), e.nombre.as_str()), ("propio", "Mi sistema"));
    // Se usa la copia comprobada aunque el original cambie, y la elección sobrevive a un reinicio.
    std::fs::write(&ruta, b"otro").unwrap();
    assert_eq!(b.s.compatibilidad().unwrap().nivel, Nivel::Automatico);
    assert_eq!(abrir(&b.sim, b.dir.path()).elegido().unwrap(), e);
    assert_eq!(instalar_elegido(&b), ["unlock", "flash boot", "sideload"]);
}

#[test]
fn un_archivo_propio_peligroso_no_se_acepta() {
    let b = banco(Escenario::Normal);
    hasta_revision(&b);
    let ruta = b.dir.path().join("x.zip");
    for (codigo, p) in [("bonito", vec!["system"]), ("sargo", vec!["system", "xbl"])] {
        std::fs::write(&ruta, zip_propio(codigo, &p)).unwrap();
        assert!(b.s.examinar_propio(&ruta).is_err());
        assert!(b.s.usar_propio(&ruta, &suma(&ruta).unwrap(), &mut |_, _, _| {}).is_err());
    }
    let b = banco(Escenario::SinSistema);
    b.sim.tocar();
    b.s.detectar().unwrap();
    b.s.compatibilidad().unwrap();
    assert!(!b.s.sistemas().unwrap().admite_propio);
    std::fs::write(&ruta, zip_propio("modelo_x", &["system"])).ok();
    assert!(b.s.usar_propio(&ruta, &"0".repeat(64), &mut |_, _, _| {}).is_err());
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

    // El índice real de la wiki se baja, se descodifica y permite buscar por nombre.
    use renueva_core::catalogo::{buscar_modelos, leer_indice, Fuente};
    let indice = leer_indice(&Oficial.indice().unwrap().expect("la wiki trae el índice")).unwrap();
    println!("modelos en el índice: {}", indice.len());
    assert!(indice.len() > 500);
    let por = |q: &str| buscar_modelos(&indice, q).into_iter().next().map(|m| m.codigo);
    println!("Pixel 3a -> {:?} | Vibe K5 -> {:?}", por("Pixel 3a"), por("Vibe K5"));
    assert_eq!(por("Pixel 3a").as_deref(), Some("sargo"));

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

/// Busca en los proyectos reales y lee la cabecera de un sistema publicado. RENUEVA_RED=1.
#[test]
fn proyectos_reales() {
    use renueva_core::catalogo::{comprobar, Oficial};
    use renueva_core::dispositivo::{propiedades, Dispositivo};
    if std::env::var("RENUEVA_RED").is_err() {
        return;
    }
    for (codigo, modelo) in [("sargo", "Pixel 3a"), ("Pong", "A065"), ("oriole", "Pixel 6"), ("no_existe_este_modelo", "X")] {
        let p = propiedades(&format!("[ro.product.device]: [{codigo}]\n[ro.product.model]: [{modelo}]\n"));
        let c = comprobar(&Oficial, &Dispositivo::desde("X", &p, None)).unwrap();
        let r = renueva_core::sistemas::buscar(&Oficial, codigo, &c);
        println!("== {codigo}: sin respuesta {:?}", r.sin_respuesta);
        for o in &r.opciones {
            println!("{} {:?} {:?} {:?} {:?} {}", o.nombre, o.nivel, o.numero, o.fecha, o.guia, o.version.as_ref().map_or(0, |v| v.bytes()));
        }
        assert!(codigo != "no_existe_este_modelo" || r.opciones.is_empty());
    }
}
