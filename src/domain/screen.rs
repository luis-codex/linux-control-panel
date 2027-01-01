//! La pantalla: lo que se ve en ella ahora, las capturas que pide el usuario y su grabación.

use std::path::PathBuf;
use std::time::Duration;

use image::RgbImage;

use super::layout::Rect;
use super::recording::Recording;
use super::shared::service::ServiceError;

/// Qué parte de la pantalla se captura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    /// Todo lo que se ve.
    Screen,
    /// La zona que el usuario marque con el ratón.
    Region,
    /// La ventana que el usuario elija.
    Window,
}

pub trait ScreenPort: Send + Sync {
    /// Lo que hay en pantalla ahora, en px físicos. Con esto se pinta el cristal de los paneles.
    fn snapshot(&self) -> Result<RgbImage, ServiceError>;
    /// Guarda como imagen lo que hay en `area`. Una zona la marca el usuario con el ratón, y una
    /// ventana la elige entre `windows`, que dice dónde está cada una en px lógicos. `None`: lo
    /// canceló, o no había entre qué elegir.
    fn capture(&self, area: Area, windows: &[Rect]) -> Result<Option<PathBuf>, ServiceError>;
}

/// La grabación de la pantalla en un vídeo.
pub trait RecorderPort: Send + Sync {
    /// Si en este equipo hay con qué grabar.
    fn is_available(&self) -> bool;
    /// Empieza a grabar, como diga `how`, la pantalla entera o, con `region`, la zona que el
    /// usuario marque con el ratón. `false`: canceló al marcarla.
    fn start(&self, region: bool, how: Recording) -> Result<bool, ServiceError>;
    /// Deja de grabar. Dice dónde quedó el vídeo, si se estaba grabando.
    fn stop(&self) -> Result<Option<PathBuf>, ServiceError>;
    /// Cuánto lleva grabando. `None`: no se graba.
    fn elapsed(&self) -> Option<Duration>;

    fn is_recording(&self) -> bool {
        self.elapsed().is_some()
    }
}

#[cfg(test)]
mod tests;

/// Una captura sin sus `rows` filas de arriba, las de la barra: quedan como la fila de justo
/// debajo. Detrás de los paneles está el escritorio, no la barra; sin esto, al desenfocar, las
/// letras de la barra se correrían hacia abajo.
pub fn without_strip(mut image: RgbImage, rows: u32) -> RgbImage {
    let row = image.width() as usize * 3;
    let rows = rows.min(image.height().saturating_sub(1)) as usize;
    if row == 0 || rows == 0 {
        return image;
    }
    let (strip, rest) = image.split_at_mut(rows * row);
    for line in strip.chunks_exact_mut(row) {
        line.copy_from_slice(&rest[..row]);
    }
    image
}
