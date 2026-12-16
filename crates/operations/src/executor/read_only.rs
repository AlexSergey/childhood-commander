//! Whether the items of a delete or a move lie on a read-only volume: the flag alone, asked once per device.

use std::collections::HashMap;
use std::path::Path;

use commander_core::Volumes;

/// Whether one of `folders` lies on a volume that says it is read only (`Volumes::read_only`: never its free space nor
/// its limits), asked once per volume, by its device and the epoch the disks' table gives it: a folder on a volume
/// known already is answered by it. A volume that cannot be read says nothing, and the system refuses what it cannot
/// do.
pub(super) fn on_a_read_only_volume<'a>(volumes: &dyn Volumes, folders: impl IntoIterator<Item = &'a Path>) -> bool {
    let mut known: HashMap<(u64, Option<u64>), bool> = HashMap::new();
    let volume_of = |device: u64| (device, volumes.epoch(device));
    folders.into_iter().any(|folder| {
        let before = volumes.device(folder).ok().map(volume_of);
        if let Some(read_only) = before.and_then(|volume| known.get(&volume).copied()) {
            return read_only;
        }
        let Ok((device, read_only)) = volumes.read_only(folder) else { return false };
        known.insert(before.filter(|(known, _)| *known == device).unwrap_or_else(|| volume_of(device)), read_only);
        read_only
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use commander_core::{VolumeError, VolumeFacts};
    use commander_testing::apfs_volume;

    use super::*;

    /// Volumes where the folders under `/ro` are on device 2, read only, and every other one on device 1; counts the
    /// whole facts and the read-only flags asked. `/gone` cannot be read. With `remounts`, each device is mounted anew
    /// before every look at its epoch.
    #[derive(Default)]
    struct Counted {
        facts: AtomicUsize,
        flags: AtomicUsize,
        remounts: bool,
        epochs: AtomicU64,
    }

    impl Counted {
        fn asked(&self) -> (usize, usize) {
            (self.facts.load(Ordering::SeqCst), self.flags.load(Ordering::SeqCst))
        }
    }

    impl Volumes for Counted {
        fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
            self.facts.fetch_add(1, Ordering::SeqCst);
            let device = self.device(path)?;
            Ok(VolumeFacts { read_only: device == 2, ..apfs_volume(device) })
        }

        fn read_only(&self, path: &Path) -> Result<(u64, bool), VolumeError> {
            self.flags.fetch_add(1, Ordering::SeqCst);
            self.device(path).map(|device| (device, device == 2))
        }

        fn device(&self, path: &Path) -> Result<u64, VolumeError> {
            if path.starts_with("/gone") {
                Err(VolumeError::Unreadable)
            } else if path.starts_with("/ro") {
                Ok(2)
            } else {
                Ok(1)
            }
        }

        fn is_mounted_at(&self, _folder: &Path, _device: u64, _above: u64) -> bool {
            false
        }

        fn epoch(&self, _device: u64) -> Option<u64> {
            self.remounts.then(|| self.epochs.fetch_add(1, Ordering::SeqCst))
        }
    }

    fn folders(paths: &[&'static str]) -> Vec<&'static Path> {
        paths.iter().map(|path| Path::new(*path)).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_volume_that_cannot_be_read_says_nothing() {
            let volumes = Counted::default();

            assert!(!on_a_read_only_volume(&volumes, folders(&["/gone/a", "/gone/b"])));
        }

        #[test]
        fn folders_of_a_writable_volume_are_not_read_only() {
            let volumes = Counted::default();

            assert!(!on_a_read_only_volume(&volumes, folders(&["/home/a", "/home/b", "/home/c"])));
        }

        #[test]
        fn a_device_mounted_anew_is_asked_again() {
            let volumes = Counted { remounts: true, ..Counted::default() };

            on_a_read_only_volume(&volumes, folders(&["/home/a", "/home/b"]));

            assert_eq!(volumes.asked(), (0, 2));
        }

        #[test]
        fn the_whole_facts_are_never_read_and_a_device_is_asked_once() {
            let volumes = Counted::default();

            on_a_read_only_volume(&volumes, folders(&["/home/a", "/home/b", "/home/c", "/ro/x"]));

            assert_eq!(volumes.asked(), (0, 2));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_folder_on_a_read_only_volume_among_others_is_told() {
            let volumes = Counted::default();

            assert!(on_a_read_only_volume(&volumes, folders(&["/home/a", "/gone/b", "/ro/x"])));
        }
    }
}
