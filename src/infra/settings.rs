//! La elección del usuario, guardada en un archivo TOML.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::domain::settings::{Settings, SettingsError, SettingsStore};

#[cfg(test)]
mod tests;

/// Carpeta dentro de la configuración del usuario.
const APP_DIR: &str = "linux-control-panel";
const FILE: &str = "settings.toml";

pub struct FileSettings {
    path: PathBuf,
}

impl FileSettings {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// `$XDG_CONFIG_HOME/linux-control-panel/settings.toml`, o lo mismo bajo `~/.config`.
    pub fn default_path() -> Option<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(config.join(APP_DIR).join(FILE))
    }
}

impl SettingsStore for FileSettings {
    fn load(&self) -> Result<Settings, SettingsError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(source) => {
                return Err(SettingsError::Read {
                    path: self.path.clone(),
                    source,
                });
            }
        };
        Settings::decode(&text).map_err(|source| SettingsError::Parse {
            path: self.path.clone(),
            source,
        })
    }

    /// Escribe en un archivo vecino y lo renombra: un corte a medias no deja el archivo roto.
    fn save(&self, settings: Settings) -> Result<(), SettingsError> {
        let text = settings.encode()?;
        let failed = |source| SettingsError::Write {
            path: self.path.clone(),
            source,
        };
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        let draft = self.path.with_extension("toml.tmp");
        fs::write(&draft, text).map_err(failed)?;
        fs::rename(&draft, &self.path).map_err(failed)
    }

    fn persists(&self) -> bool {
        true
    }
}
