//! El volumen que asoma cuando cambia: una cápsula con el nombre de la salida de audio y su
//! pista entre dos altavoces, como la de macOS Tahoe. Va abajo, en el centro de la pantalla y
//! separada del borde: donde macOS lo enseñaba antes de llevarlo bajo la barra.

use super::{BAR_HEIGHT, Layout, PANEL_GAP, Rect};
use crate::domain::sound::STEP;

#[cfg(test)]
mod tests;

/// Ancho y alto de la cápsula, y su radio.
const HUD: (f32, f32) = (288.0, 62.0);
pub const HUD_RADIUS: f32 = 22.0;
/// Lo que la cápsula se separa del borde de abajo, en partes del alto de la pantalla: abajo, pero
/// sin pegarse a él.
const HUD_LIFT: f32 = 0.14;
/// Aire a los lados de lo que lleva dentro.
const PAD: f32 = 16.0;
/// El renglón del nombre: dónde empieza, desde lo alto de la cápsula, y su alto.
const NAME: (f32, f32) = (11.0, 15.0);
/// A qué altura va el centro de la pista y de sus iconos, desde lo alto de la cápsula.
const ROW: f32 = 40.0;
/// Lado de la caja de un icono. Su dibujo deja en blanco [`GLYPH_LEAD`] a la izquierda, y el del
/// altavoz que suena llega hasta [`GLYPH_REACH`].
pub const HUD_GLYPH: f32 = 22.0;
const GLYPH_LEAD: f32 = 2.0;
const GLYPH_REACH: f32 = 19.0;
/// Lo que separa la pista de la caja de cada altavoz: a la izquierda menos, que el dibujo solo
/// llena su caja cuando lleva el aspa de silenciado.
const TRACK_GAPS: (f32, f32) = (2.0, 5.0);
/// Grosor de la pista y de lo que lleva lleno.
pub const HUD_TRACK: f32 = 2.0;
pub const HUD_FILL: f32 = 4.0;
/// Las marcas de bajo la pista, una por cada toque a las teclas del volumen: cuántas, su lado,
/// lo que se meten desde cada extremo de la pista y lo que baja su centro desde el de ella.
pub const HUD_TICKS: usize = 100 / STEP as usize + 1;
pub const HUD_TICK: f32 = 2.0;
const TICK_INSET: f32 = 5.0;
const TICK_DROP: f32 = 6.0;

/// Dónde va cada cosa del volumen que asoma, en px de pantalla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudPlace {
    pub capsule: Rect,
    /// El renglón del nombre de la salida.
    pub name: Rect,
    /// La pista entera, con el grosor de lo que lleva lleno.
    pub track: Rect,
    /// Las cajas de los dos altavoces: el que calla y el que suena.
    pub quiet: Rect,
    pub loud: Rect,
}

impl HudPlace {
    /// Lo que la pista lleva lleno con el volumen en `level`, de 0 a 1.
    pub fn filled(&self, level: f32) -> f32 {
        self.track.width * level.clamp(0.0, 1.0)
    }

    /// El centro de la marca `index`, de izquierda a derecha. Van a pasos iguales y algo metidas
    /// desde los extremos, como en macOS: así caen todas en px enteros.
    pub fn tick(&self, index: usize) -> (f32, f32) {
        let last = HUD_TICKS - 1;
        let along = index.min(last) as f32 / last as f32;
        (
            self.track.x + TICK_INSET + (self.track.width - 2.0 * TICK_INSET) * along,
            self.track.y + self.track.height / 2.0 + TICK_DROP,
        )
    }
}

impl Layout {
    /// El volumen que asoma: abajo, centrado y separado del borde [`HUD_LIFT`] del alto de la
    /// pantalla. En px enteros, y nunca más arriba de donde cuelgan los paneles.
    pub fn hud(&self) -> HudPlace {
        let stage = self.stage;
        let lift = (stage.height * HUD_LIFT).round();
        let capsule = Rect {
            x: (stage.x + (stage.width - HUD.0) / 2.0).round(),
            y: (stage.bottom() - lift - HUD.1)
                .round()
                .max(BAR_HEIGHT + PANEL_GAP),
            width: HUD.0,
            height: HUD.1,
        };
        let row = capsule.y + ROW;
        let glyph = |x: f32| Rect {
            x,
            y: row - HUD_GLYPH / 2.0,
            width: HUD_GLYPH,
            height: HUD_GLYPH,
        };
        let quiet = glyph(capsule.x + PAD - GLYPH_LEAD);
        let loud = glyph(capsule.right() - PAD - GLYPH_REACH);
        let start = quiet.right() + TRACK_GAPS.0;
        HudPlace {
            capsule,
            name: Rect {
                x: capsule.x + PAD,
                y: capsule.y + NAME.0,
                width: capsule.width - 2.0 * PAD,
                height: NAME.1,
            },
            track: Rect {
                x: start,
                y: row - HUD_FILL / 2.0,
                width: loud.x - TRACK_GAPS.1 - start,
                height: HUD_FILL,
            },
            quiet,
            loud,
        }
    }
}
