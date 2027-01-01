//! Lo que suena: título, intérprete y los mandos de reproducción.

use std::path::PathBuf;

use super::shared::service::{Changed, ServiceError, Watch};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Carátula, si el reproductor la da como archivo local.
    pub artwork: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Previous,
    PlayPause,
    Next,
}

pub trait MediaPort: Send + Sync {
    /// `None`: no hay ningún reproductor abierto.
    fn read(&self) -> Result<Option<NowPlaying>, ServiceError>;
    fn send(&self, action: Transport) -> Result<(), ServiceError>;
    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError>;
}
