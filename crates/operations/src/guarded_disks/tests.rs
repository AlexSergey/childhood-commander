use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, VolumeKind, ZoneAct};
use commander_testing::{FakeDisks, disk, startup_volume};

use super::{DiskRule, GuardedDisks};

const ACTS: [ZoneAct; 3] = [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount];

fn startup() -> DiskInfo {
    startup_volume(Path::new("/fake"), "Disk")
}

/// A volume of the whole disk `device`.
fn volume(id: &str, device: &str, kind: VolumeKind) -> DiskInfo {
    DiskInfo { device: device.to_owned(), ..disk(&Path::new("/fake").join(id), id, kind) }
}

fn image() -> DiskInfo {
    volume("IMAGE", "disk6", VolumeKind::DiskImage)
}

fn stick() -> DiskInfo {
    volume("STICK", "disk4", VolumeKind::Removable)
}

fn guarded(rule: DiskRule, fake: FakeDisks) -> (GuardedDisks, Arc<FakeDisks>) {
    let fake = Arc::new(fake);
    (GuardedDisks::new(rule, Arc::<FakeDisks>::clone(&fake)), fake)
}

/// Disks whose act resolves the disk on another list than the one `list` gave a moment before.
struct Shifting {
    listed: Vec<DiskInfo>,
    resolved: Vec<DiskInfo>,
    acted: AtomicUsize,
}

impl Shifting {
    fn guarded(listed: DiskInfo, resolved: DiskInfo) -> (GuardedDisks, Arc<Shifting>) {
        let listed = vec![startup(), listed];
        let resolved = vec![startup(), resolved];
        let disks = Arc::new(Shifting { listed, resolved, acted: AtomicUsize::new(0) });
        (GuardedDisks::new(DiskRule::ImagesOnly, Arc::<Shifting>::clone(&disks)), disks)
    }
}

impl Disks for Shifting {
    fn list(&self) -> Vec<DiskInfo> {
        self.listed.clone()
    }

    fn watch(&self, _: DisksWatcher) {}

    fn act(&self, _: &DiskId, _: ZoneAct, _: &CancelToken) -> Result<(), DiskError> {
        self.acted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn act_if(
        &self,
        disk: &DiskId,
        act: ZoneAct,
        cancel: &CancelToken,
        judge: &DiskJudge<'_>,
    ) -> Result<(), DiskError> {
        judge(&self.resolved)?;
        self.act(disk, act, cancel)
    }
}

fn act(disks: &GuardedDisks, disk: &DiskInfo, act: ZoneAct) -> Result<(), DiskError> {
    disks.act(&disk.id, act, &CancelToken::new())
}

mod negative {
    use super::*;

    #[test]
    fn a_dry_run_acts_on_nothing() {
        let (disks, fake) = guarded(DiskRule::Nothing, FakeDisks::new().with(startup()).with(image()).with(stick()));

        for disk in [image(), stick()] {
            for each in ACTS {
                assert_eq!(act(&disks, &disk, each), Err(DiskError::Development), "{each:?}");
            }
        }

        assert_eq!(fake.acts(), []);
    }

    #[test]
    fn a_sandbox_does_not_eject_a_stick() {
        let (disks, fake) = guarded(DiskRule::ImagesOnly, FakeDisks::new().with(startup()).with(stick()));

        for each in ACTS {
            assert_eq!(act(&disks, &stick(), each), Err(DiskError::Development), "{each:?}");
        }
        assert_eq!(act(&disks, &startup(), ZoneAct::Eject), Err(DiskError::Development));

        assert_eq!(fake.acts(), []);
    }

    #[test]
    fn a_disk_without_a_kind_is_not_an_image() {
        // What a mount is listed as before the system said what it is on.
        let untold = volume("disk7s1", "disk7", VolumeKind::Internal);
        let (disks, fake) = guarded(DiskRule::ImagesOnly, FakeDisks::new().with(startup()).with(untold.clone()));

        assert_eq!(act(&disks, &untold, ZoneAct::Unmount), Err(DiskError::Development));

        assert_eq!(fake.acts(), []);
    }

    #[test]
    fn an_eject_is_refused_when_one_volume_of_the_disk_is_no_image() {
        let other = volume("OTHER", "disk6", VolumeKind::External);
        let (disks, fake) = guarded(DiskRule::ImagesOnly, FakeDisks::new().with(startup()).with(image()).with(other));

        assert_eq!(act(&disks, &image(), ZoneAct::Eject), Err(DiskError::Development));

        assert_eq!(fake.acts(), []);
    }

    #[test]
    fn a_disk_not_listed_is_gone() {
        let (disks, fake) = guarded(DiskRule::ImagesOnly, FakeDisks::new().with(startup()));

        for each in ACTS {
            assert_eq!(act(&disks, &image(), each), Err(DiskError::Gone), "{each:?}");
        }

        assert_eq!(fake.acts(), []);
    }

    #[test]
    fn a_stick_that_took_an_images_name_is_not_acted_on() {
        let stick = volume("disk6s1", "disk6", VolumeKind::Removable);
        let (disks, inner) = Shifting::guarded(volume("disk6s1", "disk6", VolumeKind::DiskImage), stick.clone());

        assert_eq!(act(&disks, &stick, ZoneAct::Unmount), Err(DiskError::Development));

        assert_eq!(inner.acted.load(Ordering::SeqCst), 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_sandbox_ejects_unmounts_and_mounts_an_image() {
        let second = volume("IMAGE2", "disk6", VolumeKind::DiskImage);
        let (disks, fake) =
            guarded(DiskRule::ImagesOnly, FakeDisks::new().with(startup()).with(image()).with(second.clone()));

        assert_eq!(act(&disks, &second, ZoneAct::Unmount), Ok(()));
        assert_eq!(act(&disks, &second, ZoneAct::Mount), Ok(()));
        assert_eq!(act(&disks, &image(), ZoneAct::Eject), Ok(()));

        assert_eq!(
            fake.acts(),
            [(second.id.clone(), ZoneAct::Unmount), (second.id, ZoneAct::Mount), (image().id, ZoneAct::Eject)]
        );
        assert_eq!(disks.list(), [startup()]);
    }

    #[test]
    fn an_image_is_judged_on_what_the_act_resolves() {
        let image = volume("disk6s1", "disk6", VolumeKind::DiskImage);
        let (disks, inner) = Shifting::guarded(volume("disk6s1", "disk6", VolumeKind::Removable), image.clone());

        assert_eq!(act(&disks, &image, ZoneAct::Unmount), Ok(()));

        assert_eq!(inner.acted.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn simulated_disks_take_every_act() {
        let (disks, fake) = guarded(DiskRule::Simulated, FakeDisks::new().with(startup()).with(stick()));

        assert_eq!(act(&disks, &stick(), ZoneAct::Unmount), Ok(()));
        assert_eq!(act(&disks, &stick(), ZoneAct::Mount), Ok(()));
        assert_eq!(act(&disks, &stick(), ZoneAct::Eject), Ok(()));

        assert_eq!(fake.acts().len(), 3);
        assert_eq!(fake.list(), [startup()]);
    }

    #[test]
    fn the_list_and_the_watcher_are_the_disks_own() {
        let (disks, fake) = guarded(DiskRule::Nothing, FakeDisks::new().with(startup()));
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        disks.watch(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));

        fake.plug(stick());

        assert_eq!(disks.list(), [startup(), stick()]);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_inner_error_comes_through() {
        let busy = DiskError::InUse { program: Some("Preview".to_owned()) };
        let fake = FakeDisks::new().with(startup()).with(image()).refusing(ZoneAct::Eject, busy.clone());
        let (disks, fake) = guarded(DiskRule::ImagesOnly, fake);

        assert_eq!(act(&disks, &image(), ZoneAct::Eject), Err(busy));

        assert_eq!(fake.acts(), [(DiskId::new("IMAGE"), ZoneAct::Eject)]);
        fake.assert_kept();
    }
}
