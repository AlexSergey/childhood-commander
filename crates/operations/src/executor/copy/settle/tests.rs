//! What a copy puts on the disk for good before anything goes: each test sees the tree at every sync.

use std::fs::{self, File, FileTimes};
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, CancelToken, CopyError, CopyOptions, Destination, LineKind, Location, OPERATION_STOPPED, Operation,
    OperationError, OperationReport, Operations, Question, Questions, REPORT_FAILED_LOCKED,
    REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_REPLACED, REPORT_KEPT_SOURCE_CHANGED, REPORT_KEPT_SOURCE_NOT_REMOVED,
    REPORT_WHY_NOT_SETTLED, REPORT_WHY_PERMISSION_DENIED, Reply, ReportLine, SANDBOX_MARKER, Text, TextArg, Unanswered,
    ZoneId, core_text,
};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, ScriptedQuestions, ScriptedReply, apfs_volume};
use rustix::io::Errno;

use crate::executor::said;
use crate::io_kind::io_kind;
use crate::system::watched::{Answer, Sync, Watched, broken, files, sync, well};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, DiskPorts, Executor, Reach};

/// A sandbox whose `home` holds only what the test puts there, `dst` on another volume.
struct Disk {
    sandbox: TestSandbox,
    /// `dst` is on the volume of the rest: a copy clones.
    same_volume: bool,
}

/// `texts` below `home`, and the folder `dst`.
fn disk(texts: &[(&str, &str)]) -> Disk {
    let disk = Disk { sandbox: test_sandbox(), same_volume: false };
    let aside = |name: &str| disk.sandbox.tree.rename(&format!("sandbox/home/{name}"), &format!("sandbox/{name}"));
    aside("a.txt").unwrap();
    aside("docs").unwrap();
    fs::create_dir(disk.path("dst")).unwrap();
    for (path, text) in texts {
        disk.write(path, text);
    }
    disk
}

/// How a run ended and what it synced.
struct Ran {
    result: Result<OperationReport, OperationError>,
    syncs: Vec<Sync>,
}

impl Ran {
    fn report(&self) -> &OperationReport {
        self.result.as_ref().unwrap()
    }

    /// The syncs alone.
    fn order(&self) -> Vec<&str> {
        self.syncs.iter().map(|(what, _)| what.as_str()).collect()
    }
}

impl Disk {
    fn path(&self, relative: &str) -> PathBuf {
        self.sandbox.path("home").join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        fs::create_dir_all(self.path(relative).parent().unwrap()).unwrap();
        fs::write(self.path(relative), text).unwrap();
    }

    fn at(&self, relative: &str) -> Location {
        Location { zone: ZoneId::new(1), path: self.path(relative) }
    }

    fn files(&self) -> Vec<String> {
        files(&self.path(""))
    }

    fn copy(&self, items: &[&str]) -> Operation {
        let items = items.iter().map(|item| self.at(item)).collect();
        Operation::Copy { items, to: Destination::Into(self.at("dst")), options: CopyOptions::default() }
    }

    fn moving(&self, items: &[&str]) -> Operation {
        let items = items.iter().map(|item| self.at(item)).collect();
        Operation::Move { items, to: Destination::Into(self.at("dst")), options: CopyOptions::default() }
    }

    /// Runs `operation`, each sync answered by `answer`.
    fn run(&self, operation: &Operation, questions: &dyn Questions, answer: Answer) -> Ran {
        self.run_until(operation, questions, answer, &CancelToken::new())
    }

    fn run_until(&self, operation: &Operation, questions: &dyn Questions, answer: Answer, cancel: &CancelToken) -> Ran {
        let home = self.sandbox.path("home");
        let far = if self.same_volume { 1 } else { 2 };
        let volumes =
            FakeVolumes::new().with(self.sandbox.root.path(), apfs_volume(1)).with(&self.path("dst"), apfs_volume(far));
        let ports = DiskPorts {
            trash: Arc::new(FakeTrash::new()),
            copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
            volumes: Arc::new(volumes),
        };
        let watched = Watched::new(home, answer);
        let reach = Reach::Sandbox(self.sandbox.root.clone());
        let executor = Executor::new(reach, ports).over(Arc::<Watched>::clone(&watched));
        let result = executor.run(operation, cancel, &mut Vec::new(), questions);
        let syncs = watched.seen();
        Ran { result, syncs }
    }
}

/// The transfer question confirmed, then `replies`.
fn answers(replies: &[ScriptedReply]) -> ScriptedQuestions {
    ScriptedQuestions::new([&[ScriptedReply::key(AnswerKey::Confirm)], replies].concat())
}

fn replace() -> ScriptedReply {
    ScriptedReply::key(AnswerKey::Replace)
}

fn replace_all() -> ScriptedReply {
    ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() }
}

fn failed(text: Text) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text }
}

/// The old item of `target` was kept at `at`.
fn old_kept(target: &Path, at: &Path) -> ReportLine {
    let at = TextArg::Path(at.to_string_lossy().into_owned());
    failed(said(REPORT_KEPT_REPLACED, target).with("kept", at))
}

/// The source `name` was kept, as its copy may not be on the disk for good.
fn source_kept(name: &str) -> ReportLine {
    let why = TextArg::List(vec![core_text(REPORT_WHY_NOT_SETTLED)]);
    failed(said(REPORT_KEPT_SOURCE_NOT_REMOVED, Path::new(name)).with("why", why))
}

mod negative {
    use super::*;

    #[test]
    fn a_file_that_is_not_synced_never_takes_the_name_of_the_old_one() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);

        let ran = disk.run(
            &disk.copy(&["a.txt"]),
            &answers(&[replace(), ScriptedReply::key(AnswerKey::Skip)]),
            broken("plain dst/.a.txt.ccpart-1-1"),
        );

        let why = CopyError::Failed { kind: io_kind(&Errno::IO.into()) }.text("a.txt");
        assert_eq!(ran.report().lines, [ReportLine { kind: LineKind::Skipped, text: why }]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(ran.order(), ["plain dst/.a.txt.ccpart-1-1"]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=old"]);
    }

    #[test]
    fn a_file_that_is_not_synced_keeps_the_source_of_a_move() {
        let disk = disk(&[("a.txt", "new")]);

        let ran = disk.run(
            &disk.moving(&["a.txt"]),
            &answers(&[ScriptedReply::key(AnswerKey::Skip)]),
            broken("plain dst/.a.txt.ccpart-1-1"),
        );

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (0, 1));
        assert_eq!(disk.files(), ["a.txt=new"]);
    }

    #[test]
    fn a_folder_that_is_not_synced_keeps_the_old_file_where_it_is_seen() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);

        // An error of the disk is no missing ability: no plain sync hides it.
        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), broken("full dst"));

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &disk.path("dst/a (2).txt"))]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(ran.order(), ["plain dst/.a.txt.ccpart-1-1", "full dst"]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=old", "dst/a.txt=new"]);
    }

    #[test]
    fn an_old_file_kept_for_a_failed_sync_is_never_replaced_by_a_later_item() {
        let disk = disk(&[("a.txt", "new"), ("a (2).txt", "2"), ("b.txt", "b"), ("dst/a.txt", "old")]);
        disk.write("dst/b.txt", "old b");
        // The question about `b.txt` has what waits settled first.
        let questions = answers(&[replace(), replace_all()]);

        let ran = disk.run(&disk.copy(&["a.txt", "b.txt", "a (2).txt"]), &questions, broken("full dst"));

        assert_eq!(ran.report().items_done, 0);
        assert!(disk.files().contains(&"dst/a (2).txt=old".to_owned()), "{:?}", disk.files());
    }

    #[test]
    fn a_folder_that_is_not_synced_keeps_the_sources_of_what_is_in_it() {
        type Row = (&'static str, &'static [&'static str], &'static [&'static str], u64);
        let rows: [Row; 3] = [
            ("plain dst/t/in", &["b"], &["dst/c=c", "dst/t/a=a", "dst/t/in/b=b", "t/in/b=b"], 1),
            ("plain dst/t", &["a", "b"], &["dst/c=c", "dst/t/a=a", "dst/t/in/b=b", "t/a=a", "t/in/b=b"], 1),
            ("full dst", &["a", "b", "c"], &["c=c", "dst/c=c", "dst/t/a=a", "dst/t/in/b=b", "t/a=a", "t/in/b=b"], 0),
        ];
        for (what, kept, left, done) in rows {
            let disk = disk(&[("t/a", "a"), ("t/in/b", "b"), ("c", "c")]);

            let ran = disk.run(&disk.moving(&["t", "c"]), &answers(&[]), broken(what));

            let kept: Vec<ReportLine> = kept.iter().map(|name| source_kept(name)).collect();
            assert_eq!(ran.report().lines, kept, "{what}");
            assert_eq!(ran.report().items_done, done, "{what}");
            assert_eq!(disk.files(), left, "{what}");
        }
    }

    #[test]
    fn an_empty_folder_whose_copy_is_not_synced_stays() {
        let disk = disk(&[]);
        fs::create_dir(disk.path("empty")).unwrap();

        let ran = disk.run(&disk.moving(&["empty"]), &answers(&[]), broken("full dst"));

        let why = TextArg::List(vec![core_text(REPORT_WHY_NOT_SETTLED)]);
        let text = said(REPORT_KEPT_FOLDER_NOT_REMOVED, Path::new("empty")).with("why", why);
        assert_eq!(ran.report().lines, [failed(text)]);
        assert_eq!(ran.report().items_done, 0);
        assert!(disk.path("empty").is_dir() && disk.path("dst/empty").is_dir());
    }

    #[test]
    fn a_source_written_to_before_it_goes_is_kept() {
        let disk = disk(&[("t/a", "a"), ("t/b", "b")]);
        let source = disk.path("t/a");
        let write = Box::new(move |what: &str| {
            if what == "full dst" {
                fs::write(&source, "later").unwrap();
            }
            None
        });

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), write);

        assert_eq!(ran.report().lines, [failed(said(REPORT_KEPT_SOURCE_CHANGED, Path::new("a")))]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["dst/t/a=a", "dst/t/b=b", "t/a=later"]);
    }

    #[test]
    fn a_cancel_between_two_files_finishes_the_first_alone() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b"), ("dst/a.txt", "old")]);
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let stop = Box::new(move |what: &str| {
            if what.starts_with("plain") {
                token.cancel();
            }
            None
        });

        let ran = disk.run_until(&disk.moving(&["a.txt", "b.txt"]), &answers(&[replace()]), stop, &cancel);

        let Err(OperationError::Cancelled { report }) = &ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert_eq!(report.done, [disk.path("a.txt")]);
        assert_eq!(ran.order(), ["plain dst/.a.txt.ccpart-1-1", "full dst"]);
        assert_eq!(disk.files(), ["b.txt=b", "dst/a.txt=a"]);
    }

    #[test]
    fn a_full_disk_gets_the_room_of_the_old_files_that_wait() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b"), ("dst/a.txt", "old"), ("dst/b.txt", "old")]);
        let full = Mutex::new(true);
        let once = Box::new(move |what: &str| {
            let is_b = what == "plain dst/.b.txt.ccpart-1-1";
            (is_b && std::mem::take(&mut *full.lock().unwrap())).then_some(Errno::NOSPC)
        });

        let ran = disk.run(&disk.copy(&["a.txt", "b.txt"]), &answers(&[replace_all()]), once);

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (2, 0));
        assert_eq!(disk.files(), ["a.txt=a", "b.txt=b", "dst/a.txt=a", "dst/b.txt=b"]);
    }

    #[test]
    fn an_old_file_goes_before_its_new_folder_is_closed_to_removals() {
        let disk = disk(&[("t/a", "new")]);
        fs::set_permissions(disk.path("t"), fs::Permissions::from_mode(0o555)).unwrap();
        let target = disk.path("dst/t/a");
        // A file of that name comes into the folder the run just made.
        let come = Box::new(move |what: &str| {
            if what == "plain dst/t/.a.ccpart-1-1" {
                fs::write(&target, "came").unwrap();
            }
            None
        });

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[replace()]), come);

        let files = disk.files();
        for folder in ["t", "dst/t"] {
            fs::set_permissions(disk.path(folder), fs::Permissions::from_mode(0o755)).unwrap();
        }
        // The source's folder takes no removal, so the source stays; the old file is gone, not hidden.
        assert_eq!(files, ["dst/t/a=new", "t/a=new"]);
        assert_eq!((ran.report().items_done, ran.report().lines.len()), (0, 1));
    }

    /// At the sync `at`, `act` is done to the tree.
    fn at(at: &'static str, act: impl Fn() + Send + std::marker::Sync + 'static) -> Answer {
        Box::new(move |what| {
            if what == at {
                act();
            }
            None
        })
    }

    /// `from` of the fixture's `home` is at `to` by then.
    fn renamed(disk: &Disk, from: &str, to: &str) -> impl Fn() + Send + std::marker::Sync + 'static {
        let (from, to) = (disk.path(from), disk.path(to));
        move || {
            let moved = std::process::Command::new("/bin/mv").arg(&from).arg(&to).status().unwrap();
            assert!(moved.success());
        }
    }

    #[test]
    fn a_copy_that_is_not_there_any_more_keeps_its_source() {
        for (is_replaced, left) in
            [(false, vec!["a.txt=new", "dst/away=new"]), (true, vec!["a.txt=new", "dst/a.txt=his", "dst/away=new"])]
        {
            let disk = disk(&[("a.txt", "new")]);
            let (away, copy) = (renamed(&disk, "dst/a.txt", "dst/away"), disk.path("dst/a.txt"));
            let act = move || {
                away();
                if is_replaced {
                    fs::write(&copy, "his").unwrap();
                }
            };

            let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[]), at("full dst", act));

            assert_eq!(ran.report().lines, [source_kept("a.txt")], "{is_replaced}");
            assert_eq!(ran.report().items_done, 0);
            assert_eq!(disk.files(), left);
        }
    }

    #[test]
    fn a_copy_cut_while_it_waits_keeps_its_source() {
        let disk = disk(&[("a.txt", "new")]);
        let copy = disk.path("dst/a.txt");

        let ran =
            disk.run(&disk.moving(&["a.txt"]), &answers(&[]), at("full dst", move || fs::write(&copy, "").unwrap()));

        assert_eq!(ran.report().lines, [source_kept("a.txt")]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt="]);
    }

    #[test]
    fn a_folder_of_copies_with_an_empty_one_in_its_place_keeps_every_source() {
        let disk = disk(&[("t/a", "a"), ("t/b", "b")]);
        fs::create_dir(disk.path("t/none")).unwrap();
        let (away, folder) = (renamed(&disk, "dst/t", "dst/away"), disk.path("dst/t"));
        let act = move || {
            away();
            fs::create_dir(&folder).unwrap();
        };

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), at("full dst", act));

        let why = TextArg::List(vec![core_text(REPORT_WHY_NOT_SETTLED)]);
        let none = said(REPORT_KEPT_FOLDER_NOT_REMOVED, Path::new("none")).with("why", why);
        assert_eq!(ran.report().lines, [source_kept("a"), source_kept("b"), failed(none)]);
        assert_eq!(disk.files(), ["dst/away/a=a", "dst/away/b=b", "t/a=a", "t/b=b"]);
        assert!(disk.path("t/none").is_dir());
    }

    #[test]
    fn an_old_file_whose_new_one_is_not_there_any_more_is_kept() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let away = renamed(&disk, "dst/a.txt", "dst/away");

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), at("full dst", away));

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &disk.path("dst/a (2).txt"))]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=old", "dst/away=new"]);
    }

    #[test]
    fn a_folder_renamed_while_it_waits_holds_up_nothing_else() {
        let disk = disk(&[("t1/a", "a"), ("t2/b", "b"), ("dst/t1/a", "old"), ("dst/t2/b", "old")]);
        let away = renamed(&disk, "dst/t1", "dst/away");

        let ran =
            disk.run(&disk.copy(&["t1", "t2"]), &answers(&[replace_all()]), at("plain dst/t2/.b.ccpart-1-1", away));

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/t1/a"), &disk.path("dst/t1/.a.ccpart-1-1"))]);
        assert_eq!(ran.report().done, [disk.path("t2")]);
        assert_eq!(disk.files(), ["dst/away/.a.ccpart-1-1=old", "dst/away/a=a", "dst/t2/b=b", "t1/a=a", "t2/b=b"]);
    }

    #[test]
    fn a_refusal_while_an_old_file_waits_ends_failed_with_its_line() {
        let disk = disk(&[("a", "a"), ("b", "b"), ("dst/a", "old"), ("dst/b", "old")]);
        let marker = disk.sandbox.path(SANDBOX_MARKER);
        let gone = move || fs::write(&marker, "no marker").unwrap();

        let ran = disk.run(&disk.copy(&["a", "b"]), &answers(&[replace_all()]), at("plain dst/.b.ccpart-1-1", gone));

        let Err(OperationError::Failed { reason, report }) = &ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
        assert!(
            report.lines.contains(&old_kept(&disk.path("dst/a"), &disk.path("dst/.a.ccpart-1-1"))),
            "{:?}",
            report.lines
        );
        assert_eq!(report.items_done, 0);
        assert_eq!(disk.files(), ["a=a", "b=b", "dst/.a.ccpart-1-1=old", "dst/a=a", "dst/b=old"]);
    }

    #[test]
    fn a_refusal_in_the_settle_keeps_all_that_waits() {
        let disk = disk(&[("a", "a"), ("b", "b"), ("dst/a", "old")]);
        let marker = disk.sandbox.path(SANDBOX_MARKER);
        let gone = move || fs::write(&marker, "no marker").unwrap();

        // The folders are synced; right before the removals nothing may be changed any more.
        let ran = disk.run(&disk.moving(&["a", "b"]), &answers(&[replace()]), at("full dst", gone));

        // `a` is settled at the end with `b`: one full sync.
        let why = TextArg::List(vec![core_text(REPORT_WHY_PERMISSION_DENIED)]);
        let kept = |name| failed(said(REPORT_KEPT_SOURCE_NOT_REMOVED, Path::new(name)).with("why", why.clone()));
        let old = old_kept(&disk.path("dst/a"), &disk.path("dst/.a.ccpart-1-1"));
        assert_eq!(ran.report().lines, [old, kept("a"), kept("b")]);
        assert_eq!(ran.report().items_done, 0);
        assert_eq!(disk.files(), ["a=a", "b=b", "dst/.a.ccpart-1-1=old", "dst/a=a", "dst/b=b"]);
    }

    #[test]
    fn a_hidden_old_file_that_was_written_to_is_shown_and_never_removed() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let hidden = disk.path("dst/.a.txt.ccpart-1-1");

        let ran = disk.run(
            &disk.copy(&["a.txt"]),
            &answers(&[replace()]),
            at("full dst", move || fs::write(&hidden, "older").unwrap()),
        );

        assert_eq!(ran.report().lines, [old_kept(&disk.path("dst/a.txt"), &disk.path("dst/a (2).txt"))]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a (2).txt=older", "dst/a.txt=new"]);
    }

    #[test]
    fn a_hidden_old_file_that_is_gone_already_is_no_failure() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let away = renamed(&disk, "dst/.a.txt.ccpart-1-1", "dst/his");

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), at("full dst", away));

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new", "dst/his=old"]);
    }

    #[test]
    fn a_source_that_is_gone_already_is_no_failure() {
        let disk = disk(&[("a.txt", "new")]);
        let away = renamed(&disk, "a.txt", "his");

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[]), at("full dst", away));

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        assert_eq!(disk.files(), ["dst/a.txt=new", "his=new"]);
    }

    #[test]
    fn a_locked_old_file_that_is_kept_is_locked_again() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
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
    fn a_source_that_cannot_go_keeps_its_folder_alone() {
        let disk = disk(&[("t/a", "a"), ("t/b", "b"), ("c", "c")]);
        let set = |path: &str, flags| {
            commander_macos::set_flags(File::open(disk.path(path)).unwrap().as_fd(), flags).unwrap();
        };
        set("t/a", commander_macos::UF_IMMUTABLE);

        let ran = disk.run(&disk.moving(&["t", "c"]), &answers(&[]), well());

        set("t/a", 0);
        set("dst/t/a", 0);
        assert_eq!(ran.report().lines, [failed(said(REPORT_FAILED_LOCKED, Path::new("a")))]);
        assert_eq!(ran.report().done, [disk.path("c")]);
        assert_eq!(disk.files(), ["dst/c=c", "dst/t/a=a", "dst/t/b=b", "t/a=a"]);
    }

    #[test]
    fn an_item_whose_source_waits_already_is_not_copied_twice() {
        let disk = disk(&[("t/f", "f")]);

        let ran = disk.run(&disk.moving(&["t", "t/f"]), &answers(&[]), well());

        assert_eq!(ran.report().lines.len(), 1, "{:?}", ran.report().lines);
        assert_eq!(ran.report().lines[0].kind, LineKind::Skipped);
        assert_eq!(disk.files(), ["dst/t/f=f"]);
    }

    /// Looks at the tree when each question is asked.
    struct Looking<'a> {
        script: ScriptedQuestions,
        disk: &'a Disk,
        seen: Mutex<Vec<Vec<String>>>,
    }

    impl Questions for Looking<'_> {
        fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
            self.seen.lock().unwrap().push(self.disk.files());
            self.script.ask(question)
        }
    }

    #[test]
    fn no_old_file_is_hidden_while_a_question_waits() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b"), ("dst/a.txt", "old"), ("dst/b.txt", "old")]);
        let script = answers(&[replace(), replace()]);
        let questions = Looking { script, disk: &disk, seen: Mutex::new(Vec::new()) };

        let ran = disk.run(&disk.moving(&["a.txt", "b.txt"]), &questions, well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(questions.seen.lock().unwrap()[2], ["b.txt=b", "dst/a.txt=a", "dst/b.txt=old"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_old_file_goes_before_a_large_file_is_written() {
        let disk = disk(&[("a", "a"), ("dst/a", "old")]);
        File::create(disk.path("big")).unwrap().set_len(65 << 20).unwrap();

        let ran = disk.run(&disk.copy(&["a", "big"]), &answers(&[replace()]), well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(ran.syncs[1..], [sync("full dst", &["a=a", "big=large", "dst/.a.ccpart-1-1=old", "dst/a=a"])]);
    }

    #[test]
    fn an_old_file_waits_for_one_group_of_new_files_at_most() {
        let disk = disk(&[("t/a", "a"), ("dst/t/a", "old")]);
        for n in 0..300 {
            disk.write(&format!("t/b{n}"), "new");
        }

        let ran = disk.run(&disk.copy(&["t"]), &answers(&[replace()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        let (last, files) = ran.syncs.last().unwrap();
        let copied = files.iter().filter(|file| file.starts_with("dst/t/b")).count();
        assert_eq!((last.as_str(), ran.syncs.len()), ("full dst", 3));
        assert!((100..=128).contains(&copied), "{copied}");
    }

    #[test]
    fn a_new_folder_that_gets_the_items_is_on_the_disk_in_its_own() {
        let disk = disk(&[("a", "a")]);
        let into =
            Operation::MoveToNewFolder { items: vec![disk.at("a")], parent: disk.at("dst"), name: "new".to_owned() };

        let ran = disk.run(&into, &answers(&[]), well());

        assert_eq!(ran.order(), ["plain dst/new/.a.ccpart-1-1", "plain dst/new", "full dst"]);
        assert_eq!((ran.report().items_done, disk.files()), (1, vec!["dst/new/a=a".to_owned()]));
    }

    #[test]
    fn an_empty_folder_is_synced_itself_before_its_source_goes() {
        let disk = disk(&[]);
        fs::create_dir(disk.path("empty")).unwrap();

        let ran = disk.run(&disk.moving(&["empty"]), &answers(&[]), well());

        assert_eq!(ran.order(), ["plain dst/empty", "full dst"]);
        assert!(!disk.path("empty").exists());
    }

    #[test]
    fn a_verified_move_waits_for_the_disk_too() {
        let disk = disk(&[("a", "a")]);
        let items = vec![disk.at("a")];
        let moving =
            Operation::Move { items, to: Destination::Into(disk.at("dst")), options: CopyOptions { verify: true } };

        let ran = disk.run(&moving, &answers(&[]), well());

        assert_eq!(ran.order(), ["plain dst/.a.ccpart-1-1", "full dst"]);
        assert_eq!(disk.files(), ["dst/a=a"]);
    }

    #[test]
    fn a_replace_syncs_the_new_file_then_its_folder_then_removes_the_old_one() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        assert_eq!(
            ran.syncs,
            [
                sync("plain dst/.a.txt.ccpart-1-1", &["a.txt=new", "dst/.a.txt.ccpart-1-1=new", "dst/a.txt=old"]),
                sync("full dst", &["a.txt=new", "dst/.a.txt.ccpart-1-1=old", "dst/a.txt=new"]),
            ]
        );
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new"]);
    }

    #[test]
    fn a_move_syncs_every_file_and_new_folder_before_a_source_goes() {
        let disk = disk(&[("t/a", "a"), ("t/in/b", "b")]);

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[]), well());

        let all = ["dst/t/a=a", "dst/t/in/b=b", "t/a=a", "t/in/b=b"];
        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        assert_eq!(
            ran.syncs,
            [
                sync("plain dst/t/.a.ccpart-1-1", &["dst/t/.a.ccpart-1-1=a", "t/a=a", "t/in/b=b"]),
                sync("plain dst/t/in/.b.ccpart-1-1", &["dst/t/a=a", "dst/t/in/.b.ccpart-1-1=b", "t/a=a", "t/in/b=b"]),
                sync("plain dst/t/in", &all),
                sync("plain dst/t", &all),
                sync("full dst", &all),
            ]
        );
        assert_eq!(disk.files(), ["dst/t/a=a", "dst/t/in/b=b"]);
        assert!(!disk.path("t").exists());
    }

    #[test]
    fn a_volume_without_a_full_sync_gets_a_plain_one() {
        let disk = disk(&[("a.txt", "new")]);
        let none = Box::new(|what: &str| what.starts_with("full").then_some(Errno::NOTSUP));

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[]), none);

        assert_eq!(ran.order(), ["plain dst/.a.txt.ccpart-1-1", "full dst", "plain dst"]);
        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        assert_eq!(disk.files(), ["dst/a.txt=new"]);
    }

    #[test]
    fn a_copy_that_replaces_nothing_is_not_synced() {
        let disk = disk(&[("t/a", "a"), ("b", "b")]);

        let ran = disk.run(&disk.copy(&["t", "b"]), &answers(&[]), well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(ran.syncs, []);
    }

    #[test]
    fn a_clone_that_replaces_is_synced_as_a_copy_is() {
        let disk = Disk { same_volume: true, ..disk(&[("a.txt", "new"), ("dst/a.txt", "old")]) };

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert_eq!(ran.order(), ["plain dst/.a.txt.ccpart-1-1", "full dst"]);
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new"]);
    }

    #[test]
    fn many_small_files_share_their_full_syncs() {
        let disk = disk(&[]);
        for n in 0..300 {
            disk.write(&format!("t/{n}"), "new");
            disk.write(&format!("dst/t/{n}"), "old");
        }

        let ran = disk.run(&disk.moving(&["t"]), &answers(&[replace_all()]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (1, 0));
        let full: Vec<&Sync> = ran.syncs.iter().filter(|(what, _)| what.starts_with("full")).collect();
        assert!((2..=8).contains(&full.len()), "{}", full.len());
        // Until the first full sync nothing went: no source, no old file.
        let old = full[0].1.iter().filter(|file| file.ends_with("=old")).count();
        let sources = full[0].1.iter().filter(|file| file.starts_with("t/")).count();
        assert_eq!((old, sources), (300, 300));
        assert!(!disk.path("t").exists());
        assert!(disk.files().iter().all(|file| file.ends_with("=new") && !file.contains("ccpart")));
    }

    #[test]
    fn a_large_old_file_does_not_wait_for_others() {
        let disk = disk(&[("a", "a"), ("b", "b"), ("dst/b", "old")]);
        File::create(disk.path("dst/a")).unwrap().set_len(65 << 20).unwrap();

        let ran = disk.run(&disk.copy(&["a", "b"]), &answers(&[replace_all()]), well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(ran.order(), ["plain dst/.a.ccpart-1-1", "full dst", "plain dst/.b.ccpart-1-1", "full dst"]);
    }

    #[test]
    fn two_names_of_one_file_are_both_moved() {
        let disk = disk(&[("a", "one")]);
        fs::hard_link(disk.path("a"), disk.path("b")).unwrap();

        let ran = disk.run(&disk.moving(&["a", "b"]), &answers(&[]), well());

        assert_eq!((ran.report().items_done, ran.report().lines.len()), (2, 0));
        assert_eq!(disk.files(), ["dst/a=one", "dst/b=one"]);
    }

    #[test]
    fn a_synced_copy_keeps_the_date_of_its_source() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let date = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        File::open(disk.path("a.txt")).unwrap().set_times(FileTimes::new().set_modified(date)).unwrap();
        let before = fs::metadata(disk.path("a.txt")).unwrap();

        // The real syncs.
        let volumes =
            FakeVolumes::new().with(disk.sandbox.root.path(), apfs_volume(1)).with(&disk.path("dst"), apfs_volume(2));
        let ports =
            DiskPorts { trash: Arc::new(FakeTrash::new()), copier: Arc::new(DiskCopier), volumes: Arc::new(volumes) };
        let executor = Executor::new(Reach::Sandbox(disk.sandbox.root.clone()), ports);
        let questions = answers(&[replace()]);
        let report = executor.run(&disk.moving(&["a.txt"]), &CancelToken::new(), &mut Vec::new(), &questions).unwrap();

        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        let after = fs::metadata(disk.path("dst/a.txt")).unwrap();
        assert_eq!(after.modified().unwrap(), date);
        assert_eq!(after.permissions(), before.permissions());
        assert_eq!(disk.files(), ["dst/a.txt=new"]);
    }

    #[test]
    fn a_saved_list_is_on_the_disk_before_the_old_one_goes() {
        for (broken_at, left) in [("none", vec!["dst/l=x\n"]), ("full dst", vec!["dst/l (2)=old", "dst/l=x\n"])] {
            let disk = disk(&[("dst/l", "old")]);
            let list =
                Operation::WriteText { parent: disk.at("dst"), name: "l".to_owned(), lines: vec!["x".to_owned()] };

            let ran = disk.run(&list, &ScriptedQuestions::new(vec![replace()]), broken(broken_at));

            assert_eq!(
                ran.syncs,
                [
                    sync("full dst/.l.ccpart-1-1", &["dst/.l.ccpart-1-1=x\n", "dst/l=old"]),
                    sync("full dst", &["dst/.l.ccpart-1-1=old", "dst/l=x\n"]),
                ]
            );
            assert_eq!(disk.files(), left);
            assert_eq!(ran.report().lines.len(), left.len() - 1);
        }
    }
}
