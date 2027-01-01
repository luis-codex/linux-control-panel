//! Apagar y reiniciar el equipo.

use std::time::Duration;

use super::shared::service::ServiceError;

/// Lo que dura armada una orden a la espera de su segunda pulsación.
pub const ARMED_FOR: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    Restart,
    ShutDown,
}

impl PowerAction {
    pub const ALL: [Self; 2] = [Self::Restart, Self::ShutDown];

    pub fn label(self) -> &'static str {
        match self {
            Self::Restart => "Reiniciar…",
            Self::ShutDown => "Apagar…",
        }
    }

    /// Lo que dice su renglón mientras espera la segunda pulsación.
    pub fn confirmation(self) -> &'static str {
        match self {
            Self::Restart => "Pulsa otra vez para reiniciar",
            Self::ShutDown => "Pulsa otra vez para apagar",
        }
    }

    /// Nombre para los tests y los scripts.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Restart => "restart",
            Self::ShutDown => "shut-down",
        }
    }
}

pub trait PowerPort: Send + Sync {
    /// Lo hace ya, sin preguntar: quien llama ya pidió la confirmación.
    fn run(&self, action: PowerAction) -> Result<(), ServiceError>;
}
