use super::*;

/// Segundos entre fotogramas: una pantalla de 100 Hz.
const FRAME: f32 = 0.01;

fn run(levels: &mut Levels<u8>, showing: &[(u8, f32)], frames: usize) {
    for _ in 0..frames {
        levels.advance(showing, Some(FRAME));
    }
}

#[test]
fn a_control_seen_for_the_first_time_is_already_in_place() {
    let mut levels = Levels::default();
    levels.advance(&[(1, level(true)), (2, level(false))], Some(FRAME));
    assert_eq!(levels.get(1, 1.0), 1.0);
    assert_eq!(levels.get(2, 0.0), 0.0);
    assert!(levels.is_resting(), "la llegada no es un movimiento");
}

/// Rápido pero sin saltar: a los 150 ms ya está casi encendido, y no se pasa.
#[test]
fn a_flipped_control_gets_there_gradually_and_quickly() {
    let mut levels = Levels::default();
    levels.advance(&[(1, 0.0)], Some(FRAME));
    let mut last = 0.0;
    for frame in 1..=40 {
        levels.advance(&[(1, 1.0)], Some(FRAME));
        let now = levels.get(1, 1.0);
        assert!(
            now >= last && now <= 1.0,
            "fotograma {frame}: {last} -> {now}"
        );
        match frame {
            1 => assert!(now > 0.0 && now < 0.2, "empieza poco a poco: {now}"),
            15 => assert!(now > 0.9, "a los 150 ms: {now}"),
            _ => {}
        }
        last = now;
    }
    assert_eq!(last, 1.0);
    assert!(levels.is_resting(), "a los 400 ms ya llegó");
}

#[test]
fn a_control_flipped_back_midway_turns_around_from_where_it_was() {
    let mut levels = Levels::default();
    levels.advance(&[(1, 0.0)], Some(FRAME));
    run(&mut levels, &[(1, 1.0)], 6);
    let midway = levels.get(1, 1.0);
    assert!(midway > 0.2 && midway < 0.9, "a medio camino: {midway}");
    levels.advance(&[(1, 0.0)], Some(FRAME));
    let after = levels.get(1, 0.0);
    assert!(
        (after - midway).abs() < 0.12,
        "sin salto: {midway} -> {after}"
    );
    run(&mut levels, &[(1, 0.0)], 40);
    assert_eq!(levels.get(1, 0.0), 0.0);
    assert!(levels.is_resting());
}

#[test]
fn without_a_step_a_control_jumps_and_one_out_of_sight_is_forgotten() {
    let mut levels = Levels::default();
    levels.advance(&[(1, 0.0)], Some(FRAME));
    levels.advance(&[(1, 1.0)], None);
    assert_eq!(levels.get(1, 1.0), 1.0, "sin movimiento, de golpe");
    levels.advance(&[(1, 0.0)], Some(FRAME));
    assert!(!levels.is_resting());
    levels.advance(&[], Some(FRAME));
    assert!(levels.is_resting(), "ya no hay nada que mover");
    assert_eq!(
        levels.get(1, 0.0),
        0.0,
        "uno que no se sigue está donde dice"
    );
}

/// Un nivel cualquiera, como el del volumen: va de donde estaba a donde se le pide.
#[test]
fn a_level_glides_between_any_two_values() {
    let mut levels = Levels::default();
    levels.advance(&[(1, 0.45)], Some(FRAME));
    run(&mut levels, &[(1, 0.8)], 5);
    let midway = levels.get(1, 0.8);
    assert!(midway > 0.45 && midway < 0.8, "a medio camino: {midway}");
    run(&mut levels, &[(1, 0.8)], 40);
    assert_eq!(levels.get(1, 0.8), 0.8);
}
