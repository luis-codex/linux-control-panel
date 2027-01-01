//! Dónde están los iconos del sistema: las carpetas de datos de XDG y, dentro, los temas.

use std::path::{Path, PathBuf};

use crate::infra::shared::process;

#[cfg(test)]
mod tests;

/// Dónde puede estar un icono dentro de un tema, de mejor a peor. Unos temas ponen el tamaño
/// dentro del contexto (`apps/scalable`) y otros al revés.
const FOLDERS: [&str; 12] = [
    "apps/scalable",
    "scalable/apps",
    "512x512/apps",
    "256x256/apps",
    "apps/256",
    "128x128/apps",
    "apps/128",
    "96x96/apps",
    "64x64/apps",
    "apps/64",
    "48x48/apps",
    "apps/48",
];
/// El dibujo vectorial antes que la foto: se ve bien a cualquier tamaño.
const KINDS: [&str; 2] = ["svg", "png"];
/// El tema de repuesto que tiene todo escritorio.
const FALLBACK_THEME: &str = "hicolor";

/// Las carpetas de datos del usuario y del sistema, de la que más manda a la que menos.
pub fn data_dirs() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let data_home = var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let shared = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    data_home
        .into_iter()
        .chain(std::env::split_paths(&shared))
        .collect()
}

/// El archivo del icono `name`: en el tema `theme`, en el de repuesto o suelto en `pixmaps`.
/// Si `name` ya es una ruta, ella misma.
pub fn find(name: &str, data_dirs: &[PathBuf], theme: Option<&str>) -> Option<PathBuf> {
    if name.contains('/') {
        return Path::new(name).is_file().then(|| PathBuf::from(name));
    }
    for theme in theme.into_iter().chain([FALLBACK_THEME]) {
        for data_dir in data_dirs {
            let base = data_dir.join("icons").join(theme);
            if !base.is_dir() {
                continue;
            }
            for folder in FOLDERS {
                for kind in KINDS {
                    let candidate = base.join(folder).join(format!("{name}.{kind}"));
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    data_dirs
        .iter()
        .flat_map(|data_dir| {
            KINDS.map(|kind| data_dir.join("pixmaps").join(format!("{name}.{kind}")))
        })
        .find(|candidate| candidate.is_file())
}

/// El tema de iconos que tiene puesto el usuario.
pub fn system_theme() -> Option<String> {
    let said = process::run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "icon-theme"],
    )
    .ok()?;
    let theme = said.trim().trim_matches('\'');
    (!theme.is_empty()).then(|| theme.to_string())
}
