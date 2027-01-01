//! El escritorio: qué ventana está en primer plano, qué fondo hay y cómo se lanza un programa.

use std::sync::Arc;

use image::RgbImage;

use super::shared::service::{Changed, ServiceError, Watch};

pub trait DesktopPort: Send + Sync {
    /// Clase de la ventana en primer plano. `None`: no hay ninguna.
    fn active_window(&self) -> Result<Option<String>, ServiceError>;
    /// El fondo de pantalla. Mientras no cambie devuelve la misma imagen (`Arc::ptr_eq`).
    fn wallpaper(&self) -> Result<Option<Arc<RgbImage>>, ServiceError>;
    /// Lanza un programa fuera de este proceso; con `in_terminal`, dentro de un terminal.
    fn launch(&self, command: &[String], in_terminal: bool) -> Result<(), ServiceError>;
    /// Avisa cuando cambia la ventana en primer plano.
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}
