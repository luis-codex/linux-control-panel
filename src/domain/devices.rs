//! Los dispositivos Bluetooth emparejados: cuáles hay, cuáles están conectados y cómo se
//! conectan. Emparejar uno nuevo no se hace aquí.

use super::detail::{self, Glyph, Row, Section, WORKING};
use super::shared::service::ServiceError;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Headphones,
    Speaker,
    Keyboard,
    Mouse,
    Phone,
    Computer,
    Gamepad,
    Other,
}

impl DeviceKind {
    /// La clase que BlueZ da a un dispositivo como nombre de icono (`audio-headset`,
    /// `input-keyboard`…).
    pub fn from_icon(icon: &str) -> Self {
        match icon {
            "audio-headset" | "audio-headphones" => Self::Headphones,
            "audio-card" | "audio-speakers" => Self::Speaker,
            "input-keyboard" => Self::Keyboard,
            "input-mouse" | "input-tablet" => Self::Mouse,
            "input-gaming" => Self::Gamepad,
            "phone" | "modem" => Self::Phone,
            "computer" => Self::Computer,
            _ => Self::Other,
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::Headphones => Glyph::Headphones,
            Self::Speaker => Glyph::Speaker,
            Self::Keyboard => Glyph::Keyboard,
            Self::Mouse => Glyph::Mouse,
            Self::Phone => Glyph::Phone,
            Self::Computer => Glyph::Computer,
            Self::Gamepad => Glyph::Gamepad,
            Self::Other => Glyph::Bluetooth,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Con qué se le pide al sistema: en BlueZ, la ruta de su objeto.
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub connected: bool,
    /// Batería, de 0 a 100, si el dispositivo la cuenta.
    pub battery: Option<u8>,
}

/// Primero los conectados y, dentro de cada grupo, por nombre.
pub fn arrange(mut devices: Vec<Device>) -> Vec<Device> {
    devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    devices
}

/// Los dispositivos en renglones. `busy` es aquel al que se le acaba de pedir algo.
pub fn sections(devices: &[Device], busy: Option<&str>) -> Vec<Section> {
    let rows = devices
        .iter()
        .map(|device| Row {
            id: device.id.clone(),
            glyph: device.kind.glyph(),
            title: device.name.clone(),
            note: if busy == Some(device.id.as_str()) {
                Some(WORKING.to_string())
            } else if device.connected {
                Some(match device.battery {
                    Some(battery) => format!("Conectado · {battery} %"),
                    None => "Conectado".to_string(),
                })
            } else {
                None
            },
            lit: device.connected,
            locked: false,
        })
        .collect();
    detail::sections([("Dispositivos", rows)])
}

pub trait DevicesPort: Send + Sync {
    /// Los dispositivos emparejados, ya ordenados con [`arrange`].
    fn list(&self) -> Result<Vec<Device>, ServiceError>;
    fn connect(&self, id: &str) -> Result<(), ServiceError>;
    fn disconnect(&self, id: &str) -> Result<(), ServiceError>;
}
