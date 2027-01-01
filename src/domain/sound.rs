//! El volumen de la salida de audio.

use std::time::Duration;

use super::shared::service::{Changed, ServiceError, Watch};

#[cfg(test)]
mod tests;

/// Puntos que mueve el volumen un toque a sus teclas.
pub const STEP: u8 = 5;
/// Lo que se queda a la vista el volumen que asoma, después de su último cambio.
pub const GLANCE: Duration = Duration::from_millis(1500);
/// Lo que se le da al sonido para montarse al entrar en la sesión: aparecen las salidas, se elige
/// una y se le pone el volumen de la última vez. Nada de eso lo ha cambiado nadie: mientras dura,
/// lo que cambie el sistema no asoma.
pub const SETTLING: Duration = Duration::from_secs(5);

/// Volumen, de 0 (nada) a 1 (el máximo).
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Level(f32);

impl Level {
    pub fn new(value: f32) -> Self {
        Self(if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0)
        })
    }

    pub fn get(self) -> f32 {
        self.0
    }

    pub fn percent(self) -> u8 {
        (self.0 * 100.0).round() as u8
    }

    /// Un toque más arriba o más abajo, sin salirse. Va por puntos enteros: veinte veces 0,05
    /// no suman 1.
    pub fn stepped(self, up: bool) -> Self {
        let step = i16::from(STEP);
        let points = i16::from(self.percent()) + if up { step } else { -step };
        Self::new(f32::from(points) / 100.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sound {
    pub level: Level,
    pub muted: bool,
}

/// Cuánto suena, para elegir el icono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loudness {
    Silent,
    Quiet,
    Loud,
}

/// Un toque a las teclas del volumen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nudge {
    Up,
    Down,
    Mute,
}

impl Nudge {
    pub const ALL: [Self; 3] = [Self::Up, Self::Down, Self::Mute];

    /// Cómo se escribe en una orden.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Mute => "mute",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|nudge| nudge.slug() == slug)
    }
}

impl Sound {
    /// Lo que suena de verdad, de 0 a 1: silenciado, nada.
    pub fn audible(&self) -> f32 {
        if self.muted { 0.0 } else { self.level.get() }
    }

    /// Si se ve igual que `other`: el mismo tanto por ciento y el mismo silencio. Entre lo que
    /// se pide y lo que el sistema dice que quedó puede haber décimas, y eso no es un cambio.
    pub fn looks_like(&self, other: &Self) -> bool {
        self.muted == other.muted && self.level.percent() == other.level.percent()
    }

    pub fn loudness(&self) -> Loudness {
        if self.muted || self.level.get() == 0.0 {
            Loudness::Silent
        } else if self.level.get() < 0.5 {
            Loudness::Quiet
        } else {
            Loudness::Loud
        }
    }
}

pub trait SoundPort: Send + Sync {
    fn read(&self) -> Result<Sound, ServiceError>;
    fn set_level(&self, level: Level) -> Result<(), ServiceError>;
    fn set_muted(&self, muted: bool) -> Result<(), ServiceError>;
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}

/// Lleva el volumen a `level`. Subirlo quita el silencio, como al mover el deslizador en macOS.
/// Devuelve cómo queda el sonido.
pub fn turn(port: &dyn SoundPort, was: Sound, level: Level) -> Result<Sound, ServiceError> {
    port.set_level(level)?;
    let muted = was.muted && level.get() == 0.0;
    if was.muted && !muted {
        port.set_muted(false)?;
    }
    Ok(Sound { level, muted })
}
