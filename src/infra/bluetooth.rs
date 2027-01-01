//! El Bluetooth, por BlueZ: `bluetoothctl` lo lee y lo cambia, y `gdbus` avisa de los cambios.

use crate::domain::radio::{Radio, RadioPort};
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

pub struct BluezBluetooth;

impl BluezBluetooth {
    fn powered(&self) -> Result<Option<bool>, ServiceError> {
        match process::run("bluetoothctl", &["show"]) {
            Ok(shown) => Ok(powered(&shown)),
            // Sin adaptador `bluetoothctl show` sale con error: no es un fallo.
            Err(ServiceError::Failed { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl RadioPort for BluezBluetooth {
    fn read(&self) -> Result<Radio, ServiceError> {
        Ok(match self.powered()? {
            None => Radio::Unavailable,
            Some(false) => Radio::Off,
            Some(true) => {
                let devices =
                    process::run("bluetoothctl", &["devices", "Connected"]).unwrap_or_default();
                Radio::On {
                    link: first_device(&devices),
                }
            }
        })
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), ServiceError> {
        let state = if enabled { "on" } else { "off" };
        let asked = process::run("bluetoothctl", &["power", state]);
        if !enabled || self.powered()? == Some(true) {
            return asked.map(drop);
        }
        // No se encendió: suele ser que rfkill lo tiene bloqueado.
        process::run("rfkill", &["unblock", "bluetooth"])?;
        process::run("bluetoothctl", &["power", "on"]).map(drop)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        let args = ["monitor", "--system", "--dest", "org.bluez"];
        process::follow("gdbus", &args, move |line| {
            if concerns_state(line) {
                changed();
            }
        })
    }
}

/// La línea `Powered: yes` de `bluetoothctl show`. `None`: no hay adaptador.
fn powered(shown: &str) -> Option<bool> {
    shown
        .lines()
        .find_map(|line| line.trim().strip_prefix("Powered:"))
        .map(|value| value.trim() == "yes")
}

/// El nombre del primer dispositivo de `bluetoothctl devices`: `Device AA:BB:… Nombre`.
fn first_device(devices: &str) -> Option<String> {
    devices.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("Device ")?;
        let (_address, name) = rest.split_once(' ')?;
        (!name.trim().is_empty()).then(|| name.trim().to_string())
    })
}

/// Si una línea de `gdbus monitor` puede haber cambiado el estado: una propiedad que cambia o un
/// dispositivo que aparece o desaparece. La línea vacía es un relanzamiento.
fn concerns_state(line: &str) -> bool {
    line.is_empty() || line.contains("PropertiesChanged") || line.contains("Interfaces")
}
