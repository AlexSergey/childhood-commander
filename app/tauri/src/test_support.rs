//! What the shell's tests share.

use std::time::Duration;

/// How long a test waits for an event before it fails: long enough for a loaded run, as the e2e crate's guard.
pub(crate) const GUARD: Duration = Duration::from_secs(10);
