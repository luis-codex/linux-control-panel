//! El modo claro u oscuro del sistema: la clave `color-scheme` de GNOME, que siguen GTK, el
//! portal de escritorio y, con ellos, casi todas las aplicaciones.

use crate::domain::color_scheme::ColorSchemePort;
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::domain::theme::Appearance;
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

const SCHEMA: &str = "org.gnome.desktop.interface";
const KEY: &str = "color-scheme";

pub struct GsettingsColorScheme;

impl ColorSchemePort for GsettingsColorScheme {
    fn read(&self) -> Result<Appearance, ServiceError> {
        Ok(parse_scheme(&process::run(
            "gsettings",
            &["get", SCHEMA, KEY],
        )?))
    }

    fn set(&self, appearance: Appearance) -> Result<(), ServiceError> {
        let value = match appearance {
            Appearance::Dark => "prefer-dark",
            Appearance::Light => "prefer-light",
        };
        process::run("gsettings", &["set", SCHEMA, KEY, value]).map(drop)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        process::follow("gsettings", &["monitor", SCHEMA, KEY], move |_| changed())
    }
}

/// `'prefer-dark'` es oscuro; `'default'` y `'prefer-light'`, claro.
fn parse_scheme(said: &str) -> Appearance {
    if said.contains("dark") {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}
