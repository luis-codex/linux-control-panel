//! Un aviso tal como llega por D-Bus, y lo que de él entiende el escritorio.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use zbus::zvariant::OwnedValue;

use crate::domain::notifications::{Action, Message, Timeout, Urgency};

/// Las pistas que cuentan dónde está la imagen del aviso, con los nombres de las tres
/// versiones de la especificación.
const IMAGE_HINTS: [&str; 2] = ["image-path", "image_path"];
/// Las pistas con las que una aplicación pide que su aviso sustituya al anterior del mismo
/// asunto (el volumen, el brillo) en vez de apilarse.
const TAG_HINTS: [&str; 2] = ["x-canonical-private-synchronous", "x-dunst-stack-tag"];

/// Los argumentos de `Notify`, ya sin tipos de D-Bus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Letter {
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    /// Clave y rótulo de cada acción, una detrás de otra.
    pub actions: Vec<String>,
    pub urgency: Option<u8>,
    pub transient: bool,
    pub image: Option<String>,
    pub desktop_entry: Option<String>,
    pub tag: Option<String>,
    /// Milisegundos; -1, lo que decida el escritorio; 0, hasta que alguien lo quite.
    pub expire_timeout: i32,
}

fn text(hints: &HashMap<String, OwnedValue>, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        let text: &str = hints.get(*name)?.downcast_ref().ok()?;
        (!text.is_empty()).then(|| text.to_string())
    })
}

/// Un número pequeño, venga con el tipo que venga: cada aplicación lo manda a su manera.
fn number(hints: &HashMap<String, OwnedValue>, name: &str) -> Option<u8> {
    let value = hints.get(name)?;
    value
        .downcast_ref::<u8>()
        .ok()
        .or_else(|| u8::try_from(value.downcast_ref::<i32>().ok()?).ok())
        .or_else(|| u8::try_from(value.downcast_ref::<u32>().ok()?).ok())
        .or_else(|| value.downcast_ref::<bool>().ok().map(u8::from))
}

impl Letter {
    pub fn read(
        app_name: String,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: &HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> Self {
        Self {
            app_name,
            app_icon,
            summary,
            body,
            actions,
            urgency: number(hints, "urgency"),
            transient: number(hints, "transient").is_some_and(|value| value != 0),
            image: text(hints, &IMAGE_HINTS),
            desktop_entry: text(hints, &["desktop-entry"]),
            tag: text(hints, &TAG_HINTS),
            expire_timeout,
        }
    }

    /// Lo que el escritorio enseña de este aviso. `find_icon` da el archivo de un icono por su
    /// nombre o por su ruta.
    pub fn message(self, find_icon: impl Fn(&str) -> Option<PathBuf>) -> Message {
        // La imagen del aviso antes que el icono de la aplicación, como pide la especificación.
        let icon = [
            self.image.as_deref(),
            Some(self.app_icon.as_str()),
            self.desktop_entry.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(|name| name.strip_prefix("file://").unwrap_or(name))
        .filter(|name| !name.is_empty())
        .find_map(find_icon);
        // Vienen de dos en dos: lo que se devuelve a la aplicación y lo que se enseña.
        let actions = self
            .actions
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[key, label]| Action {
                key: key.clone(),
                label: label.clone(),
            })
            .collect();
        Message {
            app: self.app_name,
            summary: self.summary,
            body: self.body,
            icon,
            urgency: match self.urgency {
                Some(0) => Urgency::Low,
                Some(2) => Urgency::Critical,
                _ => Urgency::Normal,
            },
            timeout: match self.expire_timeout {
                0 => Timeout::Never,
                wanted if wanted > 0 => {
                    Timeout::After(Duration::from_millis(u64::from(wanted.unsigned_abs())))
                }
                _ => Timeout::Default,
            },
            transient: self.transient,
            actions,
        }
        .tidied()
    }
}
