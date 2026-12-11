//! A clock that only moves when a test says so.

use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{Clock, Timestamp};

/// A clock set and advanced by the test, kept in milliseconds; implements `Clock`.
#[derive(Debug)]
pub struct FakeClock(AtomicU64);

impl FakeClock {
    /// A clock showing `secs` seconds since the Unix epoch.
    pub fn at(secs: u64) -> Self {
        Self(AtomicU64::new(secs.saturating_mul(1000)))
    }

    /// Sets the clock to `secs`.
    pub fn set(&self, secs: u64) {
        self.0.store(secs.saturating_mul(1000), Ordering::SeqCst);
    }

    /// Moves the clock forward by `secs`.
    pub fn advance(&self, secs: u64) {
        self.advance_millis(secs.saturating_mul(1000));
    }

    /// Moves the clock forward by `millis` milliseconds.
    pub fn advance_millis(&self, millis: u64) {
        self.0.fetch_add(millis, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_secs(self.millis() / 1000)
    }

    fn millis(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;

        #[test]
        fn the_fake_clock_advances() {
            let clock = FakeClock::at(100);
            assert_eq!(clock.now().secs(), 100);

            clock.advance(5);
            assert_eq!(clock.now().secs(), 105);

            clock.set(7);
            assert_eq!(clock.now().secs(), 7);
        }

        #[test]
        fn the_fake_clock_keeps_millis() {
            let clock = FakeClock::at(2);
            assert_eq!(clock.millis(), 2000);

            clock.advance_millis(250);
            assert_eq!((clock.millis(), clock.now().secs()), (2250, 2));

            clock.advance_millis(750);
            assert_eq!(clock.now().secs(), 3);
        }
    }
}
