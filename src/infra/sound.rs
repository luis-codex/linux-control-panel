//! El volumen de la salida de audio por PipeWire: `wpctl` lo lee y lo cambia, y `pactl` avisa de
//! los cambios.

use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::domain::sound::{Level, Sound, SoundPort};
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

/// La salida por defecto, como la nombra WirePlumber.
const SINK: &str = "@DEFAULT_AUDIO_SINK@";

pub struct WpctlSound;

impl SoundPort for WpctlSound {
    fn read(&self) -> Result<Sound, ServiceError> {
        let said = process::run("wpctl", &["get-volume", SINK])?;
        parse_volume(&said).ok_or_else(|| ServiceError::Unreadable {
            command: "wpctl get-volume".to_string(),
            text: said.trim().to_string(),
        })
    }

    fn set_level(&self, level: Level) -> Result<(), ServiceError> {
        let value = format!("{:.2}", level.get());
        process::run("wpctl", &["set-volume", SINK, &value]).map(drop)
    }

    fn set_muted(&self, muted: bool) -> Result<(), ServiceError> {
        let value = if muted { "1" } else { "0" };
        process::run("wpctl", &["set-mute", SINK, value]).map(drop)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        process::follow("pactl", &["subscribe"], move |line| {
            if concerns_output(line) {
                changed();
            }
        })
    }
}

/// `Volume: 0.50` o `Volume: 0.50 [MUTED]`.
fn parse_volume(said: &str) -> Option<Sound> {
    let mut words = said.trim().strip_prefix("Volume:")?.split_whitespace();
    let level: f32 = words.next()?.parse().ok()?;
    Some(Sound {
        level: Level::new(level),
        muted: words.any(|word| word == "[MUTED]"),
    })
}

/// Si una línea de `pactl subscribe` puede haber cambiado el volumen de la salida o qué
/// dispositivos de audio hay: un cambio en una salida, en una entrada o en el servidor (otro
/// dispositivo por defecto). La línea vacía es un relanzamiento.
fn concerns_output(line: &str) -> bool {
    line.is_empty()
        || line.contains("on sink #")
        || line.contains("on source #")
        || line.contains("on server")
}
