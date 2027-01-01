//! Los dispositivos Bluetooth emparejados, por BlueZ: `busctl` habla con él por D-Bus.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::domain::devices::{self, Device, DeviceKind, DevicesPort};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
/// Dónde cuelga BlueZ sus objetos: un dispositivo que no esté ahí no es suyo.
const ROOT: &str = "/org/bluez/";
/// Lo que se espera a que un dispositivo conteste antes de darlo por imposible.
const PATIENCE: &str = "--timeout=25";
/// Letras de la respuesta de BlueZ que se enseñan cuando no se entiende: lleva nombres de
/// dispositivos, que no tienen por qué acabar en un registro.
const SHOWN: usize = 60;

pub struct BluezDevices;

impl DevicesPort for BluezDevices {
    fn list(&self) -> Result<Vec<Device>, ServiceError> {
        let args = [
            "--system",
            "--json=short",
            "call",
            BLUEZ,
            "/",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
        ];
        let said = process::run("busctl", &args)?;
        parse(&said)
            .map(devices::arrange)
            .ok_or_else(|| ServiceError::Unreadable {
                command: "busctl call org.bluez GetManagedObjects".to_string(),
                text: said.chars().take(SHOWN).collect(),
            })
    }

    fn connect(&self, id: &str) -> Result<(), ServiceError> {
        call(id, "Connect")
    }

    fn disconnect(&self, id: &str) -> Result<(), ServiceError> {
        call(id, "Disconnect")
    }
}

fn call(path: &str, method: &str) -> Result<(), ServiceError> {
    if !path.starts_with(ROOT) {
        return Err(ServiceError::Failed {
            command: format!("busctl call {BLUEZ} {method}"),
            detail: "no es un dispositivo de BlueZ".to_string(),
        });
    }
    // Conectar con un aparato tarda lo que tarde él: el plazo es el que se le da a `busctl`.
    let args = ["--system", PATIENCE, "call", BLUEZ, path, DEVICE, method];
    process::patient("busctl", &args).map(drop)
}

/// La respuesta de `GetManagedObjects` como la escribe `busctl --json`: por cada objeto, sus
/// interfaces, y de cada una, sus propiedades con tipo y valor.
#[derive(Deserialize)]
struct Reply {
    data: Vec<HashMap<String, HashMap<String, Properties>>>,
}

type Properties = HashMap<String, Variant>;

#[derive(Deserialize)]
struct Variant {
    data: Value,
}

fn text(properties: &Properties, name: &str) -> Option<String> {
    let value = properties.get(name)?.data.as_str()?.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn flag(properties: &Properties, name: &str) -> bool {
    properties
        .get(name)
        .and_then(|variant| variant.data.as_bool())
        .unwrap_or(false)
}

/// Los dispositivos emparejados de esa respuesta. `None`: no es lo que contesta BlueZ.
fn parse(said: &str) -> Option<Vec<Device>> {
    let reply: Reply = serde_json::from_str(said).ok()?;
    let devices = reply
        .data
        .into_iter()
        .flatten()
        .filter_map(|(path, interfaces)| {
            let device = interfaces.get(DEVICE)?;
            if !path.starts_with(ROOT) || !flag(device, "Paired") {
                return None;
            }
            let battery = interfaces
                .get(BATTERY)
                .and_then(|battery| battery.get("Percentage"))
                .and_then(|percentage| percentage.data.as_u64())
                .map(|percentage| percentage.min(100) as u8);
            let kind =
                text(device, "Icon").map_or(DeviceKind::Other, |icon| DeviceKind::from_icon(&icon));
            Some(Device {
                name: text(device, "Alias")
                    .or_else(|| text(device, "Name"))
                    .or_else(|| text(device, "Address"))
                    .unwrap_or_else(|| "Dispositivo".to_string()),
                kind,
                connected: flag(device, "Connected"),
                battery,
                id: path,
            })
        })
        .collect();
    Some(devices)
}
