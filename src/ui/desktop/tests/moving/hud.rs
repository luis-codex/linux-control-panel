//! El volumen que asoma al cambiar, pintado en la superficie de los paneles.

use super::*;
use crate::domain::layout::{HudPlace, layout};
use crate::domain::motion::{RISE, snap};
use crate::domain::sound::{GLANCE, Nudge};

impl Moving<'_> {
    /// Un toque a una tecla del volumen.
    fn nudge(&mut self, nudge: Nudge) {
        self.shell
            .update(self.cx, |shell, cx| shell.nudge_volume(nudge, cx));
        self.cx.run_until_parked();
    }

    fn hud_presence(&mut self) -> f32 {
        self.view.read_with(self.cx, |view, _| view.hud_presence())
    }

    fn painted(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    /// Dónde va el volumen, en px de pantalla: la superficie empieza bajo la barra.
    fn hud_place(&mut self) -> HudPlace {
        let size = self.cx.update(|window, _| window.viewport_size());
        let stage = (f32::from(size.width), f32::from(size.height) + BAR_HEIGHT);
        layout(stage.0, stage.1).hud()
    }

    /// Ancho de lo que la pista lleva lleno.
    fn filled(&mut self) -> f32 {
        f32::from(self.at("hud-fill").size.width)
    }
}

/// Sube a su sitio mientras se hace visible, sin moverse de lado; pasado su momento se funde y no
/// deja nada.
#[gpui::test]
fn the_volume_rises_into_place_at_the_bottom_centre_and_leaves_on_its_own(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.nudge(Nudge::Up);
    assert!(!stage.painted("hud"), "aún no sabe qué hay detrás");

    stage.show();
    assert!(stage.hud_presence() < 0.1, "empieza sin verse");
    let first = stage.at("hud");
    stage.frames(10);
    let midway = stage.hud_presence();
    assert!((0.6..0.9).contains(&midway), "a la décima va por {midway}");
    stage.frames(40);
    assert_eq!(stage.hud_presence(), 1.0);

    let (rest, place) = (stage.at("hud"), stage.hud_place());
    assert_eq!(
        rest.origin,
        point(px(place.capsule.x), px(place.capsule.y - BAR_HEIGHT)),
        "donde dice la disposición"
    );
    let viewport = stage.cx.update(|window, _| window.viewport_size());
    let off_centre = rest.left() - (viewport.width - rest.right());
    assert!(off_centre.abs() <= px(1.0), "centrado: {off_centre:?}");
    assert!(rest.top() > viewport.height * 0.5, "abajo");
    assert!(
        rest.bottom() + rest.size.height < viewport.height,
        "pero sin pegarse al borde"
    );
    assert_eq!(f32::from(rest.size.width), place.capsule.width);
    assert_eq!(f32::from(rest.size.height), place.capsule.height);
    let risen = first.top() - rest.top();
    assert!(
        risen > px(RISE / 2.0) && risen <= px(RISE),
        "viene de abajo: {risen:?}"
    );
    assert_eq!(first.left(), rest.left(), "sin moverse de lado");
    for part in ["hud-name", "hud-track", "hud-fill"] {
        let inner = stage.at(part);
        assert!(
            rest.contains(&inner.origin) && rest.contains(&inner.bottom_right()),
            "{part} se sale de la cápsula"
        );
    }

    stage.cx.executor().advance_clock(GLANCE);
    stage.cx.run_until_parked();
    stage.frames(6);
    let leaving = stage.hud_presence();
    assert!(leaving > 0.0 && leaving < 1.0, "se va fundiendo: {leaving}");
    assert!(stage.painted("hud"), "y mientras se va se sigue viendo");
    stage.frames(60);
    assert_eq!(stage.hud_presence(), 0.0);
    assert!(!stage.painted("hud"));
}

/// Los avisos asoman arriba, bajo la barra, y el volumen abajo: ni el aviso que llega ni el que se
/// va lo mueven.
#[gpui::test]
fn a_banner_coming_or_going_does_not_move_the_volume(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    stage.nudge(Nudge::Up);
    stage.show();
    stage.frames(80);
    let alone = stage.at("hud");

    stage.arrive("uno");
    // Otro toque: que siga a la vista mientras el aviso llega.
    stage.nudge(Nudge::Up);
    stage.frames(80);
    let banner = stage.at("banner-1");
    assert_eq!(stage.at("hud"), alone, "el aviso que llega no lo mueve");
    assert!(!banner.intersects(&alone), "cada uno en su sitio");

    stage
        .shell
        .update(stage.cx, |shell, cx| shell.dismiss_notice(1, cx));
    stage.cx.run_until_parked();
    stage.frames(3);
    assert_eq!(stage.at("hud"), alone, "ni el que se va");
    stage.frames(80);
    assert_eq!(stage.at("hud"), alone);
    assert_eq!(stage.showing(), 0);
}

/// Lo que la pista lleva lleno aparece ya en su sitio y, con otro toque, va al nuevo sin saltar.
/// Silenciado no lleva nada.
#[gpui::test]
fn the_fill_of_the_track_glides_to_the_new_volume(cx: &mut TestAppContext) {
    let mut stage = Moving::open(cx);
    let scale = stage.cx.update(|window, _| window.scale_factor());
    let place = stage.hud_place();
    let level = |stage: &mut Moving| {
        stage
            .shell
            .read_with(stage.cx, |shell, _| shell.state().sound.audible())
    };

    stage.nudge(Nudge::Up);
    stage.show();
    let before = snap(place.filled(level(&mut stage)), scale);
    assert_eq!(stage.filled(), before, "se mueve el cambio, no la llegada");

    stage.frames(60);
    stage.nudge(Nudge::Up);
    stage.frames(3);
    let after = snap(place.filled(level(&mut stage)), scale);
    let midway = stage.filled();
    assert!(midway > before && midway < after, "va de camino: {midway}");
    stage.frames(60);
    assert_eq!(stage.filled(), after);

    stage.nudge(Nudge::Mute);
    stage.frames(60);
    assert!(!stage.painted("hud-fill"), "silenciado no suena nada");
    assert!(stage.painted("hud-track"), "pero la pista sigue ahí");
}
