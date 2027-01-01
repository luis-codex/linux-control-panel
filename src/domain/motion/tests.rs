use super::*;

/// Avanza un muelle fotograma a fotograma, a `hz` por segundo, durante `seconds`.
fn run(spring: Spring, from: Motion, target: f32, seconds: f32, hz: f32) -> Motion {
    let frames = (seconds * hz).round() as usize;
    (0..frames).fold(from, |at, _| spring.step(at, target, 1.0 / hz))
}

#[test]
fn a_spring_without_bounce_arrives_and_never_overshoots() {
    for spring in [APPEAR, VANISH, EXPAND] {
        let mut at = Motion::at(0.0);
        let mut last = 0.0;
        for _ in 0..200 {
            at = spring.step(at, 1.0, 1.0 / 100.0);
            assert!(at.value <= 1.0 + 1e-4, "{spring:?}: se pasó: {}", at.value);
            assert!(at.value >= last - 1e-5, "{spring:?}: retrocede");
            last = at.value;
        }
        assert!(spring.rests(at, 1.0), "{spring:?}: a los 2 s ya llegó");
    }
}

/// Rápido pero sutil: a los 200 ms un panel ya está en su sitio para el ojo.
#[test]
fn a_panel_is_nearly_there_in_a_fifth_of_a_second_and_gone_even_sooner() {
    let opened = run(APPEAR, Motion::at(0.0), 1.0, 0.2, 100.0);
    assert!(opened.value > 0.96, "a los 200 ms: {}", opened.value);
    // Y lo que más tarda, un control que se abre, no pasa de los 300 ms.
    let unfolded = run(EXPAND, Motion::at(0.0), 1.0, 0.3, 100.0);
    assert!(unfolded.value > 0.98, "a los 300 ms: {}", unfolded.value);
    let closed = run(VANISH, Motion::at(1.0), 0.0, 0.12, 100.0);
    assert!(closed.value < 0.08, "a los 120 ms: {}", closed.value);
}

#[test]
fn the_same_time_gives_the_same_place_whatever_the_frame_rate() {
    let slow = run(APPEAR, Motion::at(0.0), 1.0, 0.1, 30.0);
    let fast = run(APPEAR, Motion::at(0.0), 1.0, 0.1, 240.0);
    assert!((slow.value - fast.value).abs() < 1e-3);
    assert!((slow.velocity - fast.velocity).abs() < 1e-2);
}

/// Con el puntero se cambia de idea a medio camino: la pieza da la vuelta desde donde iba.
#[test]
fn changing_its_mind_halfway_continues_from_where_it_was() {
    let halfway = run(APPEAR, Motion::at(0.0), 1.0, 0.06, 100.0);
    assert!(halfway.value > 0.2 && halfway.value < 0.8 && halfway.velocity > 0.0);
    let turned = VANISH.step(halfway, 0.0, 1.0 / 100.0);
    assert!(
        (turned.value - halfway.value).abs() < 0.08,
        "sin salto: {} -> {}",
        halfway.value,
        turned.value
    );
    let gone = run(VANISH, halfway, 0.0, 0.5, 100.0);
    assert!(VANISH.rests(gone, 0.0));
}

#[test]
fn a_spring_with_bounce_overshoots_and_still_settles() {
    let bouncy = Spring {
        response: 0.3,
        damping: 0.6,
    };
    let mut at = Motion::at(0.0);
    let mut top: f32 = 0.0;
    for _ in 0..300 {
        at = bouncy.step(at, 1.0, 1.0 / 100.0);
        top = top.max(at.value);
    }
    assert!(top > 1.02, "rebota: {top}");
    assert!(bouncy.rests(at, 1.0));
}

#[test]
fn presence_comes_and_goes_and_says_when_it_is_done() {
    let mut presence = Presence::GONE;
    assert!(presence.is_gone() && presence.is_resting());
    presence.advance(true, 1.0 / 60.0);
    assert!(presence.get() > 0.0 && !presence.is_resting() && !presence.is_gone());
    for _ in 0..120 {
        presence.advance(true, 1.0 / 60.0);
    }
    assert_eq!(presence, Presence::HERE);
    presence.advance(false, 1.0 / 60.0);
    assert!(presence.get() < 1.0 && !presence.is_gone());
    for _ in 0..120 {
        presence.advance(false, 1.0 / 60.0);
    }
    assert!(presence.is_gone());
    assert_eq!(presence.get(), 0.0);
}

/// Fabricar el cristal puede tardar un fotograma largo: el movimiento se retrasa, no se salta.
#[test]
fn a_late_frame_delays_the_motion_instead_of_skipping_it() {
    let mut presence = Presence::GONE;
    presence.advance(true, 0.5);
    assert!(
        presence.get() < 0.6,
        "medio segundo de golpe: {}",
        presence.get()
    );
}

#[test]
fn settling_skips_the_motion() {
    let mut presence = Presence::GONE;
    presence.settle(true);
    assert_eq!(presence, Presence::HERE);
    presence.settle(false);
    assert!(presence.is_gone());
}

#[test]
fn a_piece_rises_from_below_and_lands_while_it_is_still_fading_in() {
    assert_eq!(
        Pose::of(0.0, false),
        Pose {
            opacity: 0.0,
            rise: RISE
        }
    );
    assert_eq!(Pose::of(1.0, false), Pose::SHOWN);
    let mut last = Pose::of(0.0, false);
    for step in 1..=100 {
        let pose = Pose::of(step as f32 / 100.0, false);
        assert!(pose.opacity >= last.opacity && pose.rise <= last.rise);
        last = pose;
    }
    // El último px lo sube a medio fundir: con la pieza ya opaca se vería el salto.
    let landed = (0..=100)
        .map(|step| Pose::of(step as f32 / 100.0, false).snapped(1.0))
        .find(|pose| pose.rise == 0.0)
        .expect("acaba por llegar");
    assert!(landed.opacity > 0.5 && landed.opacity < 1.0, "{landed:?}");
}

/// Todo lo que lleva una pieza sube a la vez solo si sube px enteros de la pantalla.
#[test]
fn the_rise_is_whole_screen_pixels_at_any_scale() {
    for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
        for step in 0..=200 {
            let loose = Pose::of(step as f32 / 200.0, false);
            let pose = loose.snapped(scale);
            let on_screen = pose.rise * scale;
            assert!(
                (on_screen - on_screen.round()).abs() < 1e-3,
                "a escala {scale}, {} px de pantalla",
                on_screen
            );
            assert!(pose.rise <= loose.rise + 1e-4 && loose.rise - pose.rise < 1.0 / scale + 1e-4);
            assert_eq!(pose.opacity, loose.opacity);
        }
    }
    assert_eq!(snap(10.4, 1.0), 10.0);
    assert_eq!(snap(10.4, 2.0), 10.5);
    assert_eq!(snap(10.26, 1.5), 10.0);
}

/// Lo que se ve a tirones no es ir despacio: es quedarse parado y dar un salto. A cualquier
/// frecuencia de pantalla la subida va de un tirón, sin detenerse más de tres centésimas en
/// ningún px, y está arriba en una décima de segundo.
#[test]
fn the_rise_never_creeps_whatever_the_refresh_rate() {
    for hertz in [60.0_f32, 100.0, 120.0, 144.0, 240.0] {
        let frame = 1.0 / hertz;
        let mut presence = Presence::GONE;
        let mut heights = vec![Pose::of(presence.get(), false).snapped(1.0).rise];
        while !presence.is_resting() || heights.len() < 2 {
            presence.advance(true, frame);
            heights.push(Pose::of(presence.get(), false).snapped(1.0).rise);
        }
        assert!(
            heights.windows(2).all(|pair| pair[1] <= pair[0]),
            "{hertz} Hz: {heights:?}"
        );
        let landed = heights.iter().position(|rise| *rise == 0.0).expect("llega");
        assert!(
            landed as f32 * frame <= 0.1,
            "{hertz} Hz: llega a los {} ms",
            landed as f32 * frame * 1000.0
        );
        let mut held = 1;
        for pair in heights[..=landed].windows(2) {
            held = if pair[1] == pair[0] { held + 1 } else { 1 };
            assert!(
                held as f32 * frame <= 0.03,
                "{hertz} Hz: {held} fotogramas parada en {} px: {heights:?}",
                pair[1]
            );
        }
    }
}

/// Un movimiento a 100 Hz: el ritmo cuenta sus fotogramas, lo que duró y la peor espera.
#[test]
fn a_cadence_tells_how_a_motion_was_painted() {
    let mut cadence = Cadence::default();
    cadence.frame(0.0);
    for _ in 0..20 {
        cadence.frame(0.01);
    }
    cadence.frame(0.03);
    cadence.frame(0.01);
    for seconds in [0.002, 0.007, 0.001] {
        cadence.spent(seconds);
    }
    assert_eq!(cadence.frames, 23);
    assert!((cadence.span - 0.24).abs() < 1e-4, "{}", cadence.span);
    assert_eq!(
        cadence.worst, 0.03,
        "un fotograma llegó tres centésimas tarde"
    );
    assert_eq!(cadence.busy, 0.007, "y el que más costó, siete milésimas");
}

#[test]
fn with_less_motion_a_piece_only_fades() {
    for step in 0..=10 {
        let presence = step as f32 / 10.0;
        let pose = Pose::of(presence, true);
        assert_eq!(pose.rise, 0.0);
        assert_eq!(pose.opacity, Pose::of(presence, false).opacity);
    }
    assert_eq!(Pose::of(0.3, false).in_place().rise, 0.0);
}
