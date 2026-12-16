//! The item that was there before, renamed to make room though the disk answers an error: it is remembered, so that no
//! later item of the run takes its place, and said where it is.

use commander_core::REPORT_KEPT_RENAMED;

use super::*;
use crate::disk_copier::io_error;
use crate::executor::copy::{Placed, rename_existing};
use crate::executor::test_run::with_run_renaming;
use crate::executor::walk::Itself;
use crate::test_sandbox::test_sandbox;

const MINE: &str = "dst/a.txt";
const ROOM: &str = "dst/a (2).txt";

fn rename_it() -> ScriptedReply {
    ScriptedReply::key(AnswerKey::RenameExisting)
}

/// The existing `a.txt` is at `at`, and the copy did not take its place.
fn made_room(disk: &Disk, at: &str) -> ReportLine {
    let at = TextArg::Path(disk.path(at).to_string_lossy().into_owned());
    failed(said(REPORT_KEPT_RENAMED, Path::new("a.txt")).with("kept", at))
}

fn broke(name: &str) -> Text {
    io_error(&Errno::IO.into()).text(name)
}

/// Each disk, its first rename done and answered with an error.
fn doubles() -> [Plain; 4] {
    [
        Plain::fat().failing_once_done(1, Errno::IO),
        Plain::hfs().failing_once_done(1, Errno::IO),
        Plain::as_the_mac().failing_once_done(1, Errno::IO),
        Plain::as_the_mac().denying(1),
    ]
}

mod negative {
    use super::*;

    #[test]
    fn an_existing_file_renamed_by_a_call_that_answers_an_error_is_never_replaced_by_a_later_item() {
        for (same_volume, moves) in [(false, false), (true, false), (false, true), (true, true)] {
            for old in ["old", ""] {
                for plain in doubles() {
                    let files = [("a.txt", "new"), ("a (2).txt", "second"), (MINE, old)];
                    let disk = over(Disk { same_volume, ..disk(&files) }, plain).0;
                    let items = ["a.txt", "a (2).txt"];
                    let operation = if moves { disk.moving(&items) } else { disk.copy(&items) };

                    let ran = disk.run(&operation, &answers(&[rename_it(), replace_all()]), well());

                    let exists = failed(said(REPORT_FAILED_EXISTS, Path::new("a (2).txt")));
                    let lines = [made_room(&disk, ROOM), failed(broke("a.txt")), exists];
                    assert_eq!(ran.report().lines, lines, "{same_volume} {moves} {old:?}");
                    assert_eq!(ran.report().items_done, 0);
                    assert_eq!(disk.files(), ["a (2).txt=second", "a.txt=new", &format!("{ROOM}={old}")]);
                }
            }
        }
    }

    #[test]
    fn a_list_that_made_room_by_a_call_that_answers_an_error_says_where_the_old_one_is() {
        for plain in doubles() {
            let disk = over(disk(&[("dst/l", "old")]), plain).0;

            let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(vec![rename_it()]), well());

            let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
            let at = TextArg::Path(disk.path("dst/l (2)").to_string_lossy().into_owned());
            let line = failed(said(REPORT_KEPT_RENAMED, Path::new("l")).with("kept", at));
            assert_eq!((reason, report.lines), (broke("l"), vec![line]));
            assert_eq!(disk.files(), ["dst/l (2)=old"]);
        }
    }

    #[test]
    fn an_existing_file_nobody_can_look_for_is_said_at_both_names() {
        for is_done in [false, true] {
            let disk = disk(&[("a.txt", "new"), (MINE, "old")]);
            let dst = disk.path("dst");
            let plain = Plain::as_the_mac();
            let plain = if is_done { plain.denying(1) } else { plain.failing(1, Errno::IO) };
            let disk = over(Disk { same_volume: true, ..disk }, plain.after(1, move || set_mode(&dst, 0o000))).0;

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[rename_it()]), well());

            set_mode(&disk.path("dst"), 0o755);
            let lines = [left_either(&disk, "a.txt", (MINE, ROOM)), failed(broke("a.txt"))];
            assert_eq!(ran.report().lines, lines, "{is_done}");
            assert_eq!(disk.files(), ["a.txt=new".to_owned(), format!("{}=old", if is_done { ROOM } else { MINE })]);
        }
    }

    #[test]
    fn a_run_that_made_room_never_ends_refused_and_one_that_did_not_may() {
        let failing: fn() -> Plain = || Plain::as_the_mac().failing(1, Errno::IO);
        for (plain, is_changed) in [(failing, false), (|| Plain::as_the_mac().denying(1), true)] {
            let sandbox = test_sandbox();
            let (from, to) = (sandbox.path("home/a.txt"), sandbox.path("home/b.txt"));
            let answered = Itself::at(&from).unwrap().identity();
            let mut placed = Placed::new();

            let (lines, has_changed) =
                with_run_renaming(&sandbox, &Renames::Plain(Arc::new(plain())), Vec::new(), |run| {
                    assert!(rename_existing(run, &mut placed, (&from, answered), &to).is_err());
                    (run.report.lines.len(), run.has_changed)
                });

            assert_eq!((lines, has_changed, placed.len()), (usize::from(is_changed), is_changed, lines));
        }
    }
}
