//! Las redes Wi-Fi al alcance: cuáles hay, a cuál se está conectado y cómo se cambia de una a
//! otra.

use super::detail::{self, Glyph, Row, Section, WORKING};
use super::shared::service::ServiceError;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    /// Fuerza de la señal, de 0 a 100.
    pub signal: u8,
    pub secured: bool,
    /// Ya se usó alguna vez: el sistema guarda cómo entrar.
    pub known: bool,
    pub connected: bool,
}

impl Network {
    /// Si se entra con solo pedirlo: es abierta, o el sistema ya sabe su contraseña.
    pub fn joins_directly(&self) -> bool {
        self.known || !self.secured
    }
}

/// Señal, de 0 a 100, desde la que una red se pinta con todas sus rayas, y desde la que se pinta
/// con la mitad.
const STRONG: u8 = 60;
const FAIR: u8 = 30;

fn glyph(signal: u8) -> Glyph {
    match signal {
        STRONG.. => Glyph::Wifi,
        FAIR.. => Glyph::WifiFair,
        _ => Glyph::WifiWeak,
    }
}

/// Ordena y limpia lo que se ve en el aire: una entrada por nombre, la de más señal, y sin las
/// que no dicen cómo se llaman. Primero la conectada, luego las conocidas y luego el resto, de
/// más a menos señal.
pub fn arrange(seen: Vec<Network>) -> Vec<Network> {
    let mut networks: Vec<Network> = Vec::new();
    for network in seen {
        if network.ssid.trim().is_empty() {
            continue;
        }
        match networks.iter_mut().find(|kept| kept.ssid == network.ssid) {
            Some(kept) => {
                // Varios puntos de acceso de la misma red: cuenta el mejor, y si se está
                // conectado a alguno, se está conectado a la red.
                kept.signal = kept.signal.max(network.signal);
                kept.connected |= network.connected;
                kept.known |= network.known;
            }
            None => networks.push(network),
        }
    }
    networks.sort_by(|a, b| {
        (b.connected, b.known, b.signal)
            .cmp(&(a.connected, a.known, a.signal))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    networks
}

/// Las redes en renglones: las que el sistema ya conoce y las demás, que van plegadas hasta que
/// se piden con `others`. `busy` es la red a la que se le acaba de pedir algo.
pub fn sections(networks: &[Network], busy: Option<&str>, others: bool) -> Vec<Section> {
    let row = |network: &Network| Row {
        id: network.ssid.clone(),
        glyph: glyph(network.signal),
        title: network.ssid.clone(),
        note: if busy == Some(network.ssid.as_str()) {
            Some(WORKING.to_string())
        } else if network.connected {
            Some("Conectada".to_string())
        } else {
            None
        },
        lit: network.connected,
        locked: network.secured && !network.known,
    };
    let (known, other): (Vec<&Network>, Vec<&Network>) = networks
        .iter()
        .partition(|network| network.known || network.connected);
    let mut sections =
        detail::sections([("Redes conocidas", known.into_iter().map(row).collect())]);
    if other.is_empty() {
        return sections;
    }
    // Sin redes conocidas no hay otra cosa que enseñar: las demás van siempre a la vista.
    let fold = (!sections.is_empty()).then_some(others);
    sections.push(Section {
        heading: "Otras redes",
        rows: match fold {
            Some(false) => Vec::new(),
            _ => other.into_iter().map(row).collect(),
        },
        fold,
    });
    sections
}

pub trait NetworksPort: Send + Sync {
    /// Las redes al alcance, ya ordenadas con [`arrange`].
    fn list(&self) -> Result<Vec<Network>, ServiceError>;
    /// Pide que se busquen redes otra vez; [`NetworksPort::list`] las trae cuando aparezcan.
    fn rescan(&self) -> Result<(), ServiceError>;
    /// Entra en la red `ssid`. Solo vale para las que entran con pedirlo: no pregunta
    /// contraseñas.
    fn connect(&self, ssid: &str) -> Result<(), ServiceError>;
    fn disconnect(&self, ssid: &str) -> Result<(), ServiceError>;
}
