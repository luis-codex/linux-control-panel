//! La fecha y la hora de la barra de menús.

#[cfg(test)]
mod tests;

/// Un instante, en la hora local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub year: u16,
    /// De 1 (enero) a 12.
    pub month: u8,
    pub day: u8,
    /// De 0 (lunes) a 6 (domingo).
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

impl Moment {
    /// Como en la barra de macOS: `Sun 27 Dec  3:42 AM`, con reloj de doce horas.
    pub fn label(&self) -> String {
        let weekday = WEEKDAYS
            .get(usize::from(self.weekday))
            .copied()
            .unwrap_or_default();
        let month = MONTHS
            .get(usize::from(self.month.wrapping_sub(1)))
            .copied()
            .unwrap_or_default();
        let half = if self.hour < 12 { "AM" } else { "PM" };
        let hour = match self.hour % 12 {
            0 => 12,
            hour => hour,
        };
        format!(
            "{weekday} {} {month}  {hour}:{:02} {half}",
            self.day, self.minute
        )
    }

    /// Segundos que faltan para que cambie el minuto: cuándo hay que volver a mirar la hora.
    pub fn until_next_minute(&self) -> u8 {
        60 - self.second.min(59)
    }

    /// Minutos desde una fecha fija: solo sirve para restar dos instantes.
    fn minutes(&self) -> i64 {
        // Días desde 1970 de una fecha del calendario (la cuenta de Howard Hinnant).
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
        let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
        (days * 24 + i64::from(self.hour)) * 60 + i64::from(self.minute)
    }

    /// Minutos que van de `earlier` a este instante. Con un cambio de hora por medio se
    /// equivoca en una hora: para decir «hace un rato» da igual.
    pub fn minutes_since(&self, earlier: &Moment) -> i64 {
        self.minutes() - earlier.minutes()
    }

    /// Para nombrar archivos: `20261226_203107`.
    pub fn stamp(&self) -> String {
        format!(
            "{:04}{:02}{:02}_{:02}{:02}{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

pub trait ClockPort: Send + Sync {
    fn now(&self) -> Moment;
}
