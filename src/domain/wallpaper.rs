//! El fondo de pantalla: cómo se ajusta a la pantalla, y uno de repuesto.

use image::RgbImage;
use image::imageops::{self, FilterType};

#[cfg(test)]
mod tests;

/// Lado mayor, en px, de la copia pequeña del fondo: una miniatura de los espacios no llega a
/// tanto ni en una pantalla de doble densidad.
const SMALL_SIDE: u32 = 768;

/// Fondo de repuesto, siempre igual: zonas claras, oscuras y saturadas, y franjas para ver la lente.
pub fn generated(width: u32, height: u32) -> RgbImage {
    let (width, height) = (width.max(1), height.max(1));
    RgbImage::from_fn(width, height, |x, y| {
        let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
        let mut color = [
            0.10 + 0.85 * (0.9 * u + 0.3 * v).min(1.0),
            0.08 + 0.55 * v * (0.4 + 0.6 * u),
            0.35 + 0.50 * (1.0 - u),
        ];
        // Un sol claro arriba a la derecha.
        let reach =
            ((u - 0.72) * width as f32).hypot((v - 0.30) * height as f32) / (0.14 * height as f32);
        let sun = (1.0 - reach).clamp(0.0, 1.0);
        color = color.map(|channel| channel + (1.0 - channel) * sun * sun * 0.9);
        // Y una sombra profunda abajo a la izquierda.
        let shade = ((u - 0.15).hypot(v - 0.85) / 0.45).clamp(0.0, 1.0);
        color = color.map(|channel| channel * (0.12 + 0.88 * shade));
        if ((x + 2 * y) / 90) % 2 == 0 {
            color = color.map(|channel| channel * 0.80);
        }
        image::Rgb(color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
    })
}

/// Recorta `image` por el centro con la proporción de destino y la lleva a `width` × `height`,
/// como el modo `cover` de hyprpaper. Nunca devuelve una imagen vacía.
pub fn cover(image: &RgbImage, width: u32, height: u32) -> RgbImage {
    let (width, height) = (width.max(1), height.max(1));
    let (source_width, source_height) = image.dimensions();
    if source_width == 0 || source_height == 0 {
        return RgbImage::new(width, height);
    }
    // Lo normal al abrir un panel: lo que hay en pantalla ya es del tamaño de la pantalla.
    if (source_width, source_height) == (width, height) {
        return image.clone();
    }
    let zoom = f64::max(
        f64::from(width) / f64::from(source_width),
        f64::from(height) / f64::from(source_height),
    );
    let crop_width = ((f64::from(width) / zoom).round() as u32).clamp(1, source_width);
    let crop_height = ((f64::from(height) / zoom).round() as u32).clamp(1, source_height);
    let (left, top) = (
        (source_width - crop_width) / 2,
        (source_height - crop_height) / 2,
    );
    let cropped = imageops::crop_imm(image, left, top, crop_width, crop_height).to_image();
    if cropped.dimensions() == (width, height) {
        return cropped;
    }
    imageops::resize(&cropped, width, height, FilterType::Triangle)
}

/// Una copia de `image` con el lado mayor en `SMALL_SIDE` px como mucho: de ella salen las
/// miniaturas de los espacios. Reducir el fondo entero cada vez que se abre su vista cuesta
/// decenas de ms; esta copia se hace una vez por fondo.
pub fn small(image: &RgbImage) -> RgbImage {
    let (width, height) = image.dimensions();
    let long = width.max(height);
    if long <= SMALL_SIDE {
        return image.clone();
    }
    let side = |length: u32| {
        let reduced = u64::from(length) * u64::from(SMALL_SIDE) / u64::from(long);
        u32::try_from(reduced).unwrap_or(SMALL_SIDE).max(1)
    };
    // Cada punto es la media de su bloque: al reducir a menos de la mitad no hace falta más.
    imageops::thumbnail(image, side(width), side(height))
}
