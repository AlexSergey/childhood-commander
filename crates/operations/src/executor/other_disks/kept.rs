//! What the disk does not keep of any file is one line of the run; what a file alone lost is its own line.

use commander_core::{DISK_KEEPS_LOCKED, DISK_KEEPS_PERMISSIONS, REPORT_KEPT_PARTLY_DISK, Text, TextArg, core_text};
use commander_testing::{apfs_volume, exfat_volume, fat_volume};

use super::*;

/// The line that says what the disk keeps of no file: `lost`.
fn by_the_disk(lost: &[commander_core::CoreKey]) -> ReportLine {
    let lost: Vec<Text> = lost.iter().map(|key| core_text(*key)).collect();
    ReportLine {
        kind: LineKind::KeptPartly,
        text: core_text(REPORT_KEPT_PARTLY_DISK).with("lost", TextArg::List(lost)),
    }
}

mod positive {
    use super::*;

    #[test]
    fn what_the_disk_does_not_keep_is_said_once_a_run() {
        for (far, name) in [(fat_volume as fn(u64) -> _, "fat"), (exfat_volume, "exfat")] {
            for moves in [false, true] {
                let disk = Disk { far, ..disk(&[("a.txt", "a"), ("b.txt", "b"), ("docs/c.txt", "c")]) };
                // An odd second: FAT keeps the even one before it.
                date(&disk, "a.txt", 1_001);
                let items = ["a.txt", "b.txt", "docs"];
                let operation = if moves { disk.moving(&items) } else { disk.copy(&items) };

                let ran = disk.run(&operation, &answers(&[]), well());

                // Only the folder made lost its permissions: a file's are as its source's.
                assert_eq!(ran.report().lines, [by_the_disk(&[DISK_KEEPS_PERMISSIONS])], "{name} {moves}");
                assert_eq!(ran.report().items_done, 3, "{name} {moves}");
                let mode = fs::metadata(disk.path("dst/docs")).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o700, "{name} {moves}");
            }
        }
    }

    #[test]
    fn the_disk_line_names_only_what_the_copies_lost_each_once() {
        let disk = Disk { far: fat_volume, ..disk(&[("a.txt", "a"), ("locked.txt", "l"), ("docs/c.txt", "c")]) };
        set_lock(&disk.path("locked.txt"), commander_macos::UF_IMMUTABLE);
        // A disk that does not keep the lock.
        let (disk, _) = over(disk, Plain::ntfs());

        let ran = disk.run(&disk.copy(&["a.txt", "locked.txt", "docs"]), &answers(&[]), well());

        set_lock(&disk.path("locked.txt"), 0);
        // In the order the copies are read back: the folder's first here.
        let lines = [by_the_disk(&[DISK_KEEPS_PERMISSIONS]), by_the_disk(&[DISK_KEEPS_LOCKED])];
        assert_eq!(ran.report().lines, lines);
        assert_eq!(ran.report().items_done, 3);
    }

    #[test]
    fn a_disk_that_keeps_everything_says_nothing() {
        let disk = Disk { far: apfs_volume, ..disk(&[("a.txt", "a"), ("docs/c.txt", "c")]) };
        date(&disk, "a.txt", 1_001);

        let ran = disk.run(&disk.copy(&["a.txt", "docs"]), &answers(&[]), well());

        assert_eq!(ran.report().lines, []);
        assert_eq!(ran.report().items_done, 2);
    }
}
