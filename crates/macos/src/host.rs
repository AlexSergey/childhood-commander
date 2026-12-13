//! What a phone's names and dates need of the system: this Mac's time zone and the composed form of a name.

use commander_core::{LocalTime, Timestamp};

use crate::ffi;

/// `local` in this Mac's time zone as a moment, by the rules of its date (summer time included). `None` before 1970 and
/// for a time the clocks jumped over (`mktime` answers another one, seen by reading its answer back).
pub fn local_time_to_utc(local: LocalTime) -> Option<Timestamp> {
    let secs = ffi::mktime(local);
    moment(local, secs, ffi::localtime_r(secs))
}

/// `name` in its canonical composed form (NFC), by `NSString`.
pub fn composed(name: &str) -> String {
    ffi::composed(name)
}

/// The moment `secs` when it reads back as the time asked.
fn moment(asked: LocalTime, secs: i64, read: Option<LocalTime>) -> Option<Timestamp> {
    if read == Some(asked) { u64::try_from(secs).ok().map(Timestamp::from_secs) } else { None }
}

#[cfg(test)]
mod tests {
    use commander_core::LocalTime;

    fn at(hour: u8, minute: u8) -> LocalTime {
        LocalTime::new(2026, 3, 29, hour, minute, 0).unwrap()
    }

    mod negative {
        use commander_core::LocalTime;

        use super::at;
        use crate::host::{local_time_to_utc, moment};

        #[test]
        fn an_hour_the_clocks_skip_is_no_moment() {
            assert_eq!(moment(at(2, 30), 1_774_747_800, Some(at(3, 30))), None);
            assert_eq!(moment(at(2, 30), 1_774_747_800, None), None);
        }

        #[test]
        fn a_time_before_1970_is_no_moment() {
            assert_eq!(local_time_to_utc(LocalTime::new(1969, 6, 1, 12, 0, 0).unwrap()), None);
            assert_eq!(local_time_to_utc(LocalTime::new(1601, 1, 1, 0, 0, 0).unwrap()), None);
            // What `mktime` answers when it cannot, and the last second before 1970.
            assert_eq!(moment(at(2, 30), -1, Some(at(2, 30))), None);
        }
    }

    mod positive {
        use commander_core::Timestamp;

        use super::at;
        use crate::ffi;
        use crate::host::{composed, local_time_to_utc, moment};

        #[test]
        fn a_time_that_reads_back_is_its_moment() {
            assert_eq!(moment(at(4, 30), 7, Some(at(4, 30))), Some(Timestamp::from_secs(7)));
        }

        #[test]
        fn a_january_and_a_july_moment_come_back() {
            // Noon in UTC on 15 January and on 15 July 2026: one of them in summer time where there is one.
            for secs in [1_768_478_400_u32, 1_784_116_800] {
                let local = ffi::localtime_r(i64::from(secs)).unwrap();

                assert_eq!(local_time_to_utc(local), Some(Timestamp::from_secs(u64::from(secs))), "{local:?}");
            }
        }

        #[test]
        fn a_decomposed_accent_is_composed() {
            assert_eq!(composed("ole\u{301}.txt"), "ol\u{E9}.txt");
            assert_eq!(composed("\u{438}\u{306}"), "\u{439}");
        }

        #[test]
        fn a_plain_name_stays() {
            for name in ["", "a.jpg", "ol\u{E9}", "a\0b", "\u{1F600}", "\u{FFFD}"] {
                assert_eq!(composed(name), name, "{name:?}");
            }
        }
    }
}
