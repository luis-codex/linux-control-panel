use super::*;

const TALL: f32 = 420.0;

fn run(unfold: &mut Unfold, wanted: Option<(Detail, f32)>, seconds: f32) {
    let frames = (seconds * 100.0).round() as usize;
    for _ in 0..frames {
        unfold.advance(wanted, 0.01);
    }
}

#[test]
fn a_detail_opens_without_overshooting_and_comes_to_rest() {
    let mut unfold = Unfold::CONTROLS;
    let wanted = Some((Detail::Wifi, TALL));
    let mut last = 0.0;
    for _ in 0..80 {
        unfold.advance(wanted, 0.01);
        assert!(unfold.open() >= last && unfold.open() <= 1.0);
        last = unfold.open();
    }
    assert!(unfold.is_resting(), "a los 800 ms ya llegó");
    assert_eq!((unfold.open(), unfold.height()), (1.0, TALL));
    assert_eq!(unfold.detail(), Some(Detail::Wifi));
}

/// Rápido pero sutil: a los 250 ms el detalle ya está en su sitio para el ojo.
#[test]
fn most_of_the_way_is_done_in_a_quarter_of_a_second() {
    let mut unfold = Unfold::CONTROLS;
    run(&mut unfold, Some((Detail::Sound, TALL)), 0.25);
    assert!(unfold.open() > 0.94, "a los 250 ms: {}", unfold.open());
    assert_eq!(
        unfold.height(),
        TALL,
        "sale ya con su alto: no crece dos veces"
    );
}

#[test]
fn each_thing_fades_on_its_own_stretch_of_the_way() {
    let mut unfold = Unfold::CONTROLS;
    assert_eq!(
        (unfold.tiles(), unfold.lead(), unfold.content()),
        (1.0, 0.0, 0.0)
    );
    assert_eq!(
        unfold.detail(),
        None,
        "con los controles a la vista no hay detalle que pintar"
    );
    let wanted = Some((Detail::Bluetooth, TALL));
    while unfold.open() < 0.15 {
        unfold.advance(wanted, 0.002);
    }
    // Al empezar la pieza toma su material, pero aún no hay sitio para su contenido.
    assert!(unfold.lead() > 0.4 && unfold.content() == 0.0);
    while unfold.open() < 0.35 {
        unfold.advance(wanted, 0.002);
    }
    // Ya es de su material, los controles casi se han ido y el contenido empieza a llegar.
    assert_eq!(unfold.lead(), 1.0);
    assert!(unfold.tiles() < 0.3);
    assert!(
        (0.2..0.5).contains(&unfold.content()),
        "{}",
        unfold.content()
    );
    run(&mut unfold, wanted, 1.0);
    assert_eq!(
        (unfold.tiles(), unfold.lead(), unfold.content()),
        (0.0, 1.0, 1.0)
    );
}

#[test]
fn going_back_starts_from_where_it_was_and_keeps_the_detail_in_sight() {
    let mut unfold = Unfold::CONTROLS;
    run(&mut unfold, Some((Detail::Wifi, TALL)), 0.08);
    let halfway = unfold.open();
    assert!(halfway > 0.1 && halfway < 0.9);
    unfold.advance(None, 0.01);
    assert!(
        (unfold.open() - halfway).abs() < 0.08,
        "no salta al cambiar de idea"
    );
    assert_eq!(
        unfold.detail(),
        Some(Detail::Wifi),
        "mientras se cierra sigue a la vista"
    );
    run(&mut unfold, None, 1.0);
    assert!(unfold.is_resting());
    assert_eq!((unfold.open(), unfold.detail()), (0.0, None));
}

#[test]
fn the_sheet_grows_with_its_rows() {
    let mut unfold = Unfold::settled(Some((Detail::Wifi, 200.0)));
    assert!(unfold.is_resting() && unfold.haze_growing().is_none());
    unfold.advance(Some((Detail::Wifi, TALL)), 0.03);
    let height = unfold.height();
    assert!(height > 200.0 && height < TALL, "va de camino: {height}");
    assert_eq!(unfold.open(), 1.0);
    let (from, relay) = unfold.haze_growing().expect("el alto está cambiando");
    assert_eq!(from, 200.0);
    assert!(relay.old == 1.0 && relay.new > 0.0 && relay.new < 1.0);
    run(&mut unfold, Some((Detail::Wifi, TALL)), 1.0);
    assert!(unfold.is_resting() && unfold.haze_growing().is_none());
    assert_eq!(unfold.height(), TALL);
}

/// El cristal de cada fotograma se fabrica del tamaño que la pieza tiene en pantalla.
#[test]
fn a_shape_on_its_way_lands_on_whole_screen_pixels() {
    let tile = Shape {
        rect: Rect {
            x: 12.0,
            y: 40.0,
            width: 150.0,
            height: 64.0,
        },
        radius: 20.0,
    };
    let sheet = Shape {
        rect: Rect {
            x: 12.0,
            y: 40.0,
            width: 320.0,
            height: 371.0,
        },
        radius: 26.0,
    };
    for scale in [1.0, 1.5, 2.0] {
        for step in 0..=40 {
            let shape = tile.toward(sheet, step as f32 / 40.0).snapped(scale);
            for edge in [
                shape.rect.x,
                shape.rect.y,
                shape.rect.right(),
                shape.rect.bottom(),
            ] {
                let on_screen = edge * scale;
                assert!(
                    (on_screen - on_screen.round()).abs() < 1e-3,
                    "{edge} a {scale}"
                );
            }
        }
    }
    assert_eq!(tile.toward(sheet, 1.0).snapped(1.0), sheet);
}

#[test]
fn another_detail_shows_at_once_with_its_own_height() {
    let mut unfold = Unfold::settled(Some((Detail::Wifi, TALL)));
    unfold.advance(Some((Detail::Sound, 260.0)), 0.01);
    assert_eq!(unfold.detail(), Some(Detail::Sound));
    assert_eq!(
        unfold.height(),
        260.0,
        "pasar de un detalle a otro no anima el alto"
    );
    assert!(unfold.is_resting());
}

#[test]
fn hazes_relay_without_ever_leaving_a_gap() {
    for step in 0..=20 {
        let relay = Relay::at(step as f32 / 20.0);
        assert!(relay.old == 1.0 || relay.new == 1.0, "en {step}: {relay:?}");
    }
    assert_eq!(Relay::at(0.0), Relay { old: 1.0, new: 0.0 });
    assert_eq!(Relay::at(1.0), Relay { old: 0.0, new: 1.0 });
}

#[test]
fn the_growing_piece_goes_from_the_tile_to_the_sheet() {
    let rect = |x: f32, y: f32, width: f32, height: f32| Rect {
        x,
        y,
        width,
        height,
    };
    let tile = Shape {
        rect: rect(100.0, 300.0, 150.0, 72.0),
        radius: 36.0,
    };
    let sheet = Shape {
        rect: rect(100.0, 50.0, 324.0, TALL),
        radius: 26.0,
    };
    assert_eq!(tile.toward(sheet, 0.0), tile);
    assert_eq!(tile.toward(sheet, 1.0), sheet);
    let halfway = tile.toward(sheet, 0.5);
    assert_eq!(halfway.rect, rect(100.0, 175.0, 237.0, 246.0));
    assert_eq!(halfway.radius, 31.0);
}
