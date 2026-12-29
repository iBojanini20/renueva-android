//! Motor de Renueva: detectar, comprobar e instalar, sin depender de la interfaz.

pub mod botones;
pub mod catalogo;
pub mod dispositivo;
pub mod drivers;
pub mod error;
pub mod herramientas;
pub mod ligero;
pub mod propio;
pub mod puente;
pub mod red;
pub mod salud;
pub mod sesion;
pub mod simulador;
pub mod sistemas;

pub use error::{Error, Result};
