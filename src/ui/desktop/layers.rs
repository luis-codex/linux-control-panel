//! Las capas de Wayland (layer-shell) del escritorio: dónde va cada una y cómo se le pide al
//! compositor.

use std::rc::Rc;

use gpui::{
    AnyWindowHandle, App, Bounds, DisplayId, PlatformDisplay, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, px, size,
};

use crate::domain::layout::BAR_HEIGHT;

/// Nombre de las capas ante el compositor: con él se les aplican reglas.
pub const NAMESPACE: &str = "linux-control-panel";

/// La pantalla de más arriba a la izquierda: Wayland no dice cuál es la principal.
pub(super) fn main_display(cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    cx.displays().into_iter().min_by(|left, right| {
        let (left, right) = (left.bounds().origin, right.bounds().origin);
        f32::from(left.y)
            .total_cmp(&f32::from(right.y))
            .then_with(|| f32::from(left.x).total_cmp(&f32::from(right.x)))
    })
}

/// Quita una capa cuando acabe el turno de quien lo pide, que puede ser ella misma.
pub(super) fn close(layer: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        // Si ya no existe es que el compositor la cerró antes.
        layer.update(cx, |_, window, _| window.remove_window()).ok();
    });
}

/// La barra: de lado a lado, arriba.
pub(super) fn bar(display: DisplayId, stage: (f32, f32)) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(stage.0), px(BAR_HEIGHT)),
        })),
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: NAMESPACE.to_string(),
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            // Las ventanas no ocupan la franja de la barra.
            exclusive_zone: Some(px(BAR_HEIGHT)),
            keyboard_interactivity: KeyboardInteractivity::None,
            ..Default::default()
        }),
        focus: false,
        ..layer_options(display)
    }
}

/// La superficie de lo que cuelga de la barra: cubre la pantalla bajo ella, siempre. Va a la
/// altura de la barra, no por encima de todo: bajo una ventana a pantalla completa no estorba.
/// Nunca coge el teclado.
pub(super) fn hanging(display: DisplayId, stage: (f32, f32)) -> WindowOptions {
    WindowOptions {
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: format!("{NAMESPACE}-panels"),
            layer: Layer::Top,
            keyboard_interactivity: KeyboardInteractivity::None,
            ..under_the_bar()
        }),
        focus: false,
        ..under_the_bar_options(display, stage)
    }
}

/// La superficie del buscador: por encima de todo y con el teclado, para escribir y para Esc.
pub(super) fn search(display: DisplayId, stage: (f32, f32)) -> WindowOptions {
    WindowOptions {
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: format!("{NAMESPACE}-search"),
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..under_the_bar()
        }),
        focus: true,
        ..under_the_bar_options(display, stage)
    }
}

/// Una capa que empieza justo bajo la barra. Va anclada arriba y no también abajo: con las dos
/// anclas y un alto fijo, los compositores centran la capa y no hacen caso del margen. Tampoco
/// hace caso de las franjas reservadas: así se sabe dónde cae en la pantalla.
fn under_the_bar() -> LayerShellOptions {
    LayerShellOptions {
        anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
        exclusive_zone: Some(px(-1.0)),
        margin: Some((px(BAR_HEIGHT), px(0.0), px(0.0), px(0.0))),
        ..Default::default()
    }
}

fn under_the_bar_options(display: DisplayId, stage: (f32, f32)) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(stage.0), px(stage.1 - BAR_HEIGHT)),
        })),
        ..layer_options(display)
    }
}

/// Lo que comparten las capas: sin marco, transparentes y fijas en su pantalla.
fn layer_options(display: DisplayId) -> WindowOptions {
    WindowOptions {
        titlebar: None,
        display_id: Some(display),
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some(NAMESPACE.to_string()),
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        // Las capas que no cogen el teclado nunca son, para GPUI, la ventana activa, y a una
        // ventana inactiva le pinta 30 fotogramas por segundo como mucho: con el puntero quieto
        // en la barra, todo lo que se abre iba a tirones. Aquí ese tope no ahorra nada: solo se
        // pinta mientras algo se mueve.
        inactive_frame_interval: None,
        ..Default::default()
    }
}
