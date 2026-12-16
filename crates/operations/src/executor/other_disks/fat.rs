//! Whole runs on a disk that has neither the exclusive rename nor the swap (`Plain::fat()`): each item gets its name
//! by an empty file of ours, and one that stays is said.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Mutex;

use commander_core::{
    CopyOptions, Destination, FieldAnswer, FieldValue, OPERATION_STOPPED, REPORT_LEFT_EMPTY, core_text, name_field,
};

use super::*;
use crate::deletion::plain::Call::{Case, Empty, Exclusive, Onto};
use crate::disk_copier::io_error;
use crate::executor::copy::{OldItem, Placed, put_away};
use crate::executor::test_run::{with_run, with_run_renaming};
use crate::executor::walk::Itself;
use crate::test_sandbox::test_sandbox;

fn key(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::key(answer)
}

/// The new name answered.
fn name(value: &str) -> ScriptedReply {
    let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(value.to_owned()) }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

/// `a.txt` gets another name in its folder.
fn renaming(disk: &Disk, item: &str) -> Operation {
    let to = Destination::As { folder: disk.at(""), name: item.into() };
    Operation::Move { items: vec![disk.at(item)], to, options: CopyOptions::default() }
}

/// An empty file `name` of ours was left.
fn left(name: &str) -> ReportLine {
    failed(said(REPORT_LEFT_EMPTY, Path::new(name)))
}

/// `name` failed as the disk did.
fn broke(name: &str) -> Text {
    io_error(&Errno::IO.into()).text(name)
}

mod negative {
    use super::*;

    /// The first plain rename fails, and the empty file stays.
    fn leaving() -> Plain {
        Plain::fat().failing(1, Errno::IO).no_removal()
    }

    #[test]
    fn an_empty_file_that_was_left_has_its_line_and_is_never_asked_about() {
        for (same_volume, moves) in [(false, false), (true, false), (false, true), (true, true)] {
            let (disk, plain) = over(Disk { same_volume, ..disk(&[("a.txt", "new")]) }, leaving());
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
            // A Retry would be answered.
            let questions = answers(&[key(AnswerKey::Retry), key(AnswerKey::Skip)]);

            let ran = disk.run(&operation, &questions, well());

            assert_eq!(ran.report().lines, [left("a.txt"), failed(broke("a.txt"))], "{same_volume} {moves}");
            assert_eq!((ran.report().items_done, questions.questions().len()), (0, 1));
            assert_eq!(plain.calls(), [Exclusive, Empty, Onto]);
            assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt="]);
        }
    }

    #[test]
    fn an_empty_file_left_by_the_name_for_the_existing_one_has_its_line_and_is_never_asked_about() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let files = [("a.txt", "new"), ("dst/a.txt", "old")];
            let disk = over(Disk { same_volume, ..disk(&files) }, leaving()).0;
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
            let questions = answers(&[key(AnswerKey::RenameExisting), key(AnswerKey::Retry)]);

            let ran = disk.run(&operation, &questions, well());

            assert_eq!(ran.report().lines, [left("a (2).txt"), failed(broke("a.txt"))], "{same_volume} {moves}");
            assert_eq!((ran.report().items_done, questions.questions().len()), (0, 2));
            assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=", "dst/a.txt=old"]);
        }
        let disk = over(disk(&[("dst/l", "old")]), leaving()).0;

        let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(vec![key(AnswerKey::RenameExisting)]), well());

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!((reason, report.lines), (broke("l"), vec![left("l (2)")]));
        assert_eq!(disk.files(), ["dst/l (2)=", "dst/l=old"]);
    }

    #[test]
    fn an_empty_file_left_by_a_rename_or_a_saved_list_has_its_line() {
        let disk_of = |files: &[(&str, &str)]| over(disk(files), leaving()).0;
        let renamed = disk_of(&[("a.txt", "new")]);
        let questions = ScriptedQuestions::new(vec![name("b.txt"), name("c.txt")]);

        let ran = renamed.run(&renaming(&renamed, "a.txt"), &questions, well());

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!((reason, report.lines), (broke("a.txt"), vec![left("b.txt")]));
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(renamed.files(), ["a.txt=new", "b.txt="]);

        let saved = disk_of(&[]);
        let ran = saved.run(&list(&saved, &["x"]), &ScriptedQuestions::new(Vec::new()), well());

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!((reason, report.lines), (broke("l"), vec![left("l")]));
        assert_eq!(saved.files(), ["dst/l="]);
    }

    #[test]
    fn an_empty_file_left_by_the_name_for_an_old_one_has_its_line() {
        let sandbox = test_sandbox();
        let (target, hidden) = (sandbox.path("home/docs/b.txt"), sandbox.path("home/docs/.b.txt.ccpart-1-1"));
        fs::write(&hidden, "old").unwrap();
        let old = OldItem::swapped(&hidden, &target, &Itself::at(&hidden).unwrap(), None);
        let renames = Renames::Plain(Arc::new(leaving()));

        let (lines, has_changed) = with_run_renaming(&sandbox, &renames, Vec::new(), |run| {
            put_away(run, &mut Placed::new(), &old, false);
            (run.report.lines.clone(), run.has_changed)
        });

        assert_eq!(lines, [left("b (2).txt"), old_kept(&target, &hidden)]);
        assert!(has_changed);
        assert_eq!(fs::read_to_string(&hidden).unwrap(), "old");
    }

    #[test]
    fn an_empty_file_that_was_left_is_never_replaced_by_a_later_item() {
        for same_volume in [false, true] {
            let other = format!("sub/{OTHER}");
            let disk = Disk { same_volume, ..disk(&[(ONE, "first"), (&other, "second")]) };
            let disk = over(disk, leaving()).0;

            let ran = disk.run(&disk.moving(&[ONE, &other]), &answers(&[replace_all()]), well());

            let exists = failed(said(REPORT_FAILED_EXISTS, Path::new(OTHER)));
            assert_eq!(ran.report().lines, [left(ONE), failed(broke(ONE)), exists], "{same_volume}");
            assert_eq!(disk.files().len(), 3);
        }
    }

    #[test]
    fn a_run_that_left_an_empty_file_never_ends_refused() {
        let sandbox = test_sandbox();
        let refused = with_run(&sandbox, Vec::new(), |run| {
            run.left_empty(&sandbox.path("home/x"));
            run.refused(core_text(REPORT_LEFT_EMPTY), Path::new("/x"))
        });
        assert!(matches!(refused, OperationError::Failed { .. }), "{refused:?}");

        // The next item finds a link in place of the destination, where the reach refuses.
        let disk = disk(&[("a.txt", "new"), ("b.txt", "new"), ("elsewhere/x", "x")]);
        let aside = renamed(&disk, "dst", "aside");
        let (dst, elsewhere) = (disk.path("dst"), disk.path("elsewhere"));
        let linked = move || {
            aside();
            symlink(&elsewhere, &dst).unwrap();
        };
        let disk = over(disk, leaving().after(3, linked)).0;

        let ran = disk.run(&disk.copy(&["a.txt", "b.txt"]), &answers(&[]), well());

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
        assert!(report.lines.contains(&left("a.txt")), "{:?}", report.lines);
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_about() {
        // Right before the exclusive rename, before our empty file is made, and right after it.
        for (when, nth) in [("before", 1), ("before", 2), ("after", 2)] {
            let came = |disk: &Disk, at: &str| {
                let target = disk.path(at);
                let write = move || fs::write(&target, "his").unwrap();
                if when == "before" { Plain::fat().before(nth, write) } else { Plain::fat().after(nth, write) }
            };
            for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
                let disk = Disk { same_volume, ..disk(&[("a.txt", "new")]) };
                let plain = came(&disk, "dst/a.txt");
                let disk = over(disk, plain).0;
                let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
                let questions = answers(&[key(AnswerKey::KeepBoth)]);

                let ran = disk.run(&operation, &questions, well());

                assert_eq!((ran.report().items_done, questions.questions().len()), (1, 2), "{when} {nth}");
                let files = disk.files();
                assert!(files.ends_with(&["dst/a (2).txt=new".to_owned(), "dst/a.txt=his".to_owned()]), "{files:?}");
                assert_eq!(files.len(), if moves { 2 } else { 3 });
            }
            let renamed = disk(&[("a.txt", "new")]);
            let plain = came(&renamed, "b.txt");
            let renamed = over(renamed, plain).0;
            let questions = ScriptedQuestions::new(vec![name("b.txt"), name("c.txt")]);

            let ran = renamed.run(&renaming(&renamed, "a.txt"), &questions, well());

            assert_eq!(ran.report().land_on.as_deref(), Some(OsStr::new("c.txt")));
            assert_eq!(renamed.files(), ["b.txt=his", "c.txt=new"]);

            let saved = disk(&[]);
            let plain = came(&saved, "dst/l");
            let saved = over(saved, plain).0;

            let ran = saved.run(&list(&saved, &["x"]), &ScriptedQuestions::new(Vec::new()), well());

            let Err(OperationError::Failed { reason, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
            assert_eq!(reason, said(REPORT_FAILED_EXISTS, Path::new("l")));
            assert_eq!(saved.files(), ["dst/l=his"]);
        }
    }

    /// `Plain::fat()` that keeps what is at `path` right before and right after each call.
    fn seeing(path: &Path) -> (Plain, Arc<Mutex<Vec<Option<String>>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mut plain = Plain::fat();
        for nth in 1..=20 {
            let look = |path: PathBuf, seen: Arc<Mutex<Vec<Option<String>>>>| {
                move || seen.lock().unwrap().push(fs::read_to_string(&path).ok())
            };
            plain = plain.before(nth, look(path.to_path_buf(), Arc::clone(&seen)));
            plain = plain.after(nth, look(path.to_path_buf(), Arc::clone(&seen)));
        }
        (plain, seen)
    }

    #[test]
    fn no_half_file_ever_has_a_real_name() {
        for operation in ["copy", "move", "move within", "rename", "list"] {
            let disk = Disk { same_volume: operation == "move within", ..disk(&[("a.txt", "new\n")]) };
            let at = ["dst/a.txt", "dst/l", "b.txt"][match operation {
                "list" => 1,
                "rename" => 2,
                _ => 0,
            }];
            let (plain, seen) = seeing(&disk.path(at));
            let (disk, plain) = over(disk, plain);

            let (operation, questions) = match operation {
                "copy" => (disk.copy(&["a.txt"]), answers(&[])),
                "rename" => (renaming(&disk, "a.txt"), ScriptedQuestions::new(vec![name("b.txt")])),
                "list" => (list(&disk, &["new"]), ScriptedQuestions::new(Vec::new())),
                _ => (disk.moving(&["a.txt"]), answers(&[])),
            };
            let ran = disk.run(&operation, &questions, well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()));
            assert_eq!(plain.calls(), [Exclusive, Empty, Onto]);
            let (nothing, empty, whole) = (None, Some(String::new()), Some("new\n".to_owned()));
            let expected = [nothing.clone(), nothing.clone(), nothing, empty.clone(), empty, whole];
            assert_eq!(*seen.lock().unwrap(), expected);
        }
    }

    #[test]
    fn a_copy_that_gets_no_name_leaves_nothing() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let (disk, plain) =
                over(Disk { same_volume, ..disk(&[("a.txt", "new")]) }, Plain::fat().failing(1, Errno::IO));
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };

            let ran = disk.run(&operation, &answers(&[key(AnswerKey::Skip)]), well());

            assert_eq!(ran.report().lines, [ReportLine { kind: LineKind::Skipped, text: broke("a.txt") }]);
            assert_eq!(plain.calls(), [Exclusive, Empty, Onto]);
            assert_eq!(disk.files(), ["a.txt=new"], "{same_volume} {moves}");
        }
        let disk = over(disk(&[]), Plain::fat().failing(1, Errno::IO)).0;

        let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(Vec::new()), well());

        assert!(matches!(ran.result, Err(OperationError::Failed { .. })), "{:?}", ran.result);
        assert_eq!(disk.files(), Vec::<String>::new());
    }

    #[test]
    fn a_retry_after_a_failed_name_is_done() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let disk = Disk { same_volume, ..disk(&[("a.txt", "new")]) };
            let disk = over(disk, Plain::fat().failing(1, Errno::IO)).0;
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
            let questions = answers(&[key(AnswerKey::Retry)]);

            let ran = disk.run(&operation, &questions, well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()));
            assert_eq!(questions.questions().len(), 2);
            assert!(disk.files().contains(&"dst/a.txt=new".to_owned()));
        }
    }
}

mod positive {
    use super::*;

    const TREE: [(&str, &str); 4] = [("t/a.txt", "a"), ("t/empty", ""), ("t/in/b.txt", "b"), ("c.txt", "c")];

    fn assert_done(ran: &Ran, items: u64) {
        assert_eq!((ran.report().items_done, ran.report().lines.clone()), (items, Vec::new()));
    }

    #[test]
    fn copies_a_tree() {
        let disk = disk(&TREE);
        symlink("a.txt", disk.path("t/l")).unwrap();
        let (disk, plain) = over(disk, Plain::fat());

        let ran = disk.run(&disk.copy(&["t", "c.txt"]), &answers(&[]), well());

        assert_done(&ran, 2);
        // Four files and a link; the folders are made under their names.
        assert_eq!(plain.calls(), [Exclusive, Empty, Onto].repeat(5));
        let files = disk.files();
        let copied: Vec<_> = files.iter().filter_map(|file| file.strip_prefix("dst/")).collect();
        assert_eq!(copied, ["c.txt=c", "t/a.txt=a", "t/empty=", "t/in/b.txt=b", "t/l=a"]);
        assert_eq!(files.len(), 10);
        assert_eq!(fs::read_link(disk.path("dst/t/l")).unwrap(), Path::new("a.txt"));
    }

    #[test]
    fn copies_an_empty_file() {
        let disk = disk(&[("a.txt", "")]);
        date(&disk, "a.txt", 1000);
        let disk = over(disk, Plain::fat()).0;

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[]), well());

        assert_done(&ran, 1);
        let now = fs::metadata(disk.path("dst/a.txt")).unwrap();
        assert_eq!((now.len(), now.modified().unwrap()), (0, SystemTime::UNIX_EPOCH + Duration::from_secs(1000)));
    }

    #[test]
    fn moves_a_tree_from_another_volume() {
        let disk = over(disk(&TREE), Plain::fat()).0;

        let ran = disk.run(&disk.moving(&["t", "c.txt"]), &answers(&[]), well());

        assert_done(&ran, 2);
        assert_eq!(disk.files(), ["dst/c.txt=c", "dst/t/a.txt=a", "dst/t/empty=", "dst/t/in/b.txt=b"]);
        assert!(!disk.path("t").exists());
    }

    #[test]
    fn moves_within_the_volume() {
        let disk = Disk { same_volume: true, ..disk(&[("t/a.txt", "a"), ("c.txt", "c"), ("empty", "")]) };
        let (disk, plain) = over(disk, Plain::fat());

        let ran = disk.run(&disk.moving(&["t", "c.txt", "empty"]), &answers(&[]), well());

        assert_done(&ran, 3);
        let file = [Exclusive, Empty, Onto];
        assert_eq!(plain.calls(), [&[Exclusive, Onto], &file[..], &file[..]].concat());
        assert_eq!(disk.files(), ["dst/c.txt=c", "dst/empty=", "dst/t/a.txt=a"]);
    }

    #[test]
    fn renames() {
        for (item, files) in [("a.txt", ["b=a", "t/in=t"]), ("t", ["a.txt=a", "b/in=t"])] {
            let disk = over(disk(&[("a.txt", "a"), ("t/in", "t")]), Plain::fat()).0;

            let ran = disk.run(&renaming(&disk, item), &ScriptedQuestions::new(vec![name("b")]), well());

            assert_done(&ran, 1);
            assert_eq!(disk.files(), files);
        }
        let (disk, plain) = over(disk(&[("a.txt", "a")]), Plain::fat());

        let ran = disk.run(&renaming(&disk, "a.txt"), &ScriptedQuestions::new(vec![name("A.txt")]), well());

        assert_done(&ran, 1);
        assert_eq!(plain.calls(), [Exclusive, Case]);
        assert_eq!(disk.files(), ["A.txt=a"]);
    }

    #[test]
    fn keeps_both() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let files = [("a.txt", "new"), ("dst/a.txt", "old")];
            let disk = over(Disk { same_volume, ..disk(&files) }, Plain::fat()).0;
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };

            let ran = disk.run(&operation, &answers(&[key(AnswerKey::KeepBoth)]), well());

            assert_done(&ran, 1);
            assert!(disk.files().ends_with(&["dst/a (2).txt=new".to_owned(), "dst/a.txt=old".to_owned()]));
        }
        let disk = over(disk(&[("a.txt", "new"), ("dst/a.txt", "old")]), Plain::fat()).0;

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[key(AnswerKey::RenameExisting)]), well());

        assert_done(&ran, 1);
        assert!(disk.files().ends_with(&["dst/a (2).txt=old".to_owned(), "dst/a.txt=new".to_owned()]));
    }

    #[test]
    fn saves_a_list() {
        for (lines, text) in [(&["x", "y"][..], "x\ny\n"), (&[], "")] {
            let disk = over(disk(&[]), Plain::fat()).0;

            let ran = disk.run(&list(&disk, lines), &ScriptedQuestions::new(Vec::new()), well());

            assert_done(&ran, 1);
            assert_eq!(disk.files(), [format!("dst/l={text}")]);
        }
    }
}
