//! Abrir un resultado del buscador: lanzar la aplicación, buscar el texto en la web o llevarse
//! el resultado de una cuenta.

mod command;
mod response;
#[cfg(test)]
mod tests;

pub use command::Command;
pub use response::Response;

use crate::domain::desktop::DesktopPort;
use crate::domain::launcher::{Hit, web_search_url};
use crate::domain::shared::service::ServiceError;

/// Programa que abre una dirección con el navegador del usuario.
const URL_OPENER: &str = "xdg-open";
/// Programa que deja un texto en el portapapeles.
const COPIER: &str = "wl-copy";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    #[error("«{app}» no dice qué programa lanzar")]
    NothingToRun { app: String },
    #[error(transparent)]
    Service(#[from] ServiceError),
}

pub fn execute(command: Command, desktop: &dyn DesktopPort) -> Result<Response, OpenError> {
    let (launched, in_terminal) = match command.hit {
        Hit::App(app) if app.command.is_empty() => {
            return Err(OpenError::NothingToRun { app: app.name });
        }
        Hit::App(app) => (app.command, app.terminal),
        // El «--» es por los resultados negativos, que empiezan como una opción.
        Hit::Answer { result } => (vec![COPIER.to_string(), "--".to_string(), result], false),
        Hit::Web { query } => (vec![URL_OPENER.to_string(), web_search_url(&query)], false),
    };
    desktop.launch(&launched, in_terminal)?;
    Ok(Response { launched })
}
