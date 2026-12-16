//! A volume mounted inside a folder is none of that folder's: a copy, a move and a permanent delete leave it alone, with
//! a line, and nothing is merged into one at the destination.

use commander_core::{DeleteMode, REPORT_REFUSED_MOUNT_POINT, VolumeFacts};
use commander_testing::apfs_volume;

use super::*;

/// `texts` below `home`, another volume mounted at each of `mounted`.
fn mounted_in(texts: &[(&str, &str)], mounted: &[&'static str]) -> Disk {
    Disk { mounted: mounted.to_vec(), ..disk(texts) }
}

/// The folder `name` is another disk, and was left alone.
fn left_alone(name: &str) -> Text {
    said(REPORT_REFUSED_MOUNT_POINT, Path::new(name))
}

fn refused(name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Refused, text: left_alone(name) }
}

fn deleting(disk: &Disk, items: &[&str], mode: DeleteMode) -> Operation {
    Operation::Delete { items: items.iter().map(|item| disk.at(item)).collect(), mode }
}

/// No question is answered.
fn unasked() -> ScriptedQuestions {
    ScriptedQuestions::new(Vec::new())
}

/// An APFS volume without a Trash.
fn no_trash(device: u64) -> VolumeFacts {
    VolumeFacts { trash: false, ..apfs_volume(device) }
}

/// The words of the report's lines.
fn texts(ran: &Ran) -> Vec<Text> {
    ran.report().lines.iter().map(|line| line.text.clone()).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_delete_leaves_a_mounted_volume_and_the_folders_above_it() {
        let disk = mounted_in(&[("f/a.txt", "a"), ("f/h/m/x.txt", "x"), ("f/g/b.txt", "b")], &["f/h/m"]);

        let ran = disk.run(&deleting(&disk, &["f"], DeleteMode::Permanent), &answers(&[]), well());

        assert_eq!(ran.report().lines, [refused("m")]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["f/h/m/x.txt=x"]);
        assert!(!disk.path("f/g").exists());
    }

    #[test]
    fn a_delete_of_a_mounted_volume_is_refused() {
        let disk = mounted_in(&[("m/x.txt", "x")], &["m"]);
        let questions = unasked();

        let ran = disk.run(&deleting(&disk, &["m"], DeleteMode::Permanent), &questions, well());

        assert_eq!(ran.report().lines, [refused("m")]);
        assert_eq!(questions.questions(), []);
        assert_eq!(disk.files(), ["m/x.txt=x"]);
    }

    #[test]
    fn a_delete_after_the_trash_refused_leaves_a_mounted_volume() {
        for mounted in ["dst/f/h/m", "dst/f"] {
            let disk =
                Disk { far: no_trash, ..mounted_in(&[("dst/f/a.txt", "a"), ("dst/f/h/m/x.txt", "x")], &[mounted]) };
            let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm); 2]);

            let ran = disk.run(&deleting(&disk, &["dst/f"], DeleteMode::Trash), &questions, well());

            let name = Path::new(mounted).file_name().unwrap().to_str().unwrap();
            assert_eq!(ran.report().lines, [refused(name)], "{mounted}");
            assert_eq!(ran.report().items_done, 0, "{mounted}");
            let kept =
                if mounted == "dst/f" { vec!["dst/f/a.txt=a", "dst/f/h/m/x.txt=x"] } else { vec!["dst/f/h/m/x.txt=x"] };
            assert_eq!(disk.files(), kept, "{mounted}");
        }
    }

    #[test]
    fn a_copy_leaves_a_mounted_volume_out() {
        let disk = mounted_in(&[("f/a.txt", "a"), ("f/m/x.txt", "x"), ("f/g/b.txt", "b")], &["f/m"]);

        let ran = disk.run(&disk.copy(&["f"]), &answers(&[]), well());

        assert_eq!(ran.report().lines, [refused("m")]);
        let files = ["dst/f/a.txt=a", "dst/f/g/b.txt=b", "f/a.txt=a", "f/g/b.txt=b", "f/m/x.txt=x"];
        assert_eq!(disk.files(), files);
        assert!(!disk.path("dst/f/m").exists());
    }

    #[test]
    fn a_move_keeps_the_folder_that_holds_a_mounted_volume() {
        let disk = mounted_in(&[("f/a.txt", "a"), ("f/m/x.txt", "x"), ("f/g/b.txt", "b")], &["f/m"]);

        let ran = disk.run(&disk.moving(&["f"]), &answers(&[]), well());

        assert_eq!(ran.report().lines, [refused("m")]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["dst/f/a.txt=a", "dst/f/g/b.txt=b", "f/m/x.txt=x"]);
        assert!(!disk.path("dst/f/m").exists());
    }

    #[test]
    fn a_move_within_a_volume_of_a_mounted_volume_is_refused() {
        let disk = Disk { same_volume: true, ..mounted_in(&[("m/x.txt", "x")], &["m"]) };
        let questions = unasked();

        let ran = disk.run(&disk.moving(&["m"]), &questions, well());

        assert_eq!(ran.report().lines, [refused("m")]);
        assert_eq!(questions.questions(), []);
        assert_eq!(disk.files(), ["m/x.txt=x"]);
    }

    #[test]
    fn nothing_is_merged_into_a_mounted_volume() {
        // A copy, a move within a volume, a move across.
        for (same_volume, moves) in [(false, false), (true, true), (false, true)] {
            for (mounted, name) in [("dst/f/m", "m"), ("dst/f", "f")] {
                let tree = [("f/a.txt", "a"), ("f/m/new.txt", "new"), ("dst/f/m/old.txt", "old")];
                let disk = Disk { same_volume, ..mounted_in(&tree, &[mounted]) };
                let operation = if moves { disk.moving(&["f"]) } else { disk.copy(&["f"]) };

                let ran = disk.run(&operation, &answers(&[]), well());

                let case = format!("{same_volume} {moves} {mounted}");
                assert_eq!(texts(&ran), [left_alone(name)], "{case}");
                assert!(!disk.path("dst/f/m/new.txt").exists(), "{case}");
                assert_eq!(fs::read_to_string(disk.path("dst/f/m/old.txt")).unwrap(), "old", "{case}");
                assert_eq!(fs::read_to_string(disk.path("f/m/new.txt")).unwrap(), "new", "{case}");
                if moves {
                    assert_eq!(ran.report().items_done, 0, "{case}");
                }
            }
        }
    }

    #[test]
    fn a_folder_mounted_while_asked_is_never_merged_into() {
        for (same_volume, moves) in [(false, false), (true, true), (false, true)] {
            let disk = Disk { same_volume, ..mounted_in(&[("f/a.txt", "a")], &["dst/f"]) };
            let made = disk.path("dst/f");
            let questions = Meanwhile {
                script: ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]),
                nth: 0,
                act: move || fs::create_dir(&made).unwrap(),
            };
            let operation = if moves { disk.moving(&["f"]) } else { disk.copy(&["f"]) };

            let ran = disk.run(&operation, &questions, well());

            let case = format!("{same_volume} {moves}");
            assert_eq!(texts(&ran), [left_alone("f")], "{case}");
            assert_eq!(disk.files(), ["f/a.txt=a"], "{case}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_folder_beside_a_mounted_volume_goes() {
        let disk = mounted_in(&[("f/m/x.txt", "x"), ("f/g/b.txt", "b")], &["f/m"]);

        let ran = disk.run(&deleting(&disk, &["f/m", "f/g"], DeleteMode::Permanent), &answers(&[]), well());

        assert_eq!(ran.report().lines, [refused("m")]);
        assert_eq!(ran.report().items_done, 1);
        assert_eq!(disk.files(), ["f/m/x.txt=x"]);
        assert!(!disk.path("f/g").exists());
    }
}
