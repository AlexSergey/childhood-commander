//! The two sides of a run.

use std::path::Path;
use std::sync::Arc;

use commander_core::{EntryKind, ZoneFiles, ZoneItem, ZonePlace};

use super::disk_files::DiskFiles;
use crate::executor::walk::can_be_mounted;
use crate::zone_reach::ZoneSide;

/// One side of a run: the zone, its files and, for the Mac, its own. Kept to the run's end: a phone's session is held
/// by its files.
#[derive(Clone)]
pub(crate) struct Side {
    pub(crate) zone: ZoneSide,
    pub(crate) disk: Option<Arc<DiskFiles>>,
}

impl Side {
    /// A zone on the disk.
    pub(crate) fn on_disk(place: ZonePlace, files: DiskFiles) -> Side {
        let disk = Arc::new(files);
        let files: Arc<dyn ZoneFiles> = Arc::<DiskFiles>::clone(&disk);
        Side { zone: ZoneSide { place, files }, disk: Some(disk) }
    }

    /// A zone off the disk.
    pub(crate) fn off_disk(place: ZonePlace, files: Arc<dyn ZoneFiles>) -> Side {
        Side { zone: ZoneSide { place, files }, disk: None }
    }

    /// The same side for its folder `folder`: on the disk another volume may be there, with facts of its own.
    pub(crate) fn at(&self, folder: &Path) -> Side {
        match &self.disk {
            Some(disk) => Side::on_disk(self.zone.place.clone(), disk.at(folder)),
            None => self.clone(),
        }
    }

    /// The zone's name, for the questions and the report.
    pub(crate) fn name(&self) -> &str {
        &self.zone.place.name
    }

    /// The zone's files.
    pub(crate) fn files(&self) -> &dyn ZoneFiles {
        self.zone.files.as_ref()
    }

    /// Whether a path and an item of one side mean the same on the other: one zone, or two on the disk, as their paths
    /// and their ids are the disk's own.
    pub(crate) fn same_zone(&self, other: &Side) -> bool {
        (self.disk.is_some() && other.disk.is_some()) || self.zone.place.key == other.zone.place.key
    }

    /// Whether the folder `folder` lies on a volume that keeps marks in `._` files; only the disk has them.
    pub(crate) fn sidecars(&self, folder: &Path) -> bool {
        self.disk.as_ref().is_some_and(|disk| disk.sidecars_in(folder))
    }

    /// Whether another volume is mounted at `item`, a folder of the disk; off the disk `false`.
    pub(crate) fn is_mounted_at(&self, item: &ZoneItem) -> bool {
        can_be_mounted(item.kind) && self.disk.as_ref().is_some_and(|disk| disk.is_mounted_at(&item.path))
    }

    /// Whether `item` is a FIFO, a socket or a device, which is listed as a file; only the disk has them.
    pub(crate) fn is_special(&self, item: &ZoneItem) -> bool {
        item.kind == EntryKind::File && self.disk.as_ref().is_some_and(|disk| disk.is_special(&item.path))
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{NullTrace, ZoneKey, ZoneKind};
    use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, MemoryZoneFiles, apfs_volume};

    use super::*;
    use crate::test_sandbox::{TestSandbox, test_sandbox};
    use crate::{DiskCopier, DiskPorts, Reach};

    fn place(key: &str, kind: ZoneKind) -> ZonePlace {
        ZonePlace { key: ZoneKey::new(key), kind, name: key.to_owned() }
    }

    fn phone(key: &str) -> Side {
        Side::off_disk(place(key, ZoneKind::Phone), Arc::new(MemoryZoneFiles::new(&[("/a", b"")])))
    }

    /// The folder `docs` of the sandbox is another volume than the rest, read only.
    fn mac(sandbox: &TestSandbox, key: &str) -> Side {
        let docs = commander_core::VolumeFacts { read_only: true, ..apfs_volume(2) };
        let volumes =
            FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.path("home/docs"), docs);
        let ports = DiskPorts {
            trash: Arc::new(FakeTrash::new()),
            copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
            volumes: Arc::new(volumes),
            trace: Arc::new(NullTrace),
        };
        let reach = Reach::Sandbox(sandbox.root.clone());
        Side::on_disk(place(key, ZoneKind::Volume), DiskFiles::new(reach, Arc::new(ports), sandbox.path("home")))
    }

    mod negative {
        use super::*;

        #[test]
        fn two_phones_and_a_phone_and_the_mac_are_two_zones() {
            let sandbox = test_sandbox();

            assert!(!phone("phone:1").same_zone(&phone("phone:2")));
            assert!(!phone("phone:1").same_zone(&mac(&sandbox, "/")));
            assert!(!mac(&sandbox, "/").same_zone(&phone("phone:1")));
        }

        #[test]
        fn a_phone_has_nothing_special() {
            let phone = phone("phone:1");
            let item = phone.files().look(Path::new("/a"), &commander_core::CancelToken::new()).unwrap().unwrap();

            assert!(!phone.is_special(&item));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn two_volumes_of_the_mac_are_one_zone() {
            let sandbox = test_sandbox();

            assert!(mac(&sandbox, "/").same_zone(&mac(&sandbox, "/Volumes/usb")));
            assert!(phone("phone:1").same_zone(&phone("phone:1")));
        }

        #[test]
        fn a_side_at_another_folder_has_the_facts_of_its_volume() {
            let sandbox = test_sandbox();
            let home = mac(&sandbox, "/");

            let docs = home.at(&sandbox.path("home/docs"));

            assert!(!home.files().facts().unwrap().read_only);
            assert!(docs.files().facts().unwrap().read_only);
            assert_eq!(docs.name(), "/");
        }
    }
}
