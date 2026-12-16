//! The `._` files of FAT and exFAT (`fat_volume` over `Plain::fat()`): a `._x` that lies alone stops nothing, as in
//! Finder, one with marks goes with its `x`, and one without marks is a file of the user's. On a temporary folder the
//! system removes no `._x` by itself, so a test of a lone one holds that `x` was made.

use commander_core::{CopyOptions, DeleteMode, Destination, FieldAnswer, FieldValue, VolumeFacts, name_field};
use commander_testing::{apfs_volume, fat_volume};

use super::*;
use crate::sidecar::Clash;

/// What a file of marks starts with, then a little of them.
const MARKS: &[u8] = b"\x00\x05\x16\x07 the marks";

/// `texts` on a disk whose `dst` is FAT.
fn to_fat(texts: &[(&str, &str)]) -> Disk {
    over(Disk { far: fat_volume, ..disk(texts) }, Plain::fat()).0
}

/// `texts` on a disk that is FAT through and through, `dst` too.
fn all_fat(texts: &[(&str, &str)]) -> Disk {
    over(Disk { far: fat_volume, near: fat_volume, same_volume: true, ..disk(texts) }, Plain::fat()).0
}

/// The file of marks `name` on `disk`.
fn marks(disk: &Disk, name: &str) {
    fs::write(disk.path(name), MARKS).unwrap();
}

/// The lines but the one of what the disk keeps.
fn lines(ran: &Ran) -> Vec<ReportLine> {
    ran.report().lines.iter().filter(|line| line.kind != LineKind::KeptPartly).cloned().collect()
}

/// `name` was left out, as it would be the marks of `of`.
fn marks_of(name: &str, of: &str) -> ReportLine {
    ReportLine { kind: LineKind::Skipped, text: Clash::Of { of: of.into() }.text(name) }
}

/// `name` was left alone, as `sidecar` of its own is beside it.
fn beside(name: &str, sidecar: &str) -> ReportLine {
    let text = commander_core::core_text(commander_core::REPORT_FAILED_BESIDE_SIDECAR)
        .with("name", TextArg::Text(name.to_owned()))
        .with("sidecar", TextArg::Text(sidecar.to_owned()));
    failed(text)
}

fn key(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::key(answer)
}

/// The name answered.
fn name(value: &str) -> ScriptedReply {
    let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(value.to_owned()) }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

fn delete(disk: &Disk, items: &[&str]) -> Operation {
    Operation::Delete { items: items.iter().map(|item| disk.at(item)).collect(), mode: DeleteMode::Permanent }
}

/// A volume that keeps no extended attributes, so macOS writes `._` files there, and that has its exclusive rename.
fn without_attributes(device: u64) -> VolumeFacts {
    VolumeFacts { file_system: "nfs".to_owned(), sidecars: true, ..apfs_volume(device) }
}

/// `x` was kept, as something is still in it.
fn kept(disk: &Disk, name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Skipped, text: said(commander_core::REPORT_KEPT_NEW_ITEMS, &disk.path(name)) }
}

mod negative {
    use super::*;

    #[test]
    fn a_sidecar_of_a_merged_folder_is_left_out_before_the_question() {
        let disk = all_fat(&[("t/._x", "mine"), ("dst/t/._x", "theirs"), ("dst/t/x", "x")]);

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), well());

        assert_eq!(lines(&ran), [marks_of("._x", "x")]);
        assert_eq!(disk.files(), ["dst/t/._x=theirs", "dst/t/x=x", "t/._x=mine"]);
    }

    #[test]
    fn an_old_item_gets_back_the_name_it_held_a_moment_ago() {
        let disk = disk(&[("._x", "new"), ("dst/._x", "old")]);
        // Once the old one went aside (the exclusive rename refused, our empty file, the rename onto it), `x` comes.
        let comes = renamed(&disk, "x", "dst/x");
        disk.write("x", "x");
        let (disk, _) = over(Disk { far: fat_volume, ..disk }, Plain::fat().after(3, comes));

        let ran = disk.run(&disk.copy(&["._x"]), &answers(&[replace()]), well());

        assert_eq!(lines(&ran), [marks_of("._x", "x")]);
        assert_eq!(disk.files(), ["._x=new", "dst/._x=old", "dst/x=x"]);
    }

    #[test]
    fn a_folder_beside_a_file_of_its_own_is_left_whole() {
        let disk = all_fat(&[("d/in.txt", "in"), ("._d", "mine")]);

        let ran = disk.run(&delete(&disk, &["d"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("d", "._d")], 0));
        assert_eq!(disk.files(), ["._d=mine", "d/in.txt=in"]);
    }

    #[test]
    fn a_file_of_marks_taken_as_a_part_of_its_item_that_stays_says_so() {
        let stays = |name: &str, of: &str| {
            let text =
                said(commander_core::REPORT_KEPT_MARKS, Path::new(name)).with("of", TextArg::Text(of.to_owned()));
            ReportLine { kind: LineKind::Skipped, text }
        };
        // Locked, deleted permanently.
        let disk = all_fat(&[("a.txt", "a")]);
        marks(&disk, "._a.txt");
        set_lock(&disk.path("a.txt"), commander_macos::UF_IMMUTABLE);

        let ran = disk.run(&delete(&disk, &["._a.txt", "a.txt"]), &answers(&[]), well());

        set_lock(&disk.path("a.txt"), 0);
        let locked = failed(said(commander_core::REPORT_FAILED_LOCKED, &disk.path("a.txt")));
        assert_eq!((lines(&ran), ran.report().items_done), (vec![locked, stays("._a.txt", "a.txt")], 0));
        assert_eq!(disk.files().len(), 2);

        // Special, to the Trash.
        let disk = all_fat(&[]);
        disk.sandbox.tree.fifo("sandbox/home/p").unwrap();
        marks(&disk, "._p");
        let trash = Operation::Delete { items: vec![disk.at("._p"), disk.at("p")], mode: DeleteMode::Trash };

        let ran = disk.run(&trash, &answers(&[]), well());

        let special = said(commander_core::REPORT_FAILED_SPECIAL, &disk.path("p"));
        let special = ReportLine { kind: LineKind::Refused, text: special };
        assert_eq!((lines(&ran), ran.report().items_done), (vec![special, stays("._p", "p")], 0));
    }

    #[test]
    fn a_moved_folder_that_stays_says_so() {
        // The marks of `a.txt` go with it on FAT; a temporary folder keeps them, so `t` is not empty.
        let disk = Disk { near: fat_volume, ..disk(&[("t/a.txt", "a")]) };
        marks(&disk, "t/._a.txt");

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), well());

        assert_eq!(lines(&ran), [kept(&disk, "t")]);
        assert_eq!(ran.report().items_done, 0);
        assert!(fs::symlink_metadata(disk.path("t/._a.txt")).is_ok());
    }

    #[test]
    fn a_folder_left_with_marks_alone_is_kept_and_says_so() {
        // The marks of `a.txt` go with it: the system removes them, which a temporary folder does not. So the folder
        // stays here, and says so: one with a `._` file in it is never removed, as macOS would remove that with it.
        let disk = all_fat(&[("t/a.txt", "a"), ("t/._b.txt", "mine"), ("t/b.txt", "b")]);
        marks(&disk, "t/._a.txt");

        let ran = disk.run(&delete(&disk, &["t"]), &answers(&[]), well());

        assert_eq!(disk.files(), ["t/._a.txt=\0\u{5}\u{16}\u{7} the marks"]);
        let kept = said(commander_core::REPORT_KEPT_NEW_ITEMS, Path::new("t"));
        assert_eq!(lines(&ran), [ReportLine { kind: LineKind::Skipped, text: kept }]);
    }

    #[test]
    fn a_sidecar_is_not_written_beside_its_file() {
        // It is there.
        let there = to_fat(&[("._a.txt", "mine"), ("dst/a.txt", "a")]);

        let ran = there.run(&there.copy(&["._a.txt"]), &answers(&[]), well());

        assert_eq!(lines(&ran), [marks_of("._a.txt", "a.txt")]);
        assert_eq!(there.files(), ["._a.txt=mine", "dst/a.txt=a"]);

        // It comes in the same run; a move keeps its source.
        for moves in [false, true] {
            let disk = to_fat(&[("._a.txt", "mine"), ("a.txt", "a")]);
            let operation = if moves { disk.moving(&["._a.txt", "a.txt"]) } else { disk.copy(&["._a.txt", "a.txt"]) };

            let ran = disk.run(&operation, &answers(&[]), well());

            assert_eq!(lines(&ran), [marks_of("._a.txt", "a.txt")], "{moves}");
            assert_eq!(ran.report().items_done, 1, "{moves}");
            let left = if moves {
                vec!["._a.txt=mine", "dst/a.txt=a"]
            } else {
                vec!["._a.txt=mine", "a.txt=a", "dst/a.txt=a"]
            };
            assert_eq!(disk.files(), left, "{moves}");
        }
    }

    #[test]
    fn a_file_that_only_looks_like_a_sidecar_is_moved_itself() {
        // Named after its file, so that its own turn comes first.
        let disk = Disk { near: fat_volume, ..disk(&[("._a.txt", "mine"), ("a.txt", "a")]) };

        let ran = disk.run(&disk.moving(&["a.txt", "._a.txt"]), &answers(&[]), well());

        assert_eq!(lines(&ran), []);
        assert_eq!(ran.report().items_done, 2);
        assert_eq!(disk.files(), ["dst/._a.txt=mine", "dst/a.txt=a"]);
    }

    #[test]
    fn a_lone_sidecar_is_copied_and_deleted_as_a_file() {
        let disk = all_fat(&[]);
        marks(&disk, "._a.txt");

        let ran = disk.run(&disk.copy(&["._a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert_eq!(fs::read(disk.path("dst/._a.txt")).unwrap(), MARKS);

        let ran = disk.run(&delete(&disk, &["._a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert!(fs::symlink_metadata(disk.path("._a.txt")).is_err());
    }

    #[test]
    fn the_same_names_on_apfs_are_plain_files() {
        let disk = disk(&[("a.txt", "a"), ("b", "b"), ("dst/._b", "alone"), ("dst/a.txt", "old")]);
        marks(&disk, "._a.txt");

        let ran = disk.run(&disk.copy(&["._a.txt", "a.txt", "b"]), &answers(&[replace()]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 3));
        assert_eq!(fs::read(disk.path("dst/._a.txt")).unwrap(), MARKS);
        assert_eq!(fs::read_to_string(disk.path("dst/._b")).unwrap(), "alone");
        assert_eq!(fs::read_to_string(disk.path("dst/b")).unwrap(), "b");

        let ran = disk.run(&delete(&disk, &["dst/a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert!(fs::symlink_metadata(disk.path("dst/._a.txt")).is_ok());
    }

    #[test]
    fn a_file_of_its_own_beside_an_item_is_never_removed_with_it() {
        // A permanent delete.
        let deleted = all_fat(&[("a.txt", "a"), ("._a.txt", "mine")]);

        let ran = deleted.run(&delete(&deleted, &["a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("a.txt", "._a.txt")], 0));
        assert_eq!(deleted.files(), ["._a.txt=mine", "a.txt=a"]);

        // A Replace.
        let replaced = to_fat(&[("a.txt", "new"), ("dst/a.txt", "old"), ("dst/._a.txt", "mine")]);

        let ran = replaced.run(&replaced.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("a.txt", "._a.txt")], 0));
        assert_eq!(replaced.files(), ["a.txt=new", "dst/._a.txt=mine", "dst/a.txt=old"]);

        // The source of a move to another volume.
        let moved = Disk { near: fat_volume, ..disk(&[("a.txt", "a"), ("._a.txt", "mine")]) };

        let ran = moved.run(&moved.moving(&["a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("a.txt", "._a.txt")], 0));
        assert_eq!(moved.files(), ["._a.txt=mine", "a.txt=a", "dst/a.txt=a"]);

        // A Replace within the volume.
        let within = all_fat(&[("a.txt", "new"), ("dst/a.txt", "old"), ("dst/._a.txt", "mine")]);

        let ran = within.run(&within.moving(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("a.txt", "._a.txt")], 0));
        assert_eq!(within.files(), ["a.txt=new", "dst/._a.txt=mine", "dst/a.txt=old"]);

        // A saved list over its old one.
        let listed = to_fat(&[("dst/l", "old"), ("dst/._l", "mine")]);

        let ran = listed.run(&list(&listed, &["x"]), &answers(&[replace()]), well());

        let Err(OperationError::Failed { reason, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason, beside("l", "._l").text);
        assert_eq!(listed.files(), ["dst/._l=mine", "dst/l=old"]);

        // The source folder of a merge.
        let merged = all_fat(&[("t/a.txt", "a"), ("._t", "mine"), ("dst/t/b.txt", "b")]);

        let ran = merged.run(&merged.moving(&["t"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![beside("t", "._t")], 0));
        assert_eq!(merged.files(), ["._t=mine", "dst/t/a.txt=a", "dst/t/b.txt=b"]);
        assert!(merged.path("t").is_dir());
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_folder_with_sidecars_is_deleted_whole() {
        // Where the system removed the marks with their file, the folder goes too.
        let both = all_fat(&[("t/._b.txt", "mine"), ("t/b.txt", "b")]);

        let ran = both.run(&delete(&both, &["t"]), &answers(&[]), well());

        assert_eq!(lines(&ran), []);
        assert_eq!(both.files(), Vec::<String>::new());
    }

    #[test]
    fn a_move_within_a_volume_carries_a_file_of_its_own_along() {
        // Top items: `x` goes first, and the system takes `._x` with it (done here once `x` was renamed).
        let top = all_fat(&[("._x", "mine"), ("x", "x")]);
        let carry = renamed(&top, "._x", "dst/._x");
        let (top, _) = over(top, Plain::fat().after(3, carry));

        let ran = top.run(&top.moving(&["._x", "x"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 2));
        assert_eq!(top.files(), ["dst/._x=mine", "dst/x=x"]);

        // Inside a merged folder.
        let merged = all_fat(&[("t/._x", "mine"), ("t/x", "x"), ("dst/t/b", "b")]);
        let carry = renamed(&merged, "t/._x", "dst/t/._x");
        let (merged, _) = over(merged, Plain::fat().after(3, carry));

        let ran = merged.run(&merged.moving(&["t"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert_eq!(merged.files(), ["dst/t/._x=mine", "dst/t/b=b", "dst/t/x=x"]);
    }

    #[test]
    fn a_merge_moves_no_sidecar_alone() {
        let disk = all_fat(&[("t/a.txt", "new"), ("dst/t/b.txt", "b")]);
        marks(&disk, "t/._a.txt");

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), well());

        assert!(fs::symlink_metadata(disk.path("dst/t/._a.txt")).is_err(), "{:?}", disk.files());
        assert_eq!(fs::read_to_string(disk.path("dst/t/a.txt")).unwrap(), "new");
        // Here the marks stay, as the system did not carry them: the folder that stays says so.
        let kept = said(commander_core::REPORT_KEPT_NEW_ITEMS, &disk.path("t"));
        assert_eq!(lines(&ran), [ReportLine { kind: LineKind::Skipped, text: kept }]);
    }

    #[test]
    fn an_item_and_its_sidecar_are_one_item() {
        let disk = all_fat(&[("a.txt", "a")]);
        marks(&disk, "._a.txt");
        let questions = answers(&[]);

        let ran = disk.run(&disk.copy(&["a.txt", "._a.txt"]), &questions, well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert!(fs::symlink_metadata(disk.path("dst/._a.txt")).is_err());

        let ran = disk.run(&delete(&disk, &["._a.txt", "a.txt"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert_eq!(disk.files(), ["._a.txt=\0\u{5}\u{16}\u{7} the marks", "dst/a.txt=a"]);
    }

    /// macOS removes a `._x` that lies alone, or takes it for the marks of `x`, once `x` is made: as in Finder, nothing
    /// is asked and nothing is said (the user's decision).
    #[test]
    fn an_item_is_made_beside_a_lone_sidecar() {
        for kind in ["file", "empty", "link", "folder"] {
            for moves in [false, true] {
                let disk = to_fat(&[("dst/._x", "alone"), ("t", "t")]);
                match kind {
                    "file" => disk.write("x", "x"),
                    "empty" => disk.write("x", ""),
                    // To a file that is there, as the run reads every file through its links.
                    "link" => symlink(disk.path("t"), disk.path("x")).unwrap(),
                    _ => disk.write("x/in.txt", "in"),
                }
                let operation = if moves { disk.moving(&["x"]) } else { disk.copy(&["x"]) };

                let ran = disk.run(&operation, &answers(&[]), well());

                assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1), "{kind} {moves}");
                assert!(fs::symlink_metadata(disk.path("dst/x")).is_ok(), "{kind} {moves}");
                assert_eq!(fs::symlink_metadata(disk.path("x")).is_ok(), !moves, "{kind} {moves}");
            }
        }
    }

    #[test]
    fn an_item_is_made_beside_a_lone_sidecar_by_a_name_that_is_asked() {
        let renamed = to_fat(&[("dst/b", "b"), ("dst/._a", "alone")]);
        let to = Destination::As { folder: renamed.at("dst"), name: "b".into() };
        let operation = Operation::Move { items: vec![renamed.at("dst/b")], to, options: CopyOptions::default() };

        let ran = renamed.run(&operation, &ScriptedQuestions::new(vec![name("a")]), well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        assert_eq!(renamed.files(), ["dst/._a=alone", "dst/a=b"]);

        for folder in [true, false] {
            let disk = to_fat(&[("dst/._a", "alone")]);
            let parent = disk.at("dst");
            let operation = if folder {
                Operation::MakeFolder { parent, name: "a".to_owned() }
            } else {
                Operation::MakeFile { parent, name: "a".to_owned() }
            };
            let questions = ScriptedQuestions::new(vec![name("a")]);

            let ran = disk.run(&operation, &questions, well());

            assert!(ran.result.is_ok(), "{folder}: {:?}", ran.result);
            assert_eq!(questions.questions().len(), 1, "{folder}");
            assert_eq!(fs::symlink_metadata(disk.path("dst/a")).unwrap().is_dir(), folder);
        }
    }

    #[test]
    fn an_item_is_made_beside_a_lone_sidecar_by_a_saved_list() {
        let disk = to_fat(&[("dst/._l", "alone")]);

        let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(Vec::new()), well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        assert!(fs::symlink_metadata(disk.path("dst/l")).is_ok());
    }

    #[test]
    fn an_item_is_made_beside_a_lone_sidecar_by_keep_both_or_rename_the_existing() {
        for (answer, made) in [(AnswerKey::KeepBoth, "dst/x (2)=new"), (AnswerKey::RenameExisting, "dst/x (2)=old")] {
            let disk = to_fat(&[("x", "new"), ("dst/x", "old"), ("dst/._x (2)", "alone")]);

            let ran = disk.run(&disk.copy(&["x"]), &answers(&[key(answer)]), well());

            assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1), "{answer:?}");
            assert!(disk.files().contains(&made.to_owned()), "{answer:?} {:?}", disk.files());
        }
    }

    #[test]
    fn a_lone_sidecar_that_comes_before_the_second_rename_stops_no_replace() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let sidecar = disk.path("dst/._a.txt");
        // The old one went aside by its exclusive rename (refused), our empty file and the rename onto it.
        let comes = move || fs::write(&sidecar, "alone").unwrap();
        let (disk, _) = over(Disk { far: fat_volume, ..disk }, Plain::fat().before(4, comes));

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
        assert_eq!(disk.files(), ["a.txt=new", "dst/._a.txt=alone", "dst/a.txt=new"]);
    }

    #[test]
    fn an_item_is_made_beside_a_lone_sidecar_where_the_disk_renames_exclusively() {
        for moves in [false, true] {
            let disk = Disk { far: without_attributes, ..disk(&[("x", "x"), ("dst/._x", "alone")]) };
            let operation = if moves { disk.moving(&["x"]) } else { disk.copy(&["x"]) };

            let ran = disk.run(&operation, &answers(&[]), well());

            assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1), "{moves}");
            assert!(disk.files().contains(&"dst/x=x".to_owned()), "{moves}");
        }
    }

    #[test]
    fn an_apfs_disk_asks_for_nothing_of_the_kind() {
        let disk = Disk { far: apfs_volume, ..disk(&[("x", "x"), ("dst/._x", "alone")]) };

        let ran = disk.run(&disk.copy(&["x"]), &answers(&[]), well());

        assert_eq!((lines(&ran), ran.report().items_done), (vec![], 1));
    }
}
