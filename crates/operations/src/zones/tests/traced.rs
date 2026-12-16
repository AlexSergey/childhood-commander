//! The debug journal of the zones' runs: each request that changes a zone with its answer, the way the run takes and
//! why, the proof that an item has its file, and the Mac's side of such a run as the disk's executor writes it; nothing
//! of a file's contents.

use commander_core::{OperationKind, TraceAct, TraceEnd, TraceResult, TraceStep};
use commander_testing::RecordingTrace;

use super::*;

const CANARY: &str = "CANARY-5c1e";

fn recording(on: bool) -> Arc<RecordingTrace> {
    Arc::new(RecordingTrace::new(on))
}

/// Every step written, in order, without its run.
fn steps(trace: &RecordingTrace) -> Vec<TraceStep> {
    trace.steps().into_iter().map(|(_, step)| step).collect()
}

/// The steps of the acts `of`, in the order written.
fn acts(steps: &[TraceStep], of: &[TraceAct]) -> Vec<TraceAct> {
    steps.iter().map(|step| step.act).filter(|act| of.contains(act)).collect()
}

fn step_of(steps: &[TraceStep], act: TraceAct) -> &TraceStep {
    let found = steps.iter().find(|step| step.act == act);
    assert!(found.is_some(), "no {act:?} in {steps:?}");
    found.unwrap()
}

/// `home/docs/b.txt` of the Mac, copied into `/DCIM` of the phone.
fn to_the_phone(sandbox: &TestSandbox) -> Operation {
    let to = Destination::Into(at(2, "/DCIM"));
    Operation::Copy { items: vec![at(1, sandbox.path("home/docs/b.txt"))], to, options: CopyOptions::default() }
}

/// `/DCIM/a.jpg` of the phone, copied into `home/docs` of the Mac.
fn from_the_phone(sandbox: &TestSandbox) -> Operation {
    let to = Destination::Into(at(1, sandbox.path("home/docs")));
    Operation::Copy { items: vec![at(2, "/DCIM/a.jpg")], to, options: CopyOptions::default() }
}

fn confirmed() -> ScriptedQuestions {
    ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)])
}

mod negative {
    use super::*;

    #[test]
    fn a_zone_run_with_the_journal_off_writes_nothing() {
        let sandbox = test_sandbox();
        let (phone, trace) = (phone(), recording(false));

        let report = traced_run(&sandbox, &phone, &to_the_phone(&sandbox), &trace, &confirmed());

        assert_eq!(report.unwrap().items_done, 1);
        assert_eq!((trace.runs(), trace.steps()), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_failed_request_writes_its_error() {
        let sandbox = test_sandbox();
        let files = MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]);
        let phone = Arc::new(files.failing(ZoneCallKind::WriteNew, ZoneError::NoSpace));
        let trace = recording(true);

        let ended = traced_run(&sandbox, &phone, &to_the_phone(&sandbox), &trace, &confirmed());

        // The item failed and the run went on: its end is the report's, never the item's.
        let report = ended.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (0, 1));
        let steps = steps(&trace);
        let written = step_of(&steps, TraceAct::Call("zone-write"));
        assert_eq!(written.result, TraceResult::Failed { error: "no-space".to_owned() });
        assert_eq!(trace.runs().into_iter().map(|(_, _, _, end)| end).collect::<Vec<_>>(), [Some(TraceEnd::Done)]);
    }

    #[test]
    fn no_contents_of_a_phone_are_ever_written() {
        let sandbox = test_sandbox();
        std::fs::write(sandbox.path("home/docs/b.txt"), CANARY).unwrap();
        let phone = Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", CANARY.as_bytes())]));
        let trace = recording(true);

        let there = traced_run(&sandbox, &phone, &to_the_phone(&sandbox), &trace, &confirmed());
        let back = traced_run(&sandbox, &phone, &from_the_phone(&sandbox), &trace, &confirmed());

        assert_eq!((there.unwrap().items_done, back.unwrap().items_done), (1, 1));
        let steps = steps(&trace);
        assert!(steps.len() > 8, "{steps:?}");
        for step in &steps {
            assert!(!serde_json::to_string(step).unwrap().contains(CANARY), "{step:?}");
            let is_own = |path: &Path| path.starts_with(sandbox.path("")) || path.starts_with("/DCIM");
            assert!(step.paths.iter().all(|path| is_own(path)), "{step:?}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_copy_to_a_phone_writes_its_requests() {
        let sandbox = test_sandbox();
        let (phone, trace) = (phone(), recording(true));

        let report = traced_run(&sandbox, &phone, &to_the_phone(&sandbox), &trace, &confirmed());

        assert_eq!(report.unwrap().items_done, 1);
        let steps = steps(&trace);
        let wanted = [
            TraceAct::Way("route"),
            TraceAct::Way("hidden-name"),
            TraceAct::Call("zone-write"),
            TraceAct::Call("zone-rename"),
            TraceAct::Look("proof"),
        ];
        assert_eq!(acts(&steps, &wanted), wanted, "{steps:?}");
        let route = step_of(&steps, TraceAct::Way("route"));
        assert_eq!((route.paths.len(), &route.result), (0, &TraceResult::Chose { way: "stream", why: "other-device" }));
        let hidden = step_of(&steps, TraceAct::Way("hidden-name"));
        assert_eq!(hidden.result, TraceResult::Chose { way: "hidden-name", why: "zone-renames" });
        assert_eq!(hidden.paths.last().map(PathBuf::as_path), Some(Path::new("/DCIM/b.txt")));
        assert_eq!(step_of(&steps, TraceAct::Call("zone-write")).result, TraceResult::Ok);
        assert_eq!(step_of(&steps, TraceAct::Look("proof")).result, TraceResult::Same { same: true });
        assert_eq!(step_of(&steps, TraceAct::Call("zone-rename")).result, TraceResult::Ok);
        let runs: Vec<_> = trace.runs().into_iter().map(|(_, kind, items, end)| (kind, items, end)).collect();
        assert_eq!(runs, [(OperationKind::Copy, 1, Some(TraceEnd::Done))]);
    }

    #[test]
    fn a_copy_from_a_phone_writes_the_disks_steps() {
        let sandbox = test_sandbox();
        let (phone, trace) = (phone(), recording(true));

        let report = traced_run(&sandbox, &phone, &from_the_phone(&sandbox), &trace, &confirmed());

        assert_eq!(report.unwrap().items_done, 1);
        let steps = steps(&trace);
        let renamed = step_of(&steps, TraceAct::Call("rename-exclusive"));
        assert_eq!(renamed.result, TraceResult::Ok);
        assert_eq!(renamed.paths.last().map(PathBuf::as_path), Some(sandbox.path("home/docs/a.jpg").as_path()));
        assert_eq!(step_of(&steps, TraceAct::Call("zone-write")).result, TraceResult::Ok);
        assert!(steps.iter().any(|step| matches!(step.act, TraceAct::Sync(_))), "{steps:?}");
    }

    #[test]
    fn a_replace_where_a_phone_cannot_rename_writes_the_delete_first() {
        let sandbox = test_sandbox();
        let files = MemoryZoneFiles::new(&[("/dst/b.txt", b"old")]);
        let phone = Arc::new(files.with_facts(|facts| facts.placing = commander_core::Placing::Direct));
        let trace = recording(true);
        let replies = [AnswerKey::Confirm, AnswerKey::Replace, AnswerKey::Replace];
        let questions = ScriptedQuestions::new(replies.into_iter().map(ScriptedReply::key).collect());
        let to = Destination::Into(at(2, "/dst"));
        let items = vec![at(1, sandbox.path("home/docs/b.txt"))];
        let operation = Operation::Copy { items, to, options: CopyOptions::default() };

        let report = traced_run(&sandbox, &phone, &operation, &trace, &questions);

        assert_eq!(report.unwrap().items_done, 1);
        let steps = steps(&trace);
        let wanted = [
            TraceAct::Way("route"),
            TraceAct::Way("delete-first"),
            TraceAct::Call("zone-remove"),
            TraceAct::Way("direct"),
            TraceAct::Call("zone-write"),
        ];
        assert_eq!(acts(&steps, &wanted), wanted, "{steps:?}");
        let first = step_of(&steps, TraceAct::Way("delete-first"));
        assert_eq!(first.result, TraceResult::Chose { way: "delete-first", why: "zone-cannot-replace" });
        assert_eq!(first.paths, [PathBuf::from("/dst/b.txt")]);
        let direct = step_of(&steps, TraceAct::Way("direct"));
        assert_eq!(direct.result, TraceResult::Chose { way: "direct", why: "zone-cannot-rename" });
        assert_eq!(direct.paths, [PathBuf::from("/dst/b.txt")]);
    }

    #[test]
    fn a_replace_where_a_phone_cannot_swap_writes_the_two_renames() {
        let sandbox = test_sandbox();
        let phone = Arc::new(MemoryZoneFiles::new(&[("/dst/b.txt", b"old")]));
        let trace = recording(true);
        let replies = [AnswerKey::Confirm, AnswerKey::Replace];
        let questions = ScriptedQuestions::new(replies.into_iter().map(ScriptedReply::key).collect());
        let to = Destination::Into(at(2, "/dst"));
        let items = vec![at(1, sandbox.path("home/docs/b.txt"))];
        let operation = Operation::Copy { items, to, options: CopyOptions::default() };

        let report = traced_run(&sandbox, &phone, &operation, &trace, &questions);

        assert_eq!(report.unwrap().items_done, 1);
        let steps = steps(&trace);
        let two = step_of(&steps, TraceAct::Way("two-renames"));
        assert_eq!(two.result, TraceResult::Chose { way: "two-renames", why: "zone-without-swap" });
        assert_eq!(two.paths.last().map(PathBuf::as_path), Some(Path::new("/dst/b.txt")));
        let renames = steps.iter().filter(|step| step.act == TraceAct::Call("zone-rename")).count();
        assert_eq!(renames, 2, "{steps:?}");
    }
}
