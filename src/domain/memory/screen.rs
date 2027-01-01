//! La pantalla y su grabación, en memoria.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use image::RgbImage;

use super::locked;
use crate::domain::layout::Rect;
use crate::domain::recording::Recording;
use crate::domain::screen::{Area, RecorderPort, ScreenPort};
use crate::domain::shared::service::ServiceError;

/// Una pantalla que enseña siempre la misma imagen, o que no se deja capturar.
pub struct MemoryScreen {
    picture: Option<RgbImage>,
    shots: Mutex<Vec<(Area, usize)>>,
}

impl MemoryScreen {
    pub fn new(picture: Option<RgbImage>) -> Self {
        Self {
            picture,
            shots: Mutex::new(Vec::new()),
        }
    }

    /// Cuántas capturas se han pedido.
    pub fn captures(&self) -> u32 {
        locked(&self.shots).len() as u32
    }

    /// Las capturas que se han pedido: de qué, y entre cuántas ventanas se daba a elegir.
    pub fn shots(&self) -> Vec<(Area, usize)> {
        locked(&self.shots).clone()
    }
}

impl ScreenPort for MemoryScreen {
    fn snapshot(&self) -> Result<RgbImage, ServiceError> {
        self.picture
            .clone()
            .ok_or_else(|| ServiceError::Missing("grim".to_string()))
    }

    fn capture(&self, area: Area, windows: &[Rect]) -> Result<Option<PathBuf>, ServiceError> {
        locked(&self.shots).push((area, windows.len()));
        Ok(None)
    }
}

/// Un grabador que solo apunta lo que se le pide.
pub struct MemoryRecorder {
    available: bool,
    /// Desde cuándo graba, si graba.
    recording: Mutex<Option<Instant>>,
    /// Las grabaciones que se han empezado: de cada una, si era de una zona y con qué ajustes.
    runs: Mutex<Vec<(bool, Recording)>>,
    /// Lo que dice que lleva grabando, cuando no es lo que marca el reloj.
    frozen: Mutex<Option<Duration>>,
}

impl MemoryRecorder {
    pub fn new(available: bool) -> Self {
        Self {
            available,
            recording: Mutex::new(None),
            runs: Mutex::new(Vec::new()),
            frozen: Mutex::new(None),
        }
    }

    /// Las grabaciones que se han empezado: de cada una, si era de una zona.
    pub fn runs(&self) -> Vec<bool> {
        locked(&self.runs)
            .iter()
            .map(|(region, _)| *region)
            .collect()
    }

    /// Con qué ajustes se pidió cada una.
    pub fn takes(&self) -> Vec<Recording> {
        locked(&self.runs).iter().map(|(_, how)| *how).collect()
    }

    /// Desde ahora, mientras grabe, dice que lleva `elapsed`, pase el tiempo que pase.
    pub fn freeze(&self, elapsed: Duration) {
        *locked(&self.frozen) = Some(elapsed);
    }

    /// La grabación se corta sola, como si el programa que graba se cerrase.
    pub fn cut(&self) {
        *locked(&self.recording) = None;
    }
}

impl RecorderPort for MemoryRecorder {
    fn is_available(&self) -> bool {
        self.available
    }

    fn start(&self, region: bool, how: Recording) -> Result<bool, ServiceError> {
        if !self.available {
            return Err(ServiceError::Missing("gpu-screen-recorder".to_string()));
        }
        *locked(&self.recording) = Some(Instant::now());
        locked(&self.runs).push((region, how));
        Ok(true)
    }

    fn stop(&self) -> Result<Option<PathBuf>, ServiceError> {
        let was = locked(&self.recording).take();
        Ok(was.map(|_| PathBuf::from("grabacion.mp4")))
    }

    fn elapsed(&self) -> Option<Duration> {
        let since = (*locked(&self.recording))?;
        Some(locked(&self.frozen).unwrap_or_else(|| since.elapsed()))
    }
}
