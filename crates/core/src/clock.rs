//! The clock port.

use crate::size::Timestamp;

/// The current time; injected so nothing in the core reads the wall clock.
pub trait Clock: Send + Sync {
    /// Now, in whole seconds since the Unix epoch.
    fn now(&self) -> Timestamp;

    /// Milliseconds on the same clock, for throttling; the default is `now()` in milliseconds.
    fn millis(&self) -> u64 {
        self.now().secs().saturating_mul(1000)
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::Clock;
        use crate::size::Timestamp;

        struct At(u64);

        impl Clock for At {
            fn now(&self) -> Timestamp {
                Timestamp::from_secs(self.0)
            }
        }

        #[test]
        fn the_default_millis_are_the_seconds_times_a_thousand() {
            assert_eq!(At(7).millis(), 7_000);
            assert_eq!(At(u64::MAX).millis(), u64::MAX);
        }
    }
}
