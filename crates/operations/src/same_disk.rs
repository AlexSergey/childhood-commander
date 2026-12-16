//! Whether a folder is still on the disk a run was made for. macOS gives a device number again to the next disk it
//! mounts, at the same path too, so the number alone is no identity: the epoch the disks' table gives the volume on it,
//! another one at each mount, is looked at with it.

use std::path::Path;

use commander_core::{VolumeError, VolumeFacts, Volumes};

/// The disk a run writes on, as it was when the run took it: its device number and the epoch of the volume on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SameDisk {
    device: u64,
    /// `None` where the disks' table lists no volume on the device (no table, the startup disk's data, a hidden
    /// mount): then the device alone tells it.
    epoch: Option<u64>,
}

impl SameDisk {
    /// The disk on `device` now, its epoch read from memory.
    pub(crate) fn on(volumes: &dyn Volumes, device: u64) -> SameDisk {
        SameDisk { device, epoch: volumes.epoch(device) }
    }

    /// The disk of the folder `folder` now; `None` when its device cannot be read.
    pub(crate) fn of(volumes: &dyn Volumes, folder: &Path) -> Option<SameDisk> {
        volumes.device(folder).ok().map(|device| SameDisk::on(volumes, device))
    }

    /// The facts of the volume of `folder` and the disk they were read on. The epoch is read before the facts, so a
    /// volume mounted anew between the two gives the older epoch and is found another disk at the first look; read
    /// after, it would be taken for the new one.
    pub(crate) fn read(volumes: &dyn Volumes, folder: &Path) -> Result<(VolumeFacts, SameDisk), VolumeError> {
        let before = volumes.device(folder).ok().map(|device| SameDisk::on(volumes, device));
        let facts = volumes.facts(folder)?;
        let disk =
            before.filter(|disk| disk.device == facts.device).unwrap_or_else(|| SameDisk::on(volumes, facts.device));
        Ok((facts, disk))
    }

    /// The device number and the epoch, as the caches of a run key their answers.
    pub(crate) fn key(self) -> (u64, Option<u64>) {
        (self.device, self.epoch)
    }

    /// Whether the folder `folder` is on this disk now: its device, looked at by its path and never through a link,
    /// then the epoch of that device, from memory. A folder that cannot be looked at is not; nor is one on a volume
    /// that the table lists, or stopped listing, since the disk was taken.
    pub(crate) fn holds(self, volumes: &dyn Volumes, folder: &Path) -> bool {
        volumes.device(folder).is_ok_and(|now| now == self.device && volumes.epoch(now) == self.epoch)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use commander_core::{VolumeError, VolumeFacts, Volumes};
    use commander_testing::{FakeVolumes, apfs_volume};

    use super::SameDisk;

    fn volumes() -> FakeVolumes {
        FakeVolumes::new().with(Path::new("/usb"), apfs_volume(2))
    }

    /// Volumes on which the disk is mounted anew right after its facts are read.
    struct Remounting(FakeVolumes);

    impl Volumes for Remounting {
        fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool {
            self.0.is_mounted_at(folder, device, above)
        }

        fn device(&self, path: &Path) -> Result<u64, VolumeError> {
            self.0.device(path)
        }

        fn epoch(&self, device: u64) -> Option<u64> {
            self.0.epoch(device)
        }

        fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
            let facts = self.0.facts(path);
            self.0.set_epoch(2, 8);
            facts
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_disk_mounted_anew_while_its_facts_are_read_is_not_the_one_they_are_of() {
            let volumes = Remounting(volumes());
            volumes.0.set_epoch(2, 7);

            let (_, disk) = SameDisk::read(&volumes, Path::new("/usb/dst")).unwrap();

            assert!(!disk.holds(&volumes, Path::new("/usb/dst")));
        }

        #[test]
        fn a_folder_that_cannot_be_looked_at_is_not_on_it() {
            let volumes = volumes();

            assert!(!SameDisk::on(&volumes, 2).holds(&volumes, Path::new("/elsewhere")));
        }

        #[test]
        fn another_device_is_not_it() {
            let volumes = volumes();
            let disk = SameDisk::on(&volumes, 2);

            volumes.now_on(Path::new("/usb"), 3);

            assert!(!disk.holds(&volumes, Path::new("/usb/dst")));
        }

        #[test]
        fn the_same_device_mounted_anew_is_not_it() {
            let volumes = volumes();
            volumes.set_epoch(2, 7);
            let disk = SameDisk::on(&volumes, 2);

            volumes.set_epoch(2, 8);

            assert!(!disk.holds(&volumes, Path::new("/usb/dst")));
        }

        #[test]
        fn a_device_the_table_came_to_list_is_not_it() {
            let volumes = volumes();
            let disk = SameDisk::on(&volumes, 2);

            volumes.set_epoch(2, 8);

            assert!(!disk.holds(&volumes, Path::new("/usb/dst")));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_same_device_and_epoch_is_it() {
            let volumes = volumes();
            volumes.set_epoch(2, 7);

            assert!(SameDisk::on(&volumes, 2).holds(&volumes, Path::new("/usb/dst")));
        }

        #[test]
        fn without_a_table_the_device_alone_tells_it() {
            let volumes = volumes();

            assert!(SameDisk::on(&volumes, 2).holds(&volumes, Path::new("/usb/dst")));
        }
    }
}
