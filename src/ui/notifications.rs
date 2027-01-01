//! Los avisos en pantalla: los que asoman bajo la barra y el centro de notificaciones, que
//! cuelga del reloj y los guarda hasta que alguien los quite.

use gpui::{AnyElement, Div, FontWeight, Img, div, img, prelude::*, px};

use crate::domain::layout::{Layout, NOTICE_GAP, NOTICE_RADIUS, NoticeShape, Rect, row_height};
use crate::domain::motion::snap;
use crate::domain::notifications::{Notice, Row, Stack};
use crate::domain::theme::{Shadow, Tokens};
use crate::ui::panels::Frame;
use crate::ui::shared::scene::{Loose, Scene};
use crate::ui::shared::widgets::{glass, paint};

mod calendar;
mod card;
mod center;
mod group;

pub use center::{body, center};

use card::{Card, Where};

/// px que recorre de lado un aviso al asomar y al recogerse.
const SLIDE: f32 = 28.0;
/// Sombra de un botón suelto: es pequeño, y la de una tarjeta le vendría grande.
const LIFT: [Shadow; 2] = [
    Shadow {
        y: 4.0,
        blur: 12.0,
        alpha: 0.12,
    },
    Shadow {
        y: 1.0,
        blur: 3.0,
        alpha: 0.16,
    },
];

/// Alto de la tarjeta de un aviso.
pub fn height(notice: &Notice) -> f32 {
    NoticeShape::of(&notice.message).height()
}

/// Una lista de avisos vacía, con el hueco que llevan entre sí.
pub fn stack() -> Stack {
    Stack::new(NOTICE_GAP)
}

/// Esos avisos ya en su sitio: para pintarlos sin transiciones.
pub fn settled(notices: &[Notice]) -> Stack {
    Stack::settled(notices, height, NOTICE_GAP)
}

/// Los renglones del centro, sin ninguno aún.
pub fn rows() -> Stack<Row> {
    Stack::new(NOTICE_GAP)
}

/// Esos renglones del centro ya en su sitio.
pub fn settled_rows(rows: &[Row]) -> Stack<Row> {
    Stack::settled(rows, row_height, NOTICE_GAP)
}

/// Dónde va algo que se mueve con la lista del centro: `rect`, en lo que lo contiene, y
/// `place`, dónde cae en la pantalla cuando todo se para, que es de donde sale su cristal.
#[derive(Clone, Copy, Debug)]
struct Spot {
    rect: Rect,
    place: Rect,
    /// Atiende al ratón: lo que se está yendo ya no.
    live: bool,
    opacity: f32,
}

/// Lo que va detrás de un texto suelto, en su sitio; `origin` es la esquina, en la pantalla,
/// de lo que lo contiene.
fn under(pieces: Vec<Loose>, origin: (f32, f32)) -> impl Iterator<Item = Img> {
    pieces.into_iter().map(move |(image, around)| {
        img(image)
            .absolute()
            .left(px(around.x - origin.0))
            .top(px(around.y - origin.1))
            .w(px(around.width))
            .h(px(around.height))
    })
}

/// Un botón de cristal suelto sobre el escritorio, con la forma de una cápsula. Lo que lleve
/// dentro se lo pone quien lo pide, con [`face`].
fn chip(scene: &mut Scene, tokens: &Tokens, rect: Rect, place: Rect) -> Div {
    let radius = rect.height / 2.0;
    glass(rect, radius, scene.sheet(tokens, place, radius), LIFT)
}

/// La cara de un botón suelto: lo que lleva, centrado, y el resalte con el puntero encima.
fn face(tokens: &Tokens) -> Div {
    let hover = paint(tokens.selection);
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |face| face.bg(hover))
        .text_size(px(12.0))
        .line_height(px(15.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(paint(tokens.label))
}

/// Dónde quedan los avisos que asoman: ahí atienden al ratón.
pub fn banner_rects(stack: &Stack, layout: &Layout) -> Vec<Rect> {
    let column = layout.banners();
    stack
        .placed(true)
        .into_iter()
        .filter(|placed| !placed.leaving)
        .map(|placed| Rect {
            y: column.y + placed.rest,
            height: placed.height,
            ..column
        })
        .collect()
}

/// Los avisos que asoman bajo la barra, del más nuevo al más viejo: entran de lado y, al irse
/// uno, los de debajo suben a ocupar su sitio.
pub fn banners(frame: &Frame, scene: &mut Scene, stack: &Stack) -> Vec<AnyElement> {
    let Frame {
        shell,
        handle,
        tokens,
        layout,
        still,
        ..
    } = *frame;
    let column = layout.banners();
    let now = &shell.state().moment;
    let scale = scene.scale();
    stack
        .placed(still)
        .into_iter()
        .map(|placed| {
            let slide = if still {
                0.0
            } else {
                (1.0 - placed.presence).max(0.0) * SLIDE
            };
            // El cristal es el de su sitio de reposo: mientras se mueve no se rehace.
            let rest = Rect {
                y: column.y + placed.rest,
                height: placed.height,
                ..column
            };
            let card = Card {
                notice: placed.item,
                place: Where::Banner,
                // En px enteros de la pantalla: lo que lleva la tarjeta se mueve con ella.
                rect: Rect {
                    x: snap(column.x + slide, scale),
                    y: snap(column.y + placed.top, scale),
                    ..rest
                },
                image: scene.sheet(tokens, rest, NOTICE_RADIUS),
                live: !placed.leaving,
                opacity: placed.shown,
                piled: false,
            };
            card::render(card, tokens, handle, now)
        })
        .collect()
}
