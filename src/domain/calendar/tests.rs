use super::*;

fn on(year: u16, month: u8, day: u8, weekday: u8) -> Moment {
    Moment {
        year,
        month,
        day,
        weekday,
        hour: 12,
        minute: 0,
        second: 0,
    }
}

#[test]
fn a_month_is_laid_out_in_weeks_that_start_on_monday() {
    // El 27 de diciembre de 2026 es domingo: el día 1 cayó en martes.
    let month = Month::of(&on(2026, 12, 27, 6));
    assert_eq!(month.name, "December");
    assert_eq!(month.today, 27);
    assert_eq!(month.weeks.len(), 5);
    assert_eq!(
        month.weeks[0],
        [None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]
    );
    assert_eq!(
        month.weeks[3][6],
        Some(27),
        "hoy, en la columna del domingo"
    );
    assert_eq!(
        month.weeks[4],
        [Some(28), Some(29), Some(30), Some(31), None, None, None]
    );
}

#[test]
fn a_month_takes_from_four_to_six_weeks() {
    // Febrero de 2027 empieza en lunes y tiene 28 días: cuatro semanas justas.
    let february = Month::of(&on(2027, 2, 1, 0));
    assert_eq!(february.weeks.len(), 4);
    assert_eq!(february.weeks[3][6], Some(28));
    // Agosto de 2026 empieza en sábado: seis.
    let august = Month::of(&on(2026, 8, 31, 0));
    assert_eq!(august.weeks.len(), 6);
    assert_eq!(
        august.weeks[0],
        [None, None, None, None, None, Some(1), Some(2)]
    );
    assert_eq!(august.weeks[5][0], Some(31));
}

#[test]
fn february_has_a_29th_only_in_leap_years() {
    let last = |year: u16| {
        let month = Month::of(&on(year, 2, 1, 0));
        month.weeks.iter().flatten().flatten().copied().max()
    };
    assert_eq!(last(2028), Some(29));
    assert_eq!(last(2027), Some(28));
    assert_eq!(
        last(2100),
        Some(28),
        "los siglos no, salvo cada cuatrocientos años"
    );
    assert_eq!(last(2000), Some(29));
}

/// Sea cual sea el día por el que se pregunta, el mes sale igual: el día 1 cae donde cae.
#[test]
fn the_grid_does_not_depend_on_which_day_is_today() {
    let from_the_first = Month::of(&on(2026, 12, 1, 1));
    let from_the_last = Month::of(&on(2026, 12, 31, 3));
    assert_eq!(from_the_first.weeks, from_the_last.weeks);
    // Una fecha imposible no rompe nada: se queda en el último día del mes.
    assert_eq!(Month::of(&on(2027, 2, 31, 0)).today, 28);
}
