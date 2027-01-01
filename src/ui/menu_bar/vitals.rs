//! El monitor del equipo en la barra: cuánto trabajan el procesador y la gráfica y cuánto llevan
//! llenos la memoria y el disco. De sus cifras cuelga la pieza que lo cuenta con más detalle.

use gpui::{
    App, ClickEvent, Div, Entity, FontWeight, MouseButton, Stateful, Window, canvas, div,
    prelude::*, px,
};

use super::ITEM;
use crate::domain::theme::Tokens;
use crate::domain::vitals::readouts;
use crate::ui::shared::widgets::{PRESSED, paint};
use crate::ui::shell::{Panel, Shell};

/// Ancho que se le guarda a cada cifra con su nombre. Va con lo más largo que puede decir
/// («100%») y no con lo que dice ahora: al cambiar no se mueve nada en la barra.
const CELL: f32 = 30.0;
/// Aire a cada lado de las cifras, dentro de su resalte.
const PAD: f32 = 5.0;
/// Tamaño y alto de línea del nombre de cada cifra, y de la cifra.
const NAME: (f32, f32) = (8.0, 9.0);
const VALUE: (f32, f32) = (11.0, 12.0);
/// Lo que tiene que moverse el centro de las cifras para volver a decirlo, en px.
const MOVED: f32 = 0.5;

/// Las cifras del monitor, si la barra lo lleva y ya hay algo que decir.
pub(super) fn indicator(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
) -> Option<Stateful<Div>> {
    if !shell.shows_monitor() {
        return None;
    }
    let readouts = readouts(shell.vitals());
    if readouts.is_empty() {
        return None;
    }
    let highlight = paint(tokens.selection);
    let cells = readouts.into_iter().map(|(name, percent)| {
        div()
            .flex_none()
            .w(px(CELL))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .text_size(px(NAME.0))
                    .line_height(px(NAME.1))
                    .font_weight(FontWeight::SEMIBOLD)
                    // Con la tinta del resto de la barra, la que su velo tiene en cuenta: con
                    // una más tenue no llegaban a 4,5:1 sobre los fondos de tono medio.
                    .text_color(paint(tokens.label))
                    .child(name),
            )
            .child(
                div()
                    .debug_selector(move || format!("bar-monitor-{}", name.to_lowercase()))
                    .text_size(px(VALUE.0))
                    .line_height(px(VALUE.1))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(paint(tokens.label))
                    .child(format!("{percent}%")),
            )
    });
    let (pressed, hovered, placed) = (handle.clone(), handle.clone(), handle.clone());
    // Dónde quedan las cifras solo se sabe al pintarlas: lo que ocupa lo demás de la barra
    // depende de lo que diga. De su centro cuelga la pieza del monitor.
    let spot = canvas(
        move |bounds, _, cx| {
            let centre = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0;
            let known = placed.read(cx).monitor_spot();
            if known.is_none_or(|known| (known - centre).abs() > MOVED) {
                let placed = placed.clone();
                // A medio pintar no se puede pedir otro fotograma: se dice al acabar este.
                cx.defer(move |cx| {
                    placed.update(cx, |shell, cx| shell.place_monitor(centre, cx));
                });
            }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();
    Some(
        div()
            .id("bar-monitor")
            .debug_selector(|| "bar-monitor".to_string())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(ITEM.1))
            .px(px(PAD))
            .rounded_full()
            .cursor_pointer()
            // Como los demás elementos: que la pulsación no llegue a la barra.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(shell.is_open(Panel::Monitor), |item| item.bg(highlight))
            .hover(move |item| item.bg(highlight))
            .active(|item| item.opacity(PRESSED))
            .children(cells)
            .child(spot)
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                pressed.update(cx, |shell, cx| shell.press(Panel::Monitor, cx));
            })
            .on_hover(move |over: &bool, _: &mut Window, cx: &mut App| {
                hovered.update(cx, |shell, cx| {
                    shell.aim("bar-monitor", Panel::Monitor, *over, cx);
                });
            }),
    )
}
