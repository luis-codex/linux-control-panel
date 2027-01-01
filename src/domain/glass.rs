//! Fabrica cada pieza de cristal a partir de los píxeles que tiene detrás.
//!
//! No usa GPUI ni el compositor: recibe el fondo y devuelve una imagen RGBA. Por eso los dos
//! temas se pueden comparar y probar sin abrir una ventana.

use std::thread;

use image::{RgbImage, Rgba, RgbaImage};

use crate::domain::theme::{Blur, Color, Material, Tinting, Veil};

mod blur;
mod paint;
mod shape;
mod soft;
#[cfg(test)]
mod tests;

use blur::Level;
use shape::{Edge, RoundedRect};
pub use soft::{haze, shade, wash};

/// Dirección hacia la luz: arriba a la izquierda, a 45°.
const LIGHT: [f32; 2] = [-0.707, -0.707];
/// Cuánto se recoge el reflejo en la esquina que mira a la luz y en la contraria.
const GLINT_FOCUS: f32 = 2.5;
/// Parte de la lente, desde el borde, en la que el cristal es más fino y pierde tinte.
const THIN_BAND: f32 = 0.5;
/// Lo que pierde de perfil a la luz, frente a lo que pierde de cara o de espaldas a ella.
const THIN_SIDEWAYS: f32 = 0.55;
/// Lado de la celda con la que se mide si el texto se lee, en px.
const CELL: usize = 8;
const WHITE: [f32; 3] = [1.0; 3];

/// El fondo a tamaño de pantalla, nítido y con dos desenfoques ya calculados.
pub struct Backdrop {
    sharp: RgbImage,
    soft: Level,
    strong: Level,
}

impl Backdrop {
    /// `scale` es el factor de escala de la pantalla: los desenfoques se miden en px lógicos.
    /// `sharp` no puede estar vacía.
    pub fn new(sharp: RgbImage, scale: f32) -> Self {
        let factor = |base: f32| (base * scale).round().max(1.0) as usize;
        // Tres cajas de radio 1 a 1/4 dan una gaussiana de unos 6 px; de radio 3 a 1/8, unos 28 px.
        // Cada desenfoque en su hilo: es lo que más pesa al abrir un panel, y así tarda la mitad.
        let (soft, strong) = thread::scope(|scope| {
            let strong = scope.spawn(|| Level::new(&sharp, factor(8.0), 3));
            let soft = Level::new(&sharp, factor(4.0), 1);
            match strong.join() {
                Ok(strong) => (soft, strong),
                // Si el otro hilo se rompió, se rompe aquí con lo mismo.
                Err(panic) => std::panic::resume_unwind(panic),
            }
        });
        Self {
            sharp,
            soft,
            strong,
        }
    }

    pub fn sharp(&self) -> &RgbImage {
        &self.sharp
    }

    /// Lo que `material` deja ver en el punto (`x`, `y`) de la pantalla, antes del tinte.
    fn through(&self, material: &Material, x: f32, y: f32) -> [f32; 3] {
        let blurred = self.blurred(material.blur, x, y);
        let seen = if material.clarity > 0.0 {
            mix(blurred, self.clear(x, y), material.clarity)
        } else {
            blurred
        };
        saturate(seen, material.saturation)
    }

    /// Lo de detrás en (`x`, `y`), con ese desenfoque.
    fn blurred(&self, blur: Blur, x: f32, y: f32) -> [f32; 3] {
        match blur {
            Blur::Soft => self.soft.sample(x, y),
            // A medio camino entre los dos: se adivinan las formas y no se lee nada.
            Blur::Medium => mix(self.soft.sample(x, y), self.strong.sample(x, y), 0.5),
            Blur::Strong => self.strong.sample(x, y),
        }
    }

    fn clear(&self, x: f32, y: f32) -> [f32; 3] {
        let (width, height) = self.sharp.dimensions();
        let fx = (x - 0.5).clamp(0.0, width.saturating_sub(1) as f32);
        let fy = (y - 0.5).clamp(0.0, height.saturating_sub(1) as f32);
        let (left, top) = (fx.floor() as u32, fy.floor() as u32);
        let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
        let at = |px: u32, py: u32| {
            self.sharp
                .get_pixel(px, py)
                .0
                .map(|channel| f32::from(channel) / 255.0)
        };
        let upper = mix(at(left, top), at(right, top), fx - left as f32);
        let lower = mix(at(left, bottom), at(right, bottom), fx - left as f32);
        mix(upper, lower, fy - top as f32)
    }
}

/// Sitio y forma de una pieza, en px físicos de la pantalla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub radius: f32,
}

impl Piece {
    fn shape(&self) -> RoundedRect {
        RoundedRect::new(self.width as f32, self.height as f32, self.radius)
    }
}

/// Cuánto tinte lleva una pieza.
#[derive(Clone, Copy, Debug)]
pub enum Coverage<'a> {
    /// El mismo en toda ella.
    Even(f32),
    /// En cada punto, el que pide lo que se ve ahí.
    Each(&'a Veil),
}

impl<'a> Coverage<'a> {
    /// El tinte de un juego de piezas del mismo material. Si el material tiñe parejo, todas
    /// llevan el de la que más pide: con tintes distintos parecerían de juegos distintos.
    pub fn for_pieces(backdrop: &Backdrop, pieces: &[Piece], veil: &'a Veil, scale: f32) -> Self {
        match veil.material().tinting {
            Tinting::Adaptive { .. } => Self::Each(veil),
            Tinting::Even => Self::Even(
                pieces
                    .iter()
                    .map(|piece| needed_coverage(backdrop, *piece, veil, scale))
                    .fold(veil.material().tint.a, f32::max),
            ),
        }
    }

    /// Cobertura donde lo que se ve a través del cristal es `seen`.
    pub fn at(&self, seen: Color) -> f32 {
        match self {
            Self::Even(alpha) => *alpha,
            Self::Each(veil) => veil.at(seen),
        }
    }
}

/// Cobertura del tinte que hace falta para que el texto de `veil` se lea en toda la pieza.
///
/// Mide lo que se ve a través de la pieza en celdas de 8 px y se queda con la que más tinte pide.
pub fn needed_coverage(backdrop: &Backdrop, piece: Piece, veil: &Veil, scale: f32) -> f32 {
    let material = veil.material();
    let shape = piece.shape();
    // Ni en el reflejo del filo ni en la franja donde el cristal se afina va texto.
    let margin = thin_band(material).max(2.0) * scale;
    let mut alpha = material.tint.a;
    for top in (0..piece.height as usize).step_by(CELL) {
        for left in (0..piece.width as usize).step_by(CELL) {
            let cell = Cell { left, top, margin };
            if let Some(mean) = cell.mean(backdrop, piece, material, &shape, scale) {
                alpha = alpha.max(veil.at(mean));
            }
        }
    }
    alpha
}

/// Una celda de la pieza. Lo que quede a menos de `margin` del borde no cuenta.
struct Cell {
    left: usize,
    top: usize,
    margin: f32,
}

impl Cell {
    /// Color medio de lo que se ve en la celda, ya doblado por la lente y antes del tinte.
    fn mean(
        &self,
        backdrop: &Backdrop,
        piece: Piece,
        material: &Material,
        shape: &RoundedRect,
        scale: f32,
    ) -> Option<Color> {
        let mut sum = [0.0_f32; 3];
        let mut count = 0_u16;
        for dy in (1..CELL).step_by(2) {
            for dx in (1..CELL).step_by(2) {
                let (x, y) = ((self.left + dx) as f32, (self.top + dy) as f32);
                let edge = shape.edge(x, y);
                if edge.distance < self.margin {
                    continue;
                }
                let (x, y) = (piece.x as f32 + x, piece.y as f32 + y);
                let seen = refracted(backdrop, material, scale, x, y, &edge);
                sum = [sum[0] + seen[0], sum[1] + seen[1], sum[2] + seen[2]];
                count += 1;
            }
        }
        // Una celda casi toda fuera de la zona de texto no decide.
        (count >= 8).then(|| Color::from_rgb(sum.map(|channel| channel / f32::from(count))))
    }
}

/// Pinta la pieza con el tinte que diga `coverage`. Fuera de la forma queda transparente.
pub fn render(
    backdrop: &Backdrop,
    piece: Piece,
    material: &Material,
    coverage: Coverage<'_>,
    scale: f32,
) -> RgbaImage {
    let shape = piece.shape();
    paint::image(piece.width, piece.height, |column, row| {
        let (local_x, local_y) = (column as f32 + 0.5, row as f32 + 0.5);
        let edge = shape.edge(local_x, local_y);
        let opacity = (edge.distance + 0.5).clamp(0.0, 1.0);
        if opacity == 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let (x, y) = (piece.x as f32 + local_x, piece.y as f32 + local_y);
        let seen = refracted(backdrop, material, scale, x, y, &edge);
        let alpha = coverage.at(Color::from_rgb(seen)) * (1.0 - thinning(material, &edge, scale));
        let mut color = mix(seen, material.tint.rgb(), alpha);
        color = glint(color, material, &edge, scale);
        if let Some(line) = material.hairline {
            let cover = (1.0 - (edge.distance - 0.5).max(0.0) / scale).clamp(0.0, 1.0);
            color = mix(color, line.rgb(), line.a * cover);
        }
        if material.noise > 0.0 {
            let speck = grain(piece.x + column as i32, piece.y + row as i32) * 2.0 * material.noise;
            color = color.map(|channel| channel + speck);
        }
        Rgba([
            to_byte(color[0]),
            to_byte(color[1]),
            to_byte(color[2]),
            to_byte(opacity),
        ])
    })
}

/// Lo que se ve en (`x`, `y`). En el canto de la lente la mirada se dobla hacia dentro, y cada
/// canal un poco distinto: de ahí el filo de color. Solo cambia de dónde viene la imagen, no su
/// brillo ni su tinte: el cristal no lleva luces ni sombras por dentro.
fn refracted(
    backdrop: &Backdrop,
    material: &Material,
    scale: f32,
    x: f32,
    y: f32,
    edge: &Edge,
) -> [f32; 3] {
    let Some(lens) = material.lens else {
        return backdrop.through(material, x, y);
    };
    let bulb = lens.bulb * scale;
    if edge.distance >= bulb {
        return backdrop.through(material, x, y);
    }
    let depth = 1.0 - edge.distance.max(0.0) / bulb;
    let shift = lens.displacement * scale * depth * depth;
    let spreads = [1.0 + lens.aberration, 1.0, 1.0 - lens.aberration];
    let mut color = [0.0; 3];
    for (channel, spread) in spreads.into_iter().enumerate() {
        let reach = shift * spread;
        let seen = backdrop.through(
            material,
            x - edge.normal[0] * reach,
            y - edge.normal[1] * reach,
        );
        color[channel] = seen[channel];
    }
    color
}

/// Ancho de la franja del canto donde el cristal se afina, en px lógicos.
fn thin_band(material: &Material) -> f32 {
    match material.lens {
        Some(lens) if lens.thinning > 0.0 => lens.bulb * THIN_BAND,
        _ => 0.0,
    }
}

/// Parte del tinte que pierde este punto por estar en el canto: `Lens::thinning` en el filo y
/// nada donde acaba la franja. Como el reflejo, es mayor de cara y de espaldas a la luz que de
/// perfil: un borde igual por todo el contorno parecería pintado.
fn thinning(material: &Material, edge: &Edge, scale: f32) -> f32 {
    let band = thin_band(material) * scale;
    // Sin franja no se afina nada. Y fuera del filo, donde la distancia es negativa, dividir
    // por una franja de cero no da un número: el punto saldría negro.
    if band <= 0.0 || edge.distance >= band {
        return 0.0;
    }
    let Some(lens) = material.lens else {
        return 0.0;
    };
    let depth = 1.0 - edge.distance.max(0.0) / band;
    let facing = (edge.normal[0] * LIGHT[0] + edge.normal[1] * LIGHT[1]).abs();
    let turned = THIN_SIDEWAYS + (1.0 - THIN_SIDEWAYS) * facing.min(1.0);
    lens.thinning * depth * depth * depth * turned
}

/// El reflejo: una línea fina en el filo, viva en la esquina que mira a la luz y en la contraria,
/// y apagada en las otras dos.
fn glint(color: [f32; 3], material: &Material, edge: &Edge, scale: f32) -> [f32; 3] {
    let Some(rim) = material.rim else {
        return color;
    };
    let line = (1.0 - (edge.distance - 0.5).max(0.0) / (rim.width * scale)).clamp(0.0, 1.0);
    if line == 0.0 {
        return color;
    }
    let facing = edge.normal[0] * LIGHT[0] + edge.normal[1] * LIGHT[1];
    let strength = rim.ambient
        + rim.primary * facing.max(0.0).powf(GLINT_FOCUS)
        + rim.secondary * (-facing).max(0.0).powf(GLINT_FOCUS);
    mix(color, WHITE, (strength * line).min(1.0))
}

fn mix(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    [
        from[0] + (to[0] - from[0]) * amount,
        from[1] + (to[1] - from[1]) * amount,
        from[2] + (to[2] - from[2]) * amount,
    ]
}

fn saturate(color: [f32; 3], amount: f32) -> [f32; 3] {
    let gray = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
    color.map(|channel| (gray + (channel - gray) * amount).clamp(0.0, 1.0))
}

/// Ruido fijo por píxel, entre -0,5 y 0,5: el mismo grano en cada captura.
fn grain(x: i32, y: i32) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2c1b_3c6d);
    hash ^= hash >> 12;
    hash = hash.wrapping_mul(0x297a_2d39);
    hash ^= hash >> 15;
    hash as f32 / u32::MAX as f32 - 0.5
}

fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}
