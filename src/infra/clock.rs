//! La hora local del sistema.

use chrono::{Datelike, Local, Timelike};

use crate::domain::clock::{ClockPort, Moment};

pub struct SystemClock;

impl ClockPort for SystemClock {
    fn now(&self) -> Moment {
        let now = Local::now();
        // Los campos de `chrono` caben de sobra: mes 1-12, día 1-31, hora 0-23…
        Moment {
            year: now.year().clamp(0, i32::from(u16::MAX)) as u16,
            month: now.month() as u8,
            day: now.day() as u8,
            weekday: now.weekday().num_days_from_monday() as u8,
            hour: now.hour() as u8,
            minute: now.minute() as u8,
            second: now.second() as u8,
        }
    }
}
