//! A size in bytes and a point in time.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A size in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct ByteSize(u64);

impl ByteSize {
    /// A size of `bytes` bytes.
    pub fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The number of bytes.
    pub fn get(self) -> u64 {
        self.0
    }

    /// The sum, or `None` when it does not fit.
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }
}

/// Whole seconds since the Unix epoch, as the `Clock` port gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct Timestamp(u64);

impl Timestamp {
    /// The point `secs` seconds after the Unix epoch.
    pub fn from_secs(secs: u64) -> Self {
        Self(secs)
    }

    /// The seconds since the Unix epoch.
    pub fn secs(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn refuses_a_byte_size_sum_that_overflows() {
            assert_eq!(ByteSize::new(u64::MAX).checked_add(ByteSize::new(1)), None);
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn exports_sizes_and_times_as_numbers() {
            use ts_rs::TS;
            assert_eq!(<ByteSize as TS>::inline(&ts_rs::Config::default()), "number");
            assert_eq!(<Timestamp as TS>::inline(&ts_rs::Config::default()), "number");
        }

        #[test]
        fn adds_byte_sizes() {
            assert_eq!(ByteSize::new(2).checked_add(ByteSize::new(3)), Some(ByteSize::new(5)));
        }

        #[test]
        fn serializes_a_size_and_a_timestamp_as_numbers() {
            assert_eq!(serde_json::to_string(&ByteSize::new(1024)).unwrap(), "1024");
            assert_eq!(serde_json::to_string(&Timestamp::from_secs(9)).unwrap(), "9");
            assert_eq!(Timestamp::from_secs(9).secs(), 9);
        }
    }
}
