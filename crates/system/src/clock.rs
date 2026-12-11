//! The wall clock.

use std::time::{SystemTime, UNIX_EPOCH};

use commander_core::{Clock, Timestamp};

/// The wall clock, in whole seconds and in milliseconds; the only place the crate reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        // A clock set before 1970 reads as the epoch itself.
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        Timestamp::from_secs(secs)
    }

    fn millis(&self) -> u64 {
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
        u64::try_from(millis).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use commander_core::{Clock, Timestamp};

        use super::super::SystemClock;

        // 2026-01-01T00:00:00Z. This test reads the wall clock on purpose: it is the adapter's own test, the one
        // accepted exception to "no wall clock in tests".
        const START_OF_2026: u64 = 1_767_225_600;

        #[test]
        fn the_system_clock_is_after_a_fixed_past_time() {
            assert!(SystemClock.now() > Timestamp::from_secs(START_OF_2026));
        }

        #[test]
        fn the_system_millis_agree_with_its_seconds() {
            let before = SystemClock.now().secs();
            let secs = SystemClock.millis() / 1000;
            assert!(secs >= before && secs <= before + 1);
        }
    }
}
