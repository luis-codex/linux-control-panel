//! Las aplicaciones instaladas: los archivos `.desktop` de las carpetas XDG, con sus iconos.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::launcher::{AppCatalog, AppEntry, Reading, parse_desktop_entry};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::icons;

#[cfg(test)]
mod tests;

/// La interfaz está en español: las aplicaciones también se pueden buscar por su nombre en
/// español, aunque el sistema esté en otro idioma.
const ALSO_SEARCH_IN: [&str; 1] = ["es"];
/// Hasta dónde se baja por las subcarpetas de `applications`: un enlace circular no lo cuelga.
const DEPTH: u8 = 4;

pub struct XdgApps {
    /// Carpetas de datos, de la que más manda a la que menos.
    data_dirs: Vec<PathBuf>,
    language: String,
    desktops: Vec<String>,
    /// Tema de iconos fijo. `None`: el que diga el sistema en cada lectura.
    icon_theme: Option<String>,
}

impl XdgApps {
    pub fn new(
        data_dirs: Vec<PathBuf>,
        language: &str,
        desktops: &[&str],
        icon_theme: Option<&str>,
    ) -> Self {
        Self {
            data_dirs,
            language: language.to_string(),
            desktops: desktops.iter().map(|desktop| desktop.to_string()).collect(),
            icon_theme: icon_theme.map(str::to_string),
        }
    }

    /// Con las carpetas, el idioma y el escritorio del entorno del usuario.
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let locale = var("LC_ALL")
            .or_else(|| var("LC_MESSAGES"))
            .or_else(|| var("LANG"))
            .unwrap_or_default();
        Self {
            data_dirs: icons::data_dirs(),
            language: language_of(&locale),
            desktops: var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .split(':')
                .filter(|desktop| !desktop.is_empty())
                .map(str::to_string)
                .collect(),
            icon_theme: None,
        }
    }
}

impl AppCatalog for XdgApps {
    fn apps(&self) -> Result<Vec<AppEntry>, ServiceError> {
        let theme = self.icon_theme.clone().or_else(icons::system_theme);
        let desktops: Vec<&str> = self.desktops.iter().map(String::as_str).collect();
        let reading = Reading {
            language: &self.language,
            also: &ALSO_SEARCH_IN,
            desktops: &desktops,
        };
        let mut seen = HashSet::new();
        let mut apps = Vec::new();
        for data_dir in &self.data_dirs {
            let mut files = Vec::new();
            collect(&data_dir.join("applications"), "", DEPTH, &mut files);
            for (id, path) in files {
                // La primera carpeta que trae un id manda, aunque sea para ocultarlo.
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&path) else {
                    continue;
                };
                if let Some(mut app) = parse_desktop_entry(&id, &text, reading) {
                    app.icon_path = app
                        .icon
                        .as_deref()
                        .and_then(|icon| icons::find(icon, &self.data_dirs, theme.as_deref()));
                    apps.push(app);
                }
            }
        }
        apps.sort_by_key(|app| app.name.to_lowercase());
        Ok(apps)
    }
}

/// Los `.desktop` de `folder` y de sus subcarpetas, cada uno con su id: la ruta desde `folder`
/// con `-` en vez de `/` y sin la extensión.
fn collect(folder: &Path, prefix: &str, depth: u8, found: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth > 0 {
                collect(&path, &format!("{prefix}{name}-"), depth - 1, found);
            }
        } else if let Some(stem) = name.strip_suffix(".desktop") {
            found.push((format!("{prefix}{stem}"), path));
        }
    }
}

/// El idioma de una configuración regional, con su país y su variante y sin la codificación:
/// `es_ES.UTF-8` → `es_ES`. De ellos depende qué nombre de una aplicación se enseña. `C` y
/// `POSIX` no son ningún idioma.
fn language_of(locale: &str) -> String {
    let (place, variant) = match locale.split_once('@') {
        Some((place, variant)) => (place, Some(variant)),
        None => (locale, None),
    };
    match (place.split('.').next().unwrap_or_default(), variant) {
        ("C" | "POSIX" | "", _) => String::new(),
        (place, Some(variant)) => format!("{place}@{variant}"),
        (place, None) => place.to_string(),
    }
}
