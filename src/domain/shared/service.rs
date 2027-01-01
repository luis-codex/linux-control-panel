//! Lo que comparten los puertos de los servicios del sistema: su error y la forma de vigilarlos.

use std::sync::Arc;

/// Un servicio del sistema no respondió como se esperaba.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    #[error("falta el programa «{0}»")]
    Missing(String),
    #[error("«{command}» falló: {detail}")]
    Failed { command: String, detail: String },
    #[error("no entiendo la respuesta de «{command}»: {text}")]
    Unreadable { command: String, text: String },
}

/// Aviso de que el estado de un servicio cambió. Quien lo recibe vuelve a leerlo.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// Una vigilancia en marcha: se para al soltarla.
pub struct Watch {
    stop: Option<Box<dyn FnOnce() + Send>>,
}

impl Watch {
    pub fn new(stop: impl FnOnce() + Send + 'static) -> Self {
        Self {
            stop: Some(Box::new(stop)),
        }
    }

    /// Para los servicios que no cambian por su cuenta.
    pub fn idle() -> Self {
        Self { stop: None }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
    }
}
