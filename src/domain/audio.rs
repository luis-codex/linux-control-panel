//! Por dónde sale y por dónde entra el sonido: los dispositivos de audio y cuál se usa.

use super::detail::{self, Glyph, Row, Section};
use super::shared::service::ServiceError;

#[cfg(test)]
mod tests;

/// Hacia dónde va el sonido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Output,
    Input,
}

impl Flow {
    /// Cómo empieza el identificador de sus renglones: una salida y una entrada pueden llamarse
    /// igual.
    const fn prefix(self) -> &'static str {
        match self {
            Self::Output => "out:",
            Self::Input => "in:",
        }
    }

    /// De qué renglón es `id`: su sentido y el nombre del dispositivo.
    pub fn of_row(id: &str) -> Option<(Self, &str)> {
        [Self::Output, Self::Input]
            .into_iter()
            .find_map(|flow| Some((flow, id.strip_prefix(flow.prefix())?)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioKind {
    Speaker,
    Headphones,
    /// Una pantalla o un televisor, por HDMI o DisplayPort.
    Display,
    Microphone,
}

impl AudioKind {
    /// La clase de un dispositivo por el tipo de su puerto en uso (`Headphones`, `HDMI`,
    /// `Mic`…) y, si no lo dice, por su sentido.
    pub fn from_port(port: Option<&str>, flow: Flow) -> Self {
        match (port, flow) {
            (Some("Headphones" | "Headset"), _) => Self::Headphones,
            (Some("HDMI"), _) => Self::Display,
            (_, Flow::Input) => Self::Microphone,
            (_, Flow::Output) => Self::Speaker,
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::Speaker => Glyph::Speaker,
            Self::Headphones => Glyph::Headphones,
            Self::Display => Glyph::Display,
            Self::Microphone => Glyph::Microphone,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDevice {
    /// Su nombre para el sistema: con él se elige.
    pub name: String,
    /// Su nombre para las personas.
    pub label: String,
    pub kind: AudioKind,
    /// Es el que se usa.
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Routes {
    pub outputs: Vec<AudioDevice>,
    pub inputs: Vec<AudioDevice>,
}

impl Routes {
    /// La salida que se usa, si se sabe cuál es.
    pub fn output(&self) -> Option<&AudioDevice> {
        self.outputs.iter().find(|device| device.selected)
    }

    /// Como si ya se hubiera elegido `name` para `flow`: es lo que se enseña mientras el sistema
    /// lo hace.
    pub fn selecting(mut self, flow: Flow, name: &str) -> Self {
        let devices = match flow {
            Flow::Output => &mut self.outputs,
            Flow::Input => &mut self.inputs,
        };
        if devices.iter().any(|device| device.name == name) {
            for device in devices {
                device.selected = device.name == name;
            }
        }
        self
    }
}

/// Las salidas y las entradas en renglones.
pub fn sections(routes: &Routes) -> Vec<Section> {
    let rows = |devices: &[AudioDevice], flow: Flow| -> Vec<Row> {
        devices
            .iter()
            .map(|device| Row {
                id: format!("{}{}", flow.prefix(), device.name),
                glyph: device.kind.glyph(),
                title: device.label.clone(),
                note: None,
                lit: device.selected,
                locked: false,
            })
            .collect()
    };
    detail::sections([
        ("Salida", rows(&routes.outputs, Flow::Output)),
        ("Entrada", rows(&routes.inputs, Flow::Input)),
    ])
}

pub trait RoutesPort: Send + Sync {
    fn read(&self) -> Result<Routes, ServiceError>;
    /// Usa el dispositivo `name` para `flow`.
    fn select(&self, flow: Flow, name: &str) -> Result<(), ServiceError>;
}
