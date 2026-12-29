#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use renueva_core::catalogo::{Compatibilidad, EntradaRecovery, Modelo, Oficial};
use renueva_core::dispositivo::Modo;
use renueva_core::drivers::Diagnostico;
use renueva_core::herramientas::{self, Reales, SinConexion};
use renueva_core::ligero::{Analisis, Informe};
use renueva_core::propio::Examen;
use renueva_core::puente::Puente;
use renueva_core::salud::{Pantalla, Salud};
use renueva_core::sesion::{Consulta, Deteccion, Elegido, EstadoDesbloqueo, FinInstalacion, PruebaApp, Revision, Sesion};
use renueva_core::simulador::{zip_propio, Escenario, Simulador};
use renueva_core::sistemas::Busqueda;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

type Respuesta<T> = Result<T, String>;

#[derive(Default)]
struct App {
    sesion: Mutex<Option<Arc<Sesion>>>,
    simulador: Mutex<Option<Simulador>>,
    guia: Mutex<Option<String>>,
    /// Páginas de los sistemas encontrados, por identificador.
    guias: Mutex<HashMap<String, String>>,
    /// Archivo que eligió la persona en la ventana de Windows.
    propio: Mutex<Option<PathBuf>>,
}

fn guardar<T>(m: &Mutex<T>, v: T) {
    *m.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

fn copia<T: Clone>(m: &Mutex<T>) -> T {
    m.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[derive(Clone, Serialize)]
struct Avance {
    texto: String,
    hecho: u64,
    total: u64,
}

fn avisar(app: &AppHandle) -> impl FnMut(&str, u64, u64) + '_ {
    move |texto, hecho, total| {
        // Si la ventana se cerró no hay a quién avisar; el trabajo debe seguir igual.
        let _ = app.emit("progreso", Avance { texto: texto.into(), hecho, total });
    }
}

/// Ejecuta fuera del hilo de la interfaz: estas órdenes pueden tardar minutos.
async fn con<T, F>(app: AppHandle, f: F) -> Respuesta<T>
where
    T: Send + 'static,
    F: FnOnce(&Sesion, &AppHandle) -> renueva_core::Result<T> + Send + 'static,
{
    let s = copia(&app.state::<App>().sesion).ok_or("Primero elige cómo empezar.")?;
    tauri::async_runtime::spawn_blocking(move || f(&s, &app))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn datos(app: &AppHandle) -> Respuesta<PathBuf> {
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

/// Abre la sesión. Devuelve `false` si faltan las herramientas de Google.
#[tauri::command]
async fn iniciar(app: AppHandle, simulacion: Option<Escenario>) -> Respuesta<bool> {
    let base = datos(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let estado = app.state::<App>();
        let error = |e: renueva_core::Error| e.to_string();
        guardar(&estado.guia, None);
        guardar(&estado.guias, HashMap::new());
        guardar(&estado.propio, None);
        if let Some(e) = simulacion {
            let carpeta = base.join("simulacion");
            if carpeta.is_dir() {
                std::fs::remove_dir_all(&carpeta).map_err(|e| e.to_string())?;
            }
            let sim = Simulador::nuevo(e, Duration::from_millis(60));
            let s = Sesion::nueva(Box::new(sim.clone()), Box::new(sim.clone()), carpeta, Duration::from_millis(200)).map_err(error)?;
            guardar(&estado.sesion, Some(Arc::new(s)));
            guardar(&estado.simulador, Some(sim));
            return Ok(true);
        }
        guardar(&estado.simulador, None);
        let Some(h) = Reales::en(&base.join("platform-tools")) else {
            // Sin adb ni fastboot todavía: dejamos una sesión solo para buscar modelos en la
            // wiki (no habla con ningún celular) y avisamos que faltan las herramientas.
            let s = Sesion::nueva(Box::new(SinConexion), Box::new(Oficial), base.join("celular"), Duration::from_secs(1)).map_err(error)?;
            guardar(&estado.sesion, Some(Arc::new(s)));
            return Ok(false);
        };
        h.iniciar_servidor().map_err(error)?;
        let s = Sesion::nueva(Box::new(h), Box::new(Oficial), base.join("celular"), Duration::from_secs(1)).map_err(error)?;
        guardar(&estado.sesion, Some(Arc::new(s)));
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn instalar_herramientas(app: AppHandle) -> Respuesta<()> {
    let base = datos(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut a = avisar(&app);
        herramientas::instalar(&base, &mut |h, t| {
            a("Descargando", h, t);
            true
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn detectar(app: AppHandle) -> Respuesta<Deteccion> {
    con(app, |s, _| s.detectar()).await
}

/// Busca modelos en la wiki por lo que escriba la persona, sin conectar el celular.
#[tauri::command]
async fn buscar_modelo(app: AppHandle, consulta: String) -> Respuesta<Vec<Modelo>> {
    con(app, move |s, _| s.buscar_modelo(&consulta)).await
}

/// Compatibilidad y otros sistemas de un modelo elegido de la búsqueda.
#[tauri::command]
async fn consultar_modelo(app: AppHandle, codigo: String) -> Respuesta<Consulta> {
    let c = con(app.clone(), move |s, _| s.consultar_modelo(&codigo)).await?;
    let estado = app.state::<App>();
    guardar(&estado.guia, c.compat.guia.clone());
    let guias = c.sistemas.opciones.iter().filter_map(|o| Some((o.id.clone(), o.guia.clone()?))).collect();
    guardar(&estado.guias, guias);
    Ok(c)
}

#[tauri::command]
async fn compatibilidad(app: AppHandle) -> Respuesta<Compatibilidad> {
    let c = con(app.clone(), |s, _| s.compatibilidad()).await?;
    guardar(&app.state::<App>().guia, c.guia.clone());
    Ok(c)
}

#[tauri::command]
async fn sistemas(app: AppHandle) -> Respuesta<Busqueda> {
    let b = con(app.clone(), |s, _| s.sistemas()).await?;
    let guias = b.opciones.iter().filter_map(|o| Some((o.id.clone(), o.guia.clone()?))).collect();
    guardar(&app.state::<App>().guias, guias);
    Ok(b)
}

#[tauri::command]
async fn elegido(app: AppHandle) -> Respuesta<Elegido> {
    con(app, |s, _| s.elegido()).await
}

#[tauri::command]
async fn elegir_sistema(app: AppHandle, id: String) -> Respuesta<Elegido> {
    con(app, move |s, _| s.elegir_sistema(&id)).await
}

#[derive(Serialize)]
struct Propio {
    nombre: String,
    bytes: u64,
    examen: Examen,
    /// Suma que venía en un archivo al lado del ZIP, si la hay.
    suma: Option<String>,
}

/// Abre la ventana de Windows para elegir un ZIP. La ruta se queda aquí: la interfaz no puede
/// pedir que se lea un archivo cualquiera. En simulación se usa un ZIP de mentira.
#[tauri::command]
async fn elegir_archivo(app: AppHandle, ventana: tauri::WebviewWindow) -> Respuesta<Option<Propio>> {
    let simulado = copia(&app.state::<App>().simulador).is_some();
    let base = datos(&app)?.join("simulacion");
    con(app, move |s, a| {
        let ruta = if simulado {
            let ruta = base.join("MiSistema-sargo.zip");
            std::fs::write(&ruta, zip_propio("sargo", &["boot", "system", "vendor"]))?;
            std::fs::write(base.join("MiSistema-sargo.zip.sha256sum"), renueva_core::sesion::suma(&ruta)?)?;
            Some(ruta)
        } else {
            rfd::FileDialog::new().set_parent(&ventana).set_title("Elige el ZIP del sistema").add_filter("Sistema en ZIP", &["zip"]).pick_file()
        };
        let Some(ruta) = ruta else { return Ok(None) };
        let examen = s.examinar_propio(&ruta)?;
        let suma = ["sha256sum", "sha256"].iter().find_map(|e| {
            let mut n = ruta.clone().into_os_string();
            n.push(format!(".{e}"));
            let n = PathBuf::from(n);
            let corto = std::fs::metadata(&n).is_ok_and(|m| m.len() < 4096);
            corto.then(|| std::fs::read_to_string(n).ok()).flatten().and_then(|t| renueva_core::propio::leer_suma(&t))
        });
        let p = Propio {
            nombre: ruta.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            bytes: std::fs::metadata(&ruta)?.len(),
            examen,
            suma,
        };
        guardar(&a.state::<App>().propio, Some(ruta));
        Ok(Some(p))
    })
    .await
}

#[tauri::command]
async fn usar_propio(app: AppHandle, suma: String) -> Respuesta<Elegido> {
    let ruta = copia(&app.state::<App>().propio).ok_or("Primero elige el archivo.")?;
    con(app, move |s, a| s.usar_propio(&ruta, &suma, &mut avisar(a))).await
}

#[tauri::command]
async fn revisar(app: AppHandle) -> Respuesta<Vec<Revision>> {
    con(app, |s, _| s.revisar()).await
}

#[tauri::command]
async fn confirmar(app: AppHandle, id: String, valor: bool) -> Respuesta<()> {
    con(app, move |s, _| s.confirmar(&id, valor)).await
}

#[tauri::command]
async fn elegir_modelo(app: AppHandle, modelo: String) -> Respuesta<()> {
    con(app, move |s, _| s.elegir_modelo(&modelo)).await
}

#[derive(Serialize)]
struct Respaldo {
    carpeta: String,
    copiadas: Vec<String>,
}

#[tauri::command]
async fn respaldar(app: AppHandle) -> Respuesta<Respaldo> {
    let simulado = copia(&app.state::<App>().simulador).is_some();
    let base = if simulado { datos(&app)?.join("simulacion") } else { app.path().document_dir().map_err(|e| e.to_string())?.join("Renueva") };
    let segundos = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    let destino = base.join(format!("respaldo-{segundos}"));
    con(app, move |s, a| {
        let copiadas = s.respaldar(&destino, &mut avisar(a))?;
        Ok(Respaldo { carpeta: destino.display().to_string(), copiadas })
    })
    .await
}

#[tauri::command]
async fn descargar(app: AppHandle) -> Respuesta<()> {
    con(app, |s, a| s.descargar(&mut avisar(a))).await
}

#[tauri::command]
fn cancelar(estado: State<App>) {
    if let Some(s) = copia(&estado.sesion) {
        s.cancelar_descarga();
    }
}

#[tauri::command]
async fn desbloquear(app: AppHandle, frase: String) -> Respuesta<EstadoDesbloqueo> {
    con(app, move |s, _| s.desbloquear(&frase)).await
}

#[tauri::command]
async fn verificar_desbloqueo(app: AppHandle) -> Respuesta<EstadoDesbloqueo> {
    con(app, |s, _| s.verificar_desbloqueo()).await
}

#[tauri::command]
async fn preparar_recovery(app: AppHandle, frase: String) -> Respuesta<EntradaRecovery> {
    con(app, move |s, a| s.preparar_recovery(&frase, &mut avisar(a))).await
}

#[tauri::command]
async fn modo_actual(app: AppHandle) -> Respuesta<Option<Modo>> {
    con(app, |s, _| s.modo_actual()).await
}

#[tauri::command]
async fn instalar_sistema(app: AppHandle) -> Respuesta<FinInstalacion> {
    con(app, |s, a| s.instalar_sistema(&mut avisar(a))).await
}

#[tauri::command]
async fn terminar(app: AppHandle) -> Respuesta<()> {
    con(app, |s, _| s.terminar()).await
}

#[tauri::command]
async fn analizar(app: AppHandle) -> Respuesta<Analisis> {
    con(app, |s, _| s.analizar()).await
}

#[tauri::command]
async fn aligerar(app: AppHandle, paquetes: Vec<String>, sin_uso: Vec<String>, animaciones: bool, caches: bool, optimizar: bool) -> Respuesta<Informe> {
    con(app, move |s, a| s.aligerar(&paquetes, &sin_uso, animaciones, caches, optimizar, &mut avisar(a))).await
}

#[tauri::command]
async fn deshacer(app: AppHandle) -> Respuesta<Informe> {
    con(app, |s, a| s.deshacer(&mut avisar(a))).await
}

#[tauri::command]
async fn exportar_respaldo(app: AppHandle) -> Respuesta<String> {
    let simulado = copia(&app.state::<App>().simulador).is_some();
    let base = if simulado {
        datos(&app)?.join("simulacion")
    } else {
        app.path().document_dir().map_err(|e| e.to_string())?.join("Renueva")
    };
    con(app, move |s, _| s.exportar_respaldo(&base).map(|p| p.display().to_string())).await
}

#[tauri::command]
async fn probar_optimizacion(app: AppHandle) -> Respuesta<Vec<PruebaApp>> {
    con(app, |s, a| s.probar_optimizacion(&mut avisar(a))).await
}

#[tauri::command]
async fn revisar_salud(app: AppHandle) -> Respuesta<Salud> {
    con(app, |s, _| s.revisar_salud()).await
}

/// Abre una pantalla de ajustes en el celular; el motor comprueba que la app exista.
#[tauri::command]
async fn abrir_ajuste(app: AppHandle, pantalla: Pantalla, paquete: Option<String>) -> Respuesta<()> {
    con(app, move |s, _| s.abrir_ajuste(pantalla, paquete.as_deref())).await
}

/// Qué falta para usar Renueva en el celular sin computador. Solo lee.
#[tauri::command]
async fn puente(app: AppHandle) -> Respuesta<Puente> {
    con(app, |s, _| s.puente()).await
}

#[tauri::command]
async fn llevar_al_celular(app: AppHandle) -> Respuesta<Puente> {
    con(app, |s, a| s.llevar_al_celular(&mut avisar(a))).await
}

/// Solo en simulación: hace lo que la persona haría en el celular.
#[tauri::command]
fn tocar(estado: State<App>) -> Respuesta<&'static str> {
    copia(&estado.simulador).map(|s| s.tocar()).ok_or_else(|| "Esto solo existe en la simulación.".into())
}

/// La interfaz pide enlaces por nombre; nunca puede abrir una dirección cualquiera.
#[tauri::command]
fn abrir_enlace(estado: State<App>, cual: &str) -> Respuesta<()> {
    let guia = copia(&estado.guia);
    let guias = copia(&estado.guias);
    let url = match cual {
        "licencia" => "https://developer.android.com/studio/terms",
        "controladores" => "https://developer.android.com/studio/run/oem-usb",
        "motorola" => "https://motorola-global-portal.custhelp.com/app/standalone/bootloader/unlock-your-device-a",
        "xiaomi" => "https://en.miui.com/unlock/download_en.html",
        "zadig" => "https://zadig.akeo.ie/",
        "guia" => guia.as_deref().ok_or("No hay una guía para este modelo.")?,
        _ => cual.strip_prefix("sistema-").and_then(|id| guias.get(id)).ok_or("Enlace desconocido.")?,
    };
    open::that(url).map_err(|e| e.to_string())
}

#[tauri::command]
async fn diagnostico_usb(app: AppHandle) -> Respuesta<Diagnostico> {
    con(app, |s, _| s.diagnostico_usb()).await
}

/// Abre el Administrador de dispositivos de Windows; solo muestra, no cambia nada.
#[tauri::command]
fn abrir_administrador() -> Respuesta<()> {
    open::that("devmgmt.msc").map_err(|e| e.to_string())
}

fn main() {
    let r = tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            iniciar, instalar_herramientas, detectar, buscar_modelo, consultar_modelo, compatibilidad, revisar, confirmar, elegir_modelo, respaldar,
            descargar, cancelar, desbloquear, verificar_desbloqueo, preparar_recovery, modo_actual, instalar_sistema,
            sistemas, elegido, elegir_sistema, elegir_archivo, usar_propio, terminar, analizar, aligerar, deshacer, exportar_respaldo, probar_optimizacion, revisar_salud, abrir_ajuste, puente, llevar_al_celular, diagnostico_usb, abrir_administrador, tocar, abrir_enlace
        ])
        .run(tauri::generate_context!());
    if let Err(e) = r {
        eprintln!("No se pudo abrir Renueva: {e}");
        std::process::exit(1);
    }
}
