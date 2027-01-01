//! En memoria, lo que se administra desde el detalle de un control: las redes Wi-Fi, los
//! dispositivos Bluetooth y los de audio.

use std::sync::{Arc, Mutex};

use super::{MemoryRadio, locked};
use crate::domain::audio::{Flow, Routes, RoutesPort};
use crate::domain::devices::{self, Device, DevicesPort};
use crate::domain::networks::{self, Network, NetworksPort};
use crate::domain::radio::{Radio, RadioPort};
use crate::domain::shared::service::ServiceError;

#[cfg(test)]
mod tests;

fn refused(command: &str, what: &str) -> ServiceError {
    ServiceError::Failed {
        command: command.to_string(),
        detail: what.to_string(),
    }
}

/// Las redes al alcance de una radio en memoria: la red en uso es el enlace de esa radio, como
/// en el sistema de verdad.
pub struct MemoryNetworks {
    radio: Arc<MemoryRadio>,
    networks: Mutex<Vec<Network>>,
    rescans: Mutex<u32>,
}

impl MemoryNetworks {
    pub fn new(networks: Vec<Network>, radio: Arc<MemoryRadio>) -> Self {
        Self {
            radio,
            networks: Mutex::new(networks),
            rescans: Mutex::new(0),
        }
    }

    /// Cuántas veces se pidió buscar redes.
    pub fn rescans(&self) -> u32 {
        *locked(&self.rescans)
    }

    fn link(&self) -> Option<String> {
        match self.radio.read() {
            Ok(Radio::On { link }) => link,
            _ => None,
        }
    }
}

impl NetworksPort for MemoryNetworks {
    fn list(&self) -> Result<Vec<Network>, ServiceError> {
        // Con la radio apagada no se ve ninguna red.
        if !self.radio.read().is_ok_and(|radio| radio.is_on()) {
            return Ok(Vec::new());
        }
        let link = self.link();
        let seen = locked(&self.networks)
            .iter()
            .cloned()
            .map(|network| Network {
                connected: link.as_deref() == Some(network.ssid.as_str()),
                ..network
            })
            .collect();
        Ok(networks::arrange(seen))
    }

    fn rescan(&self) -> Result<(), ServiceError> {
        *locked(&self.rescans) += 1;
        Ok(())
    }

    fn connect(&self, ssid: &str) -> Result<(), ServiceError> {
        {
            let mut networks = locked(&self.networks);
            let Some(network) = networks.iter_mut().find(|network| network.ssid == ssid) else {
                return Err(refused("conectar", "esa red no está al alcance"));
            };
            if !network.joins_directly() {
                return Err(refused("conectar", "la red pide contraseña"));
            }
            network.known = true;
        }
        self.radio.link_to(Some(ssid.to_string()));
        Ok(())
    }

    fn disconnect(&self, _: &str) -> Result<(), ServiceError> {
        self.radio.link_to(None);
        Ok(())
    }
}

/// Los dispositivos emparejados con una radio en memoria. El enlace de la radio es el primero de
/// los conectados.
pub struct MemoryDevices {
    radio: Arc<MemoryRadio>,
    devices: Mutex<Vec<Device>>,
}

impl MemoryDevices {
    pub fn new(devices: Vec<Device>, radio: Arc<MemoryRadio>) -> Self {
        Self {
            radio,
            devices: Mutex::new(devices),
        }
    }

    fn set(&self, id: &str, connected: bool) -> Result<(), ServiceError> {
        let link = {
            let mut devices = locked(&self.devices);
            let Some(device) = devices.iter_mut().find(|device| device.id == id) else {
                return Err(refused("conectar", "ese dispositivo no está emparejado"));
            };
            device.connected = connected;
            devices::arrange(devices.clone())
                .into_iter()
                .find(|device| device.connected)
                .map(|device| device.name)
        };
        self.radio.link_to(link);
        Ok(())
    }
}

impl DevicesPort for MemoryDevices {
    fn list(&self) -> Result<Vec<Device>, ServiceError> {
        let on = self.radio.read().is_ok_and(|radio| radio.is_on());
        let devices = locked(&self.devices)
            .iter()
            .cloned()
            // Con la radio apagada no hay nada conectado.
            .map(|device| Device {
                connected: device.connected && on,
                ..device
            })
            .collect();
        Ok(devices::arrange(devices))
    }

    fn connect(&self, id: &str) -> Result<(), ServiceError> {
        self.set(id, true)
    }

    fn disconnect(&self, id: &str) -> Result<(), ServiceError> {
        self.set(id, false)
    }
}

pub struct MemoryRoutes(Mutex<Routes>);

impl MemoryRoutes {
    pub fn new(routes: Routes) -> Self {
        Self(Mutex::new(routes))
    }
}

impl RoutesPort for MemoryRoutes {
    fn read(&self) -> Result<Routes, ServiceError> {
        Ok(locked(&self.0).clone())
    }

    fn select(&self, flow: Flow, name: &str) -> Result<(), ServiceError> {
        let mut routes = locked(&self.0);
        let chosen = routes.clone().selecting(flow, name);
        if chosen == *routes {
            let devices = match flow {
                Flow::Output => &routes.outputs,
                Flow::Input => &routes.inputs,
            };
            if !devices.iter().any(|device| device.name == name) {
                return Err(refused("elegir", "ese dispositivo de audio no existe"));
            }
        }
        *routes = chosen;
        Ok(())
    }
}
