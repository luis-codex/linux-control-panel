//! El Wi-Fi, por NetworkManager (`nmcli`).

use crate::domain::radio::{Radio, RadioPort};
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::nmcli::split_terse;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

pub struct NmWifi;

impl RadioPort for NmWifi {
    fn read(&self) -> Result<Radio, ServiceError> {
        let devices = process::run(
            "nmcli",
            &["--terse", "--fields", "TYPE,STATE,CONNECTION", "device"],
        )?;
        let Some(link) = wifi_link(&devices) else {
            return Ok(Radio::Unavailable);
        };
        let radio = process::run("nmcli", &["--terse", "--fields", "WIFI", "radio"])?;
        Ok(if radio.trim() == "enabled" {
            Radio::On { link }
        } else {
            Radio::Off
        })
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), ServiceError> {
        let state = if enabled { "on" } else { "off" };
        process::run("nmcli", &["radio", "wifi", state]).map(drop)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        process::follow("nmcli", &["monitor"], move |_| changed())
    }
}

/// Lo que dice `nmcli device` del Wi-Fi. `None`: el equipo no tiene. Si tiene, la red a la que
/// está conectado, si lo está.
fn wifi_link(devices: &str) -> Option<Option<String>> {
    let mut found = None;
    for line in devices.lines() {
        let fields = split_terse(line);
        if fields.first().map(String::as_str) != Some("wifi") {
            continue;
        }
        let connected = fields.get(1).is_some_and(|state| state == "connected");
        let network = fields.get(2).filter(|name| !name.is_empty());
        if let (true, Some(network)) = (connected, network) {
            return Some(Some(network.clone()));
        }
        found = Some(None);
    }
    found
}
