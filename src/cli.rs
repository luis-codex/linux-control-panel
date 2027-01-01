//! La línea de órdenes.

use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use linux_control_panel::domain::sound::Nudge;
use linux_control_panel::ui::shell::Panel;

#[cfg(test)]
mod tests;

pub const USAGE: &str = "\
uso: linux-control-panel [ORDEN] [OPCIONES]

órdenes:
  (ninguna)            pone la barra en lo alto de la pantalla
  toggle PANEL         abre o cierra un panel de la barra en marcha:
                       control-center, spotlight, system-menu, workspaces, notifications
                       o monitor
  volume up|down|mute  sube, baja o silencia el volumen y lo enseña un momento, abajo y en el
                       centro de la pantalla: es lo que hacen sus teclas
  quit                 cierra la barra en marcha
  state                dice en una línea qué enseña la barra en marcha (para scripts)
  status               lee los servicios del sistema y los enseña; no cambia nada
  demo                 abre una ventana de demostración con datos de mentira
  shot CARPETA         guarda capturas de la demostración, sin abrir nada
  version              dice qué versión es

opciones:
  --wallpaper IMAGEN   el fondo de pantalla, si no lo pone hyprpaper
  --settings ARCHIVO   dónde se guarda la elección de tema
  --demo               la barra con servicios de mentira; solo la pantalla es la de verdad
  --bus DIRECCIÓN      atiende las notificaciones de ese bus de D-Bus y no las de la sesión:
                       para probar sin quitarle los avisos a nadie
  --generated          demo y shot: fondo generado, con zonas muy claras y muy oscuras
  --size ANCHOxALTO    demo y shot: tamaño de la ventana (1920x1080)";

/// Tamaño mínimo en el que caben todas las piezas de la demostración.
const MIN_SIZE: (u32, u32) = (1100, 720);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Bar,
    Toggle(Panel),
    Volume(Nudge),
    Quit,
    State,
    Status,
    Demo,
    Shot(PathBuf),
    Version,
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub wallpaper: Option<PathBuf>,
    pub settings: Option<PathBuf>,
    pub demo: bool,
    /// El bus en el que atender las notificaciones. `None`: el de la sesión.
    pub bus: Option<String>,
    pub generated: bool,
    pub size: (u32, u32),
}

pub fn parse(words: impl Iterator<Item = String>) -> Result<Args> {
    let mut words = words.peekable();
    let mut args = Args {
        command: Command::Bar,
        wallpaper: None,
        settings: None,
        demo: false,
        bus: None,
        generated: false,
        size: (1920, 1080),
    };
    let mut command = None;
    while let Some(word) = words.next() {
        // Otra opción no es el valor de esta palabra: a quien se le olvidó, se le dice.
        let mut value = |name: &str| {
            words
                .next_if(|next| !next.starts_with("--"))
                .with_context(|| format!("falta el valor de {name}\n\n{USAGE}"))
        };
        let order = match word.as_str() {
            "toggle" => Command::Toggle(parse_panel(&value("toggle")?)?),
            "volume" => Command::Volume(parse_nudge(&value("volume")?)?),
            "shot" => Command::Shot(value("shot")?.into()),
            "quit" => Command::Quit,
            "state" => Command::State,
            "status" => Command::Status,
            "demo" => Command::Demo,
            "version" | "--version" | "-V" => Command::Version,
            "help" | "--help" | "-h" => Command::Help,
            "--wallpaper" => {
                args.wallpaper = Some(value("--wallpaper")?.into());
                continue;
            }
            "--settings" => {
                args.settings = Some(value("--settings")?.into());
                continue;
            }
            "--size" => {
                args.size = parse_size(&value("--size")?)?;
                continue;
            }
            "--demo" => {
                args.demo = true;
                continue;
            }
            "--bus" => {
                args.bus = Some(value("--bus")?);
                continue;
            }
            "--generated" => {
                args.generated = true;
                continue;
            }
            other => bail!("no entiendo «{other}»\n\n{USAGE}"),
        };
        if let Some(first) = command.replace(order) {
            bail!("solo cabe una orden, y ya había una: {first:?}\n\n{USAGE}");
        }
    }
    args.command = command.unwrap_or(Command::Bar);
    Ok(args)
}

fn parse_panel(name: &str) -> Result<Panel> {
    Ok(match name {
        "control-center" => Panel::ControlCenter,
        "spotlight" => Panel::Spotlight,
        "system-menu" => Panel::SystemMenu,
        "workspaces" => Panel::Workspaces,
        "notifications" => Panel::Notifications,
        "monitor" => Panel::Monitor,
        other => bail!(
            "no hay ningún panel «{other}»: son control-center, spotlight, system-menu, \
             workspaces, notifications y monitor"
        ),
    })
}

fn parse_nudge(way: &str) -> Result<Nudge> {
    Nudge::from_slug(way)
        .with_context(|| format!("al volumen se le dice up, down o mute, no «{way}»\n\n{USAGE}"))
}

fn parse_size(text: &str) -> Result<(u32, u32)> {
    let parsed = text
        .split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)));
    match parsed {
        Some((width, height)) if width >= MIN_SIZE.0 && height >= MIN_SIZE.1 => Ok((width, height)),
        _ => bail!(
            "el tamaño «{text}» debe ser ANCHOxALTO, de {}x{} como mínimo",
            MIN_SIZE.0,
            MIN_SIZE.1
        ),
    }
}
