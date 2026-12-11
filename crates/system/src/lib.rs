//! Safe adapters of the system: the clock, the local disk as a read-only folder source and as the content of files
//! (`LocalContent`), the startup disk and the mounted volumes as zones, with their free space, and the user's
//! programs, each run by its absolute path.

#![forbid(unsafe_code)]

mod clock;
mod content;
mod local_source;
mod local_volumes;
mod local_zones;
mod probe;
mod programs;

pub use clock::SystemClock;
pub use content::LocalContent;
pub use local_source::LocalFolderSource;
pub use local_volumes::LocalVolumes;
pub use local_zones::LocalZones;
pub use probe::{SystemProbe, VolumeProbe};
pub use programs::SystemPrograms;
