//! Volumes that answer the facts a test names.

use std::path::{Path, PathBuf};

use commander_core::{ByteSize, DestinationLimits, VolumeError, VolumeFacts, Volumes};

/// The core's `Volumes` for tests: every path under a prefix has the facts given for it; the longest prefix wins and
/// a path under none is `Unreadable`.
#[derive(Debug, Default)]
pub struct FakeVolumes {
    volumes: Vec<(PathBuf, VolumeFacts)>,
}

impl FakeVolumes {
    /// No volume: every path is unreadable.
    pub fn new() -> FakeVolumes {
        FakeVolumes::default()
    }

    /// Every path under `prefix` (by components) has `facts`; the longest prefix wins.
    #[must_use]
    pub fn with(mut self, prefix: &Path, facts: VolumeFacts) -> FakeVolumes {
        self.volumes.push((prefix.to_path_buf(), facts));
        self
    }
}

impl Volumes for FakeVolumes {
    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        self.volumes
            .iter()
            .filter(|(prefix, _)| path.starts_with(prefix))
            .max_by_key(|(prefix, _)| prefix.components().count())
            .map(|(_, facts)| facts.clone())
            .ok_or(VolumeError::Unreadable)
    }
}

/// An ordinary APFS folder on `device`: writable, clones, has a Trash, 1 TiB free, and the limits a real APFS volume
/// reports (255 bytes, case insensitive, 56 file size bits).
pub fn apfs_volume(device: u64) -> VolumeFacts {
    VolumeFacts {
        device,
        file_system: "apfs".to_owned(),
        read_only: false,
        clones: true,
        trash: true,
        free: Some(ByteSize::new(1 << 40)),
        limits: DestinationLimits::of("apfs", Some(255), Some(false), Some(56)),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use commander_core::{ByteSize, VolumeError, Volumes};

    use super::{FakeVolumes, apfs_volume};

    mod negative {
        use super::*;

        #[test]
        fn a_path_outside_every_prefix_is_unreadable() {
            let volumes = FakeVolumes::new().with(Path::new("/a/b"), apfs_volume(1));

            assert_eq!(volumes.facts(Path::new("/elsewhere")), Err(VolumeError::Unreadable));
            assert_eq!(FakeVolumes::new().facts(Path::new("/a/b")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_sibling_with_a_common_prefix_is_outside() {
            let volumes = FakeVolumes::new().with(Path::new("/a/b"), apfs_volume(1));

            assert_eq!(volumes.facts(Path::new("/a/bc")), Err(VolumeError::Unreadable));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_longest_prefix_wins() {
            let volumes =
                FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).with(Path::new("/usb"), apfs_volume(2));

            assert_eq!(volumes.facts(Path::new("/usb/x/y")).unwrap().device, 2);
            assert_eq!(volumes.facts(Path::new("/home")).unwrap().device, 1);
        }

        #[test]
        fn an_apfs_volume_reports_what_a_real_one_does() {
            let facts = apfs_volume(7);

            assert_eq!(facts.limits.max_file_size.map(ByteSize::get), Some((1 << 56) - 1));
            assert!(facts.clones && facts.trash && !facts.read_only);
        }
    }
}
