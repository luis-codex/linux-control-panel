//! Las imágenes de las ventanas de la vista de los espacios, ya del tamaño al que se pintan.

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{RenderImage, Window};
use image::{RgbaImage, imageops};

use super::{Scene, render_image};
use crate::domain::layout::{Rect, Visible};
use crate::domain::previews::Album;

/// Un trozo de una imagen, en px: de dónde sale (x, y) y cuánto mide.
type Crop = (u32, u32, u32, u32);

/// La imagen de una ventana lista para pintar: de cuál salió, qué trozo de ella, a qué tamaño
/// (px físicos) y ella.
pub(super) struct WindowImage {
    pub(super) source: Arc<RgbaImage>,
    crop: Crop,
    pub(super) size: (u32, u32),
    pub(super) image: Arc<RenderImage>,
}

/// El trozo de una imagen de `whole` px que corresponde a la parte `part` de la ventana.
fn crop_of(whole: (u32, u32), part: Rect) -> Crop {
    let edge = |at: f32, length: u32| (at.clamp(0.0, 1.0) * length as f32).round() as u32;
    let (left, top) = (edge(part.x, whole.0), edge(part.y, whole.1));
    let (right, bottom) = (edge(part.right(), whole.0), edge(part.bottom(), whole.1));
    // Por poco que se vea, un px: y dentro de la imagen.
    let (left, top) = (
        left.min(whole.0.saturating_sub(1)),
        top.min(whole.1.saturating_sub(1)),
    );
    (
        left,
        top,
        right.saturating_sub(left).max(1),
        bottom.saturating_sub(top).max(1),
    )
}

/// El trozo `crop` de `preview`, reducido a `size` si es mayor.
fn pictured(preview: &RgbaImage, crop: Crop, size: (u32, u32)) -> RgbaImage {
    let (x, y, width, height) = crop;
    let part = if (width, height) == preview.dimensions() {
        Cow::Borrowed(preview)
    } else {
        Cow::Owned(imageops::crop_imm(preview, x, y, width, height).to_image())
    };
    if size.0 <= width && size.1 <= height && size != (width, height) {
        shrunk(&part, size)
    } else {
        // Ya es de ese tamaño, o más pequeña: se pinta tal cual.
        part.into_owned()
    }
}

/// `image` reducida a `size`. Cada px pesa lo que se ve: uno transparente no presta su color,
/// que suele ser negro, a los que tiene al lado. Sin eso, el borde redondo de una ventana clara
/// saldría con un cerco oscuro.
fn shrunk(image: &RgbaImage, size: (u32, u32)) -> RgbaImage {
    if image.pixels().all(|pixel| pixel[3] == u8::MAX) {
        return imageops::thumbnail(image, size.0, size.1);
    }
    let whole = u16::from(u8::MAX);
    let mut weighted = image.clone();
    for pixel in weighted.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u16::from(*channel) * alpha + whole / 2) / whole) as u8;
        }
    }
    let mut small = imageops::thumbnail(&weighted, size.0, size.1);
    for pixel in small.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 {
            pixel.0 = [0; 4];
            continue;
        }
        for channel in &mut pixel.0[..3] {
            *channel = ((u16::from(*channel) * whole + alpha / 2) / alpha).min(whole) as u8;
        }
    }
    small
}

impl Scene {
    /// Px físicos por px lógico de la pantalla para la que se fabricó todo.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Lo que se ve (`seen`) de la ventana `id`, sacado de su imagen `preview` y reducido al
    /// tamaño exacto de su sitio: así no lo tiene que encoger la tarjeta gráfica, que lo hace
    /// con dientes.
    pub fn window(
        &mut self,
        id: &str,
        preview: &Arc<RgbaImage>,
        seen: Visible,
    ) -> Arc<RenderImage> {
        let scale = self.scale;
        let physical = |length: f32| (length * scale).round().max(1.0) as u32;
        let size = (physical(seen.place.width), physical(seen.place.height));
        let crop = crop_of(preview.dimensions(), seen.part);
        if let Some(made) = self.windows.get(id)
            && Arc::ptr_eq(&made.source, preview)
            && made.size == size
            && made.crop == crop
        {
            return made.image.clone();
        }
        let image = render_image(pictured(preview, crop, size));
        let made = WindowImage {
            source: preview.clone(),
            crop,
            size,
            image: image.clone(),
        };
        if let Some(old) = self.windows.insert(id.to_string(), made) {
            self.stale.push(old.image);
        }
        image
    }

    /// Suelta las texturas de las imágenes que ya no se pintan: las que se cambiaron por otra,
    /// sean de una ventana o el cristal de un fotograma anterior, y las de ventanas de las que
    /// `album` ya no guarda esa imagen.
    pub fn sweep_windows(&mut self, album: &Album, window: &mut Window) {
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.windows)
            .into_iter()
            .partition(|(id, made)| album.holds(id, &made.source));
        self.windows = kept.into_iter().collect();
        let stale = std::mem::take(&mut self.stale);
        for image in gone.into_iter().map(|(_, made)| made.image).chain(stale) {
            if let Err(error) = window.drop_image(image) {
                eprintln!("linux-control-panel: no se pudo liberar una textura: {error:#}");
            }
        }
    }
}
