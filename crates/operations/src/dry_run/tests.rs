use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use commander_core::{CopyOptions, DeleteMode, Destination, Location, Operation, OperationKind, Timestamp, ZoneId};
use commander_testing::{FixtureTree, Node};

use super::{ActRecord, Check, DryRun, DryRunRecord, ProgramRecord, WouldBe, would_be_acts};
use crate::{JsonlRunLog, RunId, RunLogError};

fn run() -> RunId {
    RunId::new(Timestamp::from_secs(1), 1)
}

fn at(path: &str) -> Location {
    Location { zone: ZoneId::new(1), path: PathBuf::from(path) }
}

fn tree() -> (FixtureTree, PathBuf) {
    let tree = FixtureTree::build(&[Node::Folder("home")]).unwrap();
    let root = fs::canonicalize(tree.root()).unwrap();
    (tree, root)
}

fn into(to: &str) -> Destination {
    Destination::Into(at(to))
}

fn as_name(folder: &str, name: &str) -> Destination {
    Destination::As { folder: at(folder), name: name.into() }
}

fn copy_of(items: Vec<Location>, to: Destination) -> Operation {
    Operation::Copy { items, to, options: CopyOptions::default() }
}

fn move_of(items: Vec<Location>, to: Destination) -> Operation {
    Operation::Move { items, to, options: CopyOptions::default() }
}

fn copy_record(seq: u64, from: &str, to: &str) -> DryRunRecord {
    DryRunRecord {
        seq,
        operation: OperationKind::Copy,
        acts: vec![ActRecord {
            act: OperationKind::Copy,
            from: Some(from.to_owned()),
            to: Some(to.to_owned()),
            check: Check::Ok,
            reason: None,
        }],
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_failing_log_does_not_stop_the_dry_run() {
        static STOPPED: AtomicUsize = AtomicUsize::new(0);
        static WRITE_ERRORS: AtomicUsize = AtomicUsize::new(0);
        let (_tree, root) = tree();
        let path = root.join("home").join("log.jsonl");
        fs::write(&path, "").unwrap();
        let read_only = fs::OpenOptions::new().read(true).open(&path).unwrap();
        let log = JsonlRunLog::over(read_only, path.clone());
        let dry_run = DryRun::new(Some(log), |error| {
            STOPPED.fetch_add(1, Ordering::SeqCst);
            if matches!(error, RunLogError::Write { .. }) {
                WRITE_ERRORS.fetch_add(1, Ordering::SeqCst);
            }
        });

        dry_run.record(&copy_record(1, "/a", "/b/a"));
        dry_run.record(&copy_record(2, "/a", "/b/a"));

        assert_eq!(STOPPED.load(Ordering::SeqCst), 1);
        assert_eq!(WRITE_ERRORS.load(Ordering::SeqCst), 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
    }

    #[test]
    fn a_dry_run_without_a_log_records_nothing_and_tells_no_one() {
        static STOPPED: AtomicUsize = AtomicUsize::new(0);
        let dry_run = DryRun::new(None, |_| {
            STOPPED.fetch_add(1, Ordering::SeqCst);
        });

        dry_run.record(&copy_record(1, "/a", "/b/a"));

        assert_eq!(STOPPED.load(Ordering::SeqCst), 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn writes_one_line_per_operation_in_sequence() {
        let (_tree, root) = tree();
        let log = JsonlRunLog::create(&root.join("logs"), &run()).unwrap();
        let path = log.path().to_path_buf();
        let first = DryRun::new(Some(log), |_| {});
        let second = first.clone();
        let from = root.join("a.txt").to_string_lossy().into_owned();
        let to = root.join("b").join("a.txt").to_string_lossy().into_owned();

        let (one, two) = (first.next_seq(), second.next_seq());
        first.record(&copy_record(one, &from, &to));
        second.record(&DryRunRecord { seq: two, operation: OperationKind::Trash, acts: vec![] });

        assert_eq!((one, two), (1, 2));
        let text = fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0],
            format!(
                r#"{{"seq":1,"operation":"copy","acts":[{{"act":"copy","from":"{from}","to":"{to}","check":"ok"}}]}}"#
            )
        );
        assert_eq!(lines[1], r#"{"seq":2,"operation":"trash","acts":[]}"#);
    }

    #[test]
    fn a_program_record_is_one_kebab_line() {
        let (_tree, root) = tree();
        let log = JsonlRunLog::create(&root.join("logs"), &run()).unwrap();
        let path = log.path().to_path_buf();
        let dry_run = DryRun::new(Some(log), |_| {});
        let ok = ProgramRecord {
            seq: dry_run.next_seq(),
            program: "/h/write-args.sh".to_owned(),
            args: vec!["a b".to_owned()],
            folder: "/h".to_owned(),
            check: Check::Ok,
            reason: None,
        };
        let refused = ProgramRecord {
            seq: dry_run.next_seq(),
            check: Check::Refused,
            reason: Some("missing".to_owned()),
            ..ok.clone()
        };

        dry_run.record_program(&ok);
        dry_run.record_program(&refused);

        assert_eq!(
            fs::read_to_string(path).unwrap(),
            concat!(
                r#"{"seq":1,"program":"/h/write-args.sh","args":["a b"],"folder":"/h","check":"ok"}"#,
                "\n",
                r#"{"seq":2,"program":"/h/write-args.sh","args":["a b"],"folder":"/h","check":"refused","reason":"missing"}"#,
                "\n",
            )
        );
    }

    #[test]
    fn a_refused_act_carries_its_reason_and_no_empty_paths() {
        let record = DryRunRecord {
            seq: 3,
            operation: OperationKind::DeletePermanently,
            acts: vec![ActRecord {
                act: OperationKind::DeletePermanently,
                from: Some("/a".to_owned()),
                to: None,
                check: Check::Refused,
                reason: Some("missing".to_owned()),
            }],
        };

        assert_eq!(
            serde_json::to_string(&record).unwrap(),
            r#"{"seq":3,"operation":"delete-permanently","acts":[{"act":"delete-permanently","from":"/a","check":"refused","reason":"missing"}]}"#
        );
    }

    #[test]
    fn the_record_names_each_operations_kind() {
        let make = Operation::MakeFolder { parent: at("/h"), name: "new".to_owned() };
        let make_file = Operation::MakeFile { parent: at("/h"), name: "new".to_owned() };
        let copy = copy_of(vec![at("/h/a")], into("/d"));
        let copy_as = copy_of(vec![at("/h/a")], as_name("/d", "b"));
        let moved = move_of(vec![at("/h/a")], into("/d"));
        let rename = move_of(vec![at("/h/a")], as_name("/h", "b"));
        let trash = Operation::Delete { items: vec![at("/h/a")], mode: DeleteMode::Trash };
        let permanent = Operation::Delete { items: vec![at("/h/a")], mode: DeleteMode::Permanent };
        let into_new = Operation::MoveToNewFolder { items: vec![at("/h/a")], parent: at("/h"), name: "n".to_owned() };
        let named = |operation: &Operation| serde_json::to_value(operation.kind()).unwrap();

        assert_eq!(named(&make), "make-folder");
        assert_eq!(named(&make_file), "make-file");
        assert_eq!(named(&copy), "copy");
        assert_eq!(named(&copy_as), "copy-as");
        assert_eq!(named(&moved), "move");
        assert_eq!(named(&rename), "rename");
        assert_eq!(named(&trash), "trash");
        assert_eq!(named(&permanent), "delete-permanently");
        assert_eq!(named(&into_new), "move-to-new-folder");
    }

    #[test]
    fn a_move_to_a_new_folder_would_make_the_folder_then_move_each_item() {
        let into_new = Operation::MoveToNewFolder {
            items: vec![at("/h/a"), at("/h/photos")],
            parent: at("/h"),
            name: "batch".to_owned(),
        };
        let act = |from: Option<&str>, to: &str| WouldBe {
            act: OperationKind::MoveToNewFolder,
            from: from.map(PathBuf::from),
            to: Some(PathBuf::from(to)),
        };

        assert_eq!(
            would_be_acts(&into_new),
            vec![act(None, "/h/batch"), act(Some("/h/a"), "/h/batch/a"), act(Some("/h/photos"), "/h/batch/photos")]
        );
    }

    #[test]
    fn would_be_acts_of_each_operation() {
        let make = Operation::MakeFolder { parent: at("/h"), name: "new".to_owned() };
        let make_file = Operation::MakeFile { parent: at("/h"), name: "new".to_owned() };
        let copy = copy_of(vec![at("/h/a"), at("/h/b")], into("/d"));
        let copy_as = copy_of(vec![at("/h/a")], as_name("/d", "z"));
        let moved = move_of(vec![at("/h/a")], into("/d"));
        let rename = move_of(vec![at("/h/a")], as_name("/h", "z"));
        let trash = Operation::Delete { items: vec![at("/h/a")], mode: DeleteMode::Trash };
        let permanent = Operation::Delete { items: vec![at("/h/a")], mode: DeleteMode::Permanent };
        let nameless = copy_of(vec![at("/")], into("/d"));
        let act = |act, from: Option<&str>, to: Option<&str>| WouldBe {
            act,
            from: from.map(PathBuf::from),
            to: to.map(PathBuf::from),
        };

        assert_eq!(would_be_acts(&make), vec![act(OperationKind::MakeFolder, None, Some("/h/new"))]);
        assert_eq!(
            would_be_acts(&copy),
            vec![
                act(OperationKind::Copy, Some("/h/a"), Some("/d/a")),
                act(OperationKind::Copy, Some("/h/b"), Some("/d/b")),
            ]
        );
        assert_eq!(would_be_acts(&moved), vec![act(OperationKind::Move, Some("/h/a"), Some("/d/a"))]);
        assert_eq!(would_be_acts(&make_file), vec![act(OperationKind::MakeFile, None, Some("/h/new"))]);
        assert_eq!(would_be_acts(&copy_as), vec![act(OperationKind::CopyAs, Some("/h/a"), Some("/d/z"))]);
        assert_eq!(would_be_acts(&rename), vec![act(OperationKind::Rename, Some("/h/a"), Some("/h/z"))]);
        assert_eq!(would_be_acts(&trash), vec![act(OperationKind::Trash, Some("/h/a"), None)]);
        assert_eq!(would_be_acts(&permanent), vec![act(OperationKind::DeletePermanently, Some("/h/a"), None)]);
        assert_eq!(would_be_acts(&nameless), vec![act(OperationKind::Copy, Some("/"), None)]);
    }

    #[test]
    fn write_text_is_logged_as_one_act() {
        let (_tree, root) = tree();
        let log = JsonlRunLog::create(&root.join("logs"), &run()).unwrap();
        let path = log.path().to_path_buf();
        let dry_run = DryRun::new(Some(log), |_| {});
        let home = root.join("home");
        let write = Operation::WriteText {
            parent: Location { zone: ZoneId::new(1), path: home.clone() },
            name: "selection.txt".to_owned(),
            lines: vec!["secret-words".to_owned()],
        };
        let acts: Vec<ActRecord> = would_be_acts(&write)
            .into_iter()
            .map(|would_be| ActRecord {
                act: would_be.act,
                from: would_be.from.map(|path| path.to_string_lossy().into_owned()),
                to: would_be.to.map(|path| path.to_string_lossy().into_owned()),
                check: Check::Ok,
                reason: None,
            })
            .collect();

        dry_run.record(&DryRunRecord { seq: dry_run.next_seq(), operation: write.kind(), acts });

        let to = home.join("selection.txt").to_string_lossy().into_owned();
        assert_eq!(
            fs::read_to_string(path).unwrap().trim_end(),
            format!(r#"{{"seq":1,"operation":"write-text","acts":[{{"act":"write-text","to":"{to}","check":"ok"}}]}}"#)
        );
    }

    #[test]
    fn a_record_carries_paths_never_contents() {
        let (_tree, root) = tree();
        fs::write(root.join("home").join("secret.txt"), "secret-words").unwrap();
        let log = JsonlRunLog::create(&root.join("logs"), &run()).unwrap();
        let path = log.path().to_path_buf();
        let dry_run = DryRun::new(Some(log), |_| {});
        let from = root.join("home").join("secret.txt");
        let copy = copy_of(
            vec![Location { zone: ZoneId::new(1), path: from.clone() }],
            Destination::Into(Location { zone: ZoneId::new(1), path: root.join("home") }),
        );
        let acts = would_be_acts(&copy)
            .into_iter()
            .map(|a| ActRecord {
                act: a.act,
                from: a.from.map(|p| p.to_string_lossy().into_owned()),
                to: a.to.map(|p| p.to_string_lossy().into_owned()),
                check: Check::Ok,
                reason: None,
            })
            .collect();

        dry_run.record(&DryRunRecord { seq: dry_run.next_seq(), operation: OperationKind::Copy, acts });

        let line = fs::read_to_string(path).unwrap();
        assert!(line.contains(&from.to_string_lossy().into_owned()));
        assert!(!line.contains("secret-words"));
    }
}
