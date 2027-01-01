//! La elección del usuario: tema, fondo de la barra de menús, si lleva el monitor del sistema y
//! con qué se graba la pantalla.
//!
//! El modo claro u oscuro no va aquí: lo lleva el sistema (ver `color_scheme`).

use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::recording::Recording;
use super::theme::{BarStyle, ThemeKind};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeKind,
    /// Fondo de la barra de menús.
    pub menu_bar: BarStyle,
    /// Si la barra lleva el monitor del sistema: procesador, memoria, gráfica y disco.
    pub system_monitor: bool,
    /// Con qué se graba la pantalla. Va la última: en TOML, una tabla cierra el archivo.
    pub recording: Recording,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeKind::default(),
            menu_bar: BarStyle::default(),
            system_monitor: true,
            recording: Recording::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("no se pudo leer {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} no es un archivo de ajustes válido: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("no se pudieron preparar los ajustes para guardarlos: {0}")]
    Encode(#[from] toml::ser::Error),
    #[error("no se pudo guardar {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
}

impl Settings {
    /// Lee el texto de un archivo de ajustes. Una clave que falta toma su valor de fábrica, y
    /// una que ya no se usa (la `appearance` de versiones anteriores) se ignora.
    pub fn decode(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn encode(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }
}

/// Dónde se guarda la elección.
pub trait SettingsStore: Send + Sync {
    /// Si aún no hay nada guardado devuelve los ajustes de fábrica.
    fn load(&self) -> Result<Settings, SettingsError>;
    fn save(&self, settings: Settings) -> Result<(), SettingsError>;
    /// `false`: la elección no dura más que esta sesión, como en las capturas.
    fn persists(&self) -> bool;
}
