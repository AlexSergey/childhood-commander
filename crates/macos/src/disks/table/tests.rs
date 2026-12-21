use std::path::PathBuf;
use std::time::{Duration, Instant};

use commander_core::{DiskDescription, DiskInfo};

use super::{Table, at_root, is_still, shown};
use crate::ffi::disks::{Described, Mount, Notice};

const ROOT: u32 = libc::MNT_ROOTFS.cast_unsigned();
const LOCAL: u32 = libc::MNT_LOCAL.cast_unsigned();
const READ_ONLY: u32 = libc::MNT_RDONLY.cast_unsigned();
const HIDDEN: u32 = libc::MNT_DONTBROWSE.cast_unsigned();
const SNAPSHOT: u32 = libc::MNT_SNAPSHOT.cast_unsigned();

fn mount(root: &str, disk: &str, device: i32) -> Mount {
    let disk = (!disk.is_empty()).then(|| disk.to_owned());
    Mount { root: PathBuf::from(root), disk, file_system: "apfs".to_owned(), device, flags: LOCAL }
}

fn startup() -> Mount {
    Mount { flags: ROOT | LOCAL | READ_ONLY | SNAPSHOT, ..mount("/", "disk3s1s1", 1) }
}

/// A stick's volume; not mounted without a path.
fn described(id: &str, whole: &str, path: Option<&str>) -> Described {
    Described {
        id: id.to_owned(),
        whole: Some(whole.to_owned()),
        description: DiskDescription {
            label: Some("CARD".to_owned()),
            removable: Some(true),
            internal: Some(false),
            ..DiskDescription::default()
        },
        path: path.map(PathBuf::from),
        mountable: true,
        content: Some("Windows_FAT_32".to_owned()),
        file_system: Some("msdos".to_owned()),
        on_device: None,
        uuid: None,
    }
}

fn there(id: &str, whole: &str, path: Option<&str>) -> Notice {
    Notice::There(described(id, whole, path))
}

/// A stick's volume that says its UUID.
fn with_uuid(id: &str, path: Option<&str>, uuid: &str) -> Notice {
    Notice::There(Described { uuid: Some(uuid.to_owned()), ..described(id, "disk4", path) })
}

const UUID: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";

fn left(id: &str) -> Notice {
    Notice::Left { id: id.to_owned() }
}

/// The disks of one external device, numbered `device`: the whole disk `disk4` with an exFAT partition `disk4s3`
/// mounted at `/Volumes/EXFAT`, an APFS store `disk4s2`, and the container `disk5` the system made of it, whose volume
/// `disk5s1` is mounted at `/Volumes/SSD`. Only the volumes can be mounted.
fn ssd(device: u64) -> Vec<Notice> {
    let on = |id: &str, whole: &str, path: Option<&str>, content: &str| {
        let (content, mountable) = (Some(content.to_owned()), path.is_some());
        Notice::There(Described { on_device: Some(device), content, mountable, ..described(id, whole, path) })
    };
    vec![
        on("disk4", "disk4", None, "GUID_partition_scheme"),
        on("disk4s2", "disk4", None, "7C3457EF-0000-11AA-AA11-00306543ECAC"),
        on("disk4s3", "disk4", Some("/Volumes/EXFAT"), "Microsoft Basic Data"),
        on("disk5", "disk5", None, "EF57347C-0000-11AA-AA11-00306543ECAC"),
        on("disk5s1", "disk5", Some("/Volumes/SSD"), "41504653-0000-11AA-AA11-00306543ECAC"),
    ]
}

fn ssd_mounts() -> [Mount; 2] {
    [mount("/Volumes/EXFAT", "disk4s3", 43), mount("/Volumes/SSD", "disk5s1", 51)]
}

/// How long a volume stays not mounted before it is listed, in the tests of the settle alone.
const SETTLE: Duration = Duration::from_secs(1);

/// Any moment: with no settle, what is listed does not hang on it.
fn now() -> Instant {
    Instant::now()
}

fn table(mounts: &[Mount]) -> Table {
    let mut all = vec![startup()];
    all.extend_from_slice(mounts);
    Table::of(all, Some("Macintosh".to_owned()), Duration::ZERO, now()).unwrap()
}

fn look(table: &mut Table, mounts: &[Mount]) -> bool {
    let mut all = vec![startup()];
    all.extend_from_slice(mounts);
    table.look(all, now())
}

/// A table on the startup disk alone that lists a volume not mounted once it stayed so for `SETTLE`, from `origin`.
fn settling(origin: Instant) -> Table {
    Table::of(vec![startup()], None, SETTLE, origin).unwrap()
}

fn roots(table: &Table) -> Vec<Option<&str>> {
    table.list().iter().map(|disk| disk.root.as_deref().and_then(|root| root.to_str())).collect()
}

fn at<'a>(table: &'a Table, root: &str) -> &'a DiskInfo {
    table.list().iter().find(|disk| disk.root.as_deref() == Some(root.as_ref())).unwrap()
}

fn not_mounted(table: &Table) -> Vec<&DiskInfo> {
    table.list().iter().filter(|disk| disk.root.is_none()).collect()
}

mod negative {
    use commander_core::{DiskId, VolumeKind};

    use super::*;

    #[test]
    fn another_disk_at_the_same_root_is_not_the_one_asked_about() {
        let was = mount("/Volumes/CARD", "disk4s1", 7);

        assert!(!is_still(&was, &[startup(), mount("/Volumes/CARD", "disk5s1", 7)]));
        assert!(!is_still(&was, &[startup(), mount("/Volumes/CARD", "disk4s1", 8)]));
        let covered = [startup(), was.clone(), mount("/Volumes/CARD", "disk5s1", 9)];
        assert!(!is_still(&was, &covered));
    }

    #[test]
    fn a_mount_that_is_gone_is_not_still_there() {
        let was = mount("/Volumes/CARD", "disk4s1", 7);

        assert!(!is_still(&was, &[startup()]));
        assert!(!is_still(&was, &[startup(), mount("/Volumes/CARD 1", "disk4s1", 7)]));
    }

    #[test]
    fn mounts_without_a_startup_disk_are_refused() {
        assert!(Table::of(vec![], None, Duration::ZERO, now()).is_none());
        assert!(Table::of(vec![mount("/Volumes/CARD", "disk4s1", 4)], None, Duration::ZERO, now()).is_none());
    }

    #[test]
    fn a_hidden_mount_a_snapshot_and_a_dot_name_are_not_listed() {
        let hidden = Mount { flags: LOCAL | HIDDEN, ..mount("/System/Volumes/Data", "disk3s5", 2) };
        let snapshot = Mount { flags: LOCAL | SNAPSHOT, ..mount("/Volumes/then", "disk3s7", 3) };
        let dot = mount("/Volumes/.timemachine", "disk5s1", 4);

        assert_eq!(roots(&table(&[hidden, snapshot, dot])), [Some("/")]);
    }

    #[test]
    fn a_hidden_mount_is_not_listed_as_not_mounted() {
        let hidden = Mount { flags: LOCAL | HIDDEN, ..mount("/private/image", "disk4s1", 4) };
        let mut table = table(&[]);
        table.hear(there("disk4s1", "disk4", None));

        assert!(!look(&mut table, &[hidden]));
        assert_eq!(roots(&table), [Some("/")]);
    }

    #[test]
    fn of_two_mounts_at_one_path_the_last_alone_is_listed() {
        let table = table(&[mount("/Volumes/a", "disk4s1", 4), mount("/Volumes/a", "disk5s1", 5)]);

        assert_eq!(roots(&table), [Some("/"), Some("/Volumes/a")]);
        assert_eq!(at(&table, "/Volumes/a").id, DiskId::new("disk5s1"));
    }

    #[test]
    fn an_efi_partition_and_the_systems_volumes_are_not_listed() {
        let mut table = table(&[]);
        for (id, content) in [("disk4s1", "EFI"), ("disk4s2", "C12A7328-F81F-11D2-BA4B-00A0C93EC93B")] {
            let content = Some(content.to_owned());
            table.hear(Notice::There(Described { content, ..described(id, "disk4", None) }));
        }
        for (number, name) in ["Preboot", "Recovery", "VM", "Update"].into_iter().enumerate() {
            let mut volume = described(&format!("disk5s{number}"), "disk5", None);
            volume.file_system = Some("apfs".to_owned());
            volume.description.label = Some(name.to_owned());
            table.hear(Notice::There(volume));
        }
        let whole = Described { mountable: false, ..described("disk6", "disk6", None) };
        table.hear(Notice::There(whole));

        assert!(!look(&mut table, &[]));
        assert_eq!(roots(&table), [Some("/")]);
    }

    #[test]
    fn a_volume_of_another_device_is_not_on_the_disk_of_the_ssd() {
        let mut table = table(&[]);
        for notice in ssd(7) {
            table.hear(notice);
        }
        let stick = Described { on_device: Some(8), ..described("disk6s1", "disk6", Some("/Volumes/CARD")) };
        table.hear(Notice::There(stick));
        let mut mounts = ssd_mounts().to_vec();
        mounts.push(mount("/Volumes/CARD", "disk6s1", 61));

        look(&mut table, &mounts);

        assert_eq!(at(&table, "/Volumes/CARD").device, "disk6");
        assert_eq!(at(&table, "/Volumes/SSD").device, "disk4");
    }

    #[test]
    fn a_container_whose_physical_disk_was_not_described_is_its_own_disk() {
        let mut table = table(&[]);
        for notice in ssd(7).into_iter().filter(|notice| !matches!(notice, Notice::There(disk) if disk.id == "disk4")) {
            table.hear(notice);
        }

        look(&mut table, &ssd_mounts());

        assert_eq!(at(&table, "/Volumes/SSD").device, "disk5");
        assert_eq!(at(&table, "/Volumes/EXFAT").device, "disk4");
    }

    #[test]
    fn a_device_listed_by_no_mount_has_no_epoch() {
        let hidden = Mount { flags: LOCAL | HIDDEN, ..mount("/System/Volumes/Data", "disk3s5", 35) };
        let mut table = table(&[hidden.clone(), mount("/Volumes/CARD", "disk4s1", 4)]);

        look(&mut table, &[hidden]);

        assert_eq!(table.epoch_of(35), None, "a hidden mount");
        assert_eq!(table.epoch_of(4), None, "a mount that went");
    }

    #[test]
    fn a_partition_of_an_internal_disk_that_is_not_mounted_is_not_listed() {
        let mut inside = described("disk0s3", "disk0", None);
        inside.description.internal = Some(true);
        let mut table = table(&[]);
        table.hear(Notice::There(inside));

        assert!(!look(&mut table, &[]));
        assert_eq!(roots(&table), [Some("/")]);
    }

    #[test]
    fn the_startup_disk_is_never_read_only() {
        let locked = Mount { flags: LOCAL | READ_ONLY, ..mount("/Volumes/CARD", "disk4s1", 4) };
        let table = table(&[locked]);

        assert!(!at(&table, "/").read_only);
        assert!(at(&table, "/").startup);
        assert!(at(&table, "/Volumes/CARD").read_only);
        assert!(!at(&table, "/Volumes/CARD").startup);
    }

    #[test]
    fn a_volume_without_a_description_is_internal_or_network() {
        let share = Mount { flags: 0, ..mount("/Volumes/share", "", 5) };
        let table = table(&[mount("/Volumes/CARD", "disk4s1", 4), share]);

        let (card, share) = (at(&table, "/Volumes/CARD"), at(&table, "/Volumes/share"));
        assert_eq!((card.kind, &card.id, card.label.as_str()), (VolumeKind::Internal, &DiskId::new("disk4s1"), "CARD"));
        assert_eq!((share.kind, &share.id), (VolumeKind::Network, &DiskId::new("/Volumes/share")));
        assert_eq!(share.device, "/Volumes/share");
    }

    #[test]
    fn a_table_without_a_startup_disk_changes_nothing() {
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = table(std::slice::from_ref(&card));
        let before = table.list().to_vec();

        assert!(!table.look(vec![], now()));
        assert!(!table.look(vec![card.clone()], now()));
        assert_eq!(table.list(), before);
        assert!(!look(&mut table, &[card]));
    }

    #[test]
    fn a_first_description_keeps_the_epoch() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        let before = at(&table, "/Volumes/CARD").epoch;
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));

        assert!(look(&mut table, &card));
        assert_eq!(at(&table, "/Volumes/CARD").kind, VolumeKind::Removable);
        assert_eq!(at(&table, "/Volumes/CARD").epoch, before);
    }

    #[test]
    fn a_first_description_under_another_id_keeps_the_epoch_too() {
        let share = [Mount { flags: 0, ..mount("/Volumes/share", "", 5) }];
        let mut table = table(&share);
        let before = [at(&table, "/").epoch, at(&table, "/Volumes/share").epoch];
        table.hear(there("disk3s1", "disk3", Some("/")));
        table.hear(there("/Volumes/share", "", Some("/Volumes/share")));

        assert!(look(&mut table, &share));
        assert_eq!(at(&table, "/").id, DiskId::new("disk3s1"));
        assert_eq!([at(&table, "/").epoch, at(&table, "/Volumes/share").epoch], before);
    }

    #[test]
    fn another_name_keeps_the_epoch() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        look(&mut table, &card);
        let before = at(&table, "/Volumes/CARD").epoch;
        let mut renamed = described("disk4s1", "disk4", Some("/Volumes/CARD"));
        renamed.description.label = Some("PHOTOS".to_owned());
        table.hear(Notice::There(renamed));

        assert!(look(&mut table, &card));
        assert_eq!(at(&table, "/Volumes/CARD").label, "PHOTOS");
        assert_eq!(at(&table, "/Volumes/CARD").epoch, before);
    }

    #[test]
    fn a_share_that_went_is_not_remembered_for_the_next_mount_at_its_path() {
        let share = Mount { flags: 0, ..mount("/Volumes/X", "", 5) };
        let mut table = table(std::slice::from_ref(&share));
        let mut said = described("/Volumes/X", "", Some("/Volumes/X"));
        said.description.network = true;
        table.hear(Notice::There(said));
        look(&mut table, &[share]);
        table.hear(left(""));
        look(&mut table, &[]);

        look(&mut table, &[mount("/Volumes/X", "disk4s1", 4)]);

        assert_eq!(at(&table, "/Volumes/X").kind, VolumeKind::Internal);
        assert_eq!(at(&table, "/Volumes/X").id, DiskId::new("disk4s1"));
    }

    #[test]
    fn a_volume_of_a_disk_under_eject_is_not_listed_as_not_mounted() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.hear(there("disk4s2", "disk4", None));
        table.hear(there("disk5s1", "disk5", None));
        look(&mut table, &card);

        let listed = shown(table.list(), &["disk4".to_owned()]);

        let ids: Vec<_> = listed.iter().map(|disk| disk.id.as_str()).collect();
        assert_eq!(ids, ["disk3s1s1", "disk4s1", "disk5s1"], "its mounted one stays until it is gone");
        assert_eq!(shown(table.list(), &[]), table.list());
    }

    #[test]
    fn a_volume_not_mounted_for_less_than_the_settle_is_not_listed() {
        let origin = now();
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", None));
        assert!(!table.look(vec![startup()], origin));

        let almost = origin + Duration::from_millis(999);
        assert!(!table.look(vec![startup()], almost));

        assert_eq!(not_mounted(&table).len(), 0);
        assert_eq!(table.wait(almost), Some(Duration::from_millis(1)));
    }

    #[test]
    fn a_volume_mounted_within_the_settle_is_never_listed_as_not_mounted() {
        let origin = now();
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));

        assert!(table.look(vec![startup(), card.clone()], origin + SETTLE));

        assert_eq!(roots(&table), [Some("/"), Some("/Volumes/CARD")]);
        assert_eq!(table.wait(origin + SETTLE), None);
    }

    #[test]
    fn a_table_without_a_startup_disk_is_looked_at_again_only_after_the_settle() {
        let origin = now();
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);
        let late = origin + SETTLE * 3;

        assert!(!table.look(vec![], late));

        assert_eq!(table.wait(late), Some(SETTLE), "never at once again: no spin");
        assert_eq!(not_mounted(&table).len(), 0);
    }

    #[test]
    fn a_table_that_cannot_be_read_is_read_again_only_after_the_settle() {
        let origin = now();
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);
        let late = origin + SETTLE * 3;

        table.not_read(late);

        assert_eq!(table.wait(late), Some(SETTLE));
        assert_eq!(table.wait(late + SETTLE), Some(Duration::ZERO), "then read once more");
    }

    #[test]
    fn a_table_that_cannot_be_read_with_nothing_due_is_not_read_again_unasked() {
        let origin = now();
        let mut table = settling(origin);

        table.not_read(origin);

        assert_eq!(table.wait(origin), None);
    }

    #[test]
    fn a_mount_gone_from_the_table_alone_makes_no_volume_wait() {
        let origin = now();
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.look(vec![startup(), card], origin);

        table.look(vec![startup()], origin);

        assert_eq!(table.wait(origin), None, "only a notice, heard on the run loop, starts a wait");
        assert_eq!(roots(&table), [Some("/")]);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);
        assert_eq!(table.wait(origin), Some(SETTLE));
    }

    #[test]
    fn the_startup_disk_has_no_uuid() {
        let mut table = table(&[]);
        table.hear(Notice::There(Described {
            uuid: Some(UUID.to_owned()),
            description: DiskDescription { internal: Some(true), ..DiskDescription::default() },
            ..described("disk3s1s1", "disk3", Some("/"))
        }));

        look(&mut table, &[]);

        assert_eq!(at(&table, "/").uuid, None);
    }

    #[test]
    fn a_mount_without_a_description_has_no_uuid() {
        let mut table = table(&[mount("/Volumes/CARD", "disk4s1", 4)]);
        table.hear(with_uuid("disk5s1", Some("/Volumes/OTHER"), UUID));

        look(&mut table, &[mount("/Volumes/CARD", "disk4s1", 4)]);

        assert_eq!(at(&table, "/Volumes/CARD").uuid, None);
    }
}

mod positive {
    use commander_core::{DiskId, VolumeKind};

    use super::*;

    #[test]
    fn a_listed_disk_has_its_mount() {
        let card = mount("/Volumes/CARD", "disk4s1", 7);
        let share = share();
        let mut table = table(&[card.clone(), share.clone()]);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        look(&mut table, &[card.clone(), share.clone()]);

        assert_eq!(table.mount_of(&DiskId::new("disk4s1")), Some(&card));
        assert_eq!(table.mount_of(&DiskId::new("/Volumes/share")), Some(&share));
        assert_eq!(table.mount_of(&DiskId::new("disk3s1s1")), Some(&startup()));
        assert_eq!(table.mount_of(&DiskId::new("disk9s1")), None);
        assert!(is_still(&card, &[startup(), share.clone(), card.clone()]));
        assert!(is_still(&share, &[startup(), share.clone()]));
    }

    #[test]
    fn a_device_number_given_to_the_next_disk_has_its_epoch() {
        let mut table = table(&[mount("/Volumes/CARD", "disk4s1", 4)]);
        let first = table.epoch_of(4);
        assert_eq!(first, Some(at(&table, "/Volumes/CARD").epoch));
        table.hear(left("disk4s1"));
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));

        look(&mut table, &[mount("/Volumes/CARD", "disk4s1", 4)]);

        assert_eq!(table.epoch_of(4), Some(at(&table, "/Volumes/CARD").epoch));
        assert_ne!(table.epoch_of(4), first);
        look(&mut table, &[mount("/Volumes/NET", "", -5)]);
        assert_eq!(table.epoch_of((-5_i64).cast_unsigned()), Some(at(&table, "/Volumes/NET").epoch));
    }

    #[test]
    fn the_last_mount_at_a_root_is_the_one_there() {
        let covered = mount("/Volumes/CARD", "disk4s1", 7);
        let over = mount("/Volumes/CARD", "disk5s1", 9);
        let mounts = [startup(), covered.clone(), over.clone()];

        assert_eq!(at_root(&mounts, &covered.root), Some(&over));
        assert_eq!(at_root(&mounts, PathBuf::from("/Volumes/OTHER").as_path()), None);
        assert!(is_still(&over, &mounts));
    }

    /// A network volume's mount: no short name, not local.
    fn share() -> Mount {
        Mount { disk: None, flags: 0, ..mount("/Volumes/share", "", 9) }
    }

    #[test]
    fn the_startup_disk_comes_first_then_the_mounts_by_path() {
        let mounts = [mount("/Volumes/b", "disk5s1", 5), mount("/Volumes/a", "disk6s1", 6)];
        let table = Table::of(
            [mounts.as_slice(), &[startup()], &[mount("/Applications/x", "disk7s1", 7)]].concat(),
            Some("Macintosh".to_owned()),
            Duration::ZERO,
            now(),
        )
        .unwrap();

        assert_eq!(roots(&table), [Some("/"), Some("/Applications/x"), Some("/Volumes/a"), Some("/Volumes/b")]);
        assert_eq!(at(&table, "/").label, "Macintosh");
    }

    #[test]
    fn a_volume_mounted_elsewhere_is_listed() {
        assert_eq!(roots(&table(&[mount("/Users/me/image", "disk4s1", 4)])), [Some("/"), Some("/Users/me/image")]);
    }

    #[test]
    fn a_mountable_partition_is_listed_without_a_root() {
        let mut table = table(&[mount("/Volumes/a", "disk6s1", 6)]);
        table.hear(there("disk5s1", "disk5", None));
        let mut nameless = described("disk4s1", "disk4", None);
        nameless.description.label = None;
        table.hear(Notice::There(nameless));

        assert!(look(&mut table, &[mount("/Volumes/a", "disk6s1", 6)]));
        assert_eq!(roots(&table), [Some("/"), Some("/Volumes/a"), None, None]);
        let listed: Vec<_> = not_mounted(&table).iter().map(|disk| (disk.id.as_str(), disk.label.as_str())).collect();
        assert_eq!(listed, [("disk4s1", "disk4s1"), ("disk5s1", "CARD")]);
    }

    #[test]
    fn the_volumes_of_one_disk_have_one_device() {
        let mounts = [mount("/Volumes/a", "disk4s1", 4)];
        let mut table = table(&mounts);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/a")));
        table.hear(there("disk4s2", "disk4", None));
        look(&mut table, &mounts);

        assert_eq!(at(&table, "/Volumes/a").device, "disk4");
        assert_eq!(not_mounted(&table)[0].device, "disk4");
    }

    #[test]
    fn the_volumes_of_one_physical_disk_have_its_device_whatever_container_they_are_in() {
        let mut table = table(&[]);
        for notice in ssd(7) {
            table.hear(notice);
        }
        table.hear(Notice::There(Described { on_device: Some(7), ..described("disk4s4", "disk4", None) }));

        look(&mut table, &ssd_mounts());

        assert_eq!(at(&table, "/Volumes/SSD").device, "disk4", "the APFS volume: the physical disk, not its container");
        assert_eq!(at(&table, "/Volumes/EXFAT").device, "disk4");
        assert_eq!(not_mounted(&table)[0].device, "disk4");
    }

    #[test]
    fn a_mount_is_joined_by_its_path_before_its_name() {
        let mounts = [mount("/Volumes/a", "disk4s1", 4), mount("/Volumes/b", "disk5s1", 5)];
        let mut table = table(&mounts);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/elsewhere")));
        table.hear(there("disk9s1", "disk9", Some("/Volumes/a")));
        table.hear(there("disk5s1", "disk5", None));
        look(&mut table, &mounts);

        assert_eq!(at(&table, "/Volumes/a").id, DiskId::new("disk9s1"));
        assert_eq!(at(&table, "/Volumes/b").kind, VolumeKind::Removable);
        assert_eq!(not_mounted(&table).len(), 0);
    }

    #[test]
    fn another_device_at_one_path_has_another_epoch() {
        let mut table = table(&[mount("/Volumes/CARD", "disk4s1", 4)]);
        let before = at(&table, "/Volumes/CARD").epoch;

        assert!(look(&mut table, &[mount("/Volumes/CARD", "disk4s1", 5)]));
        assert_ne!(at(&table, "/Volumes/CARD").epoch, before);
    }

    #[test]
    fn a_disk_that_left_between_two_looks_has_another_epoch() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let said = || there("disk4s1", "disk4", Some("/Volumes/CARD"));
        let mut table = table(&card);
        let mut epochs = vec![at(&table, "/Volumes/CARD").epoch];
        let meanwhile = [
            vec![left("disk4s1"), said()],
            vec![left("disk4s1")],
            vec![said(), left("disk4s1"), said()],
            vec![there("disk4s1", "disk4", None), said()],
            vec![left("disk4s1"), there("disk5s1", "disk5", Some("/Volumes/CARD"))],
        ];
        for notices in meanwhile {
            for notice in notices {
                table.hear(notice);
            }
            assert!(look(&mut table, &card));
            epochs.push(at(&table, "/Volumes/CARD").epoch);
        }

        assert!(epochs.is_sorted_by(|one, next| one < next), "{epochs:?}");
    }

    #[test]
    fn no_epoch_is_used_twice() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        let mut epochs = vec![at(&table, "/").epoch, at(&table, "/Volumes/CARD").epoch];
        table.hear(there("disk4s1", "disk4", None));
        for _ in 0..2 {
            look(&mut table, &[]);
            epochs.push(not_mounted(&table)[0].epoch);
            look(&mut table, &card);
            epochs.push(at(&table, "/Volumes/CARD").epoch);
        }

        assert_eq!(at(&table, "/").epoch, epochs[0]);
        assert!(epochs.is_sorted_by(|one, next| one < next), "{epochs:?}");
    }

    #[test]
    fn the_same_mounts_again_are_no_change() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.hear(there("disk4s2", "disk4", None));

        assert!(look(&mut table, &card));
        assert!(!look(&mut table, &card));
        table.hear(there("disk4s2", "disk4", None));
        assert!(!look(&mut table, &card));
    }

    #[test]
    fn an_unmounted_volume_is_listed_without_a_root() {
        let card = [mount("/Volumes/CARD", "disk4s1", 4)];
        let mut table = table(&card);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        look(&mut table, &card);
        let before = at(&table, "/Volumes/CARD").epoch;
        table.hear(there("disk4s1", "disk4", None));

        assert!(look(&mut table, &[]));

        let unmounted = not_mounted(&table);
        assert_eq!(roots(&table), [Some("/"), None]);
        assert_eq!((unmounted[0].id.as_str(), unmounted[0].label.as_str()), ("disk4s1", "CARD"));
        assert!(unmounted[0].epoch > before);
    }

    #[test]
    fn a_volume_not_mounted_is_listed_once_it_stayed_so_for_the_settle() {
        let origin = now();
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);

        assert!(table.look(vec![startup()], origin + SETTLE));

        assert_eq!(roots(&table), [Some("/"), None]);
        assert_eq!(table.wait(origin + SETTLE), None);
    }

    #[test]
    fn a_volume_whose_unmount_was_asked_here_is_listed_before_the_notice_of_its_path() {
        let origin = now();
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.look(vec![startup(), card], origin);

        table.unmounted_here(&DiskId::new("disk4s1"));

        assert!(table.look(vec![startup()], origin));
        assert_eq!(roots(&table), [Some("/"), None]);
        let listed = not_mounted(&table)[0].clone();
        table.hear(there("disk4s1", "disk4", None));
        assert!(!table.look(vec![startup()], origin), "the notice that comes later changes nothing");
        assert_eq!(not_mounted(&table), [&listed]);
    }

    #[test]
    fn a_volume_whose_unmount_was_asked_here_is_listed_at_once() {
        let origin = now();
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = settling(origin);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.look(vec![startup(), card.clone()], origin);

        table.unmounted_here(&DiskId::new("disk4s1"));
        table.hear(there("disk4s1", "disk4", None));

        assert!(table.look(vec![startup()], origin));
        assert_eq!(roots(&table), [Some("/"), None]);
        table.hear(there("disk4s1", "disk4", Some("/Volumes/CARD")));
        table.look(vec![startup(), card], origin);
        table.hear(there("disk4s1", "disk4", None));
        table.look(vec![startup()], origin);
        assert_eq!(roots(&table), [Some("/")], "once mounted again, the next unmount waits");
    }

    #[test]
    fn a_mounted_volume_has_its_descriptions_uuid() {
        let card = mount("/Volumes/CARD", "disk4s1", 4);
        let mut table = table(std::slice::from_ref(&card));
        assert_eq!(at(&table, "/Volumes/CARD").uuid, None, "not described yet");
        table.hear(with_uuid("disk4s1", Some("/Volumes/CARD"), UUID));

        assert!(look(&mut table, &[card]), "a UUID that comes later changes the list");

        assert_eq!(at(&table, "/Volumes/CARD").uuid.as_deref(), Some(UUID));
    }

    #[test]
    fn a_volume_not_mounted_keeps_its_uuid() {
        let mut table = table(&[]);
        table.hear(with_uuid("disk4s1", None, UUID));

        look(&mut table, &[]);

        assert_eq!(not_mounted(&table)[0].uuid.as_deref(), Some(UUID));
    }
}
