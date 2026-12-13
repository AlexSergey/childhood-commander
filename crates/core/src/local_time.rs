//! A date and a time of day without a time zone.

use crate::size::Timestamp;

const SECONDS_A_DAY: u64 = 24 * 60 * 60;
/// The first and the last year a date may have.
const FIRST_YEAR: u16 = 1601;
const LAST_YEAR: u16 = 9999;

/// A date and a time of day without a time zone, as a phone says them. Always a real day: 30 February cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl LocalTime {
    /// `None` for a year before 1601 or after 9999, a day the month does not have, or a time past 23:59:59.
    pub fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<Self> {
        let real = (FIRST_YEAR..=LAST_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_of(year, month)).contains(&day)
            && hour < 24
            && minute < 60
            && second < 60;
        real.then_some(Self { year, month, day, hour, minute, second })
    }

    /// The year, 1601 to 9999.
    pub fn year(self) -> u16 {
        self.year
    }

    /// The month, from 1.
    pub fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    pub fn day(self) -> u8 {
        self.day
    }

    /// The hour, 0 to 23.
    pub fn hour(self) -> u8 {
        self.hour
    }

    /// The minute, 0 to 59.
    pub fn minute(self) -> u8 {
        self.minute
    }

    /// The second, 0 to 59.
    pub fn second(self) -> u8 {
        self.second
    }

    /// This date and time read as UTC; `None` before 1970.
    pub fn as_utc(self) -> Option<Timestamp> {
        let months: u64 = (1..self.month).map(|month| u64::from(days_of(self.year, month))).sum();
        let days = (days_before(self.year) + months + u64::from(self.day) - 1).checked_sub(days_before(1970))?;
        let minutes = u64::from(self.hour) * 60 + u64::from(self.minute);
        Some(Timestamp::from_secs(days * SECONDS_A_DAY + minutes * 60 + u64::from(self.second)))
    }

    /// `at` in UTC; `None` after the year 9999.
    pub fn utc_of(at: Timestamp) -> Option<Self> {
        let since_1970 = at.secs() / SECONDS_A_DAY;
        // No year is longer than 366 days, so this one is never too late, and at most some years too early.
        let mut year = u16::try_from(1970 + since_1970 / 366).ok().filter(|year| *year <= LAST_YEAR)?;
        let days = days_before(1970) + since_1970;
        while days_before(year + 1) <= days {
            year += 1;
        }
        let mut month = 1;
        let mut left = days - days_before(year);
        while left >= u64::from(days_of(year, month)) {
            left -= u64::from(days_of(year, month));
            month += 1;
        }
        let small = |value: u64| u8::try_from(value).ok();
        let second = at.secs() % SECONDS_A_DAY;
        Self::new(year, month, small(left + 1)?, small(second / 3600)?, small(second / 60 % 60)?, small(second % 60)?)
    }
}

fn is_leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// How many days `month` (1 to 12) of `year` has.
fn days_of(year: u16, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The days of every year from the year 1 up to `year`, itself left out.
fn days_before(year: u16) -> u64 {
    let years = u64::from(year) - 1;
    years * 365 + years / 4 - years / 100 + years / 400
}

#[cfg(test)]
mod tests {
    use super::LocalTime;
    use crate::size::Timestamp;

    fn midnight(year: u16, month: u8, day: u8) -> Option<LocalTime> {
        LocalTime::new(year, month, day, 0, 0, 0)
    }

    mod negative {
        use super::{LocalTime, Timestamp, midnight};

        #[test]
        fn a_day_the_month_lacks_is_refused() {
            for (year, month, day) in [
                (2026, 2, 29),
                (2024, 2, 30),
                (2100, 2, 29),
                (2026, 4, 31),
                (2026, 1, 32),
                (2026, 1, 0),
                (2026, 0, 1),
                (2026, 13, 1),
                (1600, 12, 31),
                (10_000, 1, 1),
                (0, 1, 1),
            ] {
                assert_eq!(midnight(year, month, day), None, "{year}-{month}-{day}");
            }
        }

        #[test]
        fn a_time_past_the_day_is_refused() {
            for (hour, minute, second) in [(24, 0, 0), (0, 60, 0), (0, 0, 60), (255, 255, 255)] {
                assert_eq!(LocalTime::new(2026, 1, 2, hour, minute, second), None, "{hour}:{minute}:{second}");
            }
        }

        #[test]
        fn a_moment_before_1970_has_no_timestamp() {
            assert_eq!(LocalTime::new(1969, 12, 31, 23, 59, 59).unwrap().as_utc(), None);
            assert_eq!(midnight(1601, 1, 1).unwrap().as_utc(), None);
        }

        #[test]
        fn a_moment_after_the_year_9999_has_no_date() {
            for secs in [253_402_300_800, u64::MAX] {
                assert_eq!(LocalTime::utc_of(Timestamp::from_secs(secs)), None, "{secs}");
            }
        }
    }

    mod positive {
        use proptest::prelude::*;

        use super::{LocalTime, Timestamp, midnight};

        #[test]
        fn a_leap_day_is_a_day() {
            for year in [1604, 2000, 2024, 2400] {
                assert!(midnight(year, 2, 29).is_some(), "{year}");
            }
        }

        #[test]
        fn known_moments_are_read_both_ways() {
            for ((year, month, day), (hour, minute, second), secs) in [
                ((1970, 1, 1), (0, 0, 0), 0),
                ((2000, 2, 29), (23, 59, 59), 951_868_799),
                ((2000, 3, 1), (0, 0, 0), 951_868_800),
                ((2024, 2, 29), (12, 0, 0), 1_709_208_000),
                ((2026, 1, 2), (3, 4, 5), 1_767_323_045),
                ((2100, 3, 1), (0, 0, 0), 4_107_542_400),
                ((9999, 12, 31), (23, 59, 59), 253_402_300_799),
            ] {
                let local = LocalTime::new(year, month, day, hour, minute, second).unwrap();

                assert_eq!(local.as_utc(), Some(Timestamp::from_secs(secs)));
                assert_eq!(LocalTime::utc_of(Timestamp::from_secs(secs)), Some(local));
                assert_eq!((local.year(), local.month(), local.day()), (year, month, day));
                assert_eq!((local.hour(), local.minute(), local.second()), (hour, minute, second));
            }
        }

        proptest! {
            #[test]
            fn a_moment_becomes_a_date_and_back(secs in 0..253_402_300_800_u64) {
                let at = Timestamp::from_secs(secs);

                prop_assert_eq!(LocalTime::utc_of(at).and_then(LocalTime::as_utc), Some(at));
            }
        }
    }
}
