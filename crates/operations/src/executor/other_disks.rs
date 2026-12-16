//! Whole runs on a disk that is not the Mac's own (`Renames::Plain`), and what another program does right beside a
//! rename: an item is looked at again after each rename of ours, and only what is surely the same one goes.

use std::fs::{self, File, FileTimes};
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, LineKind, Operation, OperationError, OperationReport, Question, Questions, REPORT_FAILED_CHANGED,
    REPORT_FAILED_EXISTS, REPORT_KEPT_ANOTHER, REPORT_KEPT_TEMPORARY, REPORT_LEFT_EITHER, REPORT_SKIPPED_CHANGED,
    Reply, ReportLine, Text, TextArg, Unanswered,
};
use commander_testing::{ScriptedQuestions, ScriptedReply};
use rustix::fs::{XattrFlags, setxattr};
use rustix::io::Errno;

use super::said;
use super::test_disk::{Disk, Ran, answers, at, disk, failed, old_kept, renamed, replace, replace_all, source_kept};
use crate::deletion::Renames;
use crate::deletion::plain::Plain;
use crate::system::watched::{broken, well};

mod deleted;
mod existing;
mod fat;
mod kept;
mod mounted;
mod ntfs;
mod replace;
mod sidecars;
mod went;

/// `disk`, its renames done as `plain` says.
fn over(disk: Disk, plain: Plain) -> (Disk, Arc<Plain>) {
    let plain = Arc::new(plain);
    (disk.renaming(Renames::Plain(Arc::clone(&plain))), plain)
}

fn another_inode(disk: Disk) -> Disk {
    over(disk, Plain::another_inode()).0
}

/// The date of the file `path` is `secs`.
fn date(disk: &Disk, path: &str, secs: u64) {
    let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    File::options().write(true).open(disk.path(path)).unwrap().set_times(date).unwrap();
}

/// Writes `lines` as `dst/l`.
fn list(disk: &Disk, lines: &[&str]) -> Operation {
    let lines = lines.iter().map(|line| (*line).to_owned()).collect();
    Operation::WriteText { parent: disk.at("dst"), name: "l".to_owned(), lines }
}

/// One name in two Unicode forms: the plan sees no clash.
const ONE: &str = "\u{439}";
const OTHER: &str = "\u{438}\u{306}";

mod negative {
    use super::*;

    /// The empty `ONE` is moved within the volume, over the old files there, then another file of its name comes.
    fn a_later_one_comes(old: &[(&str, &str)]) {
        let (one, other) = (ONE, format!("sub/{OTHER}"));
        let disk = disk(&[("o", "o"), (one, ""), (&other, "second"), ("dst/o", "old")]);
        for (path, text) in old {
            disk.write(path, text);
        }
        let disk = another_inode(Disk { same_volume: true, ..disk });

        let ran = disk.run(&disk.moving(&["o", one, &other]), &answers(&[replace_all()]), well());

        assert_eq!(ran.report().lines, [failed(said(REPORT_FAILED_EXISTS, Path::new(OTHER)))]);
        assert_eq!(ran.report().items_done, 2);
        assert_eq!(disk.files(), ["dst/o=o".to_owned(), format!("dst/{one}="), format!("{other}=second")]);
    }

    #[test]
    fn an_empty_file_this_run_moved_is_never_replaced_by_a_later_item() {
        a_later_one_comes(&[]);
    }

    #[test]
    fn an_empty_file_this_run_swapped_in_is_never_replaced_by_a_later_item() {
        a_later_one_comes(&[(&format!("dst/{ONE}"), "old")]);
    }

    #[test]
    fn a_file_put_in_place_of_an_empty_copy_keeps_the_source() {
        let disk = disk(&[("a.txt", ""), ("his", "")]);
        date(&disk, "a.txt", 1000);
        date(&disk, "his", 2000);
        let his = renamed(&disk, "his", "dst/a.txt");
        let (disk, plain) = over(disk, Plain::another_inode().after(1, his));

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[]), well());

        assert_eq!(plain.calls().len(), 1);
        // Its other date is said too.
        assert_eq!(ran.report().lines.last(), Some(&source_kept("a.txt")));
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["a.txt=", "dst/a.txt="]);
    }

    #[test]
    fn a_file_put_at_the_hidden_name_is_never_renamed_and_keeps_the_source_and_the_old_one() {
        for old in [None, Some("old")] {
            // As large as the copy, so that its place alone tells it.
            let disk = disk(&[("a.txt", "new"), ("his", "his")]);
            if let Some(old) = old {
                disk.write("dst/a.txt", old);
            }
            let his = renamed(&disk, "his", "dst/.a.txt.ccpart-1-1");
            let replies = if old.is_some() { vec![replace()] } else { Vec::new() };

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&replies), at("plain dst/.a.txt.ccpart-1-1", his));

            assert_eq!(ran.report().items_done, 0);
            let another = another_kept("a.txt", &disk.path("dst/.a.txt.ccpart-1-1"));
            assert_eq!(ran.report().lines, [another, failed(changed("a.txt"))]);
            let files = disk.files();
            assert!(files.contains(&"a.txt=new".to_owned()), "{files:?}");
            assert!(files.contains(&"dst/.a.txt.ccpart-1-1=his".to_owned()), "{files:?}");
            assert_eq!(files.contains(&"dst/a.txt=old".to_owned()), old.is_some(), "{files:?}");
        }
    }

    /// `his` comes to the name `to` right before the swap with the file that the user answered about, which goes by
    /// that.
    fn swapped_with_his(disk: Disk, to: &str) -> Disk {
        let his = renamed(&disk, "his", to);
        over(disk, Plain::as_the_mac().before(1, his)).0
    }

    #[test]
    fn a_file_put_at_the_name_right_before_the_swap_is_never_removed_by_a_copy() {
        let disk = disk(&[("a.txt", "new"), ("his", "his"), ("dst/a.txt", "old")]);
        let disk = swapped_with_his(disk, "dst/a.txt");

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &disk.path("dst/a (2).txt"))]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=his", "dst/a.txt=new"]);
    }

    #[test]
    fn a_file_put_at_the_name_right_before_the_swap_is_never_removed_by_a_move_within_a_volume() {
        let disk = disk(&[("a.txt", "new"), ("his", "his"), ("dst/a.txt", "old")]);
        let disk = swapped_with_his(Disk { same_volume: true, ..disk }, "dst/a.txt");

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &disk.path("a.txt"))]);
        assert_eq!(disk.files(), ["a.txt=his", "dst/a.txt=new"]);
    }

    #[test]
    fn a_file_put_at_the_name_right_before_the_swap_is_never_removed_by_a_saved_list() {
        let disk = disk(&[("his", "his"), ("dst/l", "old")]);
        let disk = swapped_with_his(disk, "dst/l");

        let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(vec![replace()]), well());

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/l"), &disk.path("dst/l (2)"))]);
        assert_eq!(disk.files(), ["dst/l (2)=his", "dst/l=x\n"]);
    }

    #[test]
    fn an_old_file_written_to_right_before_the_swap_is_never_removed() {
        for same_volume in [false, true] {
            // As long as before: its date alone tells it.
            let disk = Disk { same_volume, ..disk(&[("a.txt", "new"), ("dst/a.txt", "old")]) };
            date(&disk, "dst/a.txt", 1000);
            let target = disk.path("dst/a.txt");
            let write = move || fs::write(&target, "his").unwrap();
            let disk = over(disk, Plain::as_the_mac().before(1, write)).0;

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[replace()]), well());

            assert_eq!(ran.report().lines.len(), 1, "{:?}", ran.report().lines);
            let kept = if same_volume { "a.txt=his" } else { "dst/a (2).txt=his" };
            assert_eq!(disk.files(), [kept, "dst/a.txt=new"]);
        }
    }

    #[test]
    fn an_empty_locked_old_file_that_is_kept_is_locked_again() {
        let disk = another_inode(disk(&[("a.txt", "new"), ("dst/a.txt", "")]));
        let set = |path: &Path, flags| {
            commander_macos::set_flags(File::open(path).unwrap().as_fd(), flags).unwrap();
        };
        set(&disk.path("dst/a.txt"), commander_macos::UF_IMMUTABLE);

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace(), replace()]), broken("full dst"));

        let kept = disk.path("dst/a (2).txt");
        let flags = fs::symlink_metadata(&kept).unwrap().st_flags();
        set(&kept, 0);
        assert!(commander_macos::is_locked(flags));
        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &kept)]);
    }

    #[test]
    fn the_lock_of_an_old_file_is_never_set_on_another_one() {
        let disk = disk(&[("a.txt", "new"), ("his", "his"), ("dst/a.txt", "old")]);
        commander_macos::set_flags(File::open(disk.path("dst/a.txt")).unwrap().as_fd(), commander_macos::UF_IMMUTABLE)
            .unwrap();
        let disk = swapped_with_his(disk, "dst/a.txt");

        disk.run(&disk.copy(&["a.txt"]), &answers(&[replace(), replace()]), well());

        assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=his", "dst/a.txt=new"]);
        let flags = fs::symlink_metadata(disk.path("dst/a (2).txt")).unwrap().st_flags();
        assert!(!commander_macos::is_locked(flags));
    }
}

/// Answers by script; at the question `nth`, from 0, another program acts first.
struct Meanwhile<A: Fn()> {
    script: ScriptedQuestions,
    nth: usize,
    act: A,
}

impl<A: Fn() + Send + Sync> Questions for Meanwhile<A> {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        if self.script.questions().len() == self.nth {
            (self.act)();
        }
        self.script.ask(question)
    }
}

/// Answers by script; before every answer another program acts.
struct EachTime<A: Fn()> {
    script: ScriptedQuestions,
    act: A,
}

impl<A: Fn() + Send + Sync> Questions for EachTime<A> {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        (self.act)();
        self.script.ask(question)
    }
}

/// The old item `name` is at one of `places`, and nobody knows at which.
fn left_either(disk: &Disk, name: &str, (one, other): (&str, &str)) -> ReportLine {
    let at = |path: &str| TextArg::Path(disk.path(path).to_string_lossy().into_owned());
    failed(said(REPORT_LEFT_EITHER, Path::new(name)).with("one", at(one)).with("other", at(other)))
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn changed(name: &str) -> Text {
    said(REPORT_FAILED_CHANGED, Path::new(name))
}

fn skipped(name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Skipped, text: said(REPORT_SKIPPED_CHANGED, Path::new(name)) }
}

/// Another program's file was left at the hidden name of the copy `name`.
fn another_kept(name: &str, at: &Path) -> ReportLine {
    let at = TextArg::Path(at.to_string_lossy().into_owned());
    failed(said(REPORT_KEPT_ANOTHER, Path::new(name)).with("kept", at))
}

fn set_lock(path: &Path, flags: u32) {
    commander_macos::set_flags(File::open(path).unwrap().as_fd(), flags).unwrap();
}

fn is_locked(path: &Path) -> bool {
    commander_macos::is_locked(fs::symlink_metadata(path).unwrap().st_flags())
}

/// Nothing is removed on the word of an old look.
mod beside_another_program {
    use super::*;

    const HIDDEN: &str = "dst/.a.txt.ccpart-1-1";

    #[test]
    fn an_old_file_stays_when_the_new_one_left_its_place_after_the_swap() {
        for (from, to, left) in [
            ("dst/a.txt", "dst/away", ["a.txt=old", "dst/away=new", "his=his"]),
            ("his", "dst/a.txt", ["a.txt=old", "dst/a.txt=his", ""]),
        ] {
            let disk = disk(&[("a.txt", "new"), ("his", "his"), ("dst/a.txt", "old")]);
            let act = renamed(&disk, from, to);
            let disk = over(Disk { same_volume: true, ..disk }, Plain::as_the_mac().after(1, act)).0;

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[replace()]), well());

            let old = old_kept(&disk.path("dst/a.txt"), &disk.path("a.txt"));
            assert_eq!(ran.report().lines, [old, failed(changed("a.txt"))]);
            assert_eq!(ran.report().items_done, 0);
            assert_eq!(disk.files(), left.into_iter().filter(|file| !file.is_empty()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn what_came_to_the_place_of_a_source_while_the_question_waits_is_never_moved() {
        for answer in [AnswerKey::Replace, AnswerKey::KeepBoth] {
            for his in ["his", "folder"] {
                let disk = disk(&[("a.txt", "new"), ("his", "his"), ("folder/x", "x"), ("dst/a.txt", "old")]);
                let disk = Disk { same_volume: true, ..disk };
                let (away, come) = (renamed(&disk, "a.txt", "away"), renamed(&disk, his, "a.txt"));
                let act = || {
                    away();
                    come();
                };
                let questions = Meanwhile { script: answers(&[ScriptedReply::key(answer)]), nth: 1, act };

                let ran = disk.run(&disk.moving(&["a.txt"]), &questions, well());

                assert_eq!((ran.report().items_done, ran.report().lines.clone()), (0, vec![skipped("a.txt")]));
                let files = disk.files();
                let his = if his == "his" { "a.txt=his" } else { "a.txt/x=x" };
                assert!(files.contains(&his.to_owned()) && files.contains(&"away=new".to_owned()), "{files:?}");
                assert_eq!(files.iter().filter(|file| file.starts_with("dst/")).collect::<Vec<_>>(), ["dst/a.txt=old"]);
            }
        }
    }

    #[test]
    fn what_came_to_the_name_while_the_question_waits_is_never_renamed_to_make_room() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let disk = Disk { same_volume, ..disk(&[("a.txt", "new"), ("his", "his"), ("dst/a.txt", "old")]) };
            let replies = [ScriptedReply::key(AnswerKey::RenameExisting), ScriptedReply::key(AnswerKey::Skip)];
            let questions = Meanwhile { script: answers(&replies), nth: 1, act: renamed(&disk, "his", "dst/a.txt") };
            let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };

            let ran = disk.run(&operation, &questions, well());

            assert_eq!((ran.report().items_done, questions.script.questions().len()), (0, 3));
            assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=his"]);
        }
        let disk = disk(&[("his", "his"), ("dst/l", "old")]);
        let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::RenameExisting)]);
        let questions = Meanwhile { script, nth: 0, act: renamed(&disk, "his", "dst/l") };

        let ran = disk.run(&list(&disk, &["x"]), &questions, well());

        assert!(matches!(ran.result, Err(OperationError::Failed { .. })), "{:?}", ran.result);
        assert_eq!(disk.files(), ["dst/l=his"]);
    }

    /// `his` comes to the hidden name while the question about `came`, at `dst/a.txt`, waits for `reply`.
    fn hidden_while_asked(moves: bool, reply: ScriptedReply) -> (Disk, Result<OperationReport, OperationError>) {
        let disk = disk(&[("a.txt", "new"), ("his", "his")]);
        let target = disk.path("dst/a.txt");
        let came = move || fs::write(&target, "came").unwrap();
        let disk = over(disk, Plain::as_the_mac().before(1, came)).0;
        let questions = Meanwhile { script: answers(&[reply]), nth: 1, act: renamed(&disk, "his", HIDDEN) };
        let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
        let ran = disk.run(&operation, &questions, well());
        (disk, ran.result)
    }

    #[test]
    fn another_file_at_the_hidden_name_is_neither_removed_nor_renamed_whatever_is_answered() {
        for moves in [false, true] {
            for answer in [AnswerKey::Skip, AnswerKey::Replace, AnswerKey::KeepBoth] {
                let (disk, result) = hidden_while_asked(moves, ScriptedReply::key(answer));

                let report = result.unwrap();
                let lines = &report.lines;
                assert!(lines.contains(&another_kept("a.txt", &disk.path(HIDDEN))), "{lines:?}");
                assert_eq!(lines.contains(&failed(changed("a.txt"))), answer != AnswerKey::Skip, "{lines:?}");
                assert_eq!(report.items_done, 0);
                assert_eq!(disk.files(), ["a.txt=new", "dst/.a.txt.ccpart-1-1=his", "dst/a.txt=came"]);
            }
            let (disk, result) = hidden_while_asked(moves, ScriptedReply::Unanswered(Unanswered::Cancelled));

            let Err(OperationError::Cancelled { report }) = result else { unreachable!("{result:?}") };
            assert_eq!(report.lines, [another_kept("a.txt", &disk.path(HIDDEN))]);
            assert_eq!(disk.files(), ["a.txt=new", "dst/.a.txt.ccpart-1-1=his", "dst/a.txt=came"]);
        }
    }

    #[test]
    fn a_retry_never_removes_another_file_at_the_hidden_name() {
        let disk = disk(&[("a.txt", "new"), ("his", "his")]);
        let his = renamed(&disk, "his", HIDDEN);
        let once = Box::new(move |what: &str| {
            let is_first = what == "plain dst/.a.txt.ccpart-1-1";
            is_first.then(&his).map(|()| Errno::IO)
        });

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[ScriptedReply::key(AnswerKey::Retry)]), once);

        assert_eq!(ran.report().lines, [another_kept("a.txt", &disk.path(HIDDEN))]);
        assert_eq!(ran.report().items_done, 1);
        assert_eq!(disk.files(), ["dst/.a.txt.ccpart-1-1=his", "dst/a.txt=new"]);
    }

    #[test]
    fn a_hidden_file_that_somebody_wrote_to_stays_and_is_said() {
        let disk = disk(&[("a.txt", "new")]);
        let target = disk.path("dst/a.txt");
        let came = move || fs::write(&target, "came").unwrap();
        let disk = over(disk, Plain::as_the_mac().before(1, came)).0;
        let hidden = disk.path(HIDDEN);
        let act = || fs::write(&hidden, "longer").unwrap();
        let questions = Meanwhile { script: answers(&[ScriptedReply::key(AnswerKey::Skip)]), nth: 1, act };

        let ran = disk.run(&disk.copy(&["a.txt"]), &questions, well());

        let at = TextArg::Path(hidden.to_string_lossy().into_owned());
        let kept = failed(said(REPORT_KEPT_TEMPORARY, Path::new("a.txt")).with("kept", at));
        assert!(ran.report().lines.contains(&kept), "{:?}", ran.report().lines);
        assert_eq!(disk.files(), ["a.txt=new", "dst/.a.txt.ccpart-1-1=longer", "dst/a.txt=came"]);
    }

    #[test]
    fn a_file_whose_rename_answers_an_error_is_never_replaced_by_a_later_item() {
        for same_volume in [false, true] {
            let other = format!("sub/{OTHER}");
            let disk = Disk { same_volume, ..disk(&[(ONE, "first"), (&other, "second")]) };
            let disk = over(disk, Plain::as_the_mac().denying(1)).0;

            let questions = answers(&[ScriptedReply::key(AnswerKey::Skip), replace()]);
            let ran = disk.run(&disk.moving(&[ONE, &other]), &questions, well());

            assert_eq!(ran.report().lines.last(), Some(&failed(said(REPORT_FAILED_EXISTS, Path::new(OTHER)))));
            let files = disk.files();
            assert!(files.contains(&format!("dst/{ONE}=first")) && files.contains(&format!("{other}=second")));
        }
    }

    #[test]
    fn another_file_that_took_the_name_gets_no_lock_of_the_source() {
        let disk = disk(&[("a.txt", "new"), ("his", "his")]);
        set_lock(&disk.path("a.txt"), commander_macos::UF_IMMUTABLE);
        let his = renamed(&disk, "his", "dst/a.txt");
        let disk = over(disk, Plain::as_the_mac().after(1, his)).0;

        disk.run(&disk.copy(&["a.txt"]), &answers(&[]), well());

        let locked = is_locked(&disk.path("dst/a.txt"));
        set_lock(&disk.path("a.txt"), 0);
        set_lock(&disk.path("dst/a.txt"), 0);
        assert!(!locked);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=his"]);
    }

    #[test]
    fn a_hidden_file_that_cannot_be_looked_at_is_said() {
        let disk = disk(&[("a.txt", "new")]);
        let mode = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        let folder = disk.path("dst");
        let shut = Box::new(move |_: &str| {
            mode(&folder, 0o000);
            Some(Errno::IO)
        });

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[ScriptedReply::key(AnswerKey::Skip)]), shut);

        mode(&disk.path("dst"), 0o755);
        let at = TextArg::Path(disk.path(HIDDEN).to_string_lossy().into_owned());
        let kept = failed(said(REPORT_KEPT_TEMPORARY, Path::new("a.txt")).with("kept", at));
        assert!(ran.report().lines.contains(&kept), "{:?}", ran.report().lines);
    }

    #[test]
    fn a_swap_that_was_done_and_answers_an_error_keeps_both_files() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            for locked in [false, true] {
                let disk = Disk { same_volume, ..disk(&[("a.txt", "new"), ("dst/a.txt", "old")]) };
                set_lock(&disk.path("dst/a.txt"), if locked { commander_macos::UF_IMMUTABLE } else { 0 });
                let disk = over(disk, Plain::as_the_mac().denying(1)).0;
                let operation = if moves { disk.moving(&["a.txt"]) } else { disk.copy(&["a.txt"]) };
                let replies = if locked { vec![replace(), replace()] } else { vec![replace()] };

                let ran = disk.run(&operation, &answers(&replies), well());

                let kept = if same_volume { "a.txt" } else { "dst/a (2).txt" };
                let locks = (is_locked(&disk.path(kept)), is_locked(&disk.path("dst/a.txt")));
                set_lock(&disk.path(kept), 0);
                set_lock(&disk.path("dst/a.txt"), 0);
                assert_eq!(locks, (locked, false), "{same_volume} {moves}");
                let lines = &ran.report().lines;
                assert_eq!((ran.report().items_done, lines.len()), (0, 2), "{lines:?}");
                assert_eq!(lines[0], old_kept(&disk.path("dst/a.txt"), &disk.path(kept)));
                let files = if same_volume {
                    vec!["a.txt=old", "dst/a.txt=new"]
                } else {
                    vec!["a.txt=new", "dst/a (2).txt=old", "dst/a.txt=new"]
                };
                assert_eq!(disk.files(), files);
            }
        }
        let disk = over(disk(&[("dst/l", "old")]), Plain::as_the_mac().denying(1)).0;

        let ran = disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(vec![replace()]), well());

        let Err(OperationError::Failed { report, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(report.lines, [old_kept(&disk.path("dst/l"), &disk.path("dst/l (2)"))]);
        assert_eq!(disk.files(), ["dst/l (2)=old", "dst/l=x\n"]);
    }

    #[test]
    fn another_file_in_place_of_a_written_list_is_never_taken_for_it() {
        for old in [None, Some("old")] {
            let disk = disk(&[("his", "his")]);
            if let Some(old) = old {
                disk.write("dst/l", old);
            }
            let his = renamed(&disk, "his", "dst/.l.ccpart-1-1");
            let replies = if old.is_some() { vec![replace()] } else { Vec::new() };

            let ran =
                disk.run(&list(&disk, &["x"]), &ScriptedQuestions::new(replies), at("full dst/.l.ccpart-1-1", his));

            let Err(OperationError::Failed { report, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
            assert_eq!(report.lines, [another_kept("l", &disk.path("dst/.l.ccpart-1-1"))]);
            let left = [Some("dst/.l.ccpart-1-1=his"), old.map(|_| "dst/l=old")];
            assert_eq!(disk.files(), left.into_iter().flatten().collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_locked_old_file_written_to_right_before_the_swap_is_locked_again() {
        for same_volume in [false, true] {
            let disk = Disk { same_volume, ..disk(&[("a.txt", "new"), ("dst/a.txt", "old")]) };
            set_lock(&disk.path("dst/a.txt"), commander_macos::UF_IMMUTABLE);
            let target = disk.path("dst/a.txt");
            let write = move || fs::write(&target, "longer").unwrap();
            let disk = over(disk, Plain::as_the_mac().before(1, write)).0;

            disk.run(&disk.moving(&["a.txt"]), &answers(&[replace(), replace()]), well());

            let kept = disk.path(if same_volume { "a.txt" } else { "dst/a (2).txt" });
            let locked = is_locked(&kept);
            set_lock(&kept, 0);
            assert!(locked, "{same_volume}");
            assert_eq!(fs::read_to_string(&kept).unwrap(), "longer");
        }
    }

    #[test]
    fn an_old_file_goes_though_the_new_one_is_written_to_while_it_moves() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let target = disk.path("dst/a.txt");
        let write = move || fs::write(&target, "longer").unwrap();
        let disk = over(Disk { same_volume: true, ..disk }, Plain::as_the_mac().after(1, write)).0;

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()));
        assert_eq!(disk.files(), ["dst/a.txt=longer"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_empty_file_moved_to_another_volume_leaves_its_source() {
        let disk = another_inode(disk(&[("t/a.txt", ""), ("b.txt", "")]));

        let ran = disk.run(&disk.moving(&["t", "b.txt"]), &answers(&[]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, Vec::new()));
        assert_eq!(disk.files(), ["dst/b.txt=", "dst/t/a.txt="]);
    }

    #[test]
    fn an_empty_old_file_goes_once_the_new_one_is_settled() {
        let disk = another_inode(disk(&[("a.txt", "new"), ("dst/a.txt", "")]));

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()));
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new"]);
    }

    #[test]
    fn an_empty_file_replaces_an_empty_one() {
        for same_volume in [false, true] {
            let disk = Disk { same_volume, ..disk(&[("a.txt", ""), ("dst/a.txt", "")]) };
            date(&disk, "a.txt", 2000);
            date(&disk, "dst/a.txt", 1000);
            let disk = another_inode(disk);

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[replace()]), well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()), "{same_volume}");
            assert_eq!(disk.files(), ["dst/a.txt="]);
            let now = fs::metadata(disk.path("dst/a.txt")).unwrap().modified().unwrap();
            assert_eq!(now, SystemTime::UNIX_EPOCH + Duration::from_secs(2000));
        }
    }

    #[test]
    fn an_empty_saved_list_replaces_the_old_one() {
        for old in ["old", ""] {
            let disk = another_inode(disk(&[("dst/l", old)]));

            let ran = disk.run(&list(&disk, &[]), &ScriptedQuestions::new(vec![replace()]), well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()), "{old:?}");
            assert_eq!(disk.files(), ["dst/l="]);
        }
    }

    /// On the Mac's own disk nothing more stays than before: what only looks at a file changes its status alone.
    #[test]
    fn an_old_file_that_a_program_only_marked_goes() {
        for when in ["plain dst/.a.txt.ccpart-1-1", "full dst"] {
            let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
            let old = disk.path(if when == "full dst" { "dst/.a.txt.ccpart-1-1" } else { "dst/a.txt" });
            let mark = move || setxattr(&old, c"com.example.seen", b"1", XattrFlags::empty()).unwrap();

            let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), at(when, mark));

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()), "{when}");
            assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new"]);
        }
    }

    #[test]
    fn two_names_of_one_old_file_are_both_replaced() {
        for (same_volume, moves) in [(false, false), (false, true), (true, true)] {
            let disk = Disk { same_volume, ..disk(&[("a", "new a"), ("b", "new b"), ("dst/a", "old")]) };
            fs::hard_link(disk.path("dst/a"), disk.path("dst/b")).unwrap();
            let operation = if moves { disk.moving(&["a", "b"]) } else { disk.copy(&["a", "b"]) };

            let ran = disk.run(&operation, &answers(&[replace_all()]), well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, Vec::new()));
            let files = disk.files();
            assert!(files.ends_with(&["dst/a=new a".to_owned(), "dst/b=new b".to_owned()]), "{files:?}");
            assert_eq!(files.len(), if moves { 2 } else { 4 });
        }
    }

    #[test]
    fn two_names_of_one_file_become_one_when_it_replaces_itself() {
        let disk = Disk { same_volume: true, ..disk(&[("a", "one")]) };
        fs::hard_link(disk.path("a"), disk.path("dst/a")).unwrap();

        let ran = disk.run(&disk.moving(&["a"]), &answers(&[replace()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.clone()), (1, Vec::new()));
        assert_eq!(disk.files(), ["dst/a=one"]);
    }

    #[test]
    fn a_file_and_a_link_are_moved_and_replaced_as_the_mac_does_it() {
        for same_volume in [false, true] {
            let disk = Disk { same_volume, ..disk(&[("a", "new"), ("dst/a", "old"), ("to", "to")]) };
            symlink(disk.path("to"), disk.path("l")).unwrap();
            symlink(disk.path("dst/a"), disk.path("dst/l")).unwrap();
            let (disk, plain) = over(disk, Plain::as_the_mac());

            let ran = disk.run(&disk.moving(&["a", "l"]), &answers(&[replace_all()]), well());

            assert_eq!(plain.calls().len(), 2);
            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, Vec::new()), "{same_volume}");
            assert_eq!(fs::read_link(disk.path("dst/l")).unwrap(), disk.path("to"));
            assert_eq!(disk.files(), ["dst/a=new", "dst/l=to", "to=to"]);
        }
    }
}
