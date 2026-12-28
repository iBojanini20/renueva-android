//! Motor de Renueva: detectar, comprobar e instalar, sin depender de la interfaz.

pub mod catalogo;
pub mod dispositivo;
pub mod error;
pub mod herramientas;
pub mod ligero;
pub mod red;
pub mod sesion;
pub mod simulador;

pub use error::{Error, Result};
