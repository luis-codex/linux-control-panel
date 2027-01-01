//! El puntero cuando sale de una ventana.
//!
//! GPUI se queda con el último sitio donde lo vio: lo que tenía debajo sigue resaltado y, al
//! repintar, vuelve a darse por señalado. Aquí se le dice que ya no está en ningún sitio.

use std::rc::Rc;

use gpui::{
    App, DispatchPhase, InputEvent as _, MouseExitEvent, MouseMoveEvent, Pixels, Point, Window,
    canvas, point, prelude::*, px,
};

/// Donde se da por puesto al puntero que salió de la ventana: fuera de ella.
pub const NOWHERE: Point<Pixels> = point(px(-1.0), px(-1.0));

/// Un elemento que no pinta nada y avisa con `left` cuando el puntero sale de la ventana.
/// Además deja a GPUI sin puntero dentro: se apagan los resaltes y lo que estaba señalado deja de
/// estarlo.
pub fn on_leave(left: impl Fn(&mut Window, &mut App) + 'static) -> impl IntoElement {
    let left = Rc::new(left);
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                left(window, cx);
                // A medio arrastre el puntero sigue siendo de quien arrastra.
                if event.pressed_button.is_some() || cx.has_active_drag() {
                    return;
                }
                let modifiers = event.modifiers;
                // Cuando acabe de repartirse la salida: mientras tanto nadie más escucharía.
                window.defer(cx, move |window, cx| {
                    let nowhere = MouseMoveEvent {
                        position: NOWHERE,
                        pressed_button: None,
                        modifiers,
                    };
                    window.dispatch_event(nowhere.to_platform_input(), cx);
                });
            });
        },
    )
    .absolute()
    .size_full()
}
