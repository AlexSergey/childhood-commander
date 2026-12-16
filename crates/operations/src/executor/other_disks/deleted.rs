//! A permanent delete on FAT and exFAT, where a freed inode goes to the next file: an item is held by all that tells
//! it (kind, device, inode, size, date), and one that changed since the question is left. Elsewhere it is held by its
//! inode alone, so a file that is being written can be deleted.

use commander_core::DeleteMode;
use commander_testing::{apfs_volume, exfat_volume, fat_volume};

use super::*;

/// Deletes `items` of `dst` as `mode` says.
fn deleting(disk: &Disk, items: &[&str], mode: DeleteMode) -> Operation {
    let items = items.iter().map(|item| disk.at(&format!("dst/{item}"))).collect();
    Operation::Delete { items, mode }
}

/// Every question confirmed; at the last one another program does `act` first.
fn confirmed_after(mode: DeleteMode, act: impl Fn() + Send + Sync) -> Meanwhile<impl Fn() + Send + Sync> {
    // To the Trash: the delete's question, then the one of a disk without a Trash.
    let (count, nth) = if mode == DeleteMode::Trash { (2, 1) } else { (1, 0) };
    let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm); count]);
    Meanwhile { script, nth, act }
}

/// `dst/a.txt` written to: longer, or the same length with another date.
fn written(disk: &Disk, longer: bool) -> impl Fn() + Send + Sync + use<> {
    let path = disk.path("dst/a.txt");
    move || {
        if longer {
            fs::write(&path, "older and longer").unwrap();
        } else {
            let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(7_000));
            File::options().write(true).open(&path).unwrap().set_times(date).unwrap();
        }
    }
}

/// A volume's facts on a device.
type Facts = fn(u64) -> commander_core::VolumeFacts;

fn the_disks() -> [(Facts, &'static str); 2] {
    [(fat_volume, "fat"), (exfat_volume, "exfat")]
}

mod negative {
    use super::*;

    #[test]
    fn a_file_written_to_since_the_question_is_not_deleted_on_fat_or_exfat() {
        for (far, name) in the_disks() {
            for mode in [DeleteMode::Permanent, DeleteMode::Trash] {
                for longer in [true, false] {
                    let disk = Disk { far, ..disk(&[("dst/a.txt", "old"), ("dst/b.txt", "b")]) };
                    let questions = confirmed_after(mode, written(&disk, longer));

                    let ran = disk.run(&deleting(&disk, &["a.txt", "b.txt"], mode), &questions, well());

                    let case = format!("{name} {mode:?} {longer}");
                    assert_eq!(ran.report().items_done, 1, "{case}");
                    let lines: Vec<_> = ran
                        .report()
                        .lines
                        .iter()
                        .filter(|line| line.kind != LineKind::DeletedPermanently)
                        .cloned()
                        .collect();
                    assert_eq!(lines, [skipped("a.txt")], "{case}");
                    let text = if longer { "older and longer" } else { "old" };
                    assert_eq!(disk.files(), [format!("dst/a.txt={text}")], "{case}");
                }
            }
        }
    }

    #[test]
    fn a_file_in_a_folder_written_to_since_the_question_keeps_its_folder_on_fat() {
        let disk = Disk { far: fat_volume, ..disk(&[("dst/f/a.txt", "old"), ("dst/f/b.txt", "b")]) };
        let path = disk.path("dst/f/a.txt");
        let questions = confirmed_after(DeleteMode::Permanent, move || fs::write(&path, "longer").unwrap());

        let ran = disk.run(&deleting(&disk, &["f"], DeleteMode::Permanent), &questions, well());

        assert_eq!(ran.report().items_done, 0);
        assert_eq!(ran.report().lines, [skipped("a.txt")]);
        assert_eq!(disk.files(), ["dst/f/a.txt=longer"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_file_written_to_since_the_question_is_deleted_elsewhere() {
        for longer in [true, false] {
            let disk = Disk { far: apfs_volume, ..disk(&[("dst/a.txt", "old"), ("dst/b.txt", "b")]) };
            let questions = confirmed_after(DeleteMode::Permanent, written(&disk, longer));

            let ran = disk.run(&deleting(&disk, &["a.txt", "b.txt"], DeleteMode::Permanent), &questions, well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, vec![]), "{longer}");
            assert_eq!(disk.files(), Vec::<String>::new());
        }
    }

    #[test]
    fn a_folder_whose_content_goes_is_deleted_whole_on_fat_and_exfat() {
        for (far, name) in the_disks() {
            let disk = Disk { far, ..disk(&[("dst/f/a.txt", "a"), ("dst/f/g/b.txt", "b"), ("dst/c.txt", "c")]) };
            let questions = confirmed_after(DeleteMode::Permanent, || {});

            let ran = disk.run(&deleting(&disk, &["f", "c.txt"], DeleteMode::Permanent), &questions, well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, vec![]), "{name}");
            assert_eq!(disk.files(), Vec::<String>::new(), "{name}");
        }
    }
}
