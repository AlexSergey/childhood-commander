//! What a copy puts on the disk for good before anything goes: each test sees the tree at every sync.

use std::fs::{self, File, FileTimes};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, CancelToken, CopyError, CopyOptions, Destination, LineKind, Location, Operation, OperationError,
    OperationReport, Operations, Question, Questions, REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_REPLACED,
    REPORT_KEPT_SOURCE_CHANGED, REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_WHY_NOT_SETTLED, Reply, ReportLine, Text,
    TextArg, Unanswered, ZoneId, core_text,
};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, ScriptedQuestions, ScriptedReply, apfs_volume};
use rustix::fs::getpath;
use rustix::io::Errno;

use crate::executor::said;
use crate::io_kind::io_kind;
use crate::system::{MacSystem, System};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, DiskPorts, Executor, Reach};

/// One sync: how, of what, and every file there was then, with its text.
type Sync = (String, Vec<String>);

/// What a test answers a sync with, by how and of what it is.
type Answer = Box<dyn Fn(&str) -> Option<Errno> + Send + core::marker::Sync>;

/// The Mac's system without its syncs: it notes each, and answers what the test says.
struct Watched {
    home: PathBuf,
    answer: Answer,
    seen: Mutex<Vec<Sync>>,
}

impl Watched {
    fn sync(&self, how: &str, file: &File) -> io::Result<()> {
        let path = PathBuf::from(getpath(file)?.into_string().unwrap());
        let what = format!("{how} {}", path.strip_prefix(&self.home).unwrap().display());
        self.seen.lock().unwrap().push((what.clone(), files(&self.home)));
        (self.answer)(&what).map_or(Ok(()), |errno| Err(errno.into()))
    }
}

impl System for Watched {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        self.sync("full", file)
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        self.sync("plain", file)
    }

    fn clear_lock(&self, path: &Path) -> io::Result<u32> {
        MacSystem.clear_lock(path)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        MacSystem.restore_flags(path, flags)
    }
}

/// Every file below `home`, as `path=text`, sorted.
fn files(home: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let text = String::from_utf8(fs::read(&path).unwrap()).unwrap();
                found.push(format!("{}={text}", path.strip_prefix(home).unwrap().display()));
            }
        }
    }
    found.sort();
    found
}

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
        let home = self.path("");
        let far = if self.same_volume { 1 } else { 2 };
        let volumes =
            FakeVolumes::new().with(self.sandbox.root.path(), apfs_volume(1)).with(&self.path("dst"), apfs_volume(far));
        let ports = DiskPorts {
            trash: Arc::new(FakeTrash::new()),
            copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
            volumes: Arc::new(volumes),
        };
        let home = PathBuf::from(home.to_str().unwrap().trim_end_matches('/'));
        let watched = Arc::new(Watched { home, answer, seen: Mutex::new(Vec::new()) });
        let reach = Reach::Sandbox(self.sandbox.root.clone());
        let executor = Executor::new(reach, ports).over(Arc::<Watched>::clone(&watched));
        let result = executor.run(operation, cancel, &mut Vec::new(), questions);
        let syncs = watched.seen.lock().unwrap().clone();
        Ran { result, syncs }
    }
}

/// Every sync is done.
fn well() -> Answer {
    Box::new(|_| None)
}

/// The sync `what` fails as a broken disk does.
fn broken(what: &'static str) -> Answer {
    Box::new(move |asked| (asked == what).then_some(Errno::IO))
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

fn sync(what: &str, files: &[&str]) -> Sync {
    (what.to_owned(), files.iter().map(|file| (*file).to_owned()).collect())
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
    fn a_folder_that_is_not_synced_keeps_every_source_of_a_move() {
        for what in ["plain dst/t/in", "plain dst/t", "full dst"] {
            let disk = disk(&[("t/a", "a"), ("t/in/b", "b"), ("c", "c")]);

            let ran = disk.run(&disk.moving(&["t", "c"]), &answers(&[]), broken(what));

            assert_eq!(ran.report().lines, [source_kept("a"), source_kept("b"), source_kept("c")], "{what}");
            assert_eq!(ran.report().items_done, 0, "{what}");
            assert_eq!(disk.files(), ["c=c", "dst/c=c", "dst/t/a=a", "dst/t/in/b=b", "t/a=a", "t/in/b=b"], "{what}");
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
