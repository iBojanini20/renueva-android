use renueva_core::sesion::Sesion;
use renueva_core::simulador::{Escenario, Simulador, PROTEGIDA, TRABAJAN};
use std::time::Duration;

fn abrir(sim: &Simulador, dir: &std::path::Path) -> Sesion {
    Sesion::nueva(Box::new(sim.clone()), Box::new(sim.clone()), dir.to_path_buf(), Duration::ZERO).unwrap()
}

fn lista(p: &[&str]) -> Vec<String> {
    p.iter().map(|x| x.to_string()).collect()
}

#[test]
fn aligerar_y_deshacer_deja_todo_igual() {
    let sim = Simulador::nuevo(Escenario::Samsung, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    let foto = |s: &Simulador| {
        let c = s.ver();
        (c.activas.clone(), c.desactivadas.clone(), c.ajustes.clone())
    };
    let antes = foto(&sim);
    let a = s.analizar().unwrap();
    assert!(a.apps.iter().all(|x| !x.paquete.contains("systemui") && !x.paquete.contains("dialer")));
    assert_eq!(a.por_deshacer, 0);

    let i = s.aligerar(&lista(&["com.facebook.system", PROTEGIDA, "com.google.android.videos"]), &[], true, true, true, &mut |_, _, _| {}).unwrap();
    assert_eq!(i.fallidas, ["Bixby"]);
    assert_eq!(i.hechas.len(), 4);
    assert!(i.liberado > 1_000_000_000);
    let opt = sim.ver().optimizadas.clone();
    assert!(opt.contains("com.android.systemui") && opt.contains("com.samsung.android.dialer"), "optimiza el núcleo que se queda");
    assert!(!opt.contains("com.facebook.system"), "no re-trabaja las que desactivó");
    assert!(!opt.contains("com.microsoft.skydrive"), "solo el núcleo del sistema, no cualquier app");
    assert!(i.hechas.iter().any(|x| x.starts_with("Aplicaciones optimizadas")));
    // Repetir no debe perder los valores originales de las animaciones.
    s.aligerar(&[], &[], true, false, false, &mut |_, _, _| {}).unwrap();
    assert!(s.analizar().unwrap().animaciones_rapidas);
    drop(s);

    // Se deshace incluso después de cerrar la app.
    let s = abrir(&sim, dir.path());
    s.detectar().unwrap();
    assert_eq!(s.analizar().unwrap().por_deshacer, 2);
    assert!(s.deshacer(&mut |_, _, _| {}).unwrap().fallidas.is_empty());
    assert_eq!(foto(&sim), antes, "incluye lo que ya estaba desactivado antes");
    assert_eq!(s.analizar().unwrap().por_deshacer, 0);
    assert!(sim.ver().escrituras.is_empty(), "nunca se escribe en el sistema");
}

#[test]
fn solo_se_acepta_la_lista_segura() {
    let sim = Simulador::nuevo(Escenario::SinSistema, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    for malo in ["com.android.systemui", "com.facebook.system; reboot"] {
        assert!(s.aligerar(&lista(&["com.facebook.system", malo]), &[], false, false, false, &mut |_, _, _| {}).is_err());
    }
    assert!(sim.ver().activas.contains("com.facebook.system"), "no se aplica nada a medias");
}

#[test]
fn desactiva_las_apps_tuyas_sin_usar() {
    let sim = Simulador::nuevo(Escenario::Samsung, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    let a = s.analizar().unwrap();
    let cods: Vec<&str> = a.sin_uso.iter().map(|x| x.paquete.as_str()).collect();
    assert!(cods.contains(&"com.ejemplo.juego") && cods.contains(&"com.ejemplo.sinregistro"), "{cods:?}");
    assert!(!cods.contains(&"com.ejemplo.banco"), "la reciente no sale");
    assert!(!cods.contains(&"com.teclado.mio"), "el teclado actual nunca sale");
    assert!(!cods.contains(&"com.ejemplo.nueva"), "recién instalada, aunque no tenga registro de uso");
    for p in TRABAJAN {
        assert!(!cods.contains(&p), "{p} trabaja sin abrirse");
    }
    assert!(a.sin_uso.iter().find(|x| x.paquete == "com.ejemplo.juego").unwrap().dias >= 180);
    assert!(!a.sin_uso.iter().find(|x| x.paquete == "com.ejemplo.sinregistro").unwrap().con_registro);

    // Intentar colar las que trabajan se ignora en la revalidación; solo se desactiva el juego.
    let mut pedidas = lista(&["com.ejemplo.juego", "com.teclado.mio"]);
    pedidas.extend(lista(&TRABAJAN));
    let i = s.aligerar(&[], &pedidas, false, false, false, &mut |_, _, _| {}).unwrap();
    assert_eq!(i.hechas, ["Juego"]);
    assert!(i.fallidas.is_empty());
    assert!(sim.ver().desactivadas.contains("com.ejemplo.juego"));
    assert!(sim.ver().activas.contains("com.teclado.mio"), "el teclado nunca se toca");
    assert!(TRABAJAN.iter().all(|p| sim.ver().activas.contains(*p)));
    let a = s.analizar().unwrap();
    assert_eq!(a.por_deshacer, 1);
    assert!(a.sin_uso.iter().all(|x| x.paquete != "com.ejemplo.juego"), "ya desactivada: no se vuelve a ofrecer");

    // Deshacer la reactiva.
    assert!(s.deshacer(&mut |_, _, _| {}).unwrap().fallidas.is_empty());
    assert!(sim.ver().activas.contains("com.ejemplo.juego"));
    assert_eq!(s.analizar().unwrap().por_deshacer, 0);
}

#[test]
fn la_prueba_confirma_la_optimizacion() {
    let sim = Simulador::nuevo(Escenario::Samsung, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    let antes = s.probar_optimizacion(&mut |_, _, _| {}).unwrap();
    assert!(antes.iter().all(|a| !a.optimizada), "el modo de fábrica (speed-profile) no cuenta");
    s.aligerar(&[], &[], false, false, true, &mut |_, _, _| {}).unwrap();
    let r = s.probar_optimizacion(&mut |_, _, _| {}).unwrap();
    assert_eq!(r.iter().map(|a| a.nombre.as_str()).collect::<Vec<_>>(), ["Teléfono"], "solo lo que tiene pantalla");
    assert!(r.iter().all(|a| a.optimizada), "tras optimizar, el núcleo está en modo rápido");
    assert!(r.iter().all(|a| a.ms.unwrap() <= 300), "optimizadas abren rápido en la simulación");
}

#[test]
fn guarda_una_hoja_de_recuperacion_legible() {
    let sim = Simulador::nuevo(Escenario::Samsung, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    s.aligerar(&lista(&["com.facebook.system"]), &[], false, false, false, &mut |_, _, _| {}).unwrap();
    // El .txt junto al registro se escribe solo, con el comando para reactivar.
    let txt = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|x| x == "txt")).unwrap();
    assert!(std::fs::read_to_string(&txt).unwrap().contains("adb shell pm enable --user 0 com.facebook.system"));
    // Y se puede exportar a una carpeta elegida.
    let ruta = s.exportar_respaldo(&dir.path().join("export")).unwrap();
    assert!(ruta.ends_with("respaldo-aligerar.txt"));
    assert!(std::fs::read_to_string(&ruta).unwrap().contains("Instalador de Facebook"));
}

#[test]
fn la_copia_incluye_whatsapp() {
    let sim = Simulador::nuevo(Escenario::Normal, Duration::ZERO);
    let dir = tempfile::tempdir().unwrap();
    let s = abrir(&sim, dir.path());
    sim.tocar();
    s.detectar().unwrap();
    let copiadas = s.respaldar(&dir.path().join("copia"), &mut |_, _, _| {}).unwrap();
    assert_eq!(copiadas, ["DCIM", "Download", "Voice Recorder", "WhatsApp", "Messenger"]);
    assert!(sim.ver().copiadas.iter().any(|r| r == "/sdcard/Android/media/com.whatsapp"));
}
