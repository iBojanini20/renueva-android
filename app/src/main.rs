#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use renueva_core::catalogo::{Compatibilidad, EntradaRecovery, Oficial};
use renueva_core::dispositivo::Modo;
use renueva_core::herramientas::{self, Reales};
use renueva_core::ligero::{Analisis, Informe};
use renueva_core::sesion::{Deteccion, EstadoDesbloqueo, FinInstalacion, Revision, Sesion};
use renueva_core::simulador::{Escenario, Simulador};
use serde::Serialize;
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
            guardar(&estado.sesion, None);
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

#[tauri::command]
async fn compatibilidad(app: AppHandle) -> Respuesta<Compatibilidad> {
    let c = con(app.clone(), |s, _| s.compatibilidad()).await?;
    guardar(&app.state::<App>().guia, c.guia.clone());
    Ok(c)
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
async fn aligerar(app: AppHandle, paquetes: Vec<String>, animaciones: bool, caches: bool) -> Respuesta<Informe> {
    con(app, move |s, a| s.aligerar(&paquetes, animaciones, caches, &mut avisar(a))).await
}

#[tauri::command]
async fn deshacer(app: AppHandle) -> Respuesta<Informe> {
    con(app, |s, a| s.deshacer(&mut avisar(a))).await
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
    let url = match cual {
        "licencia" => "https://developer.android.com/studio/terms",
        "controladores" => "https://developer.android.com/studio/run/oem-usb",
        "motorola" => "https://motorola-global-portal.custhelp.com/app/standalone/bootloader/unlock-your-device-a",
        "xiaomi" => "https://en.miui.com/unlock/download_en.html",
        "guia" => guia.as_deref().ok_or("No hay una guía para este modelo.")?,
        _ => return Err("Enlace desconocido.".into()),
    };
    open::that(url).map_err(|e| e.to_string())
}

fn main() {
    let r = tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            iniciar, instalar_herramientas, detectar, compatibilidad, revisar, confirmar, elegir_modelo, respaldar,
            descargar, cancelar, desbloquear, verificar_desbloqueo, preparar_recovery, modo_actual, instalar_sistema,
            terminar, analizar, aligerar, deshacer, tocar, abrir_enlace
        ])
        .run(tauri::generate_context!());
    if let Err(e) = r {
        eprintln!("No se pudo abrir Renueva: {e}");
        std::process::exit(1);
    }
}
