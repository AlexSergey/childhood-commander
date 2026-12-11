use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    AnswerKey, CancelToken, CopyOptions, DeleteMode, Destination, LineKind, Location, Operation, OperationError,
    OperationKind, OperationProgress, OperationReport, Operations, ReportLine, SANDBOX_MARKER, Timestamp, ZoneId,
    delete_question,
};
use commander_testing::{RecordingOperations, ScriptedQuestions, ScriptedReply};

use super::{GuardedOperations, each_path};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DryRun, JsonlRunLog, Reach, ReachError, RunId, WouldBe};

fn at(path: PathBuf) -> Location {
    Location { zone: ZoneId::new(1), path }
}

fn guarded(reach: Reach) -> (GuardedOperations, Arc<RecordingOperations>) {
    let executor = Arc::new(RecordingOperations::new());
    let port: Arc<dyn Operations> = Arc::<RecordingOperations>::clone(&executor);
    (GuardedOperations::new(reach, port), executor)
}

fn in_sandbox(sandbox: &TestSandbox) -> (GuardedOperations, Arc<RecordingOperations>) {
    guarded(Reach::Sandbox(sandbox.root.clone()))
}

/// A dry run whose log is `<tree>/logs/run-1-1.jsonl`, returned with the log's path.
fn dry_run(sandbox: &TestSandbox) -> (GuardedOperations, Arc<RecordingOperations>, PathBuf) {
    let folder = sandbox.root.path().with_file_name("logs");
    let log = JsonlRunLog::create(&folder, &RunId::new(Timestamp::from_secs(1), 1)).unwrap();
    let path = log.path().to_path_buf();
    let (operations, executor) = guarded(Reach::DryRun(DryRun::new(Some(log), |_| {})));
    (operations, executor, path)
}

fn run(operations: &GuardedOperations, operation: &Operation) -> Result<OperationReport, OperationError> {
    operations.run(operation, &CancelToken::new(), &mut Vec::new(), &ScriptedQuestions::new(Vec::new()))
}

fn copy(from: PathBuf, to: PathBuf) -> Operation {
    Operation::Copy { items: vec![at(from)], to: Destination::Into(at(to)), options: CopyOptions::default() }
}

fn refused(error: &ReachError) -> Result<OperationReport, OperationError> {
    Err(OperationError::Refused { reason: error.text() })
}

/// Gives a folder its mode back when the test ends, so the temporary tree can be removed.
struct Mode(PathBuf);

impl Drop for Mode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_sandbox_refuses_an_item_outside_and_never_calls_the_executor() {
        let sandbox = test_sandbox();
        let outside = sandbox.root.path().with_file_name("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("a.txt"), "outside").unwrap();
        let (operations, executor) = in_sandbox(&sandbox);

        let result = run(&operations, &copy(outside.join("a.txt"), sandbox.path("home")));

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside.join("a.txt") }));
        assert_eq!(executor.recorded(), Vec::new());
        assert_eq!(fs::read_to_string(outside.join("a.txt")).unwrap(), "outside");
    }

    #[test]
    fn a_sandbox_refuses_a_new_file_outside_and_never_calls_the_executor() {
        let sandbox = test_sandbox();
        let outside = sandbox.root.path().with_file_name("outside");
        fs::create_dir(&outside).unwrap();
        let (operations, executor) = in_sandbox(&sandbox);
        let make = Operation::MakeFile { parent: at(outside.clone()), name: "New file".to_owned() };

        let result = run(&operations, &make);

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside.join("New file") }));
        assert_eq!(executor.recorded(), Vec::new());
        assert!(!outside.join("New file").exists());
    }

    #[test]
    fn write_text_outside_the_sandbox_is_refused() {
        let sandbox = test_sandbox();
        let outside = sandbox.root.path().with_file_name("outside");
        fs::create_dir(&outside).unwrap();
        let (operations, executor) = in_sandbox(&sandbox);
        let write = Operation::WriteText {
            parent: at(outside.clone()),
            name: "selection.txt".to_owned(),
            lines: vec!["a.txt".to_owned()],
        };

        let result = run(&operations, &write);

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside.join("selection.txt") }));
        assert_eq!(executor.recorded(), Vec::new());
        assert!(!outside.join("selection.txt").exists());
    }

    #[test]
    fn a_sandbox_refuses_a_name_given_outside_and_never_calls_the_executor() {
        let sandbox = test_sandbox();
        let outside = sandbox.root.path().with_file_name("outside");
        fs::create_dir(&outside).unwrap();
        let (operations, executor) = in_sandbox(&sandbox);
        let copy_as = Operation::Copy {
            items: vec![at(sandbox.path("home/a.txt"))],
            to: Destination::As { folder: at(outside.clone()), name: "b.txt".into() },
            options: CopyOptions::default(),
        };

        let result = run(&operations, &copy_as);

        assert_eq!(result, refused(&ReachError::OutsideSandbox { path: outside.join("b.txt") }));
        assert_eq!(executor.recorded(), Vec::new());
        assert!(!outside.join("b.txt").exists());
    }

    #[test]
    fn a_sandbox_refuses_a_destination_through_a_link() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs"), sandbox.path("home/via")).unwrap();
        let (operations, executor) = in_sandbox(&sandbox);

        let result = run(&operations, &copy(sandbox.path("home/a.txt"), sandbox.path("home/via")));

        let error = ReachError::ThroughLink { path: sandbox.path("home/via/a.txt"), link: sandbox.path("home/via") };
        assert_eq!(result, refused(&error));
        assert_eq!(executor.recorded(), Vec::new());
    }

    #[test]
    fn a_lost_marker_refuses_the_next_operation() {
        let sandbox = test_sandbox();
        let (operations, executor) = in_sandbox(&sandbox);
        sandbox.tree.rename(&format!("sandbox/{SANDBOX_MARKER}"), "moved-marker").unwrap();

        let first = run(&operations, &copy(sandbox.path("home/a.txt"), sandbox.path("home/docs")));
        let second = run(&operations, &Operation::MakeFolder { parent: at(sandbox.path("home")), name: "new".into() });

        assert_eq!(first, refused(&ReachError::Marker));
        assert_eq!(second, refused(&ReachError::Marker));
        assert_eq!(executor.recorded(), Vec::new());
    }

    #[test]
    fn a_copy_without_a_destination_name_is_not_plain() {
        let nameless = WouldBe { act: OperationKind::Copy, from: Some(PathBuf::from("/")), to: None };

        let result = each_path(&nameless, |_, _| Ok(()));

        assert_eq!(result, Err(ReachError::NotPlain { path: PathBuf::from("/") }));
    }

    #[test]
    fn a_rename_without_a_destination_name_is_not_plain() {
        let nameless = WouldBe { act: OperationKind::Rename, from: Some(PathBuf::from("/")), to: None };

        let result = each_path(&nameless, |_, _| Ok(()));

        assert_eq!(result, Err(ReachError::NotPlain { path: PathBuf::from("/") }));
    }

    #[test]
    fn a_move_to_a_new_folder_whose_name_is_a_link_is_refused() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs"), sandbox.path("home/batch")).unwrap();
        let (operations, executor) = in_sandbox(&sandbox);
        let into_new = Operation::MoveToNewFolder {
            items: vec![at(sandbox.path("home/a.txt"))],
            parent: at(sandbox.path("home")),
            name: "batch".to_owned(),
        };

        let result = run(&operations, &into_new);

        let link = sandbox.path("home/batch");
        assert_eq!(result, refused(&ReachError::ThroughLink { path: link.join("a.txt"), link }));
        assert_eq!(executor.recorded(), Vec::new());
        assert!(sandbox.path("home/a.txt").exists());
    }

    #[test]
    fn a_move_to_a_new_folder_of_an_item_with_no_name_is_not_plain() {
        let into_new = Operation::MoveToNewFolder {
            items: vec![at(PathBuf::from("/"))],
            parent: at(PathBuf::from("/h")),
            name: "batch".to_owned(),
        };
        let acts = crate::would_be_acts(&into_new);

        let result = acts.iter().try_for_each(|act| each_path(act, |_, _| Ok(())));

        assert_eq!(result, Err(ReachError::NotPlain { path: PathBuf::from("/") }));
    }

    #[test]
    fn a_new_folder_with_an_empty_name_is_not_plain() {
        let sandbox = test_sandbox();
        let (operations, executor) = in_sandbox(&sandbox);
        let make = Operation::MakeFolder { parent: at(sandbox.path("home")), name: String::new() };

        let result = run(&operations, &make);

        let not_plain = ReachError::NotPlain { path: sandbox.path("home").join("") };
        assert_eq!(result, refused(&not_plain));
        assert_eq!(executor.recorded(), Vec::new());
    }

    #[test]
    fn a_sandbox_refuses_a_copy_of_the_file_system_root() {
        let sandbox = test_sandbox();
        let (operations, executor) = in_sandbox(&sandbox);

        let result = run(&operations, &copy(PathBuf::from("/"), sandbox.path("home/docs")));

        assert!(matches!(result, Err(OperationError::Refused { .. })));
        assert_eq!(executor.recorded(), Vec::new());
    }

    #[test]
    fn a_dry_run_never_calls_the_executor() {
        let sandbox = test_sandbox();
        let (operations, executor, _log) = dry_run(&sandbox);
        let cancel = CancelToken::new();
        cancel.cancel();
        let mut progress: Vec<OperationProgress> = Vec::new();

        let operation = copy(sandbox.path("home/a.txt"), sandbox.path("home/docs"));
        let result = operations.run(&operation, &cancel, &mut progress, &ScriptedQuestions::new(Vec::new()));

        assert_eq!(result, Ok(OperationReport { dry_run: true, ..OperationReport::default() }));
        assert_eq!(executor.recorded(), Vec::new());
        assert_eq!(progress, Vec::new());
    }

    #[test]
    fn a_dry_run_never_asks() {
        let sandbox = test_sandbox();
        let executor = RecordingOperations::new().asking(vec![delete_question(DeleteMode::Trash, 1, None, Vec::new())]);
        let folder = sandbox.root.path().with_file_name("logs");
        let log = JsonlRunLog::create(&folder, &RunId::new(Timestamp::from_secs(1), 1)).unwrap();
        let operations = GuardedOperations::new(Reach::DryRun(DryRun::new(Some(log), |_| {})), Arc::new(executor));
        let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let operation = Operation::Delete { items: vec![at(sandbox.path("home/a.txt"))], mode: DeleteMode::Trash };
        let result = operations.run(&operation, &CancelToken::new(), &mut Vec::new(), &script);

        assert_eq!(result, Ok(OperationReport { dry_run: true, ..OperationReport::default() }));
        assert_eq!(script.questions(), []);
    }

    #[test]
    fn a_dry_run_lists_each_refusal_as_a_refused_line() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs"), sandbox.path("home/via")).unwrap();
        let locked = sandbox.path("home/locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("c.txt"), "c").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let _restore = Mode(locked.clone());
        if fs::read_dir(&locked).is_ok() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }
        let (operations, executor, log) = dry_run(&sandbox);
        let items = ["home/gone.txt", "home/via/b.txt", "home/locked/c.txt", "home/a.txt"];
        let delete = Operation::Delete {
            items: items.iter().map(|item| at(sandbox.path(item))).collect(),
            mode: DeleteMode::Trash,
        };

        let result = run(&operations, &delete);

        let refused = |error: ReachError| ReportLine { kind: LineKind::Refused, text: error.text() };
        let lines = vec![
            refused(ReachError::Missing { path: sandbox.path("home/gone.txt") }),
            refused(ReachError::ThroughLink { path: sandbox.path("home/via/b.txt"), link: sandbox.path("home/via") }),
            refused(ReachError::Unreadable { path: locked.join("c.txt"), kind: std::io::ErrorKind::PermissionDenied }),
        ];
        assert_eq!(result, Ok(OperationReport { lines, dry_run: true, ..OperationReport::default() }));
        assert_eq!(executor.recorded(), Vec::new());
        let text = fs::read_to_string(log).unwrap();
        let line: serde_json::Value = serde_json::from_str(text.trim_end()).unwrap();
        let act = |item: &str, check: &str, reason: Option<&str>| {
            let mut act = serde_json::json!({
                "act": "trash",
                "from": sandbox.path(item).to_string_lossy(),
                "check": check,
            });
            if let Some(reason) = reason {
                act["reason"] = reason.into();
            }
            act
        };
        assert_eq!(
            line,
            serde_json::json!({
                "seq": 1,
                "operation": "trash",
                "acts": [
                    act(items[0], "refused", Some("missing")),
                    act(items[1], "refused", Some("through-link")),
                    act(items[2], "refused", Some("unreadable")),
                    act(items[3], "ok", None),
                ],
            })
        );
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_sandbox_hands_an_admitted_operation_to_the_executor() {
        let sandbox = test_sandbox();
        let answer = Ok(OperationReport { items_done: 7, ..OperationReport::default() });
        let executor = Arc::new(RecordingOperations::new().answering(answer.clone()));
        let port: Arc<dyn Operations> = Arc::<RecordingOperations>::clone(&executor);
        let operations = GuardedOperations::new(Reach::Sandbox(sandbox.root.clone()), port);
        let operation = copy(sandbox.path("home/a.txt"), sandbox.path("home/docs"));

        let result = run(&operations, &operation);

        assert_eq!(result, answer);
        assert_eq!(executor.recorded(), vec![operation]);
    }

    #[test]
    fn the_executor_gets_the_questions_port() {
        let sandbox = test_sandbox();
        let question = delete_question(DeleteMode::Trash, 1, None, vec!["a.txt".to_owned()]);
        let executor = Arc::new(RecordingOperations::new().asking(vec![question.clone()]));
        let port: Arc<dyn Operations> = Arc::<RecordingOperations>::clone(&executor);
        let operations = GuardedOperations::new(Reach::Sandbox(sandbox.root.clone()), port);
        let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let operation = Operation::Delete { items: vec![at(sandbox.path("home/a.txt"))], mode: DeleteMode::Trash };
        let result = operations.run(&operation, &CancelToken::new(), &mut Vec::new(), &script);

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(executor.recorded(), vec![operation]);
        assert_eq!(executor.replies().iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Confirm]);
        assert_eq!(script.questions(), [question]);
    }

    #[test]
    fn a_sandbox_admits_a_new_file() {
        let sandbox = test_sandbox();
        let (operations, executor) = in_sandbox(&sandbox);
        let make = Operation::MakeFile { parent: at(sandbox.path("home")), name: "New file".to_owned() };

        let result = run(&operations, &make);

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(executor.recorded(), vec![make]);
    }

    #[test]
    fn a_sandbox_hands_a_move_to_a_new_folder_to_the_executor() {
        let sandbox = test_sandbox();
        let (operations, executor) = in_sandbox(&sandbox);
        let into_new = Operation::MoveToNewFolder {
            items: vec![at(sandbox.path("home/a.txt")), at(sandbox.path("home/docs"))],
            parent: at(sandbox.path("home")),
            name: "batch".to_owned(),
        };

        let result = run(&operations, &into_new);

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(executor.recorded(), vec![into_new]);
    }

    #[test]
    fn a_dry_run_checks_every_act_of_a_move_to_a_new_folder_ok() {
        let sandbox = test_sandbox();
        let (operations, executor, log) = dry_run(&sandbox);
        let into_new = Operation::MoveToNewFolder {
            items: vec![at(sandbox.path("home/a.txt")), at(sandbox.path("home/docs"))],
            parent: at(sandbox.path("home")),
            name: "batch".to_owned(),
        };

        let result = run(&operations, &into_new);

        assert_eq!(result, Ok(OperationReport { dry_run: true, ..OperationReport::default() }));
        assert_eq!(executor.recorded(), Vec::new());
        let text = fs::read_to_string(log).unwrap();
        let record: serde_json::Value = serde_json::from_str(text.trim_end()).unwrap();
        assert_eq!(record["operation"], "move-to-new-folder");
        let checks: Vec<&serde_json::Value> =
            record["acts"].as_array().unwrap().iter().map(|act| &act["check"]).collect();
        assert_eq!(checks, [&serde_json::Value::from("ok"); 3]);
    }

    #[test]
    fn a_dry_run_logs_each_operation_and_reports_dry_run() {
        let sandbox = test_sandbox();
        let (operations, executor, log) = dry_run(&sandbox);
        let make = Operation::MakeFolder { parent: at(sandbox.path("home")), name: "new".to_owned() };
        let relocate = Operation::Move {
            items: vec![at(sandbox.path("home/a.txt"))],
            to: Destination::Into(at(sandbox.path("home/docs"))),
            options: CopyOptions::default(),
        };

        let first = run(&operations, &make);
        run(&operations, &relocate).unwrap();

        assert_eq!(first, Ok(OperationReport { dry_run: true, ..OperationReport::default() }));
        assert_eq!(executor.recorded(), Vec::new());
        let text = fs::read_to_string(log).unwrap();
        let lines: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0]["seq"].as_u64(), lines[1]["seq"].as_u64()), (Some(1), Some(2)));
        assert_eq!((&lines[0]["operation"], &lines[1]["operation"]), (&"make-folder".into(), &"move".into()));
    }
}
