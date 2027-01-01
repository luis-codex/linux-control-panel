//! Wi-Fi y Bluetooth: radios que se encienden y se apagan, y que pueden estar enlazadas a algo.

use super::shared::service::{Changed, ServiceError, Watch};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Radio {
    /// El equipo no la tiene, o no se pudo consultar.
    #[default]
    Unavailable,
    Off,
    /// Encendida. `link` es la red o el dispositivo al que está conectada, si lo hay.
    On {
        link: Option<String>,
    },
}

impl Radio {
    pub fn is_on(&self) -> bool {
        matches!(self, Self::On { .. })
    }

    pub fn is_available(&self) -> bool {
        !matches!(self, Self::Unavailable)
    }

    /// Cómo queda justo después de pedir el cambio, antes de que el sistema conteste.
    pub fn switched(&self) -> Self {
        match self {
            Self::Unavailable => Self::Unavailable,
            Self::Off => Self::On { link: None },
            Self::On { .. } => Self::Off,
        }
    }
}

pub trait RadioPort: Send + Sync {
    fn read(&self) -> Result<Radio, ServiceError>;
    fn set_enabled(&self, enabled: bool) -> Result<(), ServiceError>;
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}
