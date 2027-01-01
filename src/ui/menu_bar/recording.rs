//! Mientras se graba la pantalla la barra lo dice: cuánto lleva la grabación y, con un clic,
//! pararla.

use gpui::{
    App, ClickEvent, Div, Entity, FontWeight, MouseButton, SharedString, Stateful, Window, div,
    prelude::*, px,
};

use super::{GLYPH, ITEM};
use crate::domain::theme::Tokens;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, icon, paint};
use crate::ui::shell::Shell;

/// Lo que se le guarda a cada cifra del tiempo y a cada «:». El ancho va con lo que dice y no
/// con su dibujo: al pasar los segundos no se mueve nada en la barra.
const DIGIT: f32 = 7.5;
const COLON: f32 = 4.0;

/// Ancho que se le guarda a `time`.
pub(super) fn width(time: &str) -> f32 {
    time.chars()
        .map(|sign| if sign == ':' { COLON } else { DIGIT })
        .sum()
}

/// El indicador: el botón de parar y lo que lleva la grabación, `time`.
pub(super) fn indicator(
    handle: &Entity<Shell>,
    tokens: &Tokens,
    time: SharedString,
) -> Stateful<Div> {
    let handle = handle.clone();
    let highlight = paint(tokens.selection);
    div()
        .id("bar-recording")
        .debug_selector(|| "bar-recording".to_string())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .h(px(ITEM.1))
        .pl(px(7.0))
        .pr(px(9.0))
        .rounded_full()
        .cursor_pointer()
        // Como los demás elementos: que la pulsación no llegue a la barra.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .hover(move |item| item.bg(highlight))
        .active(|item| item.opacity(PRESSED))
        .child(icon(Icon::CircleStop, GLYPH, tokens.alert))
        .child(
            div()
                .debug_selector(|| "bar-recording-time".to_string())
                .flex()
                .flex_none()
                .justify_end()
                .w(px(width(&time)))
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(paint(tokens.label))
                .child(time),
        )
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.stop_recording(cx));
        })
}
