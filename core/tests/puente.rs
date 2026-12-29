use renueva_core::puente::{Situacion, ALIGERAR, SHIZUKU};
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
fn instala_enciende_y_no_repite() {
    let (sim, s, _dir) = abrir(Escenario::Samsung);
    let p = s.puente().unwrap();
    assert!(p.sirve && !p.activo && p.apps.iter().all(|a| a.situacion == Situacion::Falta));
    assert!(sim.ver().escrituras.is_empty(), "mirar no cambia nada");

    let p = s.llevar_al_celular(&mut |_, _, _| {}).unwrap();
    assert!(p.activo && p.apps.iter().all(|a| a.situacion == Situacion::AlDia));
    let hecho = [format!("install {SHIZUKU}"), format!("install {ALIGERAR}"), "shizuku".to_string()];
    assert_eq!(sim.ver().escrituras, hecho);
    assert_eq!(sim.ver().abiertas, ["com.renueva.aligerar/.MainActivity"]);

    // Tras reiniciar el celular solo hay que volver a encender Shizuku.
    sim.ver().shizuku = false;
    s.llevar_al_celular(&mut |_, _, _| {}).unwrap();
    assert_eq!(sim.ver().escrituras[3..], ["shizuku"]);
    s.llevar_al_celular(&mut |_, _, _| {}).unwrap();
    assert_eq!(sim.ver().escrituras.len(), 4, "si ya funciona, no se toca");
}

#[test]
fn actualiza_la_version_vieja() {
    let (sim, s, _dir) = abrir(Escenario::Normal);
    s.llevar_al_celular(&mut |_, _, _| {}).unwrap();
    sim.ver().moviles.get_mut(ALIGERAR).unwrap().0 = 1;
    assert_eq!(s.puente().unwrap().apps[1].situacion, Situacion::Vieja);
    s.llevar_al_celular(&mut |_, _, _| {}).unwrap();
    assert_eq!(sim.ver().escrituras.last().unwrap(), &format!("install {ALIGERAR}"));
}

#[test]
fn un_archivo_danado_no_llega_al_celular() {
    let (sim, s, _dir) = abrir(Escenario::DescargaDanada);
    let e = s.llevar_al_celular(&mut |_, _, _| {}).unwrap_err().to_string();
    assert!(e.contains("dañado"), "{e}");
    assert!(sim.ver().escrituras.is_empty());
}

#[test]
fn no_enciende_un_shizuku_desconocido() {
    let (sim, s, _dir) = abrir(Escenario::Normal);
    sim.ver().moviles.insert(SHIZUKU.into(), (9999, "0".repeat(64)));
    let e = s.llevar_al_celular(&mut |_, _, _| {}).unwrap_err().to_string();
    assert!(e.contains("no es el oficial"), "{e}");
    assert!(!sim.ver().shizuku);
}

#[test]
fn respeta_un_android_viejo_y_un_rechazo() {
    let (sim, s, _dir) = abrir(Escenario::Normal);
    sim.ver().sdk = 25;
    assert!(!s.puente().unwrap().sirve);
    assert!(s.llevar_al_celular(&mut |_, _, _| {}).is_err());
    sim.ver().sdk = 31;
    sim.ver().rechazo = Some("Failure [INSTALL_FAILED_USER_RESTRICTED: Install canceled by user]");
    let e = s.llevar_al_celular(&mut |_, _, _| {}).unwrap_err().to_string();
    assert!(e.contains("Instalar vía USB"), "{e}");
    assert!(sim.ver().escrituras.is_empty());
}
