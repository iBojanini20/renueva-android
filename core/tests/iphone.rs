use renueva_core::apple::{AppleSimulado, Deteccion, EscenarioApple, SesionApple};
use std::time::Duration;

fn sesion(e: EscenarioApple) -> SesionApple {
    SesionApple::nueva(Box::new(AppleSimulado::nuevo(e, Duration::ZERO)))
}

#[test]
fn detecta_un_iphone_con_su_espacio() {
    let s = sesion(EscenarioApple::Normal);
    let Deteccion::Listo { iphone } = s.detectar().unwrap() else { panic!("no detectó el iPhone") };
    assert_eq!(iphone.modelo, "iPhone 8");
    assert_eq!(iphone.ios, "15.7.9");
    assert_eq!(iphone.nombre.as_deref(), Some("iPhone de prueba"));
    assert_eq!((iphone.total, iphone.libre), (Some(64000000000), Some(4200000000)));
}

#[test]
fn sin_iphone_o_con_varios_no_se_respalda() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(sesion(EscenarioApple::SinIphone).detectar().unwrap(), Deteccion::Ninguno);
    assert_eq!(sesion(EscenarioApple::Varios).detectar().unwrap(), Deteccion::Varios);
    // Sin un único iPhone, respaldar avisa y no crea nada.
    assert!(sesion(EscenarioApple::SinIphone).respaldar(&dir.path().join("a"), &mut |_, _, _| {}).is_err());
    assert!(sesion(EscenarioApple::Varios).respaldar(&dir.path().join("b"), &mut |_, _, _| {}).is_err());
    assert!(!dir.path().join("a").exists(), "no se crea la carpeta si no hay iPhone");
}

#[test]
fn respalda_las_fotos_al_computador() {
    let dir = tempfile::tempdir().unwrap();
    let s = sesion(EscenarioApple::Normal);
    let destino = dir.path().join("respaldo");
    let r = s.respaldar(&destino, &mut |_, _, _| {}).unwrap();
    assert_eq!(r.archivos, 12, "se copiaron las 12 fotos de mentira");
    assert!(destino.join("DCIM/100APPLE/IMG_0001.JPG").is_file());
    // Es solo lectura del iPhone: la copia queda en el computador que la pidió.
    assert!(r.carpeta.contains("respaldo"));
}
