//! Con qué se graba la pantalla: lo elige el usuario en el detalle de captura y se guarda con
//! sus ajustes. Y cuánto lleva una grabación, como lo dice la barra.

use std::time::Duration;

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// Cuánto se cuida la imagen. A más calidad, más ocupa el vídeo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    Medium,
    High,
    #[default]
    VeryHigh,
    Ultra,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Medium, Self::High, Self::VeryHigh, Self::Ultra];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Medium => "Media",
            Self::High => "Alta",
            Self::VeryHigh => "Muy alta",
            Self::Ultra => "Ultra",
        }
    }

    /// Como se guarda en los ajustes.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Medium => "medium",
            Self::High => "high",
            Self::VeryHigh => "very-high",
            Self::Ultra => "ultra",
        }
    }
}

/// Fotogramas por segundo del vídeo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "i64", into = "u32")]
pub struct Fps(u32);

impl Fps {
    /// Entre los que se elige en el panel.
    pub const CHOICES: [Self; 3] = [Self(30), Self(60), Self(120)];
    /// Lo menos y lo más que se le pide al grabador. Un archivo de ajustes escrito a mano con
    /// otra cosa se lleva al extremo más cercano.
    const RANGE: (i64, i64) = (5, 240);

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for Fps {
    fn default() -> Self {
        Self(60)
    }
}

impl From<i64> for Fps {
    fn from(value: i64) -> Self {
        let value = value.clamp(Self::RANGE.0, Self::RANGE.1);
        Self(u32::try_from(value).unwrap_or(60))
    }
}

impl From<Fps> for u32 {
    fn from(fps: Fps) -> Self {
        fps.0
    }
}

/// Con qué se graba.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Recording {
    pub quality: Quality,
    pub fps: Fps,
    /// Se graba lo que suena en el equipo.
    pub system_audio: bool,
    /// Se graba el micrófono.
    pub microphone: bool,
}

impl Default for Recording {
    /// Como graba el programa si no se le dice nada, más lo que suena en el equipo. El
    /// micrófono no: eso lo decide quien graba.
    fn default() -> Self {
        Self {
            quality: Quality::default(),
            fps: Fps::default(),
            system_audio: true,
            microphone: false,
        }
    }
}

impl Recording {
    /// De dónde sale el sonido, en una palabra.
    pub const fn audio(self) -> &'static str {
        match (self.system_audio, self.microphone) {
            (true, true) => "system+mic",
            (true, false) => "system",
            (false, true) => "mic",
            (false, false) => "none",
        }
    }
}

/// Margen al esperar al segundo siguiente: que al mirar ya haya pasado.
const MARGIN: Duration = Duration::from_millis(15);

/// Cuánto lleva una grabación, como lo dice la barra: `0:07`, `12:34`, `1:02:03`.
pub fn timer(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Lo que falta para que eso cambie: hasta entonces no hay nada nuevo que pintar.
pub fn until_next_second(elapsed: Duration) -> Duration {
    Duration::from_secs(1) - Duration::from_nanos(u64::from(elapsed.subsec_nanos())) + MARGIN
}
