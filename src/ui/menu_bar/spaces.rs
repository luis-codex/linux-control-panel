//! El indicador de los espacios de trabajo: en el centro de la barra, una ficha por espacio con
//! el que está en pantalla resaltado, y el botón que abre su vista. Pulsar una ficha lleva a ese
//! espacio.
//!
//! El resalte cambia de ficha de golpe: de espacio se cambia con el teclado y muchas veces al
//! día, y ahí un movimiento solo retrasa lo que el ojo ya sabe.

use gpui::{
    App, ClickEvent, Div, Entity, FontWeight, MouseButton, Stateful, Window, div, prelude::*, px,
};

use super::{GLYPH, status};
use crate::domain::theme::Tokens;
use crate::domain::workspaces::Workspaces;
use crate::ui::shared::assets::Icon;
use crate::ui::shared::widgets::{PRESSED, icon, paint};
use crate::ui::shell::{Panel, Shell};

/// El indicador entero como elemento de la barra: posarse en cualquier parte de él abre la vista
/// de los espacios.
const SOURCE: &str = "bar-spaces";
/// Lado de la ficha de un espacio y hueco entre fichas.
const CHIP: f32 = 22.0;
const CHIP_GAP: f32 = 2.0;
/// Hueco entre las fichas y el botón de la vista.
const BUTTON_GAP: f32 = 4.0;

/// Dónde va el resalte dentro del indicador: bajo la ficha del espacio en pantalla. `None`: ese
/// espacio no tiene ficha.
pub fn marker_target(spaces: &Workspaces) -> Option<f32> {
    let index = spaces
        .list()
        .iter()
        .position(|space| spaces.is_active(space.id))?;
    Some(index as f32 * (CHIP + CHIP_GAP))
}

/// El indicador, con el resalte en `marker`. `None`: el escritorio no dice qué espacios tiene.
pub fn indicator(
    shell: &Shell,
    handle: &Entity<Shell>,
    tokens: &Tokens,
    marker: Option<f32>,
) -> Option<Stateful<Div>> {
    let spaces = &shell.state().workspaces;
    if spaces.list().is_empty() {
        return None;
    }
    let chips = spaces
        .list()
        .iter()
        .map(|space| chip(space.id, spaces.is_active(space.id), handle, tokens));
    let lit = paint(tokens.space_marker());
    let marker = marker.map(|x| {
        div()
            .debug_selector(|| "bar-space-marker".to_string())
            .absolute()
            .left(px(x))
            .top_0()
            .size(px(CHIP))
            .rounded_full()
            .bg(lit)
    });
    let aims = {
        let handle = handle.clone();
        move |over: &bool, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| {
                shell.aim(SOURCE, Panel::Workspaces, *over, cx);
            });
        }
    };
    let opens = {
        let handle = handle.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.press(Panel::Workspaces, cx));
        }
    };
    let overview = status(tokens, "bar-overview", shell.is_open(Panel::Workspaces))
        .child(icon(Icon::Spaces, GLYPH, tokens.label))
        .on_click(opens);
    Some(
        div()
            .id(SOURCE)
            .debug_selector(|| SOURCE.to_string())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(CHIP_GAP))
            .on_hover(aims)
            .children(marker)
            .children(chips)
            .child(div().flex_none().w(px(BUTTON_GAP)))
            .child(overview),
    )
}

/// La ficha de un espacio: su número. Pulsarla lleva a él.
///
/// Todos los números van con la tinta de la barra, que es con la que se calcula su velo: una
/// más tenue no llegaría a leerse sobre un fondo de tono medio. El del espacio en pantalla se
/// distingue por su marca y por el peso.
fn chip(id: u32, active: bool, handle: &Entity<Shell>, tokens: &Tokens) -> Stateful<Div> {
    let hover = paint(tokens.selection);
    let weight = if active {
        FontWeight::BOLD
    } else {
        FontWeight::MEDIUM
    };
    let handle = handle.clone();
    div()
        .id(("bar-space", id as usize))
        .debug_selector(move || format!("bar-space-{id}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CHIP))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(weight)
        .text_color(paint(tokens.label))
        // Como los demás elementos de la barra: la pulsación no llega a ella, que cerraría lo
        // abierto.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .when(!active, |chip| chip.hover(move |chip| chip.bg(hover)))
        .active(|chip| chip.opacity(PRESSED))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| shell.switch_workspace(id, cx));
        })
        .child(id.to_string())
}
