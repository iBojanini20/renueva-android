use thiserror::Error;

/// Errores pensados para mostrarse tal cual a una persona sin conocimientos técnicos.
#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Aviso(String),
    #[error("No se pudo ejecutar {programa}: {detalle}")]
    Programa { programa: String, detalle: String },
    #[error("{0} tardó demasiado en responder. Revisa el cable y vuelve a intentarlo.")]
    Tiempo(String),
    #[error("Problema de conexión a internet: {0}")]
    Red(String),
    #[error("Problema con un archivo: {0}")]
    Archivo(#[from] std::io::Error),
    #[error("Los datos recibidos no tienen el formato esperado: {0}")]
    Formato(String),
    #[error("Operación cancelada.")]
    Cancelado,
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn aviso<T>(texto: impl Into<String>) -> Result<T> {
    Err(Error::Aviso(texto.into()))
}
