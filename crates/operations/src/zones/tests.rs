use std::os::fd::AsFd;
use std::path::PathBuf;

use commander_core::{
    AnswerKey, CopyOptions, LineKind, NullTrace, Question, Questions, REPORT_FAILED_BEING_WRITTEN,
    REPORT_FAILED_EXISTS, REPORT_KEPT_REPLACED, REPORT_LEFT_ASIDE, REPORT_LEFT_EMPTY, REPORT_ONE_OF_TWO, Reply,
    ReportLine, TextArg, Trace, Unanswered, ZoneError, ZoneFiles, ZoneId, ZoneKey, ZoneKind,
};
use commander_testing::{
    FakeCopier, FakeFolderSource, FakeTrash, FakeVolumes, FakeZones, MemoryZoneFiles, ScriptedQuestions, ScriptedReply,
    ZoneCallKind, apfs_volume,
};
use rustix::io::Errno;

use super::*;
use crate::deletion::plain::{Call, Plain};
use crate::system::watched::{Watched, broken, files, well};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, ZoneRule};

const KEY: &str = "phone:test:1";
/// Where the old `a.jpg` hides.
const OLD: &str = ".a.jpg.ccpart-1-1";

/// The Mac's disk of a run: its system, how it renames and its volumes.
type Disks = (Arc<dyn System>, Renames, Arc<FakeVolumes>);

fn at(zone: u32, path: impl Into<PathBuf>) -> Location {
    Location { zone: ZoneId::new(zone), path: path.into() }
}

/// What the run of `operation` ends with, the Mac being zone 1 and `phone` zone 2, the Mac over `system`.
fn run_over(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    system: Arc<dyn System>,
    questions: &ScriptedQuestions,
) -> Result<OperationReport, OperationError> {
    run_on(sandbox, phone, operation, (system, Renames::System), questions)
}

/// As `run_over`, the Mac's disk renaming as it is told.
fn run_on(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    (system, renames): (Arc<dyn System>, Renames),
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    run_on_volume(sandbox, phone, operation, (system, renames, apfs_volume(1)), questions)
}

/// As `run_on`, the Mac's disk a volume of `facts`.
fn run_on_volume(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    (system, renames, facts): (Arc<dyn System>, Renames, commander_core::VolumeFacts),
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    let volumes = Arc::new(FakeVolumes::new().with(sandbox.root.path(), facts));
    run_on_volumes(sandbox, phone, operation, (system, renames, volumes), questions)
}

/// As `run_on`, the Mac's disk of `volumes`.
fn run_on_volumes(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    disk: (Arc<dyn System>, Renames, Arc<FakeVolumes>),
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    run_traced(sandbox, phone, operation, (disk, Arc::new(NullTrace)), questions)
}

/// As `run_on_volumes`, the disk's ports writing to `trace`.
fn run_traced(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    (disk, trace): (Disks, Arc<dyn Trace>),
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    let (system, renames, volumes) = disk;
    let info = commander_core::ZoneInfo {
        key: ZoneKey::new(KEY),
        kind: ZoneKind::Phone,
        name: "phone".to_owned(),
        root: PathBuf::from("/"),
        space: None,
        state: commander_core::ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: None,
    };
    let source = FakeFolderSource::new(Path::new("/"), &[]).unwrap();
    let zones =
        FakeZones::new().with_files(&info.key, Arc::<MemoryZoneFiles>::clone(phone)).with(info, Arc::new(source));
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes,
        trace,
    };
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)));
    let place = |key: &str, kind| ZonePlace { key: ZoneKey::new(key), kind, name: key.to_owned() };
    let places = [(ZoneId::new(1), place("/", ZoneKind::StartupDisk)), (ZoneId::new(2), place(KEY, ZoneKind::Phone))];
    let executor = ZoneExecutor::new(reach, Arc::new(zones), ports).over(system).renaming(renames);
    executor.run(operation, &ZonePlaces::new(places.into()), &CancelToken::new(), &mut Vec::new(), questions)
}

/// The run of `operation` on the Mac's own system and disk, its steps written to `trace`.
fn traced_run(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    trace: &Arc<commander_testing::RecordingTrace>,
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    let volumes = Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)));
    let trace: Arc<dyn Trace> = Arc::<commander_testing::RecordingTrace>::clone(trace);
    let disk = (Arc::new(MacSystem) as Arc<dyn System>, Renames::System, volumes);
    run_traced(sandbox, phone, operation, (disk, trace), questions)
}

/// `run_over` the Mac's own system; no question is answered.
fn run(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
) -> Result<OperationReport, OperationError> {
    let questions = ScriptedQuestions::new(Vec::new());
    let ended = run_over(sandbox, phone, operation, Arc::new(MacSystem), &questions);
    assert_eq!(questions.questions(), []);
    ended
}

fn phone() -> Arc<MemoryZoneFiles> {
    Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]))
}

/// `/DCIM/a.jpg`, copied over an old one of `home/docs`.
fn replacing(sandbox: &TestSandbox) -> Operation {
    std::fs::write(sandbox.path("home/docs/a.jpg"), "old").unwrap();
    let to = Destination::Into(at(1, sandbox.path("home/docs")));
    Operation::Copy { items: vec![at(2, "/DCIM/a.jpg")], to, options: CopyOptions::default() }
}

fn confirmed_and_replaced() -> ScriptedQuestions {
    ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm), ScriptedReply::key(AnswerKey::Replace)])
}

/// The Mac's side is a disk that gives an empty file another inode at every rename.
fn another_inode(sandbox: &TestSandbox) -> (Arc<dyn System>, Renames) {
    (Watched::new(sandbox.path("home"), well()), Renames::Plain(Arc::new(Plain::another_inode())))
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

fn failed(key: commander_core::CoreKey, name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text: run::said(key, Path::new(name)) }
}

/// The disk did not say whether `name` was done.
fn unknown(name: &str) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text: ZoneError::Unconfirmed.text(name, "/") }
}

/// The file `name` of `home/docs` may be at either of the two.
fn either(sandbox: &TestSandbox, name: &str, (one, other): (&str, &str)) -> ReportLine {
    let at = |name: &str| TextArg::Path(sandbox.path("home/docs").join(name).to_string_lossy().into_owned());
    let ReportLine { kind, text } = failed(REPORT_ONE_OF_TWO, name);
    let text = text.with("zone", TextArg::Text("/".to_owned())).with("one", at(one)).with("other", at(other));
    ReportLine { kind, text }
}

mod negative {
    use super::*;

    #[test]
    fn a_mounted_volume_is_not_copied_to_a_phone() {
        let sandbox = test_sandbox();
        for name in ["t/a.jpg", "t/m/x.jpg"] {
            let path = sandbox.path("home/docs").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/x.jpg", b"x")]));
        let items = vec![at(1, sandbox.path("home/docs/t"))];
        let copy = Operation::Copy { items, to: Destination::Into(at(2, "/DCIM")), options: CopyOptions::default() };
        let volumes = Arc::new(
            FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).mounted(&sandbox.path("home/docs/t/m")),
        );
        let ports = (Arc::new(MacSystem) as Arc<dyn System>, Renames::System, volumes);
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let report = run_on_volumes(&sandbox, &phone, &copy, ports, &questions).unwrap();

        let line = run::said(commander_core::REPORT_REFUSED_MOUNT_POINT, Path::new("m"));
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Refused, text: line }]);
        let names: Vec<PathBuf> = phone.files().into_keys().collect();
        assert_eq!(names, ["/DCIM", "/DCIM/t", "/DCIM/t/a.jpg", "/DCIM/x.jpg"].map(PathBuf::from));
    }

    #[test]
    fn a_disk_that_went_while_a_phone_is_read_ends_the_run() {
        let sandbox = test_sandbox();
        let volumes = Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)));
        let (docs, told) = (sandbox.path("home/docs"), Arc::clone(&volumes));
        let read: [(&str, &[u8]); 2] = [("/DCIM/a.jpg", b"a"), ("/DCIM/b.jpg", b"b")];
        let phone =
            Arc::new(MemoryZoneFiles::new(&read).watching(ZoneCallKind::Open, 2, move || told.now_on(&docs, 9)));
        let items = vec![at(2, "/DCIM/a.jpg"), at(2, "/DCIM/b.jpg")];
        let to = Destination::Into(at(1, sandbox.path("home/docs")));
        let copy = Operation::Copy { items, to, options: CopyOptions::default() };
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);
        let ports = (Arc::new(MacSystem) as Arc<dyn System>, Renames::System, volumes);

        let ended = run_on_volumes(&sandbox, &phone, &copy, ports, &questions);

        let Err(OperationError::Failed { reason, report }) = ended else { unreachable!("{ended:?}") };
        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.items_done, 1);
        assert_eq!(files(&sandbox.path("home/docs")), ["a.jpg=a", "b.txt=\0"]);
        phone.assert_kept();
    }

    #[test]
    fn an_existing_file_renamed_by_a_call_that_answers_an_error_is_never_replaced_by_a_later_item() {
        let doubles: [fn() -> Plain; 3] = [
            || Plain::fat().failing_once_done(1, Errno::IO),
            || Plain::hfs().failing_once_done(1, Errno::PERM),
            || Plain::as_the_mac().denying(1),
        ];
        for double in doubles {
            for moves in [false, true] {
                let sandbox = test_sandbox();
                // The second file has the new name in another spelling: the place alone tells it.
                let files_of = [("/DCIM/r\u{e9}.jpg", b"new".as_slice()), ("/DCIM/re\u{301} (2).jpg", b"second")];
                let phone = Arc::new(MemoryZoneFiles::new(&files_of));
                std::fs::write(sandbox.path("home/docs/r\u{e9}.jpg"), "old").unwrap();
                let to = Destination::Into(at(1, sandbox.path("home/docs")));
                let items = files_of.map(|(path, _)| at(2, path)).to_vec();
                let options = CopyOptions::default();
                let operation =
                    if moves { Operation::Move { items, to, options } } else { Operation::Copy { items, to, options } };
                let questions = ScriptedQuestions::new(vec![
                    ScriptedReply::key(AnswerKey::Confirm),
                    ScriptedReply::key(AnswerKey::RenameExisting),
                    ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() },
                ]);
                let renames = Renames::Plain(Arc::new(double()));
                let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), renames);

                let report = run_on(&sandbox, &phone, &operation, disk, &questions).unwrap();

                let lines = [
                    either(&sandbox, "r\u{e9}.jpg", ("r\u{e9}.jpg", "r\u{e9} (2).jpg")),
                    unknown("r\u{e9}.jpg"),
                    failed(REPORT_FAILED_EXISTS, "re\u{301} (2).jpg"),
                ];
                assert_eq!((report.items_done, report.lines.as_slice()), (0, &lines[..]), "{moves}");
                assert_eq!(files(&sandbox.path("home/docs")), ["b.txt=\0", "r\u{e9} (2).jpg=old"]);
            }
        }
    }

    #[test]
    fn a_file_of_a_phone_named_by_a_call_that_answers_an_error_is_said_and_never_replaced() {
        let (composed, parted) = ("/DCIM/re\u{301}.jpg", "/DCIM/r\u{e9}.jpg");
        let sandbox = test_sandbox();
        let phone = Arc::new(MemoryZoneFiles::new(&[(composed, b"first"), (parted, b"second")]));
        let to = Destination::Into(at(1, sandbox.path("home/docs")));
        let items = [composed, parted].map(|path| at(2, path)).to_vec();
        let operation = Operation::Move { items, to, options: CopyOptions::default() };
        let questions = ScriptedQuestions::new(vec![
            ScriptedReply::key(AnswerKey::Confirm),
            ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() },
        ]);
        let disk: (Arc<dyn System>, _) =
            (Arc::new(MacSystem), Renames::Plain(Arc::new(Plain::fat().failing_once_done(1, Errno::IO))));

        let report = run_on(&sandbox, &phone, &operation, disk, &questions).unwrap();

        let name = "re\u{301}.jpg";
        let lines = [
            either(&sandbox, name, (".re\u{301}.jpg.ccpart-1-1", name)),
            unknown(name),
            failed(REPORT_FAILED_EXISTS, "r\u{e9}.jpg"),
        ];
        assert_eq!((report.items_done, report.lines.as_slice()), (0, &lines[..]));
        assert!(files(&sandbox.path("home/docs")).iter().any(|file| file.ends_with("=first")));
        for path in [composed, parted] {
            assert!(ZoneFiles::look(phone.as_ref(), Path::new(path), &CancelToken::new()).unwrap().is_some());
        }
    }

    /// On FAT a refused swap makes the next one of the same name hang in the kernel for good.
    #[test]
    fn a_disk_without_a_swap_is_never_asked_for_one() {
        for double in [Plain::fat as fn() -> Plain, || Plain::named("exfat"), Plain::hfs] {
            let sandbox = test_sandbox();
            let operation = replacing(&sandbox);
            let plain = Arc::new(double());
            for _ in 0..2 {
                let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::Plain(Arc::clone(&plain)));

                let report = run_on(&sandbox, &phone(), &operation, disk, &confirmed_and_replaced()).unwrap();

                assert_eq!((report.items_done, report.lines), (1, Vec::new()));
                assert_eq!(files(&sandbox.path("home/docs")), ["a.jpg=a", "b.txt=\0"]);
            }
            assert!(!plain.calls().is_empty() && !plain.calls().contains(&Call::Swap), "{:?}", plain.calls());
        }
    }

    #[test]
    fn a_disk_whose_file_system_cannot_be_told_loses_nothing() {
        let sandbox = test_sandbox();
        let operation = replacing(&sandbox);
        let plain = Arc::new(Plain::fat().untold(Errno::IO));
        let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::Plain(Arc::clone(&plain)));
        let answers = [AnswerKey::Confirm, AnswerKey::Replace, AnswerKey::Skip].map(ScriptedReply::key);
        let questions = ScriptedQuestions::new(answers.to_vec());

        let report = run_on(&sandbox, &phone(), &operation, disk, &questions).unwrap();

        assert_eq!((report.items_done, report.lines.len(), questions.questions().len()), (0, 1, 3));
        assert_eq!(plain.calls(), []);
        assert_eq!(files(&sandbox.path("home/docs")), ["a.jpg=old", "b.txt=\0"]);
    }

    /// The old `/dst/a.jpg` of a phone that is written to before every answer, as `placing` places a file there.
    fn written_to_all_the_time(placing: commander_core::Placing) -> Arc<MemoryZoneFiles> {
        let files: [(&str, &[u8]); 2] = [("/DCIM/a.jpg", b"a"), ("/dst/a.jpg", b"old")];
        Arc::new(MemoryZoneFiles::new(&files).with_facts(|facts| facts.placing = placing))
    }

    /// Confirm, then Replace (and Delete the old one) at every question, `/dst/a.jpg` of `phone` longer each time.
    fn writing(phone: &Arc<MemoryZoneFiles>) -> EachTime<impl Fn() + Send + Sync> {
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let phone = Arc::clone(phone);
        let act = move || {
            let bytes = vec![b'x'; 10 + asked.fetch_add(1, Ordering::SeqCst)];
            let modified = Some(commander_core::Timestamp::from_secs(1_600_000_000));
            phone.write_over("/dst/a.jpg", commander_testing::MemoryNode::File { bytes, modified, protected: None });
        };
        let replies = [vec![AnswerKey::Confirm], vec![AnswerKey::Replace; 18]].concat();
        EachTime { script: ScriptedQuestions::new(replies.into_iter().map(ScriptedReply::key).collect()), act }
    }

    #[test]
    fn a_file_moved_within_a_phone_over_one_that_is_written_to_all_the_time_is_said_so() {
        for placing in [commander_core::Placing::Direct, commander_core::Placing::Rename] {
            let sandbox = test_sandbox();
            let phone = written_to_all_the_time(placing);
            let to = Destination::Into(at(2, "/dst"));
            let operation = Operation::Move { items: vec![at(2, "/DCIM/a.jpg")], to, options: CopyOptions::default() };
            let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::System);

            let report = run_on(&sandbox, &phone, &operation, disk, &writing(&phone)).unwrap();

            let line = ReportLine {
                kind: LineKind::Failed,
                text: run::said(REPORT_FAILED_BEING_WRITTEN, Path::new("/dst/a.jpg")),
            };
            assert_eq!((report.items_done, report.lines), (0, vec![line]), "{placing:?}");
            assert!(ZoneFiles::look(phone.as_ref(), Path::new("/DCIM/a.jpg"), &CancelToken::new()).unwrap().is_some());
        }
    }

    #[test]
    fn a_file_copied_where_a_phone_cannot_rename_over_one_that_is_written_to_all_the_time_is_said_so() {
        let sandbox = test_sandbox();
        std::fs::write(sandbox.path("home/docs/a.jpg"), "new").unwrap();
        let phone = written_to_all_the_time(commander_core::Placing::Direct);
        let to = Destination::Into(at(2, "/dst"));
        let items = vec![at(1, sandbox.path("home/docs/a.jpg"))];
        let operation = Operation::Copy { items, to, options: CopyOptions::default() };
        let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::System);

        let report = run_on(&sandbox, &phone, &operation, disk, &writing(&phone)).unwrap();

        let line = ReportLine {
            kind: LineKind::Failed,
            text: run::said(REPORT_FAILED_BEING_WRITTEN, Path::new("/dst/a.jpg")),
        };
        assert_eq!((report.items_done, report.lines), (0, vec![line]));
    }

    #[test]
    fn an_old_file_that_is_written_to_all_the_time_is_said_so() {
        for double in [Plain::fat as fn() -> Plain, Plain::hfs, Plain::as_the_mac] {
            for is_another in [false, true] {
                let sandbox = test_sandbox();
                let operation = replacing(&sandbox);
                let (target, his) = (sandbox.path("home/docs/a.jpg"), sandbox.path("home/docs/his"));
                let asked = std::sync::atomic::AtomicUsize::new(0);
                let act = || {
                    let text = "x".repeat(10 + asked.fetch_add(1, Ordering::SeqCst));
                    if is_another {
                        std::fs::write(&his, text).unwrap();
                        assert!(
                            std::process::Command::new("/bin/mv").arg(&his).arg(&target).status().unwrap().success()
                        );
                    } else {
                        std::fs::write(&target, text).unwrap();
                    }
                };
                let replies = [vec![AnswerKey::Confirm], vec![AnswerKey::Replace; 9]].concat();
                let script = ScriptedQuestions::new(replies.into_iter().map(ScriptedReply::key).collect());
                let questions = EachTime { script, act };
                let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::Plain(Arc::new(double())));

                let report = run_on(&sandbox, &phone(), &operation, disk, &questions).unwrap();

                let key = if is_another { REPORT_FAILED_EXISTS } else { REPORT_FAILED_BEING_WRITTEN };
                assert_eq!((report.items_done, report.lines), (0, vec![failed(key, "a.jpg")]));
                assert_eq!(files(&sandbox.path("home/docs")).len(), 2);
            }
        }
    }

    #[test]
    fn an_empty_file_from_a_phone_is_never_replaced_by_a_later_item() {
        // Two spellings of one name: two files on the phone, one name on the disk.
        let (composed, parted) = ("/DCIM/re\u{301}.jpg", "/DCIM/r\u{e9}.jpg");
        for existing in [false, true] {
            let sandbox = test_sandbox();
            let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/o", b"o"), (composed, b""), (parted, b"second")]));
            std::fs::write(sandbox.path("home/docs/o"), "old").unwrap();
            if existing {
                std::fs::write(sandbox.path("home/docs/re\u{301}.jpg"), "old").unwrap();
            }
            let to = Destination::Into(at(1, sandbox.path("home/docs")));
            let items = [composed, parted].map(|path| at(2, path));
            let items = [vec![at(2, "/DCIM/o")], items.to_vec()].concat();
            let copy = Operation::Copy { items, to, options: CopyOptions::default() };
            let for_all = ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() };
            let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm), for_all]);

            let report = run_on(&sandbox, &phone, &copy, another_inode(&sandbox), &questions).unwrap();

            assert_eq!(report.done, [PathBuf::from("/DCIM/o"), PathBuf::from(composed)], "{:?}", report.lines);
            assert_eq!(report.lines.len(), 1, "{:?}", report.lines);
            assert_eq!(files(&sandbox.path("home/docs")).iter().filter(|file| file.ends_with("jpg=")).count(), 1);
        }
    }

    #[test]
    fn an_empty_file_left_on_the_disk_is_said_and_not_tried_again() {
        // Two spellings of one name: the second file of it meets our empty one, and is not asked about it.
        let (composed, parted) = ("/DCIM/re\u{301}.jpg", "/DCIM/r\u{e9}.jpg");
        for moves in [false, true] {
            let sandbox = test_sandbox();
            let phone = Arc::new(MemoryZoneFiles::new(&[(composed, b"first"), (parted, b"second")]));
            let to = Destination::Into(at(1, sandbox.path("home/docs")));
            let (items, options) = ([composed, parted].map(|path| at(2, path)).to_vec(), CopyOptions::default());
            let operation =
                if moves { Operation::Move { items, to, options } } else { Operation::Copy { items, to, options } };
            let plain = Arc::new(Plain::fat().failing(1, Errno::IO).no_removal());
            let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::Plain(Arc::clone(&plain)));
            let questions = ScriptedQuestions::new(vec![
                ScriptedReply::key(AnswerKey::Confirm),
                ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() },
            ]);

            let report = run_on(&sandbox, &phone, &operation, disk, &questions).unwrap();

            let said = |key, path: &str| ReportLine { kind: LineKind::Failed, text: run::said(key, Path::new(path)) };
            let lines = [said(REPORT_LEFT_EMPTY, composed), said(REPORT_FAILED_EXISTS, parted)];
            assert_eq!((report.items_done, report.lines.as_slice()), (0, &lines[..]), "{moves}");
            assert_eq!((questions.questions().len(), plain.calls().len()), (1, 3));
            assert_eq!(std::fs::read_dir(sandbox.path("home/docs")).unwrap().count(), 2);
            for path in [composed, parted] {
                let there = ZoneFiles::look(phone.as_ref(), Path::new(path), &CancelToken::new());
                assert!(there.unwrap().is_some());
            }
        }
    }

    #[test]
    fn an_old_file_left_aside_on_the_disk_is_said_and_not_tried_again() {
        for double in [Plain::fat as fn() -> Plain, Plain::hfs] {
            for is_placed in [false, true] {
                let sandbox = test_sandbox();
                let mut operation = replacing(&sandbox);
                if let Operation::Copy { items, to, options } = operation {
                    operation = Operation::Move { items, to, options };
                }
                let plain = if is_placed { double() } else { double().failing(2, Errno::IO) };
                let disk: (Arc<dyn System>, _) =
                    (Arc::new(MacSystem), Renames::Plain(Arc::new(plain.failing(3, Errno::IO))));
                let questions = confirmed_and_replaced();
                let phone = phone();

                let report = run_on(&sandbox, &phone, &operation, disk, &questions).unwrap();

                let old = TextArg::Path(sandbox.path("home/docs/a (2).jpg").to_string_lossy().into_owned());
                let text = run::said(REPORT_LEFT_ASIDE, Path::new("a.jpg")).with("old", old);
                assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text }]);
                assert_eq!((report.items_done, questions.questions().len()), (u64::from(is_placed), 2));
                let new = is_placed.then_some("a.jpg=a").into_iter();
                let expected: Vec<&str> = ["a (2).jpg=old"].into_iter().chain(new).chain(["b.txt=\0"]).collect();
                assert_eq!(files(&sandbox.path("home/docs")), expected);
                let there = ZoneFiles::look(phone.as_ref(), Path::new("/DCIM/a.jpg"), &CancelToken::new());
                assert_eq!(there.unwrap().is_none(), is_placed);
            }
        }
    }

    #[test]
    fn an_old_file_stays_when_the_folder_of_its_new_one_is_not_synced() {
        let sandbox = test_sandbox();
        let copy = replacing(&sandbox);
        let system = Watched::new(sandbox.path("home"), broken("full docs"));

        let report = run_over(&sandbox, &phone(), &copy, system, &confirmed_and_replaced()).unwrap();

        assert_eq!(report.lines.iter().filter(|line| line.kind == LineKind::Failed).count(), 1);
        let text = |path| std::fs::read_to_string(sandbox.path(path)).unwrap();
        assert_eq!((text("home/docs/a.jpg"), text("home/docs/a (2).jpg")), ("a".to_owned(), "old".to_owned()));
    }

    /// The lines of a Replace from the phone, and what `home` holds then: at the sync of the folder `meanwhile` runs,
    /// and the sync ends with `answer`.
    fn replaced_while(
        meanwhile: impl Fn(&TestSandbox) + Send + Sync + 'static,
        answer: Option<Errno>,
    ) -> (Vec<ReportLine>, Vec<String>) {
        let sandbox = Arc::new(test_sandbox());
        let copy = replacing(&sandbox);
        let there = Arc::clone(&sandbox);
        let at_sync = move |what: &str| {
            if what != "full docs" {
                return None;
            }
            meanwhile(&there);
            answer
        };
        let system = Watched::new(sandbox.path("home"), Box::new(at_sync));
        let report = run_over(&sandbox, &phone(), &copy, system, &confirmed_and_replaced()).unwrap();
        (report.lines, files(&sandbox.path("home")))
    }

    #[test]
    fn an_old_file_that_is_out_of_sight_after_a_failed_sync_is_said() {
        let renamed = |sandbox: &TestSandbox| {
            sandbox.tree.rename("sandbox/home/docs", "sandbox/home/moved").unwrap();
        };

        let (lines, files) = replaced_while(renamed, Some(Errno::IO));

        let [line] = lines.as_slice() else { unreachable!("{lines:?}") };
        assert_eq!((line.kind, line.text.key().as_str()), (LineKind::Failed, REPORT_KEPT_REPLACED.as_str()));
        let Some(TextArg::Path(kept)) = line.text.args().get("kept") else { unreachable!("{line:?}") };
        assert!(kept.ends_with(&format!("home/docs/{OLD}")), "{kept}");
        assert!(files.contains(&format!("moved/{OLD}=old")), "{files:?}");
    }

    #[test]
    fn an_old_file_stays_when_its_new_one_is_gone_or_another_after_the_sync() {
        let gone = |sandbox: &TestSandbox| sandbox.tree.rename("sandbox/home/docs/a.jpg", "sandbox/a.jpg").unwrap();
        let cut = |sandbox: &TestSandbox| std::fs::write(sandbox.path("home/docs/a.jpg"), "").unwrap();
        let ends = [replaced_while(gone, None), replaced_while(cut, None)];

        for (lines, files) in ends {
            assert_eq!(lines.iter().filter(|line| line.kind == LineKind::Failed).count(), 1, "{lines:?}");
            assert!(files.iter().any(|file| file.starts_with("docs/a") && file.ends_with("=old")), "{files:?}");
        }
    }

    #[test]
    fn an_item_under_another_name_in_another_folder_is_not_plain() {
        let sandbox = test_sandbox();
        let phone = phone();
        let options = CopyOptions::default;
        let elsewhere = || Destination::As { folder: at(2, "/Music"), name: "b.jpg".into() };
        let here = || Destination::As { folder: at(2, "/DCIM"), name: "b.jpg".into() };
        let one = || vec![at(2, "/DCIM/a.jpg")];
        let two = || vec![at(2, "/DCIM/a.jpg"), at(2, "/DCIM/c.jpg")];
        for (operation, folder) in [
            (Operation::Move { items: one(), to: elsewhere(), options: options() }, "/Music"),
            (Operation::Copy { items: one(), to: elsewhere(), options: options() }, "/Music"),
            (Operation::Move { items: two(), to: here(), options: options() }, "/DCIM"),
            (Operation::Copy { items: two(), to: here(), options: options() }, "/DCIM"),
        ] {
            let reason = ReachError::NotPlain { path: folder.into() }.text();
            assert_eq!(run(&sandbox, &phone, &operation), Err(OperationError::Refused { reason }), "{operation:?}");
            assert_eq!(phone.acts(), [], "{operation:?}");
        }
    }

    #[test]
    fn a_phone_that_does_not_tell_what_it_is_gets_no_files() {
        let sandbox = test_sandbox();
        let copy = Operation::Copy {
            items: vec![at(1, sandbox.path("home/a.txt"))],
            to: Destination::Into(at(2, "/DCIM")),
            options: CopyOptions::default(),
        };
        let files = || MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]);

        let gone = Arc::new(files().failing(ZoneCallKind::Facts, ZoneError::Gone));
        let reason = core_text(OPERATION_ZONE_GONE);
        assert_eq!(run(&sandbox, &gone, &copy), Err(OperationError::Failed { reason, report: Box::default() }));
        gone.assert_kept();

        let odd = Arc::new(files().failing(ZoneCallKind::Facts, ZoneError::Unsupported));
        let reason = ReachError::Unreadable { path: "/DCIM".into(), kind: std::io::ErrorKind::Other }.text();
        assert_eq!(run(&sandbox, &odd, &copy), Err(OperationError::Refused { reason }));
        odd.assert_kept();
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_phone_gets_no_sidecars() {
        let sandbox = test_sandbox();
        let marks = b"\x00\x05\x16\x07 the marks";
        for (name, bytes) in [("t/a.jpg", &b"a"[..]), ("t/._a.jpg", marks), ("t/._b.jpg", marks), ("._c.jpg", marks)] {
            let path = sandbox.path("home/docs").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        std::fs::write(sandbox.path("home/docs/c.jpg"), "c").unwrap();
        let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/x.jpg", b"x")]));
        let items = ["t", "c.jpg", "._c.jpg"].map(|name| at(1, sandbox.path("home/docs").join(name))).to_vec();
        let copy = Operation::Copy { items, to: Destination::Into(at(2, "/DCIM")), options: CopyOptions::default() };
        let fat = (Arc::new(MacSystem) as Arc<dyn System>, Renames::System, commander_testing::fat_volume(1));

        let report = run_on_volume(
            &sandbox,
            &phone,
            &copy,
            fat,
            &ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]),
        )
        .unwrap();

        assert_eq!(report.items_done, 2);
        let names: Vec<PathBuf> = phone.files().into_keys().collect();
        // A lone `._b.jpg` is a file of its own.
        let expected = ["/DCIM", "/DCIM/c.jpg", "/DCIM/t", "/DCIM/t/._b.jpg", "/DCIM/t/a.jpg", "/DCIM/x.jpg"];
        assert_eq!(names, expected.map(PathBuf::from));
    }

    #[test]
    fn an_old_file_of_the_mac_goes_after_the_folder_of_its_new_one_is_synced() {
        let sandbox = test_sandbox();
        let copy = replacing(&sandbox);
        let system = Watched::new(sandbox.path("home"), well());

        run_over(&sandbox, &phone(), &copy, Arc::<Watched>::clone(&system), &confirmed_and_replaced()).unwrap();

        let seen = system.seen();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(seen[0].1.contains(&"docs/a.jpg=old".to_owned()));
        assert_eq!(seen[1].0, "full docs");
        assert!(seen[1].1.contains(&"docs/a.jpg=a".to_owned()) && seen[1].1.contains(&format!("docs/{OLD}=old")));
        assert!(!sandbox.path("home/docs").join(OLD).exists());
    }

    #[test]
    fn a_new_folder_of_the_mac_is_on_the_disk_in_its_own_before_a_source_goes() {
        let sandbox = test_sandbox();
        let phone = phone();
        let parent = at(1, sandbox.path("home/docs"));
        let into = Operation::MoveToNewFolder { items: vec![at(2, "/DCIM/a.jpg")], parent, name: "new".to_owned() };
        let system = Watched::new(sandbox.path("home"), well());
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let report = run_over(&sandbox, &phone, &into, Arc::<Watched>::clone(&system), &questions).unwrap();

        assert_eq!(report.items_done, 1);
        let order: Vec<String> = system.seen().into_iter().map(|(what, _)| what).collect();
        assert_eq!(order, ["full docs/new/.a.jpg.ccpart-1-1", "full docs/new", "full docs"]);
    }

    #[test]
    fn an_empty_file_moved_from_a_phone_goes_there() {
        for old in [None, Some("old"), Some("")] {
            let sandbox = test_sandbox();
            let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"")]));
            if let Some(old) = old {
                std::fs::write(sandbox.path("home/docs/a.jpg"), old).unwrap();
            }
            let to = Destination::Into(at(1, sandbox.path("home/docs")));
            let items = vec![at(2, "/DCIM/a.jpg")];
            let moving = Operation::Move { items, to, options: CopyOptions::default() };
            let mut replies = vec![ScriptedReply::key(AnswerKey::Confirm)];
            replies.extend(old.map(|_| ScriptedReply::key(AnswerKey::Replace)));

            let questions = ScriptedQuestions::new(replies);
            let report = run_on(&sandbox, &phone, &moving, another_inode(&sandbox), &questions).unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{old:?}");
            assert_eq!(files(&sandbox.path("home/docs")), ["a.jpg=", "b.txt=\0"]);
            let there = ZoneFiles::look(phone.as_ref(), Path::new("/DCIM/a.jpg"), &CancelToken::new());
            assert_eq!(there, Ok(None));
        }
    }

    #[test]
    fn a_file_of_a_phone_gets_its_name_on_a_fat_disk() {
        for (text, moves) in [("a", false), ("", false), ("a", true), ("", true)] {
            let sandbox = test_sandbox();
            let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", text.as_bytes())]));
            let to = Destination::Into(at(1, sandbox.path("home/docs")));
            let (items, options) = (vec![at(2, "/DCIM/a.jpg")], CopyOptions::default());
            let operation =
                if moves { Operation::Move { items, to, options } } else { Operation::Copy { items, to, options } };
            let plain = Arc::new(Plain::fat());
            let disk: (Arc<dyn System>, _) = (Arc::new(MacSystem), Renames::Plain(Arc::clone(&plain)));
            let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

            let report = run_on(&sandbox, &phone, &operation, disk, &questions).unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{text:?} {moves}");
            assert_eq!(plain.calls().len(), 3);
            assert_eq!(files(&sandbox.path("home/docs")), [format!("a.jpg={text}"), "b.txt=\0".to_owned()]);
            let there = ZoneFiles::look(phone.as_ref(), Path::new("/DCIM/a.jpg"), &CancelToken::new());
            assert_eq!(there.unwrap().is_none(), moves);
        }
    }

    #[test]
    fn a_file_of_a_phone_replaces_one_on_a_fat_disk() {
        for double in [Plain::fat as fn() -> Plain, Plain::hfs] {
            for (old, new, moves, is_locked) in [
                ("old", "a", false, false),
                ("", "a", true, false),
                ("old", "", true, false),
                ("", "", false, false),
                ("old", "a", true, true),
                ("", "a", false, true),
            ] {
                let sandbox = test_sandbox();
                let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", new.as_bytes())]));
                let target = sandbox.path("home/docs/a.jpg");
                std::fs::write(&target, old).unwrap();
                if is_locked {
                    let file = std::fs::File::open(&target).unwrap();
                    commander_macos::set_flags(file.as_fd(), commander_macos::UF_IMMUTABLE).unwrap();
                }
                let to = Destination::Into(at(1, sandbox.path("home/docs")));
                let (items, options) = (vec![at(2, "/DCIM/a.jpg")], CopyOptions::default());
                let operation =
                    if moves { Operation::Move { items, to, options } } else { Operation::Copy { items, to, options } };
                let renames = Renames::Plain(Arc::new(double()));
                let system = Watched::on(renames.clone(), sandbox.path("home"), well());
                let replace = || ScriptedReply::key(AnswerKey::Replace);
                let replies = vec![ScriptedReply::key(AnswerKey::Confirm), replace(), replace()];
                let questions = ScriptedQuestions::new(replies);

                let report = run_on(&sandbox, &phone, &operation, (system, renames), &questions).unwrap();

                assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{old:?} {new:?} {is_locked}");
                assert_eq!(questions.questions().len(), if is_locked { 3 } else { 2 });
                assert_eq!(files(&sandbox.path("home/docs")), [format!("a.jpg={new}"), "b.txt=\0".to_owned()]);
                let there = ZoneFiles::look(phone.as_ref(), Path::new("/DCIM/a.jpg"), &CancelToken::new());
                assert_eq!(there.unwrap().is_none(), moves);
            }
        }
    }

    #[test]
    fn a_copy_of_nothing_is_done() {
        let sandbox = test_sandbox();
        let to = Destination::Into(at(1, sandbox.path("home")));
        let phone = phone();

        let copy = Operation::Copy { items: Vec::new(), to, options: CopyOptions::default() };

        assert_eq!(run(&sandbox, &phone, &copy), Ok(OperationReport::default()));
        assert_eq!(phone.calls(), []);
        phone.assert_kept();
    }
}

mod traced;
