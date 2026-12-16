//! Volumes that answer the facts a test names.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use commander_core::{ByteSize, DestinationLimits, VolumeError, VolumeFacts, VolumeKeeps, Volumes};

/// The core's `Volumes` for tests: every path under a prefix has the facts given for it; the longest prefix wins and
/// a path under none is `Unreadable`. Another volume is mounted only at the folders named so. A prefix put on another
/// device during a run (`now_on`) has it from then on, under the same longest-prefix rule. A device has an epoch only
/// once one is given (`set_epoch`), as where no disks' table is kept. It is looser than the real ones: `device` answers
/// for any path under a prefix (the real one only for an existing folder), and `is_mounted_at` ignores both devices.
#[derive(Debug, Default)]
pub struct FakeVolumes {
    volumes: Vec<(PathBuf, VolumeFacts)>,
    mounted: Vec<PathBuf>,
    moved: Mutex<Vec<(PathBuf, u64)>>,
    epochs: Mutex<BTreeMap<u64, u64>>,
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

    /// Another volume is mounted at `folder`.
    #[must_use]
    pub fn mounted(mut self, folder: &Path) -> Self {
        self.mounted.push(folder.to_path_buf());
        self
    }

    /// From now on every path under `prefix` is on `device`: its disk went, or another one came.
    pub fn now_on(&self, prefix: &Path, device: u64) {
        self.moved().push((prefix.to_path_buf(), device));
    }

    /// The disks' table lists the volume on `device` with `epoch` from now on. Given again during a run: another disk
    /// was mounted on the same device number.
    pub fn set_epoch(&self, device: u64, epoch: u64) {
        self.epochs.lock().unwrap_or_else(PoisonError::into_inner).insert(device, epoch);
    }

    fn moved(&self) -> MutexGuard<'_, Vec<(PathBuf, u64)>> {
        // A list of whole answers: one that a panic left is still whole.
        self.moved.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Volumes for FakeVolumes {
    fn is_mounted_at(&self, folder: &Path, _device: u64, _above: u64) -> bool {
        self.mounted.iter().any(|mounted| mounted == folder)
    }

    fn device(&self, path: &Path) -> Result<u64, VolumeError> {
        self.facts(path).map(|facts| facts.device)
    }

    fn epoch(&self, device: u64) -> Option<u64> {
        self.epochs.lock().unwrap_or_else(PoisonError::into_inner).get(&device).copied()
    }

    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        let mut facts = longest(&self.volumes, path).cloned().ok_or(VolumeError::Unreadable)?;
        if let Some(device) = longest(&self.moved(), path) {
            facts.device = *device;
        }
        Ok(facts)
    }
}

/// What the longest of the prefixes that `path` is under has.
fn longest<'a, T>(prefixes: &'a [(PathBuf, T)], path: &Path) -> Option<&'a T> {
    prefixes
        .iter()
        .filter(|(prefix, _)| path.starts_with(prefix))
        .max_by_key(|(prefix, _)| prefix.components().count())
        .map(|(_, value)| value)
}

/// An ordinary APFS folder on `device`: writable, clones, has a Trash, 1 TiB free, the limits a real APFS volume
/// reports (255 bytes, case insensitive, 56 file size bits), and keeps everything to the second, with no `._` files.
pub fn apfs_volume(device: u64) -> VolumeFacts {
    VolumeFacts {
        device,
        file_system: "apfs".to_owned(),
        read_only: false,
        clones: true,
        trash: true,
        free: Some(ByteSize::new(1 << 40)),
        limits: DestinationLimits::of("apfs", Some(255), Some(false), Some(56)),
        keeps: VolumeKeeps::ALL,
        sidecars: false,
    }
}

/// FAT32 and exFAT as they were measured: no clone, no Trash, no permissions, `._` files; FAT dates to two seconds.
/// FAT32 on `device`: 255 UTF-16 units, case insensitive, 32 file size bits.
pub fn fat_volume(device: u64) -> VolumeFacts {
    VolumeFacts {
        file_system: "msdos".to_owned(),
        limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)),
        keeps: VolumeKeeps { permissions: false, date_step: 2 },
        ..exfat_volume(device)
    }
}

/// exFAT on `device`, as `fat_volume` says: 255 UTF-16 units, case insensitive, no size limit, dates to the second.
pub fn exfat_volume(device: u64) -> VolumeFacts {
    VolumeFacts {
        file_system: "exfat".to_owned(),
        clones: false,
        trash: false,
        limits: DestinationLimits::of("exfat", Some(255), Some(false), None),
        keeps: VolumeKeeps { permissions: false, date_step: 1 },
        sidecars: true,
        ..apfs_volume(device)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use commander_core::{ByteSize, VolumeError, VolumeKeeps, Volumes};

    use super::{FakeVolumes, apfs_volume, exfat_volume, fat_volume};

    mod negative {
        use super::*;

        #[test]
        fn a_path_outside_every_prefix_is_unreadable() {
            let volumes = FakeVolumes::new().with(Path::new("/a/b"), apfs_volume(1));

            assert_eq!(volumes.facts(Path::new("/elsewhere")), Err(VolumeError::Unreadable));
            assert_eq!(FakeVolumes::new().facts(Path::new("/a/b")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_path_outside_every_prefix_has_no_device() {
            let volumes = FakeVolumes::new().with(Path::new("/a/b"), apfs_volume(1));

            assert_eq!(volumes.device(Path::new("/elsewhere")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn only_a_folder_named_mounted_is_another_volume() {
            let volumes = FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).mounted(Path::new("/a/m"));

            assert!(!volumes.is_mounted_at(Path::new("/a"), 1, 1));
            assert!(!volumes.is_mounted_at(Path::new("/a/m/b"), 1, 1));
        }

        #[test]
        fn a_sibling_with_a_common_prefix_is_outside() {
            let volumes = FakeVolumes::new().with(Path::new("/a/b"), apfs_volume(1));

            assert_eq!(volumes.facts(Path::new("/a/bc")), Err(VolumeError::Unreadable));
        }

        #[test]
        fn a_device_without_an_epoch_given_has_none() {
            let volumes = FakeVolumes::new().with(Path::new("/"), apfs_volume(1));
            volumes.set_epoch(2, 7);

            assert_eq!(volumes.epoch(1), None);
        }

        #[test]
        fn a_path_beside_a_disk_that_went_keeps_its_device() {
            let volumes =
                FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).with(Path::new("/usb"), apfs_volume(2));

            volumes.now_on(Path::new("/usb/dst"), 1);

            assert_eq!(volumes.device(Path::new("/usb/other")), Ok(2));
            assert_eq!(volumes.device(Path::new("/usb/dstx")), Ok(2));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_last_epoch_given_of_a_device_is_its_epoch() {
            let volumes = FakeVolumes::new().with(Path::new("/usb"), apfs_volume(2));
            volumes.set_epoch(2, 7);
            assert_eq!(volumes.epoch(2), Some(7));

            volumes.set_epoch(2, 8);

            assert_eq!(volumes.epoch(2), Some(8));
        }

        #[test]
        fn the_longest_prefix_wins() {
            let volumes =
                FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).with(Path::new("/usb"), apfs_volume(2));

            assert_eq!(volumes.facts(Path::new("/usb/x/y")).unwrap().device, 2);
            assert_eq!(volumes.facts(Path::new("/home")).unwrap().device, 1);
        }

        #[test]
        fn a_folder_named_mounted_is_another_volume_whatever_the_devices() {
            let volumes = FakeVolumes::new().mounted(Path::new("/a/m"));

            assert!(volumes.is_mounted_at(Path::new("/a/m"), 1, 1));
        }

        #[test]
        fn the_device_alone_is_the_one_of_the_facts() {
            let volumes =
                FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).with(Path::new("/usb"), apfs_volume(2));

            assert_eq!(volumes.device(Path::new("/usb/x")), Ok(2));
        }

        #[test]
        fn a_path_under_a_disk_that_went_is_on_its_new_device() {
            let volumes =
                FakeVolumes::new().with(Path::new("/"), apfs_volume(1)).with(Path::new("/usb"), apfs_volume(2));

            volumes.now_on(Path::new("/usb"), 3);
            volumes.now_on(Path::new("/usb/dst"), 1);

            assert_eq!(volumes.device(Path::new("/usb/x")), Ok(3));
            assert_eq!(volumes.facts(Path::new("/usb/x")).map(|facts| facts.device), Ok(3));
            assert_eq!(volumes.device(Path::new("/usb/dst/y")), Ok(1));
        }

        #[test]
        fn an_apfs_volume_reports_what_a_real_one_does() {
            let facts = apfs_volume(7);

            assert_eq!(facts.limits.max_file_size.map(ByteSize::get), Some((1 << 56) - 1));
            assert!(facts.clones && facts.trash && !facts.read_only);
            assert_eq!((facts.keeps, facts.sidecars), (VolumeKeeps::ALL, false));
        }

        #[test]
        fn fat_and_exfat_keep_what_was_measured() {
            for (facts, step) in [(fat_volume(3), 2), (exfat_volume(3), 1)] {
                assert!(!facts.clones && !facts.trash && !facts.read_only && facts.sidecars, "{}", facts.file_system);
                assert_eq!(facts.keeps, VolumeKeeps { permissions: false, date_step: step });
                assert_eq!(facts.device, 3);
            }
            assert_eq!(fat_volume(3).limits.max_file_size.map(ByteSize::get), Some((1 << 32) - 1));
            assert_eq!(exfat_volume(3).limits.max_file_size, None);
        }
    }
}
