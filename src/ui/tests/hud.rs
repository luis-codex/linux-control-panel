//! El volumen que asoma al cambiar, en la demostración y con paneles abiertos.

use super::*;
use crate::domain::motion::snap;
use crate::domain::sound::Nudge;

/// En la demostración el panel de control está abierto y lleva su deslizador: el volumen no
/// asoma hasta que se cierra. Entonces va donde en el escritorio.
#[gpui::test]
fn the_demo_shows_the_volume_once_the_control_center_is_closed(cx: &mut TestAppContext) {
    let (shell, cx) = open_demo(cx, services());
    shell.update(cx, |shell, cx| shell.nudge_volume(Nudge::Up, cx));
    redraw(cx);
    assert!(!painted(cx, "hud"), "el deslizador ya lo enseña");

    shell.update(cx, |shell, cx| {
        shell.toggle_panel(Panel::ControlCenter, cx);
        shell.nudge_volume(Nudge::Up, cx);
    });
    redraw(cx);
    let (size, scale) = cx.update(|window, _| (window.viewport_size(), window.scale_factor()));
    let place = layout::layout(f32::from(size.width), f32::from(size.height))
        .staged()
        .hud();
    let capsule = bounds(cx, "hud");
    assert_eq!(
        capsule.origin,
        point(px(place.capsule.x), px(place.capsule.y))
    );
    assert_eq!(f32::from(capsule.size.width), place.capsule.width);
    let level = shell.read_with(cx, |shell, _| shell.state().sound.audible());
    assert_eq!(
        f32::from(bounds(cx, "hud-fill").size.width),
        snap(place.filled(level), scale),
        "lleno hasta donde está el volumen"
    );
    assert!(painted(cx, "hud-name") && painted(cx, "hud-track"));
}

/// Con otro panel abierto asoma por delante de él; con el de control, no.
#[gpui::test]
fn over_an_open_panel_the_volume_peeks_in_front_unless_it_has_the_slider(cx: &mut TestAppContext) {
    let (shell, cx) = open_panels(cx, services(), Panel::Notifications);
    shell.update(cx, |shell, cx| shell.nudge_volume(Nudge::Up, cx));
    redraw(cx);
    assert!(painted(cx, "hud") && painted(cx, "center-title"));

    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    redraw(cx);
    assert!(
        !painted(cx, "hud"),
        "el panel de control lleva el deslizador"
    );
    assert!(painted(cx, "control-Wifi"));
}
