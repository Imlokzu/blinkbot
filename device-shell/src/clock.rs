//! Local clock formatting (`HH:MM` digits + provisional `uk`/`en` date line).
//!
//! Pure formatting functions take any `Datelike + Timelike` so tests can verify
//! midnight zero-padding and weekday/month tables without touching the system
//! clock.

use std::time::Duration;

use chrono::{Datelike, Local, Timelike};

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

// Provisional Ukrainian copy matching the prototype screens (DESIGN: sample copy).
const UK_WEEKDAYS: [&str; 7] = [
    "Понеділок",
    "Вівторок",
    "Середа",
    "Четвер",
    "Пʼятниця",
    "Субота",
    "Неділя",
];

const UK_MONTHS: [&str; 12] = [
    "січня",
    "лютого",
    "березня",
    "квітня",
    "травня",
    "червня",
    "липня",
    "серпня",
    "вересня",
    "жовтня",
    "листопада",
    "грудня",
];

const EN_WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

const EN_MONTHS: [&str; 12] = [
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Uk,
    En,
}

impl Lang {
    /// Language tag passed to `slint::select_bundled_translation`.
    /// Empty string selects the untranslated English source strings.
    pub fn translation_code(self) -> &'static str {
        match self {
            Self::Uk => "uk",
            Self::En => "",
        }
    }
}

/// Separate digit strings because Slint cannot slice strings for `MetalClock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockParts {
    pub h0: &'static str,
    pub h1: &'static str,
    pub m0: &'static str,
    pub m1: &'static str,
    /// Numeric time, for the launcher's analog clock (hands) and the
    /// day/calendar widget; the digits alone cannot drive an angle.
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub date_line: String,
}

/// Formats a date-time in 24-hour `HH:MM` and a localised date line.
pub fn format_datetime<T: Datelike + Timelike>(dt: &T, lang: Lang) -> ClockParts {
    let hour = dt.hour().min(23) as usize;
    let minute = dt.minute().min(59) as usize;
    let wd = dt.weekday().num_days_from_monday() as usize;
    let month = dt.month0() as usize;
    let day = dt.day();

    let (weekday, month_name) = match lang {
        Lang::Uk => (UK_WEEKDAYS[wd], UK_MONTHS[month]),
        Lang::En => (EN_WEEKDAYS[wd], EN_MONTHS[month]),
    };

    ClockParts {
        h0: DIGITS[hour / 10],
        h1: DIGITS[hour % 10],
        m0: DIGITS[minute / 10],
        m1: DIGITS[minute % 10],
        hour: hour as i32,
        minute: minute as i32,
        second: dt.second().min(59) as i32,
        date_line: format!("{weekday}, {day} {month_name}"),
    }
}

/// Returns the formatted current local time and the duration until just after
/// the next whole second (for phase-aligned 1 Hz ticks).
pub fn current(lang: Lang) -> (ClockParts, Duration) {
    let now = Local::now();
    let parts = format_datetime(&now, lang);
    // Clamp leap-second nanoseconds and add a 5 ms cushion past the boundary.
    let sub_ns = u64::from(now.timestamp_subsec_nanos().min(999_999_999));
    let rem_ns = 1_000_000_000 - sub_ns + 5_000_000;
    (parts, Duration::from_nanos(rem_ns))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    #[test]
    fn formats_thursday_uk_and_en() {
        let dt = NaiveDate::from_ymd_opt(2026, 12, 3)
            .unwrap()
            .and_hms_opt(14, 32, 0)
            .unwrap();
        let uk = format_datetime(&dt, Lang::Uk);
        assert_eq!((uk.h0, uk.h1, uk.m0, uk.m1), ("1", "4", "3", "2"));
        assert_eq!(uk.date_line, "Четвер, 3 грудня");

        let en = format_datetime(&dt, Lang::En);
        assert_eq!((en.h0, en.h1, en.m0, en.m1), ("1", "4", "3", "2"));
        assert_eq!(en.date_line, "Thursday, 3 December");
    }

    #[test]
    fn zero_pads_midnight_in_24h() {
        let dt = NaiveDate::from_ymd_opt(2026, 12, 4)
            .unwrap()
            .and_hms_opt(0, 7, 45)
            .unwrap();
        let parts = format_datetime(&dt, Lang::Uk);
        assert_eq!(
            (parts.h0, parts.h1, parts.m0, parts.m1),
            ("0", "0", "0", "7")
        );
        assert_eq!(parts.date_line, "Пʼятниця, 4 грудня");
    }

    #[test]
    fn formats_evening_in_24h() {
        let dt = NaiveDate::from_ymd_opt(2026, 1, 31)
            .unwrap()
            .and_hms_opt(23, 59, 59)
            .unwrap();
        let parts = format_datetime(&dt, Lang::En);
        assert_eq!(
            (parts.h0, parts.h1, parts.m0, parts.m1),
            ("2", "3", "5", "9")
        );
        assert_eq!(parts.date_line, "Saturday, 31 January");
    }
}
