//! Safe adapters of the system: the clock, the local disk as a read-only folder source, the startup disk as a zone.

#![forbid(unsafe_code)]

mod clock;
mod local_source;
mod startup_disk;

pub use clock::SystemClock;
pub use local_source::LocalFolderSource;
pub use startup_disk::StartupDiskZones;
