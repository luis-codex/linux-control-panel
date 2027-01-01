use super::*;
use crate::domain::memory::MemorySound;

#[test]
fn a_level_stays_between_nothing_and_the_maximum() {
    assert_eq!(Level::new(-0.3).get(), 0.0);
    assert_eq!(Level::new(1.7).get(), 1.0);
    assert_eq!(Level::new(f32::NAN).get(), 0.0);
    assert_eq!(Level::new(0.374).percent(), 37);
}

#[test]
fn the_icon_follows_how_loud_it_is() {
    let sound = |level: f32, muted| Sound {
        level: Level::new(level),
        muted,
    };
    assert_eq!(sound(0.8, false).loudness(), Loudness::Loud);
    assert_eq!(sound(0.2, false).loudness(), Loudness::Quiet);
    assert_eq!(sound(0.0, false).loudness(), Loudness::Silent);
    assert_eq!(sound(0.8, true).loudness(), Loudness::Silent);
}

#[test]
fn raising_the_volume_takes_the_mute_off() {
    let muted = Sound {
        level: Level::new(0.2),
        muted: true,
    };
    let port = MemorySound::new(muted);
    let now = turn(&port, muted, Level::new(0.6)).expect("subir");
    assert_eq!(
        now,
        Sound {
            level: Level::new(0.6),
            muted: false
        }
    );
    assert_eq!(port.read().expect("leer"), now, "y el servicio queda igual");
}

#[test]
fn a_muted_sound_taken_to_zero_stays_muted() {
    let muted = Sound {
        level: Level::new(0.2),
        muted: true,
    };
    let port = MemorySound::new(muted);
    let now = turn(&port, muted, Level::new(0.0)).expect("bajar");
    assert!(now.muted);
    assert!(port.read().expect("leer").muted);
}

#[test]
fn a_nudge_moves_the_volume_five_points_without_leaving_the_scale() {
    assert_eq!(Level::new(0.45).stepped(true).percent(), 50);
    assert_eq!(Level::new(0.45).stepped(false).percent(), 40);
    assert_eq!(Level::new(0.98).stepped(true).get(), 1.0);
    assert_eq!(Level::new(0.03).stepped(false).get(), 0.0);
    // De abajo arriba son veinte toques justos, sin restos de coma flotante.
    let mut level = Level::new(0.0);
    for _ in 0..20 {
        assert!(level.get() < 1.0);
        level = level.stepped(true);
    }
    assert_eq!(level.get(), 1.0);
}

#[test]
fn a_sound_looks_the_same_until_its_percent_or_its_mute_changes() {
    let sound = |level: f32, muted| Sound {
        level: Level::new(level),
        muted,
    };
    assert!(
        sound(0.4567, false).looks_like(&sound(0.46, false)),
        "lo que el sistema redondea no se ve"
    );
    assert!(!sound(0.45, false).looks_like(&sound(0.50, false)));
    assert!(!sound(0.45, false).looks_like(&sound(0.45, true)));
    assert_eq!(sound(0.45, false).audible(), 0.45);
    assert_eq!(sound(0.45, true).audible(), 0.0, "silenciado no suena");
}

#[test]
fn a_nudge_is_written_in_an_order_and_read_back() {
    for nudge in Nudge::ALL {
        assert_eq!(Nudge::from_slug(nudge.slug()), Some(nudge));
    }
    assert_eq!(Nudge::from_slug("louder"), None);
}
