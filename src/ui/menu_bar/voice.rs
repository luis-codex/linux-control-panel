//! Mientras Hex escucha un dictado la barra lo dice, y con un clic lo para: el panel de control,
//! donde se encendió, se cierra al irse el puntero. Va en naranja, el color del micrófono en
//! uso, para no confundirse con el rojo de grabar la pantalla. De la reunión la barra no dice
//! nada: se para donde se empezó, en su píldora del panel.

use gpui::{App, ClickEvent, Div, Entity, MouseButton, Stateful, Window, div, prelude::*, px};

use super::{GLYPH, ITEM};
use crate::domain::layout::Control;
use crate::domain::theme::Tokens;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, icon, paint};
use crate::ui::shell::Shell;

/// El indicador del dictado, mientras Hex escucha: un micrófono. Un clic lo para.
pub(super) fn indicator(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
) -> Option<Stateful<Div>> {
    if !shell.is_dictating() {
        return None;
    }
    let handle = handle.clone();
    let highlight = paint(tokens.selection);
    let indicator = div()
        .id("bar-dictation")
        .debug_selector(|| "bar-dictation".to_string())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(ITEM.1))
        .min_w(px(ITEM.0))
        .rounded_full()
        .cursor_pointer()
        // Como los demás elementos: que la pulsación no llegue a la barra.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .hover(move |item| item.bg(highlight))
        .active(|item| item.opacity(PRESSED))
        .child(icon(Icon::Mic, GLYPH, tokens.mic))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.flip(Control::Dictation, cx));
        });
    Some(indicator)
}
