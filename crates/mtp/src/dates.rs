//! The dates of a phone: read, written, and whether the phone kept the one it was sent.

use commander_core::{LocalTime, Timestamp};

use crate::host::HostRules;

/// How far a date read back may be from the one sent: shared storage may keep every other second only.
const CLOSE: u64 = 2;
const QUARTER_HOUR: u64 = 15 * 60;
/// The furthest a time zone is from UTC.
const FURTHEST_ZONE: u64 = 14 * 60 * 60;
/// The calendar repeats itself after this many years, which are this many seconds.
const CYCLE_YEARS: u16 = 400;
const CYCLE: i64 = 146_097 * 24 * 60 * 60;

/// `YYYYMMDDThhmmss[.s][Z|±hhmm]`: with `Z` or an offset that moment, without one this Mac's local time. `None` for an
/// empty text, any other shape, a day that does not exist, and before 1970.
pub(crate) fn read_date(text: &str, host: &HostRules) -> Option<Timestamp> {
    let (date, rest) = text.as_bytes().split_at_checked(8)?;
    let (time, rest) = rest.strip_prefix(b"T")?.split_at_checked(6)?;
    let (year, month, day) = (digits(&date[..4])?, pair(&date[4..6])?, pair(&date[6..])?);
    let local = LocalTime::new(year, month, day, pair(&time[..2])?, pair(&time[2..4])?, pair(&time[4..])?)?;
    let zone = match rest {
        [b'.', tenths, zone @ ..] if tenths.is_ascii_digit() => zone,
        zone => zone,
    };
    match zone {
        [] => (host.utc_of)(local),
        b"Z" => local.as_utc(),
        [sign @ (b'+' | b'-'), offset @ ..] if offset.len() == 4 => {
            let (hours, minutes) = (pair(&offset[..2])?, pair(&offset[2..])?);
            let seconds = (i64::from(hours) * 60 + i64::from(minutes)) * 60;
            let ahead = if *sign == b'+' { seconds } else { -seconds };
            (hours < 24 && minutes < 60).then(|| less(local, ahead))?
        }
        _ => None,
    }
}

/// The moment `ahead` seconds before `local` read as UTC. The evening of 1969 may be 1970 in UTC, so the sum is made one
/// cycle of the calendar later.
fn less(local: LocalTime, ahead: i64) -> Option<Timestamp> {
    let (year, cycle) = if local.year() < 1970 { (local.year() + CYCLE_YEARS, CYCLE) } else { (local.year(), 0) };
    let later = LocalTime::new(year, local.month(), local.day(), local.hour(), local.minute(), local.second())?;
    let secs = i64::try_from(later.as_utc()?.secs()).ok()? - cycle - ahead;
    u64::try_from(secs).ok().map(Timestamp::from_secs)
}

/// The number `bytes` say when every one of them is a digit.
fn digits(bytes: &[u8]) -> Option<u16> {
    bytes.iter().try_fold(0_u16, |number, byte| {
        let digit = byte.is_ascii_digit().then(|| u16::from(byte - b'0'))?;
        number.checked_mul(10)?.checked_add(digit)
    })
}

fn pair(bytes: &[u8]) -> Option<u8> {
    digits(bytes).and_then(|number| u8::try_from(number).ok())
}

/// `at` as UTC with `Z`, whole seconds; `None` after the year 9999 (then no date is sent).
pub(crate) fn written_date(at: Timestamp) -> Option<String> {
    let utc = LocalTime::utc_of(at)?;
    let (year, month, day) = (utc.year(), utc.month(), utc.day());
    let (hour, minute, second) = (utc.hour(), utc.minute(), utc.second());
    Some(format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z"))
}

/// Whether the phone kept `sent`: `read` is equal within 2 s, or off by whole quarter-hours, up to 14 h, within 2 s.
/// A phone that says the moment of writing in its place looks so by chance for a file changed shortly before, so the
/// caller asks it for every file and believes the first `false`.
pub(crate) fn kept(sent: Timestamp, read: Option<Timestamp>) -> bool {
    read.is_some_and(|read| {
        let off = read.secs().abs_diff(sent.secs());
        let past_a_quarter = off % QUARTER_HOUR;
        off <= FURTHEST_ZONE + CLOSE && past_a_quarter.min(QUARTER_HOUR - past_a_quarter) <= CLOSE
    })
}

#[cfg(test)]
mod tests {
    use commander_core::Timestamp;

    use super::read_date;
    use crate::host::testing::rules;

    /// 2026-01-02 03:04:05 in UTC.
    const MOMENT: u64 = 1_767_323_045;
    const HOUR: u64 = 3600;

    fn read(text: &str) -> Option<u64> {
        read_date(text, &rules()).map(Timestamp::secs)
    }

    fn kept(off: i64) -> bool {
        let read = Timestamp::from_secs(MOMENT.checked_add_signed(off).unwrap());
        super::kept(Timestamp::from_secs(MOMENT), Some(read))
    }

    mod negative {
        use commander_core::Timestamp;

        use super::{HOUR, MOMENT, kept, read};
        use crate::dates::written_date;

        #[test]
        fn a_text_that_is_no_date_is_none() {
            for text in [
                "",
                "2026",
                "20260102",
                "20260102T",
                "20260102T0304",
                "20260102 030405",
                "20260102t030405",
                "2026-01-02T03:04:05",
                "+0260102T030405",
                "20260102T03040 ",
                "20260102T030405.",
                "20260102T030405.12",
                "20260102T030405.Z",
                "20260102T030405z",
                "20260102T030405Z ",
                "20260102T030405ZZ",
                "20260102T030405+",
                "20260102T030405+01",
                "20260102T030405+01:00",
                "20260102T030405+2400",
                "20260102T030405+0160",
                "20260102T030405+-100",
                "2026010\u{E9}T030405",
                "20260102T030405\u{E9}",
                "xxxxxxxxxxxxxxx",
            ] {
                assert_eq!(read(text), None, "{text:?}");
            }
        }

        #[test]
        fn a_day_that_does_not_exist_is_none() {
            for text in [
                "20260230T030405Z",
                "20261301T030405",
                "20260100T030405",
                "20260102T240000",
                "20260102T030460Z",
                "00000000T000000",
                "19691231T235959Z",
                "19691231T235959",
                "19700101T003000+0100",
            ] {
                assert_eq!(read(text), None, "{text}");
            }
        }

        #[test]
        fn a_moment_after_the_year_9999_is_not_written() {
            assert_eq!(written_date(Timestamp::from_secs(253_402_300_800)), None);
        }

        #[test]
        fn a_date_an_hour_and_a_minute_off_is_not_kept() {
            for off in [3660, -3660, 3, -3, 897, 903] {
                assert!(!kept(off), "{off}");
            }
        }

        #[test]
        fn a_date_15_hours_off_is_not_kept() {
            for off in [15 * 3600, -15 * 3600, 14 * 3600 + 3, 14 * 3600 + 900] {
                assert!(!kept(off), "{off}");
            }
        }

        #[test]
        fn no_date_is_not_kept() {
            assert!(!crate::dates::kept(Timestamp::from_secs(MOMENT), None));
        }

        #[test]
        fn the_moment_of_writing_in_place_of_an_old_date_is_not_kept() {
            let written = Timestamp::from_secs(MOMENT + 200 * 24 * HOUR);

            assert!(!crate::dates::kept(Timestamp::from_secs(MOMENT), Some(written)));
        }
    }

    mod positive {
        use commander_core::{LocalTime, Timestamp};
        use commander_testing::hex_fixture;
        use proptest::prelude::*;

        use super::{HOUR, MOMENT, kept, read};
        use crate::datasets::ObjectInfo;
        use crate::dates::{read_date, written_date};
        use crate::host::HostRules;
        use crate::host::testing::rules;

        #[test]
        fn a_date_with_z_is_utc() {
            let host = HostRules { utc_of: |_| None, ..rules() };

            assert_eq!(read_date("20260102T030405Z", &host), Some(Timestamp::from_secs(MOMENT)));
            assert_eq!(read("19700101T000000Z"), Some(0));
        }

        #[test]
        fn a_date_with_an_offset_is_that_moment() {
            for (text, moment) in [
                ("20260102T030405+0000", MOMENT),
                ("20260102T030405+0100", MOMENT - HOUR),
                ("20260102T030405-0330", MOMENT + 3 * HOUR + HOUR / 2),
                ("20260102T030405.0+0545", MOMENT - 5 * HOUR - 45 * 60),
                // The evening before 1970 is 1970 in UTC.
                ("19691231T190000-0500", 0),
            ] {
                assert_eq!(read(text), Some(moment), "{text}");
            }
        }

        #[test]
        fn a_date_without_a_zone_is_this_macs() {
            let an_hour_ahead = |local: LocalTime| local.as_utc().map(|at| Timestamp::from_secs(at.secs() - HOUR));
            let host = HostRules { utc_of: an_hour_ahead, ..rules() };

            assert_eq!(read_date("20260102T030405", &host), Some(Timestamp::from_secs(MOMENT - HOUR)));
            assert_eq!(read_date("20260102T030405.9", &host), Some(Timestamp::from_secs(MOMENT - HOUR)));
        }

        #[test]
        fn tenths_of_a_second_are_dropped() {
            for text in ["20260102T030405.0", "20260102T030405.9", "20260102T030405.9Z"] {
                assert_eq!(read(text), Some(MOMENT), "{text}");
            }
        }

        #[test]
        fn the_recorded_dates_are_read() {
            for name in ["recorded-object-info", "recorded-object-info-folder"] {
                let object = ObjectInfo::read(&hex_fixture(name).unwrap()).unwrap();

                assert_eq!(read(&object.modified), Some(MOMENT), "{name}");
            }
        }

        proptest! {
            #[test]
            fn a_written_date_is_read_back(secs in 0..253_402_300_800_u64) {
                let written = written_date(Timestamp::from_secs(secs)).unwrap();

                prop_assert_eq!(written.len(), 16);
                prop_assert_eq!(read(&written), Some(secs));
            }
        }

        #[test]
        fn two_seconds_off_is_kept() {
            for off in [0, 1, 2, -1, -2] {
                assert!(kept(off), "{off}");
            }
        }

        #[test]
        fn another_time_zone_is_kept() {
            for off in [3600, -3600, 5 * 3600 + 45 * 60, 900 - 2, 900 + 2, 14 * 3600, -14 * 3600, 14 * 3600 + 2] {
                assert!(kept(off), "{off}");
            }
        }
    }
}
