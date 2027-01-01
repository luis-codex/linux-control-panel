//! El modo claro u oscuro del sistema, que siguen todas las aplicaciones.

use super::shared::service::{Changed, ServiceError, Watch};
use super::theme::Appearance;

pub trait ColorSchemePort: Send + Sync {
    fn read(&self) -> Result<Appearance, ServiceError>;
    fn set(&self, appearance: Appearance) -> Result<(), ServiceError>;
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}
