//! Qué parte de la superficie de los paneles atiende al ratón.

use crate::domain::layout::{Layout, Rect};
use crate::ui::shell::{Panel, Shell};
use crate::ui::{control_center, monitor, notifications, system_menu};

/// Margen alrededor de un panel que también atiende al ratón: rozar su borde no es salirse.
const REACH: f32 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Reach {
    /// Nada: los clics pasan a lo que haya debajo.
    Nothing,
    /// El panel abierto con el puntero, con el hueco que lo separa de la barra, y los avisos que
    /// asoman.
    Around(Vec<Rect>),
    /// Todo: pulsar fuera cierra el panel que se abrió con un clic.
    Everything,
}

/// Lo que ocupa `panel` en la pantalla.
pub(super) fn body(panel: Panel, shell: &Shell, layout: &Layout) -> Rect {
    match panel {
        Panel::ControlCenter => control_center::body(shell, layout),
        Panel::SystemMenu => layout.menu(&system_menu::lines(shell)),
        Panel::Spotlight => layout.spotlight(shell.hits().len()),
        Panel::Workspaces => layout.spaces(shell.state().workspaces.list().len()).sheet,
        Panel::Notifications => notifications::body(shell, layout),
        Panel::Monitor => monitor::body(shell, layout),
    }
}

/// Lo que atiende al ratón con un panel abierto por el puntero: el panel con algo de margen y
/// todo el hueco hasta la barra, para cruzar de una al otro sin caerse fuera.
pub(super) fn around(body: Rect, top: f32) -> Rect {
    Rect {
        x: body.x - REACH,
        y: top,
        width: body.width + 2.0 * REACH,
        height: body.bottom() + REACH - top,
    }
}
