//! Lo que se pinta detrás sin ser una pieza: no tiene canto, reflejo ni sombra, y se funde con lo
//! que lo rodea.

use image::{Rgba, RgbaImage};

use super::{Backdrop, Piece, paint, to_byte};
use crate::domain::theme::{Color, Haze};

#[cfg(test)]
mod tests;

/// De 0 a 1 sin esquinas: arranca y llega despacio.
fn eased(along: f32) -> f32 {
    let along = along.clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// El fondo desenfocado de `haze` con la forma de `piece`. No tiene canto: en el borde es
/// transparente y hacia dentro gana cuerpo poco a poco, hasta el que le toca (`Haze::body`) a
/// `Haze::feather` px. Pintado sobre la pantalla, lo nítido se va desenfocando sin que se vea
/// dónde empieza.
///
/// `ceiling` es la y, en px físicos, de donde cuelga la pieza: por encima no hay nada, y hacia
/// ella se va igual que hacia el borde. Así no acaba en un corte bajo la barra.
pub fn haze(backdrop: &Backdrop, piece: Piece, haze: &Haze, ceiling: f32, scale: f32) -> RgbaImage {
    let shape = piece.shape();
    let feather = (haze.feather * scale).max(1.0);
    let whole = haze.body.clamp(0.0, 1.0);
    paint::image(piece.width, piece.height, |column, row| {
        let (local_x, local_y) = (column as f32 + 0.5, row as f32 + 0.5);
        let (x, y) = (piece.x as f32 + local_x, piece.y as f32 + local_y);
        let inward = shape.edge(local_x, local_y).distance.min(y - ceiling);
        let body = whole * eased(inward / feather);
        if body <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let color = backdrop.blurred(haze.blur, x, y);
        Rgba([
            to_byte(color[0]),
            to_byte(color[1]),
            to_byte(color[2]),
            to_byte(body),
        ])
    })
}

/// Un velo de un solo color para una franja sin fondo: tapa `alpha` arriba y en las últimas
/// `fade` filas se va hasta nada, para que la franja no acabe en una raya. No lleva nada de lo
/// que hay detrás: lo que quede debajo, como la sombra de una ventana, se sigue viendo.
pub fn wash(width: u32, height: u32, tint: Color, alpha: f32, fade: u32) -> RgbaImage {
    let [red, green, blue] = tint.rgb().map(to_byte);
    let fade = fade.clamp(1, height.max(1));
    RgbaImage::from_fn(width, height, |_, row| {
        let left = (height - 1 - row) as f32 / fade as f32;
        Rgba([red, green, blue, to_byte(alpha * eased(left))])
    })
}

/// Un velo de un solo color con la forma de `piece` y sin canto, para un texto que va suelto
/// sobre el escritorio: tapa `alpha` por dentro y hacia el borde se va hasta nada a lo largo de
/// `feather` px físicos.
pub fn shade(piece: Piece, tint: Color, alpha: f32, feather: f32) -> RgbaImage {
    let [red, green, blue] = tint.rgb().map(to_byte);
    let shape = piece.shape();
    let feather = feather.max(1.0);
    paint::image(piece.width, piece.height, |column, row| {
        let inward = shape.edge(column as f32 + 0.5, row as f32 + 0.5).distance;
        Rgba([red, green, blue, to_byte(alpha * eased(inward / feather))])
    })
}
