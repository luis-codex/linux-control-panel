//! El buscador: las aplicaciones instaladas, cómo se encuentran y cómo se abren.

use std::path::PathBuf;

use super::shared::service::ServiceError;

mod calc;
mod desktop_entry;
mod rank;
#[cfg(test)]
mod tests;
pub mod use_cases;

pub use desktop_entry::{Reading, parse as parse_desktop_entry};

/// Buscador web al que va la fila «Buscar en la web».
const WEB_SEARCH: &str = "https://duckduckgo.com/?q=";

/// Una aplicación instalada.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppEntry {
    /// Identificador del archivo `.desktop`, sin la extensión.
    pub id: String,
    pub name: String,
    /// Otros nombres por los que se la puede buscar: traducciones, nombre genérico y palabras
    /// clave.
    pub aliases: Vec<String>,
    /// Programa y argumentos, ya sin los códigos de campo (`%U`, `%f`…).
    pub command: Vec<String>,
    /// Nombre del icono, tal como viene en el archivo.
    pub icon: Option<String>,
    /// Archivo del icono, si se encontró.
    pub icon_path: Option<PathBuf>,
    pub terminal: bool,
    /// Clase de sus ventanas, para reconocerla cuando está en primer plano.
    pub window_class: Option<String>,
}

/// Un resultado del buscador.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    /// El resultado de la cuenta que se ha escrito, como se enseña y se copia.
    Answer {
        result: String,
    },
    App(AppEntry),
    /// Buscar el texto en la web.
    Web {
        query: String,
    },
}

pub trait AppCatalog: Send + Sync {
    fn apps(&self) -> Result<Vec<AppEntry>, ServiceError>;
}

/// La aplicación dueña de las ventanas de clase `class`, si se la reconoce: por la clase que
/// declara, por su identificador o por el último tramo de este.
pub fn app_of<'a>(apps: &'a [AppEntry], class: &str) -> Option<&'a AppEntry> {
    let wanted = class.to_lowercase();
    let last = |id: &str| id.rsplit('.').next().unwrap_or(id).to_lowercase();
    apps.iter()
        .find(|app| {
            app.window_class
                .as_deref()
                .is_some_and(|own| own.to_lowercase() == wanted)
        })
        .or_else(|| apps.iter().find(|app| app.id.to_lowercase() == wanted))
        .or_else(|| apps.iter().find(|app| last(&app.id) == last(class)))
}

/// Nombre que se enseña para la aplicación dueña de las ventanas de clase `class`: el de su
/// entrada si se la reconoce y, si no, la clase arreglada (`com.mitchellh.ghostty` → `Ghostty`).
pub fn app_name(apps: &[AppEntry], class: &str) -> String {
    if let Some(app) = app_of(apps, class) {
        return app.name.clone();
    }
    let tail = class.rsplit('.').next().unwrap_or(class);
    let mut letters = tail.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Dirección que busca `query` en la web.
pub fn web_search_url(query: &str) -> String {
    let mut url = String::from(WEB_SEARCH);
    for byte in query.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                url.push(char::from(byte));
            }
            b' ' => url.push('+'),
            other => url.push_str(&format!("%{other:02X}")),
        }
    }
    url
}
