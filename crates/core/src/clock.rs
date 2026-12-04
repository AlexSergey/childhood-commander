//! The clock port.

use crate::size::Timestamp;

/// The current time; injected so nothing in the core reads the wall clock.
pub trait Clock: Send + Sync {
    /// Now, in whole seconds since the Unix epoch.
    fn now(&self) -> Timestamp;
}
