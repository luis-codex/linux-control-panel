use super::*;
use crate::domain::layout::{SPOTLIGHT_ROWS, layout};

/// Pantallas de escritorio, en px lógicos: de un portátil pequeño a una grande.
const SCREENS: [(f32, f32); 5] = [
    (1920.0, 1080.0),
    (1280.0, 720.0),
    (1366.0, 768.0),
    (2560.0, 1440.0),
    (3840.0, 2160.0),
];

fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

#[test]
fn the_volume_peeks_at_the_bottom_centre_clear_of_the_edge() {
    for (width, height) in SCREENS {
        let capsule = layout(width, height).hud().capsule;
        assert_eq!((capsule.width, capsule.height), HUD);
        assert_eq!(
            capsule.x,
            width - capsule.right(),
            "centrada en {width}x{height}"
        );
        // Abajo, pero sin pegarse al borde: le deja más que su propio alto.
        let lift = height - capsule.bottom();
        assert_eq!(lift, (height * HUD_LIFT).round(), "en {width}x{height}");
        assert!(lift > capsule.height, "pegada al borde en {width}x{height}");
        assert!(capsule.y > height * 0.75, "en el cuarto de abajo");
        assert_eq!(
            (capsule.x.fract(), capsule.y.fract()),
            (0.0, 0.0),
            "en px enteros"
        );
    }
}

#[test]
fn it_keeps_clear_of_what_hangs_from_the_bar_and_of_the_tallest_search() {
    for (width, height) in SCREENS {
        let layout = layout(width, height);
        let capsule = layout.hud().capsule;
        let others = [
            ("la columna de los avisos", layout.banners()),
            ("el panel de control", layout.haze),
            (
                "el buscador con todas sus filas",
                layout.spotlight(SPOTLIGHT_ROWS),
            ),
            ("la vista de los espacios", layout.spaces(10).sheet),
        ];
        for (name, other) in others {
            assert!(
                !capsule.intersects(&other),
                "tapa {name} en {width}x{height}: {capsule:?} y {other:?}"
            );
        }
        assert!(inside(capsule, layout.stage), "se sale de la pantalla");
    }
}

#[test]
fn in_a_window_too_short_it_stays_under_the_bar() {
    let capsule = layout(400.0, 90.0).hud().capsule;
    assert_eq!(capsule.y, BAR_HEIGHT + PANEL_GAP);
}

#[test]
fn the_name_the_track_and_both_speakers_fit_without_touching() {
    for (width, height) in [(1920.0, 1080.0), (1100.0, 720.0), (3840.0, 2160.0)] {
        let place = layout(width, height).hud();
        for part in [place.name, place.track, place.quiet, place.loud] {
            assert!(
                inside(part, place.capsule),
                "{part:?} se sale de la cápsula"
            );
        }
        assert!(place.name.bottom() <= place.quiet.y, "el nombre va encima");
        // Ni el altavoz tachado, que llena su caja, llega a la pista.
        assert!(place.quiet.right() < place.track.x && place.track.right() < place.loud.x);
        // Lo dibujado guarda el mismo aire a los dos lados de la cápsula.
        assert_eq!(place.quiet.x + GLYPH_LEAD - place.capsule.x, PAD);
        assert_eq!(place.capsule.right() - (place.loud.x + GLYPH_REACH), PAD);
        // Los dos altavoces y la pista van a la misma altura.
        let middle = |rect: Rect| rect.y + rect.height / 2.0;
        assert_eq!(middle(place.quiet), middle(place.track));
        assert_eq!(middle(place.loud), middle(place.track));
    }
}

#[test]
fn the_track_fills_with_the_volume() {
    let place = layout(1920.0, 1080.0).hud();
    assert_eq!(place.filled(0.0), 0.0);
    assert_eq!(place.filled(1.0), place.track.width);
    assert_eq!(place.filled(0.5), place.track.width / 2.0);
    assert_eq!(place.filled(1.7), place.track.width, "sin salirse");
    assert_eq!(place.filled(-0.2), 0.0);
}

#[test]
fn there_is_a_tick_for_every_nudge_on_whole_pixels_under_the_track() {
    let place = layout(1920.0, 1080.0).hud();
    assert_eq!(HUD_TICKS, 21, "de cinco en cinco, de 0 a 100");
    let ticks: Vec<(f32, f32)> = (0..HUD_TICKS).map(|index| place.tick(index)).collect();
    let (first, last) = (ticks[0], ticks[HUD_TICKS - 1]);
    assert_eq!(
        first.0 - place.track.x,
        place.track.right() - last.0,
        "igual de metidas por los dos extremos"
    );
    assert!(first.0 > place.track.x && last.0 < place.track.right());
    let step = ticks[1].0 - ticks[0].0;
    for pair in ticks.windows(2) {
        assert_eq!(pair[1].0 - pair[0].0, step, "a pasos iguales");
    }
    for &(x, y) in &ticks {
        // Su esquina cae en un px entero: una marca de dos px no se emborrona.
        assert_eq!((x - HUD_TICK / 2.0).fract(), 0.0);
        assert_eq!((y - HUD_TICK / 2.0).fract(), 0.0);
        assert!(
            y - HUD_TICK / 2.0 >= place.track.bottom(),
            "por debajo de la pista"
        );
        assert!(y + HUD_TICK / 2.0 <= place.capsule.bottom());
    }
    // La de en medio cae donde acaba lo lleno con el volumen a la mitad.
    assert_eq!(ticks[HUD_TICKS / 2].0, place.track.x + place.filled(0.5));
    assert_eq!(place.tick(99), last, "no hay más marcas que esas");
}
