//! A clock that only moves when a test says so.

use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{Clock, Timestamp};

/// A clock set and advanced by the test; implements `Clock`.
#[derive(Debug)]
pub struct FakeClock(AtomicU64);

impl FakeClock {
    /// A clock showing `secs` seconds since the Unix epoch.
    pub fn at(secs: u64) -> Self {
        Self(AtomicU64::new(secs))
    }

    /// Sets the clock to `secs`.
    pub fn set(&self, secs: u64) {
        self.0.store(secs, Ordering::SeqCst);
    }

    /// Moves the clock forward by `secs`.
    pub fn advance(&self, secs: u64) {
        self.0.fetch_add(secs, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_secs(self.0.load(Ordering::SeqCst))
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
    }
}
