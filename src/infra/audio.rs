//! Por dónde sale y entra el sonido, por PipeWire: `pactl` lista los dispositivos y elige cuál
//! se usa.

use serde::Deserialize;

use crate::domain::audio::{AudioDevice, AudioKind, Flow, Routes, RoutesPort};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

/// Letras de una respuesta que se enseñan cuando no se entiende.
const SHOWN: usize = 60;

pub struct PactlRoutes;

impl RoutesPort for PactlRoutes {
    fn read(&self) -> Result<Routes, ServiceError> {
        let ask = |what: &[&str]| -> Result<String, ServiceError> {
            process::run("pactl", &[&["--format=json"], what].concat())
        };
        let info = ask(&["info"])?;
        let sinks = ask(&["list", "sinks"])?;
        let sources = ask(&["list", "sources"])?;
        parse(&info, &sinks, &sources).ok_or_else(|| ServiceError::Unreadable {
            command: "pactl --format=json list".to_string(),
            text: sinks.chars().take(SHOWN).collect(),
        })
    }

    fn select(&self, flow: Flow, name: &str) -> Result<(), ServiceError> {
        let order = match flow {
            Flow::Output => "set-default-sink",
            Flow::Input => "set-default-source",
        };
        // Un nombre que empiece por guion se leería como una opción de `pactl`.
        if name.is_empty() || name.starts_with('-') {
            return Err(ServiceError::Failed {
                command: format!("pactl {order}"),
                detail: "nombre de dispositivo no admitido".to_string(),
            });
        }
        process::run("pactl", &[order, name]).map(drop)
    }
}

#[derive(Deserialize)]
struct RawInfo {
    default_sink_name: Option<String>,
    default_source_name: Option<String>,
}

#[derive(Deserialize)]
struct RawDevice {
    name: String,
    description: Option<String>,
    active_port: Option<String>,
    #[serde(default)]
    ports: Vec<RawPort>,
    #[serde(default)]
    properties: RawProperties,
}

#[derive(Deserialize)]
struct RawPort {
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawProperties {
    #[serde(rename = "device.class")]
    class: Option<String>,
}

impl RawDevice {
    /// Lo que suena por una salida también se ofrece como entrada, para grabarlo: no es un
    /// micrófono y no se enseña.
    fn is_monitor(&self) -> bool {
        self.properties.class.as_deref() == Some("monitor") || self.name.ends_with(".monitor")
    }

    fn into_device(self, flow: Flow, default: Option<&str>) -> AudioDevice {
        let port = self
            .ports
            .iter()
            .find(|port| Some(&port.name) == self.active_port.as_ref())
            .and_then(|port| port.kind.as_deref());
        AudioDevice {
            kind: AudioKind::from_port(port, flow),
            selected: default == Some(self.name.as_str()),
            label: self
                .description
                .filter(|label| !label.trim().is_empty())
                .unwrap_or_else(|| self.name.clone()),
            name: self.name,
        }
    }
}

/// Las salidas y las entradas de lo que contesta `pactl`. `None`: no es lo que contesta.
fn parse(info: &str, sinks: &str, sources: &str) -> Option<Routes> {
    let info: RawInfo = serde_json::from_str(info).ok()?;
    let sinks: Vec<RawDevice> = serde_json::from_str(sinks).ok()?;
    let sources: Vec<RawDevice> = serde_json::from_str(sources).ok()?;
    let devices = |raw: Vec<RawDevice>, flow: Flow, default: Option<&str>| {
        raw.into_iter()
            .filter(|device| !device.is_monitor())
            .map(|device| device.into_device(flow, default))
            .collect()
    };
    Some(Routes {
        outputs: devices(sinks, Flow::Output, info.default_sink_name.as_deref()),
        inputs: devices(sources, Flow::Input, info.default_source_name.as_deref()),
    })
}
