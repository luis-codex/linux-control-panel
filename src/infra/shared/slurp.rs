//! `slurp`: el usuario marca con el ratón una zona de la pantalla, o elige una de las cajas que
//! se le dan.

use super::process;
use crate::domain::layout::Rect;
use crate::domain::shared::service::ServiceError;

#[cfg(test)]
mod tests;

const PROGRAM: &str = "slurp";
/// Cómo se le pide que escriba la zona: como la lee `grim` y como la lee el grabador.
pub const FOR_GRIM: &str = "%x,%y %wx%h";
pub const SIZE_FIRST: &str = "%wx%h+%x+%y";

/// Las cajas entre las que se elige, una por línea, como las lee `slurp`. Las que no tienen
/// tamaño no van: no habría dónde pulsar.
pub fn boxes(rects: &[Rect]) -> String {
    let whole = |length: f32| length.round() as i64;
    rects
        .iter()
        .filter(|rect| rect.width >= 1.0 && rect.height >= 1.0)
        .map(|rect| {
            format!(
                "{},{} {}x{}\n",
                whole(rect.x),
                whole(rect.y),
                whole(rect.width),
                whole(rect.height)
            )
        })
        .collect()
}

/// Deja marcar una zona o, si se dan, elegir una de las cajas `among`, y la devuelve escrita
/// como diga `format`. `None`: el usuario lo canceló.
pub fn pick(format: &str, among: Option<&[Rect]>) -> Result<Option<String>, ServiceError> {
    let said = match among {
        Some(rects) => process::ask(PROGRAM, &["-r", "-f", format], &boxes(rects)),
        // Espera a que el usuario marque la zona: sin plazo.
        None => process::patient(PROGRAM, &["-f", format]),
    };
    match said {
        Ok(region) => Ok(Some(region.trim().to_string()).filter(|region| !region.is_empty())),
        // Con Esc `slurp` sale con error: el usuario lo canceló.
        Err(ServiceError::Failed { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}
