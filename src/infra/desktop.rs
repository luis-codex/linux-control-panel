//! El escritorio de Hyprland: su IPC (`hyprctl` y el socket de eventos) y el fondo de hyprpaper.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use image::RgbImage;
use serde::Deserialize;

use crate::domain::desktop::DesktopPort;
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::{hyprland, process};

#[cfg(test)]
mod tests;

/// Terminales conocidos y lo que cada uno pide delante de la orden que debe ejecutar.
const TERMINALS: [(&str, &[&str]); 7] = [
    ("xdg-terminal-exec", &[]),
    ("kitty", &[]),
    ("ghostty", &["-e"]),
    ("foot", &[]),
    ("alacritty", &["-e"]),
    ("wezterm", &["start", "--"]),
    ("konsole", &["-e"]),
];

#[derive(Default)]
pub struct HyprlandDesktop {
    /// El fondo, dicho a mano, para quien no usa hyprpaper. `None`: se le pregunta a hyprpaper.
    fixed_wallpaper: Option<PathBuf>,
    /// El último fondo leído: no se vuelve a decodificar mientras el archivo no cambie.
    wallpaper: Mutex<Option<Loaded>>,
}

impl HyprlandDesktop {
    pub fn new(fixed_wallpaper: Option<PathBuf>) -> Self {
        Self {
            fixed_wallpaper,
            wallpaper: Mutex::default(),
        }
    }
}

struct Loaded {
    path: PathBuf,
    modified: Option<SystemTime>,
    image: Arc<RgbImage>,
}

#[derive(Deserialize)]
struct ActiveWindow {
    #[serde(default)]
    class: String,
}

fn failed(what: String, error: impl ToString) -> ServiceError {
    ServiceError::Failed {
        command: what,
        detail: error.to_string(),
    }
}

impl DesktopPort for HyprlandDesktop {
    fn active_window(&self) -> Result<Option<String>, ServiceError> {
        let said = process::run("hyprctl", &["activewindow", "-j"])?;
        active_class(&said).ok_or_else(|| ServiceError::Unreadable {
            command: "hyprctl activewindow -j".to_string(),
            text: said.trim().to_string(),
        })
    }

    fn wallpaper(&self) -> Result<Option<Arc<RgbImage>>, ServiceError> {
        let path = match &self.fixed_wallpaper {
            Some(path) => path.clone(),
            None => {
                let said = process::run("hyprctl", &["hyprpaper", "listactive"])?;
                let Some(path) = said.lines().find_map(active_line) else {
                    return Ok(None);
                };
                path
            }
        };
        let modified = fs::metadata(&path).and_then(|file| file.modified()).ok();
        let mut loaded = self
            .wallpaper
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = loaded.as_ref()
            && known.path == path
            && known.modified == modified
        {
            return Ok(Some(known.image.clone()));
        }
        let image = image::open(&path)
            .map_err(|error| failed(format!("abrir el fondo {}", path.display()), error))?;
        let image = Arc::new(image.into_rgb8());
        *loaded = Some(Loaded {
            path,
            modified,
            image: image.clone(),
        });
        Ok(Some(image))
    }

    fn launch(&self, command: &[String], in_terminal: bool) -> Result<(), ServiceError> {
        let mut words = Vec::new();
        if in_terminal {
            words = terminal().ok_or_else(|| ServiceError::Missing("un terminal".to_string()))?;
        }
        words.extend(command.iter().cloned());
        let Some(program) = words.first() else {
            return Err(failed("lanzar".to_string(), "no hay programa"));
        };
        if process::find_program(program).is_none() {
            return Err(ServiceError::Missing(program.clone()));
        }
        // `setsid --fork` deja el programa en su propia sesión y vuelve enseguida: no cuelga de
        // la barra ni queda como proceso zombi cuando se cierra.
        let status = Command::new("setsid")
            .arg("--fork")
            .args(&words)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| failed(format!("setsid --fork {program}"), error))?;
        if status.success() {
            Ok(())
        } else {
            Err(failed(format!("setsid --fork {program}"), status))
        }
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        hyprland::follow_events(
            "eventos-ventana",
            |event| event.starts_with("activewindow>>"),
            changed,
        )
    }
}

/// La clase de la ventana de `hyprctl activewindow -j`. Sin ventana, Hyprland contesta `{}`.
/// `None`: la respuesta no es JSON.
fn active_class(json: &str) -> Option<Option<String>> {
    let window: ActiveWindow = serde_json::from_str(json).ok()?;
    Some(Some(window.class).filter(|class| !class.is_empty()))
}

/// Una línea de `hyprctl hyprpaper listactive`: `HDMI-A-1: /ruta/al/fondo.jpg`.
fn active_line(line: &str) -> Option<PathBuf> {
    let (_, path) = line.split_once(": ")?;
    let path = Path::new(path.trim());
    path.is_absolute().then(|| path.to_path_buf())
}

/// El terminal del usuario (`TERMINAL`) o el primero conocido que esté instalado, con lo que
/// pide delante de la orden.
fn terminal() -> Option<Vec<String>> {
    if let Ok(own) = std::env::var("TERMINAL")
        && !own.trim().is_empty()
    {
        return Some(vec![own, "-e".to_string()]);
    }
    TERMINALS
        .iter()
        .find(|(program, _)| process::find_program(program).is_some())
        .map(|(program, flags)| {
            [*program]
                .iter()
                .chain(flags.iter())
                .map(|word| word.to_string())
                .collect()
        })
}
