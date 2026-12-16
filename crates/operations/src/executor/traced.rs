//! The debug journal of whole runs on the tests' disk: each call of the deletion point with its answer, each way chosen
//! and why, each identity look, each sync and the room, and nothing of a file's contents.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CopyOptions, DeleteMode, Destination, Journal, Operation, OperationError, OperationKind,
    RunTrace, Trace, TraceAct, TraceEnd, TraceResult, TraceStep, VolumeFacts,
};
use commander_testing::{RecordingTrace, ScriptedQuestions, ScriptedReply, apfs_volume};
use rustix::io::Errno;

use super::test_disk::{Disk, answers, disk, replace};
use super::walk::Itself;
use crate::deletion::plain::Plain;
use crate::deletion::{RenameError, Renames, swap};
use crate::system::watched::well;
use crate::{Reach, Role};

/// The disk, its runs written to a journal that is on (or off), handed back to read.
fn traced(disk: Disk, on: bool) -> (Disk, Arc<RecordingTrace>) {
    let trace = Arc::new(RecordingTrace::new(on));
    let writer: Arc<dyn Trace> = Arc::<RecordingTrace>::clone(&trace);
    (disk.tracing(writer), trace)
}

/// `disk`, its renames done as `plain` says.
fn over(disk: Disk, plain: Plain) -> Disk {
    disk.renaming(Renames::Plain(Arc::new(plain)))
}

/// Every step written, in order, without its run.
fn steps(trace: &RecordingTrace) -> Vec<TraceStep> {
    trace.steps().into_iter().map(|(_, step)| step).collect()
}

/// The steps of `act`.
fn of(steps: &[TraceStep], act: TraceAct) -> Vec<&TraceStep> {
    steps.iter().filter(|step| step.act == act).collect()
}

/// Every run begun: its kind, its items and its end.
fn runs(trace: &RecordingTrace) -> Vec<(OperationKind, u64, Option<TraceEnd>)> {
    trace.runs().into_iter().map(|(_, kind, items, end)| (kind, items, end)).collect()
}

fn chose(way: &'static str, why: &'static str) -> TraceResult {
    TraceResult::Chose { way, why }
}

fn confirm() -> ScriptedQuestions {
    ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)])
}

fn delete(disk: &Disk, items: &[&str], mode: DeleteMode) -> Operation {
    Operation::Delete { items: items.iter().map(|item| disk.at(item)).collect(), mode }
}

/// The volume of `dst` without a Trash: every item a delete names answers so.
fn no_trash(device: u64) -> VolumeFacts {
    VolumeFacts { trash: false, ..apfs_volume(device) }
}

/// The volume of `dst` with no room at all.
fn full(device: u64) -> VolumeFacts {
    VolumeFacts { free: Some(ByteSize::new(0)), ..apfs_volume(device) }
}

mod negative {
    use super::*;

    #[test]
    fn a_run_with_the_journal_off_writes_nothing() {
        let (disk, trace) = traced(disk(&[("a.txt", "new"), ("b.txt", "new"), ("dst/a.txt", "old")]), true);
        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());
        assert!(ran.result.is_ok(), "{:?}", ran.result);
        let (runs, steps) = (trace.runs(), trace.steps());
        assert_eq!(runs.len(), 1);
        assert_ne!(steps, []);

        // The same Replace, the journal turned off.
        trace.set_on(false).unwrap();
        disk.write("dst/b.txt", "old");
        let ran = disk.run(&disk.copy(&["b.txt"]), &answers(&[replace()]), well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        assert_eq!((trace.runs(), trace.steps()), (runs, steps));
    }

    #[test]
    fn a_temporary_file_moved_away_is_written_at_its_temporary_path_alone() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let (temp, away) = (disk.path("dst/.a.txt.ccpart-1-1"), disk.sandbox.path("away"));
        let (moved, his) = (temp.clone(), temp.clone());
        // Right before the swap another program takes our temporary file away and puts its own at its name.
        let meanwhile = move || {
            assert!(std::process::Command::new("/bin/mv").arg(&moved).arg(&away).status().unwrap().success());
            fs::write(&his, "his").unwrap();
        };
        let plain = Plain::as_the_mac().refusing_swap(Errno::IO).before(1, meanwhile);
        let (disk, trace) = traced(over(disk, plain), true);

        disk.run(&disk.copy(&["a.txt"]), &answers(&[replace(), ScriptedReply::key(AnswerKey::Skip)]), well());

        let steps = steps(&trace);
        let swapped = steps.iter().position(|step| step.act == TraceAct::Call("rename-swap")).unwrap();
        let looks: Vec<_> = steps[swapped..]
            .iter()
            .filter(|step| matches!(step.act, TraceAct::Look("ours" | "other-than-ours")))
            .map(|step| (step.act, step.paths.clone(), step.result.clone()))
            .collect();
        assert_eq!(
            looks,
            [
                (TraceAct::Look("ours"), vec![temp.clone()], TraceResult::Same { same: false }),
                (TraceAct::Look("other-than-ours"), vec![temp.clone()], TraceResult::Same { same: true }),
            ]
        );
        assert!(steps.iter().all(|step| step.paths.iter().all(|path| path.starts_with(disk.path("")))), "{steps:?}");
        assert_eq!(fs::read_to_string(&temp).unwrap(), "his");
    }

    #[test]
    fn no_contents_are_ever_written() {
        const CANARY: &str = "CANARY-5c1e";
        let files = [("a.txt", CANARY), ("b.txt", CANARY), ("dst/b.txt", CANARY), ("t/x.txt", CANARY)];
        let (disk, trace) = traced(disk(&files), true);

        for (operation, questions) in [
            (disk.copy(&["a.txt"]), answers(&[])),
            (disk.copy(&["b.txt"]), answers(&[replace()])),
            (delete(&disk, &["a.txt"], DeleteMode::Trash), confirm()),
            (delete(&disk, &["t"], DeleteMode::Permanent), confirm()),
        ] {
            let ran = disk.run(&operation, &questions, well());
            assert!(ran.result.is_ok(), "{:?}", ran.result);
        }

        let steps = steps(&trace);
        assert!(steps.len() > 10, "{steps:?}");
        for step in &steps {
            assert!(!serde_json::to_string(step).unwrap().contains(CANARY), "{step:?}");
            assert!(step.paths.iter().all(|path| path.starts_with(disk.path(""))), "{step:?}");
        }
    }

    #[test]
    fn a_failed_call_writes_its_errno() {
        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let (disk, trace) = traced(over(disk, Plain::fat().failing(2, Errno::IO)), true);

        disk.run(&disk.copy(&["a.txt"]), &answers(&[replace(), ScriptedReply::key(AnswerKey::Skip)]), well());

        let failed = TraceResult::Errno { errno: Errno::IO.raw_os_error() };
        let steps = steps(&trace);
        let renames: Vec<_> = of(&steps, TraceAct::Call("rename-plain")).into_iter().map(|step| &step.result).collect();
        assert_eq!(renames[..2], [&TraceResult::Ok, &failed], "{steps:?}");
    }

    #[test]
    fn a_run_refused_before_any_act_ends_refused() {
        let (disk, trace) = traced(disk(&[("a.txt", "new")]), true);
        symlink(disk.path("dst"), disk.path("link")).unwrap();
        let to = Destination::Into(disk.at("link"));
        let copy = Operation::Copy { items: vec![disk.at("a.txt")], to, options: CopyOptions::default() };

        let ran = disk.run(&copy, &answers(&[]), well());

        assert!(matches!(ran.result, Err(OperationError::Refused { .. })), "{:?}", ran.result);
        assert_eq!(runs(&trace), [(OperationKind::Copy, 1, Some(TraceEnd::Refused))]);
        assert_eq!(trace.steps(), Vec::new());
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_replace_on_a_disk_without_the_swap_writes_the_three_renames_and_why() {
        let unsupported = TraceResult::Errno { errno: Errno::NOTSUP.raw_os_error() };
        for (plain, answered) in [(Plain::hfs(), TraceResult::Ok), (Plain::fat(), unsupported)] {
            let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
            let (disk, trace) = traced(over(disk, plain), true);

            let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

            assert!(ran.result.is_ok(), "{:?}", ran.result);
            assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=new"]);
            let steps = steps(&trace);
            let ways = of(&steps, TraceAct::Way("three-renames"));
            assert_eq!(ways.len(), 1, "{steps:?}");
            assert_eq!(ways[0].result, chose("three-renames", "file-system-without-swap"));
            assert_eq!(ways[0].paths[1], disk.path("dst/a.txt"));
            let renames: Vec<_> = of(&steps, TraceAct::Call("rename-exclusive")).into_iter().cloned().collect();
            assert_eq!(renames.iter().map(|step| step.result.clone()).collect::<Vec<_>>(), vec![answered; 3]);
            assert_eq!(of(&steps, TraceAct::Call("rename-swap")), Vec::<&TraceStep>::new());
        }
    }

    #[test]
    fn a_replace_writes_the_systems_swap() {
        let (disk, trace) = traced(disk(&[("a.txt", "new"), ("dst/a.txt", "old")]), true);

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[replace()]), well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        let steps = steps(&trace);
        let ways = of(&steps, TraceAct::Way("swap"));
        assert_eq!(ways.len(), 1, "{steps:?}");
        assert_eq!(ways[0].result, chose("swap", "file-system-has-swap"));
        let swaps = of(&steps, TraceAct::Call("rename-swap"));
        assert_eq!(swaps.len(), 1, "{steps:?}");
        assert_eq!((&swaps[0].result, &swaps[0].paths[1]), (&TraceResult::Ok, &disk.path("dst/a.txt")));
        assert_eq!(of(&steps, TraceAct::Way("three-renames")), Vec::<&TraceStep>::new());
    }

    #[test]
    fn each_identity_look_is_written_with_its_answer() {
        // A Replace whose old file changed between the question and the act, on a disk without the swap.
        let (ground, trace) = traced(disk(&[("new", "new"), ("old", "old")]), true);
        let answered = Itself::at(&ground.path("old")).unwrap();
        fs::write(ground.path("old"), "his, longer").unwrap();
        let writer: Arc<dyn Trace> = Arc::<RecordingTrace>::clone(&trace);
        let run = RunTrace::begin(&writer, OperationKind::Copy, 1);
        let reach = Reach::Sandbox(ground.sandbox.root.clone());
        let admit = |relative: &str, role| reach.admit(&ground.path(relative), role).unwrap();
        let renames = Renames::Plain(Arc::new(Plain::hfs()));
        let (new, old) = (admit("new", Role::Existing), admit("old", Role::Existing));

        let answer = swap(&renames, &run, &new, &old, &answered, false, || Some(admit(".old.ccold-1-1", Role::New)));

        assert!(matches!(answer, Err(RenameError::Exists)), "{answer:?}");
        let answered = (TraceAct::Look("answered"), vec![ground.path("old")], TraceResult::Same { same: false });
        let last = steps(&trace).pop().map(|step| (step.act, step.paths, step.result));
        assert_eq!(last, Some(answered));

        let disk = disk(&[("a.txt", "new"), ("dst/a.txt", "old")]);
        let (disk, trace) = traced(over(disk, Plain::as_the_mac().refusing_swap(Errno::IO)), true);

        disk.run(&disk.copy(&["a.txt"]), &answers(&[replace(), ScriptedReply::key(AnswerKey::Skip)]), well());

        let steps = steps(&trace);
        let swapped = steps.iter().position(|step| step.act == TraceAct::Call("rename-swap")).unwrap();
        let became = &steps[swapped + 1];
        assert_eq!((became.act, &became.result), (TraceAct::Look("swap-became"), &chose("not-done", "after-an-error")));
        // The temporary file of ours looked at before it is discarded.
        let discarded = steps[swapped..].iter().find(|step| step.act == TraceAct::Look("ours")).unwrap();
        assert_eq!(discarded.result, TraceResult::Same { same: true });
        assert_eq!(discarded.paths.len(), 1);
        assert!(discarded.paths[0].starts_with(disk.path("dst")), "{discarded:?}");
        assert_eq!(disk.files(), ["a.txt=new", "dst/a.txt=old"]);
    }

    #[test]
    fn each_sync_is_written() {
        let (disk, trace) = traced(disk(&[("a.txt", "new")]), true);

        let ran = disk.run(&disk.moving(&["a.txt"]), &answers(&[]), well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        let home = disk.path("");
        let watched: Vec<(String, PathBuf)> = ran
            .syncs
            .iter()
            .map(|(what, _)| {
                let (how, path) = what.split_once(' ').unwrap();
                (how.to_owned(), if path.is_empty() { home.clone() } else { home.join(path) })
            })
            .collect();
        let written: Vec<(String, PathBuf)> = steps(&trace)
            .into_iter()
            .filter_map(|step| match step.act {
                TraceAct::Sync(how) => {
                    assert_eq!(step.result, TraceResult::Ok);
                    Some((how.to_owned(), step.paths.into_iter().next().unwrap()))
                }
                _ => None,
            })
            .collect();
        assert_ne!(watched, []);
        assert_eq!(written, watched);
    }

    #[test]
    fn a_copy_writes_its_way_its_items_and_its_end() {
        for (same_volume, way, why, call) in
            [(true, "clone", "same-apfs-volume", "clone"), (false, "bytes", "other-volume", "copy-bytes")]
        {
            let disk = Disk { same_volume, ..disk(&[("a.txt", "a"), ("b.txt", "b")]) };
            let (disk, trace) = traced(disk, true);

            let ran = disk.run(&disk.copy(&["a.txt", "b.txt"]), &answers(&[]), well());

            assert!(ran.result.is_ok(), "{:?}", ran.result);
            let steps = steps(&trace);
            let ways = of(&steps, TraceAct::Way(way));
            let items: Vec<_> =
                ways.iter().map(|step| (step.item, step.result.clone(), step.paths[0].clone())).collect();
            assert_eq!(
                items,
                [(Some(1), chose(way, why), disk.path("a.txt")), (Some(2), chose(way, why), disk.path("b.txt"))],
                "{same_volume}"
            );
            let calls = of(&steps, TraceAct::Call(call));
            assert_eq!(calls.iter().map(|step| step.result.clone()).collect::<Vec<_>>(), vec![TraceResult::Ok; 2]);
            assert_eq!(runs(&trace), [(OperationKind::Copy, 2, Some(TraceEnd::Done))]);
        }
    }

    #[test]
    fn a_delete_writes_each_removal_and_the_trash_call() {
        let (disk, trace) = traced(disk(&[("a.txt", "a"), ("t/x.txt", "x")]), true);

        disk.run(&delete(&disk, &["a.txt"], DeleteMode::Trash), &confirm(), well());
        disk.run(&delete(&disk, &["t"], DeleteMode::Permanent), &confirm(), well());

        let written: Vec<_> =
            steps(&trace).into_iter().map(|step| (step.item, step.act, step.paths, step.result)).collect();
        assert_eq!(
            written,
            [
                (Some(1), TraceAct::Call("trash"), vec![disk.path("a.txt")], TraceResult::Ok),
                (Some(1), TraceAct::Call("remove"), vec![disk.path("t/x.txt")], TraceResult::Ok),
                (Some(1), TraceAct::Call("remove-folder"), vec![disk.path("t")], TraceResult::Ok),
            ]
        );
        let ended = [
            (OperationKind::Trash, 1, Some(TraceEnd::Done)),
            (OperationKind::DeletePermanently, 1, Some(TraceEnd::Done)),
        ];
        assert_eq!(runs(&trace), ended);
        assert!(!fs::exists(disk.path("t")).unwrap());
    }

    #[test]
    fn a_trash_that_cannot_take_the_items_numbers_each_item_once() {
        let disk = Disk { far: no_trash, ..disk(&[("a.txt", "a"), ("b.txt", "b")]) };
        let (disk, trace) = traced(disk, true);
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm); 2]);

        let ran = disk.run(&delete(&disk, &["a.txt", "b.txt"], DeleteMode::Trash), &questions, well());

        assert!(ran.result.is_ok(), "{:?}", ran.result);
        let written: Vec<_> = steps(&trace).into_iter().map(|step| (step.item, step.act, step.paths)).collect();
        assert_eq!(
            written,
            [
                (Some(1), TraceAct::Call("trash"), vec![disk.path("a.txt")]),
                (Some(1), TraceAct::Call("remove"), vec![disk.path("a.txt")]),
                (Some(2), TraceAct::Call("remove"), vec![disk.path("b.txt")]),
            ]
        );
    }

    #[test]
    fn the_room_is_written() {
        for (far, way) in [(apfs_volume as fn(u64) -> VolumeFacts, "fits"), (full, "too-little")] {
            let (disk, trace) = traced(Disk { far, ..disk(&[("a.txt", "a")]) }, true);

            disk.run(&disk.copy(&["a.txt"]), &answers(&[]), well());

            let steps = steps(&trace);
            let room = of(&steps, TraceAct::Look("room"));
            let room: Vec<_> =
                room.into_iter().map(|step| (step.item, step.paths.clone(), step.result.clone())).collect();
            assert_eq!(room, [(None, vec![disk.path("dst")], chose(way, "free-space"))], "{way}");
        }
    }
}
