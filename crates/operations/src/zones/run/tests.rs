use std::io::ErrorKind;
use std::path::PathBuf;

use commander_core::{CancelToken, OperationReport, RunPolicies, RunTrace};
use commander_testing::ScriptedQuestions;

use super::*;
use crate::test_sandbox::test_sandbox;
use crate::{Reach, ReachError, ZoneRule};

/// What a run that has made an act, or none, says of `act`.
fn with_run<T>(acted: bool, act: impl FnOnce(&mut ZoneRun<'_>) -> T) -> T {
    with_run_over(ZoneRule::ReadOnly, acted, act)
}

/// As `with_run`, of the zones off the disk those changed that `rule` allows.
pub(in crate::zones) fn with_run_over<T>(rule: ZoneRule, acted: bool, act: impl FnOnce(&mut ZoneRun<'_>) -> T) -> T {
    let sandbox = test_sandbox();
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), rule);
    let mut run = ZoneRun {
        number: 1,
        reach: &reach,
        cancel: &CancelToken::new(),
        progress: &mut Vec::new(),
        questions: &ScriptedQuestions::new(Vec::new()),
        report: OperationReport { items_done: 2, ..OperationReport::default() },
        policies: RunPolicies::default(),
        items_total: None,
        bytes_total: None,
        deleted_first: None,
        acted,
        shut: Shut::default(),
        has_failed: false,
        trace: RunTrace::off(),
    };
    act(&mut run)
}

/// Every error of a zone.
pub(in crate::zones) fn every_error() -> Vec<ZoneError> {
    vec![
        ZoneError::Cancelled,
        ZoneError::Gone,
        ZoneError::Silent,
        ZoneError::Unconfirmed,
        ZoneError::Busy,
        ZoneError::Locked,
        ZoneError::NotFound,
        ZoneError::Changed,
        ZoneError::Exists,
        ZoneError::NotEmpty,
        ZoneError::NoSpace,
        ZoneError::TooLarge,
        ZoneError::PermissionDenied,
        ZoneError::Unsupported,
        ZoneError::OnlySaid,
        ZoneError::LeftEmpty { name: "a.jpg".to_owned() },
        ZoneError::LeftAside { path: "/.a.jpg.ccold-0-1".into(), placed: true, empty: None },
        ZoneError::SidecarOf { of: "a.jpg".to_owned() },
        ZoneError::BesideSidecar { sidecar: "._a.jpg".to_owned() },
        ZoneError::Failed { kind: "io".to_owned() },
    ]
}

fn words() -> Text {
    core_text(OPERATION_ZONE_GONE)
}

fn failed(reason: Text) -> OperationError {
    let report = OperationReport { items_done: 2, ..OperationReport::default() };
    OperationError::Failed { reason, report: Box::new(report) }
}

/// Every refusal of the reach.
fn refusals(path: PathBuf) -> Vec<ZoneReachError> {
    let disk = [
        ReachError::NotPlain { path: path.clone() },
        ReachError::OutsideSandbox { path: path.clone() },
        ReachError::SandboxOwn { path: path.clone() },
        ReachError::ThroughLink { path: path.clone(), link: path.clone() },
        ReachError::Missing { path: path.clone() },
        ReachError::Unreadable { path: path.clone(), kind: ErrorKind::Other },
        ReachError::Marker,
    ];
    let zones = [ZoneReachError::NotPlain { path }, ZoneReachError::Development { zone: "phone".to_owned() }];
    disk.into_iter().map(ZoneReachError::Disk).chain(zones).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_refusal_after_the_first_act_never_says_that_nothing_was_done() {
        let path = PathBuf::from("/DCIM/a.jpg");
        let stopped = core_text(OPERATION_STOPPED).with("path", TextArg::Path("/DCIM/a.jpg".to_owned()));
        for error in refusals(path.clone()) {
            let after = with_run(true, |run| run.ended(run.refused(&path, &error)));

            assert_eq!(after, failed(stopped.clone()), "{error:?}");
        }
    }

    #[test]
    fn a_lost_zone_ends_the_run_failed_with_its_report_at_any_time() {
        for acted in [false, true] {
            assert_eq!(with_run(acted, |run| run.ended(ItemEnd::Lost(words()))), failed(words()));
        }
    }

    #[test]
    fn an_end_of_one_item_alone_is_never_told_as_done() {
        for end in [ItemEnd::Skip(words()), ItemEnd::Fail(words())] {
            assert_eq!(with_run(false, |run| run.ended(end)), failed(words()));
        }
    }

    #[test]
    fn a_second_failed_line_of_one_item_is_counted_as_the_same_one() {
        with_run(false, |run| {
            run.line(LineKind::Note, words());
            run.line(LineKind::Failed, words());
            run.line(LineKind::Failed, words());
            assert_eq!(run.report.failed_again, 1);
            run.next_item();
            run.line(LineKind::Skipped, words());
            run.line(LineKind::Failed, words());
            assert_eq!((run.report.failed_again, run.report.lines.len()), (1, 5));
        });
    }

    #[test]
    fn an_unanswered_question_and_a_set_token_cancel() {
        let question = commander_core::delete_question(commander_core::DeleteMode::Trash, 1, None, Vec::new());
        with_run(false, |run| {
            assert_eq!(run.ask(question), Err(ItemEnd::Cancelled));
            assert_eq!(run.stop_if_cancelled(), Ok(()));
            run.cancel.cancel();
            assert_eq!(run.stop_if_cancelled(), Err(ItemEnd::Cancelled));
            let report = run.report.clone();
            assert_eq!(run.ended(ItemEnd::Cancelled), OperationError::Cancelled { report: Box::new(report) });
        });
    }

    #[test]
    fn what_is_said_of_one_item_ends_no_run() {
        for error in [
            ZoneError::NotFound,
            ZoneError::Changed,
            ZoneError::Exists,
            ZoneError::NotEmpty,
            ZoneError::NoSpace,
            ZoneError::TooLarge,
            ZoneError::PermissionDenied,
            ZoneError::Unsupported,
            ZoneError::OnlySaid,
            ZoneError::Failed { kind: "io".to_owned() },
        ] {
            assert_eq!(ItemEnd::of_run(&error), None, "{error:?}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_refusal_before_the_first_act_is_refused_in_its_own_words() {
        let path = PathBuf::from("/DCIM/a.jpg");
        for error in refusals(path.clone()) {
            let before = with_run(false, |run| run.ended(run.refused(&path, &error)));

            assert_eq!(before, OperationError::Refused { reason: error.text() });
        }
    }

    #[test]
    fn a_zone_that_does_not_answer_ends_the_run_in_its_words() {
        let source = |error: SourceError| ItemEnd::Lost(Text::new(error.text()));
        for (error, end) in [
            (ZoneError::Cancelled, ItemEnd::Cancelled),
            (ZoneError::Gone, ItemEnd::Lost(words())),
            (ZoneError::Silent, source(SourceError::Silent)),
            (ZoneError::Unconfirmed, source(SourceError::Silent)),
            (ZoneError::Busy, source(SourceError::Busy)),
            (ZoneError::Locked, source(SourceError::Locked)),
        ] {
            assert_eq!(ItemEnd::of_run(&error), Some(end), "{error:?}");
        }
    }
}
