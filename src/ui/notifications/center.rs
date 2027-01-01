//! El centro de notificaciones. Arriba van sueltos, sin tarjeta, su título y el botón que lo
//! vacía; debajo, los avisos juntos por quién los manda, y el calendario.

use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, ObjectFit, Window, div, img, prelude::*, px,
};

use super::card::{self, Card, Where};
use super::{Spot, calendar, chip, face, group, under};
use crate::domain::calendar::Month;
use crate::domain::layout::{
    CALENDAR, HAZE_PAD, Layout, MODULE_RADIUS, NOTICE_GAP, NOTICE_RADIUS, Rect, calendar_top,
    center_content, row_height,
};
use crate::domain::motion::{Pose, snap};
use crate::domain::notifications::Row;
use crate::domain::theme;
use crate::ui::panels::Frame;
use crate::ui::shared::scene::Scene;
use crate::ui::shared::widgets::{PRESSED, caption, paint, title};
use crate::ui::shell::Shell;

/// Hasta dónde llega, a los lados y por debajo, la sombra de una tarjeta. La ventana por la que
/// se desplaza la lista es así de grande de más: si no, la recortaría y se vería el corte.
const SHADOW_REACH: f32 = 100.0;
/// El botón que vacía el centro: ancho y alto.
const CLEAR: (f32, f32) = (92.0, 26.0);
/// Ancho, más o menos, de lo que dice el renglón de arriba: de ahí sale su velo, si lo pide.
const TITLE_WIDTH: f32 = 200.0;
const EMPTY_WIDTH: f32 = 176.0;

/// Lo que ocupa el centro en la pantalla, con lo que ahora guarda.
pub fn body(shell: &Shell, layout: &Layout) -> Rect {
    let rows = shell.center_rows();
    let gaps = NOTICE_GAP * rows.len().saturating_sub(1) as f32;
    let list = rows.iter().map(row_height).sum::<f32>() + gaps;
    layout.center(center_content(list)).body
}

/// El renglón de arriba: el título y el botón que vacía el centro o, sin avisos, que no hay.
/// Va suelto sobre el escritorio: su tinta es la que mejor se lee ahí, y solo si hace falta
/// lleva un velo detrás.
fn head(frame: &Frame, scene: &mut Scene, place: Rect, empty: bool) -> Vec<AnyElement> {
    let Frame {
        shell,
        handle,
        tokens,
        ..
    } = *frame;
    let note = shell.center_note().filter(|_| empty);
    let said = match (empty, &note) {
        (false, _) => Rect {
            width: TITLE_WIDTH.min(place.width),
            ..place
        },
        (true, None) => Rect {
            x: place.x + (place.width - EMPTY_WIDTH).max(0.0) / 2.0,
            width: EMPTY_WIDTH.min(place.width),
            ..place
        },
        (true, Some(_)) => place,
    };
    let (ink, behind) = scene.loose(tokens, said);
    let palette = theme::tokens(tokens.kind, ink);
    let mut pieces: Vec<AnyElement> = under(behind, (0.0, 0.0))
        .map(IntoElement::into_any_element)
        .collect();
    let row = div()
        .absolute()
        .left(px(place.x))
        .top(px(place.y))
        .w(px(place.width))
        .h(px(place.height))
        .flex();
    if empty {
        let note = note.map(|note| caption(format!("Sin avisos: {note}"), palette.label_dim));
        pieces.push(
            row.flex_col()
                .items_center()
                .justify_center()
                .debug_selector(|| "center-empty".to_string())
                .child(title("No hay notificaciones", palette.label_dim))
                .children(note)
                .into_any_element(),
        );
        return pieces;
    }
    pieces.push(
        row.items_center()
            .debug_selector(|| "center-title".to_string())
            .child(
                div()
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(paint(palette.label))
                    .truncate()
                    .child("Centro de notificaciones"),
            )
            .into_any_element(),
    );
    let button = Rect {
        x: place.right() - CLEAR.0,
        y: place.y + (place.height - CLEAR.1) / 2.0,
        width: CLEAR.0,
        height: CLEAR.1,
    };
    let handle = handle.clone();
    pieces.push(
        chip(scene, tokens, button, button)
            .id("center-clear")
            .debug_selector(|| "center-clear".to_string())
            .cursor_pointer()
            .occlude()
            .active(|button| button.opacity(PRESSED))
            .child(face(tokens).child("Borrar todo"))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                handle.update(cx, |shell, cx| shell.clear_notices(cx));
            })
            .into_any_element(),
    );
    pieces
}

/// El centro de notificaciones, sobre el desenfoque de lo que haya detrás. `pose` es cómo va a
/// medio aparecer.
pub fn center(frame: &Frame, scene: &mut Scene, pose: Pose) -> Div {
    let Frame {
        shell,
        handle,
        tokens,
        layout,
        cards,
        still,
        ..
    } = *frame;
    let empty = shell.center().notices().is_empty();
    let (rows_now, rows_rest) = (cards.extent(still), cards.rest_extent());
    let now = layout.center(center_content(rows_now));
    let rest = layout.center(center_content(rows_rest));
    // El desenfoque es el de cuando todo se pare, estirado lo poco que falte: mientras la lista
    // crece o encoge no se rehace.
    let hazed = now.body.grown(HAZE_PAD);
    let haze = img(scene.haze(tokens, rest.body.grown(HAZE_PAD)))
        .absolute()
        .left(px(hazed.x))
        .top(px(hazed.y))
        .w(px(hazed.width))
        .h(px(hazed.height))
        .object_fit(ObjectFit::Fill)
        .opacity(pose.opacity)
        .debug_selector(|| "center-haze".to_string());
    // Pulsar entre dos tarjetas no es pulsar fuera del centro.
    let gaps = div()
        .id("center")
        .debug_selector(|| "center".to_string())
        .absolute()
        .left(px(now.body.x))
        .top(px(now.body.y))
        .w(px(now.body.width))
        .h(px(now.body.height))
        .occlude();
    // Hasta dónde llega la lista si se llena: lo de más abajo se desplaza, y su cristal es el
    // del último sitio que se ve.
    let bottom = layout.center(f32::MAX).list.bottom();
    let moment = &shell.state().moment;
    let scale = scene.scale();
    // Lo que asoma por detrás de un aviso va antes que él: así queda debajo.
    let (mut behind, mut items): (Vec<AnyElement>, Vec<AnyElement>) = (Vec::new(), Vec::new());
    for placed in cards.placed(still) {
        let place = Rect {
            y: (rest.list.y + placed.rest).min(bottom - placed.height),
            height: placed.height,
            ..rest.list
        };
        let spot = Spot {
            rect: Rect {
                x: SHADOW_REACH,
                y: snap(NOTICE_GAP + placed.top, scale),
                ..place
            },
            place,
            live: !placed.leaving,
            opacity: placed.shown,
        };
        match placed.item {
            Row::Card(notice) | Row::Top(notice, _) => {
                let card = Card {
                    notice,
                    place: Where::Center,
                    rect: spot.rect,
                    image: scene.sheet(tokens, place, NOTICE_RADIUS),
                    live: spot.live,
                    opacity: spot.opacity,
                    piled: matches!(placed.item, Row::Top(..)),
                };
                items.push(card::render(card, tokens, handle, moment));
            }
            Row::Head(app) => items.push(group::head(frame, scene, app, spot)),
            Row::Pile(app, count) => {
                behind.push(group::pile(frame, scene, app, *count, spot, bottom));
            }
        }
    }
    let widget = Rect {
        x: rest.list.x,
        y: (rest.list.y + calendar_top(rows_rest)).min(bottom - CALENDAR),
        width: CALENDAR,
        height: CALENDAR,
    };
    items.push(calendar::render(
        tokens,
        &Month::of(moment),
        Rect {
            x: SHADOW_REACH,
            y: snap(NOTICE_GAP + calendar_top(rows_now), scale),
            ..widget
        },
        scene.sheet(tokens, widget, MODULE_RADIUS),
    ));
    // La ventana de la lista es más ancha y más alta que ella: así no recorta las sombras. Por
    // arriba solo le saca el hueco que la separa del título.
    let list = div()
        .id("center-list")
        .debug_selector(|| "center-list".to_string())
        .absolute()
        .left(px(now.list.x - SHADOW_REACH))
        .top(px(now.list.y - NOTICE_GAP))
        .w(px(now.list.width + 2.0 * SHADOW_REACH))
        .h(px(now.list.height + NOTICE_GAP + SHADOW_REACH))
        .overflow_y_scroll()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(center_content(rows_now) + NOTICE_GAP + SHADOW_REACH))
                .children(behind)
                .children(items),
        );
    let head = head(frame, scene, now.head, empty);
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(haze)
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(pose.rise))
                .size_full()
                .opacity(pose.opacity)
                .child(gaps)
                .child(list)
                .children(head),
        )
}
