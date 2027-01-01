use super::*;

const SATURDAY_NIGHT: Moment = Moment {
    year: 2026,
    month: 12,
    day: 26,
    weekday: 5,
    hour: 20,
    minute: 31,
    second: 7,
};

#[test]
fn the_bar_shows_day_date_and_time_as_macos_does() {
    assert_eq!(SATURDAY_NIGHT.label(), "Sat 26 Dec  8:31 PM");
    let morning = Moment {
        month: 3,
        day: 2,
        weekday: 0,
        hour: 9,
        minute: 5,
        ..SATURDAY_NIGHT
    };
    assert_eq!(morning.label(), "Mon 2 Mar  9:05 AM");
}

#[test]
fn the_clock_is_read_again_when_the_minute_changes() {
    assert_eq!(SATURDAY_NIGHT.until_next_minute(), 53);
    let on_the_dot = Moment {
        second: 0,
        ..SATURDAY_NIGHT
    };
    assert_eq!(on_the_dot.until_next_minute(), 60);
    // Un segundo intercalar no puede dejar la espera en cero.
    let leap = Moment {
        second: 60,
        ..SATURDAY_NIGHT
    };
    assert_eq!(leap.until_next_minute(), 1);
}

#[test]
fn a_file_stamp_sorts_by_date() {
    assert_eq!(SATURDAY_NIGHT.stamp(), "20261226_203107");
}

/// Reloj de doce horas: la medianoche y el mediodía son las 12, no las 0.
#[test]
fn midnight_and_noon_are_twelve() {
    let at = |hour: u8, minute: u8| Moment {
        year: 2026,
        month: 12,
        day: 27,
        weekday: 6,
        hour,
        minute,
        second: 0,
    };
    assert_eq!(at(0, 5).label(), "Sun 27 Dec  12:05 AM");
    assert_eq!(at(3, 42).label(), "Sun 27 Dec  3:42 AM");
    assert_eq!(at(12, 0).label(), "Sun 27 Dec  12:00 PM");
    assert_eq!(at(23, 59).label(), "Sun 27 Dec  11:59 PM");
}
