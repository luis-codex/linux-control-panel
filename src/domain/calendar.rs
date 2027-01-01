//! El mes de hoy en una rejilla, para el calendario que va bajo los avisos.

use crate::domain::clock::Moment;

#[cfg(test)]
mod tests;

const NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Las iniciales de los días, de lunes a domingo.
pub const WEEKDAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
/// La primera columna que es fin de semana.
pub const WEEKEND: usize = 5;

/// Un mes del calendario, en semanas que empiezan en lunes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Month {
    pub name: &'static str,
    /// Cada semana, de lunes a domingo: el día del mes, o nada si ese día es de otro mes.
    pub weeks: Vec<[Option<u8>; 7]>,
    pub today: u8,
}

/// Días que tiene un mes.
fn days_in(year: u16, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    }
}

impl Month {
    /// El mes en el que cae `moment`.
    pub fn of(moment: &Moment) -> Self {
        let days = days_in(moment.year, moment.month);
        let today = moment.day.clamp(1, days);
        // En qué columna cayó el día 1: la de hoy se sabe, y se cuenta hacia atrás.
        let back = (i32::from(moment.weekday) - i32::from(today - 1)).rem_euclid(7);
        let first = usize::try_from(back).unwrap_or_default();
        let mut weeks = Vec::new();
        let mut week = [None; 7];
        for day in 1..=days {
            let column = (first + usize::from(day) - 1) % 7;
            week[column] = Some(day);
            if column == 6 || day == days {
                weeks.push(week);
                week = [None; 7];
            }
        }
        Self {
            name: NAMES
                .get(usize::from(moment.month.wrapping_sub(1)))
                .copied()
                .unwrap_or_default(),
            weeks,
            today,
        }
    }
}
