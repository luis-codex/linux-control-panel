//! Las redes Wi-Fi al alcance, por NetworkManager (`nmcli`).

use crate::domain::networks::{self, Network, NetworksPort};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::nmcli::split_terse;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

/// Segundos que se espera a que una red conteste antes de darla por imposible.
const PATIENCE: &str = "25";
/// Cómo llama NetworkManager a una conexión Wi-Fi guardada.
const WIFI: &str = "802-11-wireless";

pub struct NmNetworks;

impl NetworksPort for NmNetworks {
    fn list(&self) -> Result<Vec<Network>, ServiceError> {
        let seen = process::run(
            "nmcli",
            &[
                "--terse",
                "--fields",
                "IN-USE,SSID,SIGNAL,SECURITY",
                "device",
                "wifi",
                "list",
                "--rescan",
                "no",
            ],
        )?;
        // Si no se pueden leer las redes guardadas, las del aire se enseñan igual, como nuevas.
        let saved = process::run(
            "nmcli",
            &["--terse", "--fields", "NAME,TYPE", "connection", "show"],
        )
        .unwrap_or_default();
        Ok(networks::arrange(parse(&seen, &known(&saved))))
    }

    fn rescan(&self) -> Result<(), ServiceError> {
        process::patient("nmcli", &["device", "wifi", "rescan"]).map(drop)
    }

    fn connect(&self, ssid: &str) -> Result<(), ServiceError> {
        let ssid = plain(ssid)?;
        // Unirse a una red tarda lo que tarde el punto de acceso: el plazo es el de `--wait`.
        let args = ["--wait", PATIENCE, "device", "wifi", "connect", ssid];
        process::patient("nmcli", &args).map(drop)
    }

    fn disconnect(&self, _: &str) -> Result<(), ServiceError> {
        let devices = process::run("nmcli", &["--terse", "--fields", "DEVICE,TYPE", "device"])?;
        let device = wifi_device(&devices)
            .ok_or_else(|| ServiceError::Missing("un dispositivo Wi-Fi".to_string()))?;
        process::patient("nmcli", &["device", "disconnect", &device]).map(drop)
    }
}

/// El nombre de una red viene del aire: lo pone quien la emite. Uno que empiece por guion se
/// leería como una opción de `nmcli`, así que no se le pasa.
fn plain(ssid: &str) -> Result<&str, ServiceError> {
    if ssid.is_empty() || ssid.starts_with('-') {
        return Err(ServiceError::Failed {
            command: "nmcli device wifi connect".to_string(),
            detail: "nombre de red no admitido".to_string(),
        });
    }
    Ok(ssid)
}

/// Las redes de `nmcli device wifi list`: una línea por punto de acceso, con si está en uso, su
/// nombre, su señal y su seguridad. `known` son las que el sistema tiene guardadas.
fn parse(seen: &str, known: &[String]) -> Vec<Network> {
    seen.lines()
        .filter_map(|line| {
            let fields = split_terse(line);
            let [in_use, ssid, signal, security] = fields.as_slice() else {
                return None;
            };
            Some(Network {
                ssid: ssid.clone(),
                signal: signal.trim().parse().unwrap_or(0),
                secured: !matches!(security.trim(), "" | "--"),
                known: known.contains(ssid),
                connected: in_use.trim() == "*",
            })
        })
        .collect()
}

/// Los nombres de las conexiones Wi-Fi guardadas. NetworkManager llama a cada una como su red.
fn known(saved: &str) -> Vec<String> {
    saved
        .lines()
        .filter_map(|line| {
            let fields = split_terse(line);
            let [name, kind] = fields.as_slice() else {
                return None;
            };
            (kind == WIFI).then(|| name.clone())
        })
        .collect()
}

/// El dispositivo Wi-Fi de `nmcli device`: el primero de ese tipo.
fn wifi_device(devices: &str) -> Option<String> {
    devices.lines().find_map(|line| {
        let fields = split_terse(line);
        let [device, kind] = fields.as_slice() else {
            return None;
        };
        (kind == "wifi" && !device.is_empty()).then(|| device.clone())
    })
}
