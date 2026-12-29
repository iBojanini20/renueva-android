use renueva_core::salud::{Luz, Pantalla, Poder};
use renueva_core::sesion::Sesion;
use renueva_core::simulador::{Escenario, Simulador};
use std::time::Duration;

fn abrir(e: Escenario) -> (Simulador, Sesion, tempfile::TempDir) {
    let sim = Simulador::nuevo(e, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = Sesion::nueva(Box::new(sim.clone()), Box::new(sim.clone()), dir.path().to_path_buf(), Duration::ZERO).unwrap();
    sim.tocar();
    s.detectar().unwrap();
    (sim, s, dir)
}

#[test]
fn revisa_sin_cambiar_nada() {
    let (sim, s, _dir) = abrir(Escenario::Samsung);
    let foto = |s: &Simulador| {
        let c = s.ver();
        (c.activas.clone(), c.desactivadas.clone(), c.ajustes.clone(), c.escrituras.clone())
    };
    let antes = foto(&sim);
    let r = s.revisar_salud().unwrap();
    assert_eq!(foto(&sim), antes);
    assert!(sim.ver().abiertas.is_empty(), "no abre nada sin pedirlo");
    assert!(r.sin_comprobar.is_empty(), "{:?}", r.sin_comprobar);

    assert_eq!(r.luz, Luz::Rojo);
    let lector = &r.apps[0];
    assert_eq!((lector.paquete.as_str(), lector.luz, lector.sin_icono), ("com.ejemplo.lector", Luz::Rojo, true));
    assert_eq!(lector.poderes, [Poder::Accesibilidad, Poder::Superpuesta]);
    let luz = |p: &str| r.apps.iter().find(|a| a.paquete == p).map(|a| a.luz);
    assert_eq!(luz("com.ejemplo.antirrobo"), Some(Luz::Amarillo), "administra, pero vino de Google Play");
    assert_eq!(luz("com.ejemplo.banco"), None);
    let medida = |id: &str| r.medidas.iter().find(|m| m.id == id).unwrap().luz;
    assert_eq!([medida("parches"), medida("bateria"), medida("play_protect"), medida("sistema")], [Luz::Rojo, Luz::Amarillo, Luz::Verde, Luz::Verde]);
}

#[test]
fn abre_ajustes_solo_de_apps_que_existen() {
    let (sim, s, _dir) = abrir(Escenario::Normal);
    s.abrir_ajuste(Pantalla::App, Some("com.ejemplo.lector")).unwrap();
    s.abrir_ajuste(Pantalla::Accesibilidad, None).unwrap();
    assert_eq!(sim.ver().abiertas, ["android.settings.APPLICATION_DETAILS_SETTINGS -d package:com.ejemplo.lector", "android.settings.ACCESSIBILITY_SETTINGS"]);
    for malo in [None, Some("com.no.existe"), Some("com.ejemplo.lector; reboot")] {
        assert!(s.abrir_ajuste(Pantalla::App, malo).is_err());
    }
    assert_eq!(sim.ver().abiertas.len(), 2);
}
