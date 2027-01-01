//! El detalle de un control del panel: una pieza del ancho del panel, que cuelga donde él y crece
//! hacia abajo con sus renglones.

use super::{Layout, Rect};

/// Aire por dentro de la pieza, a los lados y debajo del último renglón.
pub const DETAIL_PAD: f32 = 8.0;
/// Radio del resalte de un renglón: concéntrico con la pieza.
pub const DETAIL_ROW_RADIUS: f32 = 12.0;
/// Diámetro del disco de un renglón y del botón de volver.
pub const DETAIL_DISC: f32 = 28.0;
/// Aire que la pieza deja con el borde de abajo de la pantalla.
const FLOOR: f32 = 16.0;
/// Alto que la pieza no pasa aunque la pantalla dé para más: con más renglones, se desplazan.
const TALLEST: f32 = 460.0;

/// Un renglón del detalle. De ellos sale el alto de la pieza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailLine {
    /// El nombre del control, cómo volver y su interruptor.
    Header,
    /// El deslizador de volumen.
    Slider,
    /// Título de un grupo.
    Heading,
    /// Título de un grupo que se pliega: se pulsa, así que es más alto.
    Fold,
    /// Algo que se elige: una red, un dispositivo.
    Row,
    /// Un aviso de una línea.
    Note,
    /// Una fila de botones redondos con su rótulo debajo.
    Tiles,
}

impl DetailLine {
    pub const fn height(self) -> f32 {
        match self {
            Self::Header => 50.0,
            Self::Slider => 40.0,
            Self::Heading => 26.0,
            Self::Fold => 36.0,
            Self::Row => 40.0,
            Self::Note => 36.0,
            Self::Tiles => 82.0,
        }
    }

    /// Si se queda quieto arriba cuando los renglones no caben y hay que desplazarlos.
    pub const fn is_pinned(self) -> bool {
        matches!(self, Self::Header | Self::Slider)
    }
}

/// Dónde va el detalle con esos renglones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailPlace {
    /// La pieza entera.
    pub sheet: Rect,
    /// Alto de lo que se queda quieto arriba; el resto se desplaza si no cabe.
    pub pinned: f32,
}

impl Layout {
    /// El detalle de un control: ocupa el sitio del panel y crece hacia abajo con sus renglones.
    /// Si son más de los que caben, acaba a media altura de uno: así se ve que hay más.
    pub fn detail(&self, lines: &[DetailLine]) -> DetailPlace {
        let height = |lines: &mut dyn Iterator<Item = &DetailLine>| -> f32 {
            lines.map(|line| line.height()).sum()
        };
        let pinned = height(&mut lines.iter().filter(|line| line.is_pinned()));
        let content = height(&mut lines.iter()) + DETAIL_PAD;
        let room = (self.stage.bottom() - FLOOR - self.panel.y)
            .min(TALLEST)
            .max(pinned + DETAIL_PAD);
        let mut top = 0.0;
        let mut cut = room;
        for line in lines {
            let middle = top + line.height() / 2.0;
            if *line == DetailLine::Row && middle <= room {
                cut = middle;
            }
            top += line.height();
        }
        DetailPlace {
            sheet: Rect {
                height: if content <= room { content } else { cut },
                ..self.panel
            },
            pinned,
        }
    }
}
