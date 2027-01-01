//! La vista de los espacios de trabajo: una fila de miniaturas de la pantalla, colgada del
//! centro de la barra.

use super::{BAR_HEIGHT, Layout, PANEL_GAP, ROOM, Rect};

/// Aire entre el borde de la pieza y las miniaturas, y entre una miniatura y la siguiente.
const SPACES_PAD: f32 = 14.0;
const SPACES_GAP: f32 = 12.0;
/// Alto del rótulo que va bajo cada miniatura, y aire bajo él.
pub const SPACES_LABEL: f32 = 24.0;
const SPACES_FOOT: f32 = 6.0;
/// Radio de la pieza y de una miniatura: son concéntricos.
pub const SPACES_RADIUS: f32 = 22.0;
pub const SPACE_RADIUS: f32 = SPACES_RADIUS - SPACES_PAD;
/// Ancho de una miniatura cuando cabe, y el menor que se le deja tener.
pub(super) const SPACE_WIDTH: f32 = 200.0;
const SPACE_NARROWEST: f32 = 56.0;
/// Aire entre una ventana y el borde de su miniatura: deja la esquina de la ventana dentro de la
/// esquina redonda de la miniatura.
const WINDOW_INSET: f32 = 2.0;
/// Lado por debajo del cual una ventana no se pinta en la miniatura: no se vería.
const WINDOW_SMALLEST: f32 = 3.0;

impl Layout {
    /// Px físicos por px lógico de pantalla con los que la vista pinta una ventana, como mucho:
    /// los de su miniatura más ancha, en una pantalla de `scale` px físicos por px lógico. Una
    /// imagen con menos habría que agrandarla.
    pub fn window_density(&self, scale: f32) -> f32 {
        self.space_width * scale / self.stage.width.max(1.0)
    }
}

/// Dónde van la vista de los espacios y sus miniaturas, en px de pantalla.
#[derive(Clone, Debug, PartialEq)]
pub struct Spaces {
    pub sheet: Rect,
    /// Una por espacio, de izquierda a derecha, con la proporción de la pantalla. Si no caben
    /// todos, solo los primeros.
    pub thumbs: Vec<Rect>,
}

/// Lo más ancha que puede ser una miniatura para que la vista quepa por encima de `y`.
pub(super) fn widest_above(y: f32, stage: Rect) -> f32 {
    let chrome = SPACES_PAD + SPACES_LABEL + SPACES_FOOT;
    let height = y - (BAR_HEIGHT + PANEL_GAP) - ROOM / 2.0 - chrome;
    (height * stage.width / stage.height.max(1.0))
        .floor()
        .clamp(SPACE_NARROWEST, SPACE_WIDTH)
}

impl Layout {
    /// La vista de `count` espacios. Las miniaturas se estrechan lo que haga falta para caber.
    pub fn spaces(&self, count: usize) -> Spaces {
        let (left, right) = self.spaces_room;
        let inner = right - left - 2.0 * SPACES_PAD;
        let fit = ((inner + SPACES_GAP) / (SPACE_NARROWEST + SPACES_GAP)).floor() as usize;
        let count = count.clamp(1, fit.max(1));
        let gaps = SPACES_GAP * (count - 1) as f32;
        let width = ((inner - gaps) / count as f32)
            .floor()
            .clamp(SPACE_NARROWEST, self.space_width);
        let height = (width * self.stage.height / self.stage.width.max(1.0)).round();
        let sheet_width = 2.0 * SPACES_PAD + width * count as f32 + gaps;
        let sheet = Rect {
            x: ((left + right - sheet_width) / 2.0).round(),
            y: BAR_HEIGHT + PANEL_GAP,
            width: sheet_width,
            height: SPACES_PAD + height + SPACES_LABEL + SPACES_FOOT,
        };
        let thumbs = (0..count)
            .map(|index| Rect {
                x: sheet.x + SPACES_PAD + index as f32 * (width + SPACES_GAP),
                y: sheet.y + SPACES_PAD,
                width,
                height,
            })
            .collect();
        Spaces { sheet, thumbs }
    }
}

/// Lo que se ve de una ventana en una miniatura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible {
    /// El sitio que ocupa, en px de pantalla.
    pub place: Rect,
    /// Qué parte de la ventana es, en fracciones de su ancho y de su alto. Entera: de 0 a 1 en
    /// los dos sentidos. De una que se sale de la pantalla solo se ve un trozo, y es ese trozo,
    /// no la ventana entera, lo que va en su sitio.
    pub part: Rect,
}

impl Visible {
    /// La ventana entera, en `place`.
    pub fn whole(place: Rect) -> Self {
        let part = Rect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        Self { place, part }
    }

    /// Con el sitio en px enteros de una pantalla de `scale` px por px lógico: ver [`snapped`].
    pub fn snapped(self, scale: f32) -> Self {
        Self {
            place: snapped(self.place, scale),
            ..self
        }
    }
}

/// Dónde cae, en la miniatura `thumb` de la pantalla `stage`, lo que en la pantalla ocupa
/// `window`, y qué parte de ella es. `None`: queda fuera o no se vería.
pub fn miniature(window: Rect, stage: Rect, thumb: Rect) -> Option<Visible> {
    let scale = thumb.width / stage.width.max(1.0);
    // Dónde caería entera, y lo que de eso queda dentro de la miniatura.
    let whole = Rect {
        x: thumb.x + (window.x - stage.x) * scale,
        y: thumb.y + (window.y - stage.y) * scale,
        width: window.width * scale,
        height: window.height * scale,
    };
    let left = whole.x.max(thumb.x + WINDOW_INSET);
    let top = whole.y.max(thumb.y + WINDOW_INSET);
    let right = whole.right().min(thumb.right() - WINDOW_INSET);
    let bottom = whole.bottom().min(thumb.bottom() - WINDOW_INSET);
    if right - left < WINDOW_SMALLEST || bottom - top < WINDOW_SMALLEST {
        return None;
    }
    let place = Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    };
    let part = Rect {
        x: (left - whole.x) / whole.width,
        y: (top - whole.y) / whole.height,
        width: place.width / whole.width,
        height: place.height / whole.height,
    };
    Some(Visible { place, part })
}

/// `rect` con sus cuatro bordes en px enteros de una pantalla de `scale` px por px lógico. Se
/// redondean los bordes y no el tamaño: dos ventanas que se tocan se siguen tocando, sin una
/// línea de fondo entre ellas.
pub fn snapped(rect: Rect, scale: f32) -> Rect {
    let scale = scale.max(f32::EPSILON);
    let edge = |at: f32| (at * scale).round() / scale;
    let (left, top) = (edge(rect.x), edge(rect.y));
    Rect {
        x: left,
        y: top,
        width: (edge(rect.right()) - left).max(1.0 / scale),
        height: (edge(rect.bottom()) - top).max(1.0 / scale),
    }
}
