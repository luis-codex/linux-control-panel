//! Los espacios de trabajo de Hyprland, por `hyprctl` y su socket de eventos.

use std::cmp::Reverse;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Deserialize;

use crate::domain::layout::Rect;
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::domain::workspaces::{WindowBox, Workspace, Workspaces, WorkspacesPort};
use crate::infra::shared::{hyprland, process};

#[cfg(test)]
mod tests;

/// Eventos de Hyprland tras los que hay que volver a mirar los espacios y sus ventanas.
const EVENTS: [&str; 10] = [
    "workspace>>",
    "createworkspace>>",
    "destroyworkspace>>",
    "moveworkspace>>",
    "focusedmon>>",
    "openwindow>>",
    "closewindow>>",
    "movewindow>>",
    "changefloatingmode>>",
    "fullscreen>>",
];
/// Letras de la respuesta de `hyprctl` que se enseñan cuando no se entiende: lleva títulos de
/// ventanas, que no tienen por qué acabar en un registro.
const SHOWN: usize = 60;

/// Cómo se le pide algo a Hyprland: con la configuración clásica, por el nombre de la orden; con
/// la de Lua, llamando a su API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialect {
    Classic = 1,
    Lua = 2,
}

#[derive(Default)]
pub struct HyprlandWorkspaces {
    /// El dialecto que funcionó la última vez; 0: aún no se sabe.
    dialect: AtomicU8,
}

impl WorkspacesPort for HyprlandWorkspaces {
    fn read(&self) -> Result<Workspaces, ServiceError> {
        let spaces = process::run("hyprctl", &["workspaces", "-j"])?;
        let active = process::run("hyprctl", &["activeworkspace", "-j"])?;
        let clients = process::run("hyprctl", &["clients", "-j"])?;
        parse(&spaces, &active, &clients).ok_or_else(|| ServiceError::Unreadable {
            command: "hyprctl workspaces, activeworkspace y clients".to_string(),
            text: spaces.trim().chars().take(SHOWN).collect(),
        })
    }

    fn switch(&self, id: u32) -> Result<(), ServiceError> {
        let order = match self.dialect.load(Ordering::Relaxed) {
            known if known == Dialect::Lua as u8 => [Dialect::Lua, Dialect::Classic],
            _ => [Dialect::Classic, Dialect::Lua],
        };
        let mut said = String::new();
        for dialect in order {
            let words = switch_command(dialect, id);
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            // `hyprctl` contesta «ok» si lo hizo. Un fallo lo cuenta en texto, a veces con
            // salida 0: la orden clásica no existe con la configuración de Lua, y al revés.
            match process::run("hyprctl", &words) {
                Ok(reply) if reply.trim() == "ok" => {
                    self.dialect.store(dialect as u8, Ordering::Relaxed);
                    return Ok(());
                }
                Ok(reply) => said = reply.trim().to_string(),
                Err(ServiceError::Missing(program)) => return Err(ServiceError::Missing(program)),
                Err(error) => said = error.to_string(),
            }
        }
        Err(ServiceError::Failed {
            command: format!("hyprctl: ir al espacio {id}"),
            detail: said,
        })
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        hyprland::follow_events(
            "eventos-espacios",
            |event| EVENTS.iter().any(|name| event.starts_with(name)),
            changed,
        )
    }
}

/// Lo que se le dice a `hyprctl` para ir al espacio `id`.
fn switch_command(dialect: Dialect, id: u32) -> Vec<String> {
    match dialect {
        Dialect::Classic => vec!["dispatch".into(), "workspace".into(), id.to_string()],
        Dialect::Lua => vec![
            "eval".into(),
            format!("hl.dispatch(hl.dsp.focus({{ workspace = {id} }}))"),
        ],
    }
}

/// Un espacio tal como lo nombra Hyprland. Los especiales no llevan número, o lo llevan negativo.
#[derive(Deserialize)]
struct RawSpace {
    #[serde(default)]
    id: Option<i64>,
}

impl RawSpace {
    fn number(&self) -> Option<u32> {
        self.id
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| *id >= 1)
    }
}

#[derive(Deserialize)]
struct RawClient {
    /// El nombre que no cambia mientras la ventana vive: el mismo con el que el compositor la
    /// anuncia por Wayland. Las versiones viejas de Hyprland no lo traen.
    #[serde(default, rename = "stableId")]
    stable_id: String,
    #[serde(default)]
    class: String,
    at: [f32; 2],
    size: [f32; 2],
    workspace: RawSpace,
    #[serde(default = "yes")]
    mapped: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    floating: bool,
    /// 0: normal; 1: maximizada; 2: a pantalla completa de verdad, por encima de todo.
    #[serde(default)]
    fullscreen: i64,
    /// 0 es la ventana que se usó la última.
    #[serde(default, rename = "focusHistoryID")]
    focus_history: i64,
}

fn yes() -> bool {
    true
}

/// Los espacios con número, con sus ventanas a la vista, a partir de lo que contestan
/// `hyprctl workspaces -j`, `activeworkspace -j` y `clients -j`. `None`: algo no es el JSON
/// esperado.
fn parse(spaces: &str, active: &str, clients: &str) -> Option<Workspaces> {
    let spaces: Vec<RawSpace> = serde_json::from_str(spaces).ok()?;
    let active: RawSpace = serde_json::from_str(active).ok()?;
    let mut clients: Vec<RawClient> = serde_json::from_str(clients).ok()?;
    // Se pintan de atrás adelante: las de mosaico, las flotantes y la que esté a pantalla
    // completa; dentro de cada grupo, la última la que se usó la última.
    clients.sort_by_key(|client| {
        (
            client.fullscreen & 2 != 0,
            client.floating,
            Reverse(client.focus_history),
        )
    });
    let list = spaces
        .iter()
        .filter_map(RawSpace::number)
        .map(|id| Workspace {
            id,
            windows: clients
                .iter()
                .filter(|client| client.mapped && !client.hidden)
                .filter(|client| client.workspace.number() == Some(id))
                .map(|client| WindowBox {
                    id: client.stable_id.clone(),
                    class: client.class.clone(),
                    rect: Rect {
                        x: client.at[0],
                        y: client.at[1],
                        width: client.size[0],
                        height: client.size[1],
                    },
                })
                .collect(),
        })
        .collect();
    Some(Workspaces::new(list, active.number()))
}
