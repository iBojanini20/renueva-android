//! Descargas por HTTPS con reanudación.

use crate::error::{Error, Result};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .user_agent(concat!("renueva/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn error(e: ureq::Error) -> Error {
    match e {
        ureq::Error::Status(c, _) => Error::Red(format!("el servidor respondió con el código {c}")),
        ureq::Error::Transport(t) => Error::Red(t.to_string()),
    }
}

/// Texto de una página, o `None` si no existe (404). Distinguirlo de un fallo de red
/// evita decir «no compatible» cuando solo no hay internet.
pub fn texto_opcional(url: &str) -> Result<Option<String>> {
    let mut ultimo = None;
    for intento in 0..3 {
        match agente().get(url).call() {
            Ok(r) => return r.into_string().map(Some).map_err(|e| Error::Red(e.to_string())),
            Err(ureq::Error::Status(404, _)) => return Ok(None),
            Err(e) => ultimo = Some(error(e)),
        }
        std::thread::sleep(Duration::from_millis(500 << intento));
    }
    Err(ultimo.unwrap_or_else(|| Error::Red("sin respuesta".into())))
}

/// Tamaño que anuncia el servidor, sin bajar el archivo.
pub fn tamano(url: &str) -> Result<u64> {
    let r = agente().head(url).call().map_err(error)?;
    r.header("Content-Length")
        .and_then(|l| l.parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| Error::Red("el servidor no informó el tamaño del archivo".into()))
}

pub fn texto(url: &str) -> Result<String> {
    texto_opcional(url)?.ok_or_else(|| Error::Red("la página no existe".into()))
}

/// Descodifica una cadena de URL: `+` pasa a espacio y `%XX` al byte que representa.
/// Pensada para texto UTF-8 (el índice de modelos de la wiki llega así).
pub fn descodificar_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut salida: Vec<u8> = Vec::with_capacity(b.len());
    let hex = |c: u8| (c as char).to_digit(16);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                salida.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(a), Some(c)) => {
                    salida.push((a * 16 + c) as u8);
                    i += 3;
                }
                _ => {
                    salida.push(b'%');
                    i += 1;
                }
            },
            c => {
                salida.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&salida).into_owned()
}

/// Un nombre de archivo simple, sin rutas.
pub fn nombre_seguro(n: &str) -> bool {
    !n.is_empty()
        && !n.starts_with('.')
        && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

pub fn parcial(destino: &Path) -> PathBuf {
    let mut n = destino.as_os_str().to_owned();
    n.push(".parcial");
    n.into()
}

/// Baja `url` a `destino`, continuando una descarga anterior si quedó a medias.
/// No comprueba el contenido: eso lo hace quien llama, con la suma oficial.
pub fn bajar(url: &str, destino: &Path, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
    let temporal = parcial(destino);
    let mut fallos = 0;
    loop {
        let previo = std::fs::metadata(&temporal).map(|m| m.len()).unwrap_or(0);
        if previo == total {
            break;
        }
        if previo > total {
            std::fs::remove_file(&temporal)?;
            continue;
        }
        match continuar(url, &temporal, previo, total, progreso) {
            Ok(()) => {}
            Err(e @ (Error::Archivo(_) | Error::Cancelado)) => return Err(e),
            Err(e) => {
                // Si hubo avance, la conexión solo es inestable: no cuenta como fallo.
                let ahora = std::fs::metadata(&temporal).map(|m| m.len()).unwrap_or(0);
                fallos = if ahora > previo { 0 } else { fallos + 1 };
                if fallos >= 4 {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
    std::fs::rename(&temporal, destino)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descodifica_una_cadena_de_url() {
        assert_eq!(descodificar_url("Pixel+3a"), "Pixel 3a");
        assert_eq!(descodificar_url("%7B%22a%22%3A1%7D"), "{\"a\":1}");
        // Un `%` suelto al final se queda tal cual, sin romper.
        assert_eq!(descodificar_url("100%"), "100%");
        assert_eq!(descodificar_url("a%2"), "a%2");
    }
}

fn continuar(url: &str, temporal: &Path, previo: u64, total: u64, progreso: &mut dyn FnMut(u64, u64) -> bool) -> Result<()> {
    let mut pedido = agente().get(url);
    if previo > 0 {
        pedido = pedido.set("Range", &format!("bytes={previo}-"));
    }
    let r = pedido.call().map_err(error)?;
    let sigue = previo > 0 && r.status() == 206;
    let mut f = OpenOptions::new().create(true).write(true).append(sigue).truncate(!sigue).open(temporal)?;
    let mut hecho = if sigue { previo } else { 0 };
    let mut cuerpo = r.into_reader();
    let mut bloque = vec![0u8; 256 * 1024];
    loop {
        let n = cuerpo.read(&mut bloque).map_err(|e| Error::Red(e.to_string()))?;
        if n == 0 {
            break;
        }
        hecho += n as u64;
        if hecho > total {
            return Err(Error::Formato("el archivo es más grande de lo anunciado".into()));
        }
        f.write_all(&bloque[..n])?;
        if !progreso(hecho, total) {
            return Err(Error::Cancelado);
        }
    }
    f.sync_all()?;
    if hecho < total {
        return Err(Error::Red("la descarga se cortó".into()));
    }
    Ok(())
}
