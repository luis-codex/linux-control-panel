//! Los avisos: las tarjetas que asoman bajo la barra y el centro de notificaciones, que cuelga
//! del reloj. Van en la columna del panel de control, con su mismo ancho.

use super::{BAR_HEIGHT, CELL, GAP, Layout, Rect};
use crate::domain::notifications::{DEFAULT_ACTION, Message, Row};

#[cfg(test)]
mod tests;

/// Radio de una tarjeta, aire por dentro, lado de su icono y hueco entre el icono y el texto.
pub const NOTICE_RADIUS: f32 = 22.0;
pub const NOTICE_PAD: f32 = 12.0;
pub const NOTICE_ICON: f32 = 36.0;
pub const NOTICE_SPACE: f32 = 10.0;
/// Hueco entre una tarjeta y la siguiente.
pub const NOTICE_GAP: f32 = 8.0;
/// Renglones de una tarjeta: quién avisa y cuándo, el título, cada línea del cuerpo y, con el
/// aire que los separa del texto, los botones.
pub const NOTICE_HEAD: f32 = 14.0;
pub const NOTICE_TITLE: f32 = 18.0;
pub const NOTICE_LINE: f32 = 16.0;
pub const NOTICE_BUTTONS: f32 = 34.0;
/// Líneas del cuerpo que se enseñan, como mucho.
pub const BODY_LINES: usize = 2;
/// Letras que caben en una línea del cuerpo, más o menos: el alto de la tarjeta sale de contar
/// letras, no de medir el texto, y lo que no quepa se corta con puntos suspensivos.
const WRAP: usize = 38;
/// Alto del renglón de arriba del centro: su título o, sin avisos, que no hay. Va suelto, sin
/// tarjeta debajo.
pub const CENTER_HEAD: f32 = 32.0;
/// Lado del calendario, que va bajo los avisos, y lo que lo separa de ellos.
pub const CALENDAR: f32 = 2.0 * CELL + GAP;
const WIDGET_GAP: f32 = GAP;
/// Alto del renglón que encabeza un grupo desplegado.
pub const GROUP_HEAD: f32 = 28.0;
/// Bajo el aviso de un grupo plegado asoman los que tiene detrás: cuánto asoma cada uno,
/// cuántos como mucho y lo que se estrecha cada uno por cada lado.
pub const PILE_STEP: f32 = NOTICE_GAP;
pub const PILES: usize = 2;
pub const PILE_INSET: f32 = 12.0;
/// Lo que separa de la barra al primer aviso que asoma.
const BANNER_DROP: f32 = 10.0;
/// Aire que el centro deja con el borde de abajo de la pantalla.
const FLOOR: f32 = 16.0;

/// La forma de una tarjeta: de ella sale su alto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticeShape {
    /// Líneas del cuerpo: de ninguna a [`BODY_LINES`].
    pub body_lines: usize,
    pub buttons: bool,
}

impl NoticeShape {
    pub fn of(message: &Message) -> Self {
        Self {
            body_lines: message.body.chars().count().div_ceil(WRAP).min(BODY_LINES),
            buttons: message
                .actions
                .iter()
                .any(|action| action.key != DEFAULT_ACTION),
        }
    }

    pub fn height(&self) -> f32 {
        let text = NOTICE_HEAD + NOTICE_TITLE + self.body_lines as f32 * NOTICE_LINE;
        let buttons = if self.buttons { NOTICE_BUTTONS } else { 0.0 };
        2.0 * NOTICE_PAD + text.max(NOTICE_ICON) + buttons
    }
}

/// Alto de un renglón del centro.
pub fn row_height(row: &Row) -> f32 {
    match row {
        Row::Head(_) => GROUP_HEAD,
        Row::Card(notice) | Row::Top(notice, _) => NoticeShape::of(&notice.message).height(),
        // Va pegado a su aviso: ocupa también el hueco que lo separa de él.
        Row::Pile(_, behind) => PILE_STEP * (*behind).min(PILES) as f32 - NOTICE_GAP,
    }
}

/// Dónde empieza el calendario, medido desde el primer aviso, con unos avisos que ocupan
/// `rows` de alto. Sin avisos no hay hueco que dejarles: se cierra a la vez que se va el último.
pub fn calendar_top(rows: f32) -> f32 {
    rows + rows.min(WIDGET_GAP)
}

/// Alto de lo que el centro lleva bajo su título: los avisos y el calendario.
pub fn center_content(rows: f32) -> f32 {
    calendar_top(rows) + CALENDAR
}

/// Dónde va el centro de notificaciones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CenterPlace {
    /// El título y el botón que lo vacía o, sin avisos, lo que dice que no hay.
    pub head: Rect,
    /// La ventana por la que se ve lo demás: si no cabe, se desplaza dentro.
    pub list: Rect,
    /// Todo lo que ocupa: de ello salen el fondo desenfocado y lo que atiende al ratón.
    pub body: Rect,
}

impl Layout {
    /// La columna por la que asoman los avisos: de su esquina de arriba cuelga el primero, y los
    /// demás, debajo. Su alto es el sitio que hay.
    pub fn banners(&self) -> Rect {
        let y = BAR_HEIGHT + BANNER_DROP;
        Rect {
            y,
            height: (self.stage.bottom() - FLOOR - y).max(0.0),
            ..self.panel
        }
    }

    /// El centro de notificaciones con ese alto bajo su título (ver [`center_content`]): ocupa
    /// la columna del panel de control y crece hacia abajo, hasta donde dé la pantalla.
    pub fn center(&self, list: f32) -> CenterPlace {
        let head = Rect {
            height: CENTER_HEAD,
            ..self.panel
        };
        let top = head.bottom() + NOTICE_GAP;
        let room = (self.stage.bottom() - FLOOR - top).max(0.0);
        let list = Rect {
            y: top,
            height: list.min(room),
            ..self.panel
        };
        CenterPlace {
            head,
            list,
            body: Rect {
                height: list.bottom() - head.y,
                ..head
            },
        }
    }
}
