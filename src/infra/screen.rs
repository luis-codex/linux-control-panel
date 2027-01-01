//! La pantalla, con `grim` (capturarla) y `slurp` (elegir con el ratón una zona o una ventana).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use image::RgbImage;

use crate::domain::clock::ClockPort;
use crate::domain::layout::Rect;
use crate::domain::screen::{Area, ScreenPort};
use crate::domain::shared::service::ServiceError;
use crate::infra::shared::{notify, process, slurp};

/// En nombre de quién se avisa de que la captura está guardada.
const APP: &str = "Captura de pantalla";

#[cfg(test)]
mod tests;

pub struct GrimScreen {
    /// Carpeta donde se guardan las capturas.
    folder: PathBuf,
    clock: Arc<dyn ClockPort>,
}

impl GrimScreen {
    pub fn new(folder: PathBuf, clock: Arc<dyn ClockPort>) -> Self {
        Self { folder, clock }
    }

    /// La carpeta `Screenshots` dentro de las imágenes del usuario.
    pub fn default_folder() -> PathBuf {
        let pictures = process::run("xdg-user-dir", &["PICTURES"])
            .ok()
            .map(|said| PathBuf::from(said.trim()))
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures")
            });
        pictures.join("Screenshots")
    }
}

impl ScreenPort for GrimScreen {
    fn snapshot(&self) -> Result<RgbImage, ServiceError> {
        // PPM: sin comprimir, que es lo más rápido de escribir y de leer.
        let bytes = process::output("grim", &["-t", "ppm", "-"])?;
        parse_ppm(bytes).ok_or_else(|| ServiceError::Unreadable {
            command: "grim -t ppm -".to_string(),
            text: "no es una imagen PPM de 8 bits".to_string(),
        })
    }

    fn capture(&self, area: Area, windows: &[Rect]) -> Result<Option<PathBuf>, ServiceError> {
        let region = match area {
            Area::Screen => None,
            // Sin ventanas no hay entre qué elegir.
            Area::Window if windows.is_empty() => return Ok(None),
            Area::Region | Area::Window => {
                let among = (area == Area::Window).then_some(windows);
                match slurp::pick(slurp::FOR_GRIM, among)? {
                    Some(region) => Some(region),
                    None => return Ok(None),
                }
            }
        };
        fs::create_dir_all(&self.folder).map_err(|error| ServiceError::Failed {
            command: format!("crear {}", self.folder.display()),
            detail: error.to_string(),
        })?;
        let name = format!("{}.png", self.clock.now().stamp());
        let path = self.folder.join(&name);
        let file = path.to_string_lossy();
        match &region {
            Some(region) => process::run("grim", &["-g", region, &file])?,
            None => process::run("grim", &[&file])?,
        };
        // También al portapapeles. Si eso falla, la captura ya está guardada.
        let copied = process::feed("wl-copy", &["--type", "image/png"], &path);
        if let Err(error) = &copied {
            eprintln!("linux-control-panel: la captura no se copió al portapapeles: {error}");
        }
        let said = match copied {
            Ok(()) => format!("{name} · copiada al portapapeles"),
            Err(_) => name,
        };
        notify::send(APP, "Captura guardada", &said, Some(&path));
        Ok(Some(path))
    }
}

/// La siguiente palabra de la cabecera de un PPM, saltando blancos y comentarios.
fn header_word<'a>(bytes: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    loop {
        while bytes.get(*at)?.is_ascii_whitespace() {
            *at += 1;
        }
        if *bytes.get(*at)? != b'#' {
            break;
        }
        while *bytes.get(*at)? != b'\n' {
            *at += 1;
        }
    }
    let start = *at;
    while !bytes.get(*at)?.is_ascii_whitespace() {
        *at += 1;
    }
    bytes.get(start..*at)
}

/// Una imagen PPM binaria (`P6`) de 8 bits por canal: lo que escribe `grim -t ppm`.
fn parse_ppm(mut bytes: Vec<u8>) -> Option<RgbImage> {
    let number = |word: &[u8]| std::str::from_utf8(word).ok()?.parse::<u32>().ok();
    let mut at = 0;
    if header_word(&bytes, &mut at)? != b"P6" {
        return None;
    }
    let width = number(header_word(&bytes, &mut at)?)?;
    let height = number(header_word(&bytes, &mut at)?)?;
    if number(header_word(&bytes, &mut at)?)? != 255 {
        return None;
    }
    // Un solo blanco separa la cabecera de los píxeles.
    at += 1;
    let length = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(3)?;
    if bytes.len() < at.checked_add(length)? {
        return None;
    }
    bytes.drain(..at);
    bytes.truncate(length);
    RgbImage::from_raw(width, height, bytes)
}
