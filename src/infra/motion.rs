//! Si el escritorio pide menos movimiento: la clave `enable-animations` de GNOME, la que siguen
//! GTK y el portal de escritorio.

use crate::infra::shared::process;

#[cfg(test)]
mod tests;

const SCHEMA: &str = "org.gnome.desktop.interface";
const KEY: &str = "enable-animations";

/// Si hay que quitar el movimiento. Sin `gsettings`, o sin la clave, no: se anima.
pub fn reduced() -> bool {
    process::run("gsettings", &["get", SCHEMA, KEY]).is_ok_and(|said| parse_reduced(&said))
}

/// `false` es «sin animaciones»; cualquier otra respuesta, no.
fn parse_reduced(said: &str) -> bool {
    said.trim() == "false"
}
