//! The move on a fixture sandbox: within one volume each top item renamed exclusively (the inode kept), a conflict asked
//! as for a copy, two folders merged; across volumes each item copied, then its source removed only after its check, a
//! folder's source only when everything inside moved. A skipped, failed or cancelled item keeps its source.

use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;

use crate::copying::*;
use crate::support::{Counting, Meanwhile, Sandbox, confirm, fakes, run, run_cancelling, sandbox};
use commander_core::{
    AnswerKey, CopyOptions, Destination, FieldValue, LineKind, OPERATION_REFUSED_INTO_ITSELF, OPERATION_STOPPED,
    Operation, OperationError, Phase, QuestionBody, REPORT_FAILED_EXISTS, REPORT_FAILED_VERIFY,
    REPORT_KEPT_SOURCE_CHANGED, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED, SANDBOX_MARKER, VolumeError,
    VolumeFacts, Volumes, core_text,
};
use commander_operations::DiskPorts;
use commander_testing::{CopierCall, FakeVolumes, Node, ScriptedQuestions, ScriptedReply, apfs_volume};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    /// A move of `items` into `to`, without the verify.
    pub(crate) fn moving(sandbox: &Sandbox, items: &[&str], to: &str) -> Operation {
        Operation::Move {
            items: items.iter().map(|item| sandbox.at(item)).collect(),
            to: Destination::Into(sandbox.at(to)),
            options: CopyOptions::default(),
        }
    }

    pub(crate) fn inode(path: &Path) -> u64 {
        fs::symlink_metadata(path).unwrap().ino()
    }

    pub(crate) fn verify_on() -> ScriptedReply {
        confirm(&[("verify", FieldValue::Check(true))])
    }

    pub(crate) fn refused_key(result: Result<commander_core::OperationReport, OperationError>) -> Option<String> {
        match result {
            Err(OperationError::Refused { reason }) => Some(reason.key().as_str().to_owned()),
            _ => None,
        }
    }

    pub(crate) fn none() -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    /// The sandbox's volumes, whose device alone is told as the disk's is: by `lstat`, so of a folder that can be written
    /// in but not read too, and never of a link.
    pub(crate) struct ByPath(pub(crate) FakeVolumes);

    impl Volumes for ByPath {
        fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
            self.0.facts(path)
        }

        fn device(&self, path: &Path) -> Result<u64, VolumeError> {
            fs::symlink_metadata(path).ok().filter(fs::Metadata::is_dir).ok_or(VolumeError::Unreadable)?;
            self.0.device(path)
        }

        fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool {
            self.0.is_mounted_at(folder, device, above)
        }
    }
}

mod negative {
    use super::*;

    /// Moves `n`, `o` and `n (2)` onto `n` and `o`: the first existing one is renamed, all others are to be replaced.
    fn lands_on_a_renamed_item(same_volume: bool) {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        for (name, text) in [("n", "new"), ("o", "new"), ("n (2)", "new"), ("dst/n", "old n"), ("dst/o", "old o")] {
            fs::write(sandbox.home(name), text).unwrap();
        }
        let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
        let for_all = ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() };
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::RenameExisting), for_all]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["n", "o", "n (2)"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "n (2)")]);
        assert_eq!(report.items_done, 2);
        assert_eq!(read(&sandbox.home("dst/n (2)")), "old n");
        assert_eq!(read(&sandbox.home("n (2)")), "new");
        assert_eq!(read(&sandbox.home("dst/o")), "new");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn an_item_a_move_swapped_in_is_never_replaced_by_a_later_one() {
        let sandbox = sandbox(&[Node::Folder("dst"), Node::Folder("sub")]);
        // One name in two Unicode forms: the plan sees no clash.
        let (one, other) = ("\u{439}", "\u{438}\u{306}");
        for (name, text) in [(one, "first"), (&format!("sub/{other}"), "second"), (&format!("dst/{one}"), "old")] {
            fs::write(sandbox.home(name), text).unwrap();
        }
        let (ports, _, _) = fakes(&sandbox);
        let for_all = ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() };
        let questions = ScriptedQuestions::new(vec![confirm(&[]), for_all]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &[one, &format!("sub/{other}")], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, other)]);
        assert_eq!(read(&sandbox.home(&format!("dst/{one}"))), "first");
        assert_eq!(read(&sandbox.home(&format!("sub/{other}"))), "second");
    }

    #[test]
    fn an_item_a_move_within_a_volume_renamed_is_never_replaced_for_all() {
        lands_on_a_renamed_item(true);
    }

    #[test]
    fn an_item_a_move_across_volumes_renamed_is_never_replaced_for_all() {
        lands_on_a_renamed_item(false);
    }

    #[test]
    fn a_folder_with_a_skipped_child_is_not_done() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/b.txt", 2), Node::File("far/t/b.txt", 3)]);
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "far"), &questions);

        assert_eq!(ran.result.unwrap().done, none());
    }

    #[test]
    fn a_refusal_after_an_item_moved_ends_failed_with_the_report() {
        for same_volume in [true, false] {
            let sandbox = sandbox(&[Node::File("a", 1), Node::File("b", 1), Node::Folder("dst")]);
            let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);
            let marker = sandbox.root.path().join(SANDBOX_MARKER);

            let ran =
                run_cancelling(&sandbox.executor(ports), &moving(&sandbox, &["a", "b"], "dst"), &questions, |told| {
                    if told.phase == Phase::Acting && told.current.as_deref() == Some("b") {
                        fs::write(&marker, "no marker").unwrap();
                    }
                    false
                });

            let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
            assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
            assert!(exists(&sandbox.home("dst/a")) && exists(&sandbox.home("b")));
            // Within one volume it moved whole; else its source could not go any more, and says so.
            assert_eq!((report.items_done == 1, report.lines.len()), (same_volume, usize::from(!same_volume)));
        }
    }

    #[test]
    fn a_refusal_after_an_empty_folder_was_merged_ends_failed_with_the_report() {
        // The folder that goes is a top item, which counts, or one inside another, which does not.
        for (there, items, counted) in [("e", ["e", "z"], 1), ("t/e", ["t", "z"], 0)] {
            let into = format!("dst/{there}");
            let nodes = [Node::Folder(there), Node::File("t/kept", 1), Node::Folder(&into), Node::File("z", 1)];
            let sandbox = sandbox(&nodes);
            let (ports, _) = ports(&sandbox, "dst", disk(), true);
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);
            let marker = sandbox.root.path().join(SANDBOX_MARKER);
            let next = if counted == 1 { "z" } else { "kept" };

            let ran = run_cancelling(&sandbox.executor(ports), &moving(&sandbox, &items, "dst"), &questions, |told| {
                if told.phase == Phase::Acting && told.current.as_deref() == Some(next) {
                    fs::write(&marker, "no marker").unwrap();
                }
                false
            });

            let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
            assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
            assert!(!exists(&sandbox.home(there)) && exists(&sandbox.home("z")));
            assert_eq!(report.items_done, counted);
        }
    }

    #[test]
    fn cancel_on_the_question_moves_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(cancelled(ran.result).items_done, 0);
        assert!(exists(&sandbox.home("a.txt")));
        assert!(!exists(&sandbox.home("dst/a.txt")));
    }

    #[test]
    fn a_move_into_its_own_child_is_refused() {
        let sandbox = sandbox(&[Node::Folder("t/sub")]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "t/sub"), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some(OPERATION_REFUSED_INTO_ITSELF.as_str()));
        assert_eq!(questions.questions().len(), 0);
        assert!(exists(&sandbox.home("t/sub")));
    }

    #[test]
    fn a_move_to_its_own_folder_does_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 3)]);
        let before = inode(&sandbox.home("a.txt"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], ""), &questions);

        assert_eq!(ran.result.unwrap().items_done, 0);
        assert_eq!(inode(&sandbox.home("a.txt")), before);
        assert_eq!(questions.questions().len(), 0);
    }

    #[test]
    fn a_cancelled_cross_volume_move_keeps_its_source() {
        let sandbox = sandbox(&[Node::File("big.bin", 3 << 20), Node::Folder("far")]);
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran =
            run_cancelling(&sandbox.executor(ports), &moving(&sandbox, &["big.bin"], "far"), &questions, |told| {
                told.phase == Phase::Acting && told.bytes_done.get() > 1 << 20
            });

        assert_eq!(cancelled(ran.result).items_done, 0);
        assert_eq!(fs::metadata(sandbox.home("big.bin")).unwrap().len(), 3 << 20);
        assert!(!exists(&sandbox.home("far/big.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_failed_check_keeps_the_source() {
        let sandbox = sandbox(&[Node::File("a.bin", 20), Node::Folder("far")]);
        let (ports, _) = ports(&sandbox, "far", disk().corrupting_byte(10), false);
        let questions = ScriptedQuestions::new(vec![verify_on()]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.bin"], "far"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.bin")]);
        assert_eq!(report.items_done, 0);
        assert!(exists(&sandbox.home("a.bin")));
        assert!(!exists(&sandbox.home("far/a.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_folder_source_is_kept_when_a_child_was_skipped() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/b.txt", 2), Node::File("far/t/b.txt", 3)]);
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "far"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "b.txt")]);
        assert_eq!(report.items_done, 0);
        assert!(!exists(&sandbox.home("t/a.txt")));
        assert!(exists(&sandbox.home("far/t/a.txt")));
        assert_eq!(fs::metadata(sandbox.home("t/b.txt")).unwrap().len(), 2);
        assert_eq!(fs::metadata(sandbox.home("far/t/b.txt")).unwrap().len(), 3);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_move_never_offers_resume() {
        let sandbox = sandbox(&[Node::Folder("far")]);
        fs::write(sandbox.home("a.txt"), "abcd").unwrap();
        fs::write(sandbox.home("far/a.txt"), "ab").unwrap();
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "far"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        let asked = questions.questions();
        assert!(matches!(asked[1].body(), QuestionBody::Conflict { .. }));
        assert!(!asked[1].answers().iter().any(|answer| answer.key == AnswerKey::Resume));
        assert_eq!(read(&sandbox.home("a.txt")), "abcd");
        assert_eq!(read(&sandbox.home("far/a.txt")), "ab");
    }

    #[test]
    fn a_source_written_after_its_copy_began_is_kept() {
        let sandbox = sandbox(&[Node::File("big.bin", 3 << 20), Node::Folder("far")]);
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);
        let source = sandbox.home("big.bin");
        let mut written = false;

        // Once the first block is copied, the source's first byte is written in place: the same item, other content.
        let ran =
            run_cancelling(&sandbox.executor(ports), &moving(&sandbox, &["big.bin"], "far"), &questions, |told| {
                if !written && told.phase == Phase::Acting && told.bytes_done.get() >= 1 << 20 {
                    OpenOptions::new().write(true).open(&source).unwrap().write_all_at(b"X", 0).unwrap();
                    written = true;
                }
                false
            });

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_KEPT_SOURCE_CHANGED, "big.bin")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(fs::read(&source).unwrap()[0], b'X');
        assert!(exists(&sandbox.home("far/big.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn replace_never_swaps_out_an_item_put_there_after_the_answer() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        fs::write(sandbox.home("a.txt"), "new").unwrap();
        fs::write(sandbox.home("dst/a.txt"), "old").unwrap();
        let (ports, _, _) = fakes(&sandbox);
        let tree = &sandbox.tree;
        let target = sandbox.home("dst/a.txt");
        let replies = vec![confirm(&[]), key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let questions = Meanwhile::new(replies, 1, || {
            tree.rename("sandbox/home/dst/a.txt", "sandbox/home/dst/aside.txt").unwrap();
            fs::write(&target, "other").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        assert_eq!(report.items_done, 0);
        let asked = questions.questions();
        assert_eq!(asked.len(), 3);
        assert!(matches!(asked[2].body(), QuestionBody::Conflict { .. }));
        assert_eq!(read(&sandbox.home("a.txt")), "new");
        assert_eq!(read(&target), "other");
        assert_eq!(read(&sandbox.home("dst/aside.txt")), "old");
    }

    #[test]
    fn a_changed_source_is_never_moved() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let (ports, _, _) = fakes(&sandbox);
        let tree = &sandbox.tree;
        let source = sandbox.home("a.txt");
        let questions = Meanwhile::new(vec![confirm(&[])], 0, || {
            tree.rename("sandbox/home/a.txt", "sandbox/home/aside.txt").unwrap();
            fs::write(&source, "new").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(read(&sandbox.home("a.txt")), "new");
        assert!(!exists(&sandbox.home("dst/a.txt")));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_move_within_a_volume_names_the_items_moved() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("d/x.txt", 2), Node::Folder("dst")]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt", "d"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().done, [sandbox.home("a.txt"), sandbox.home("d")]);
    }

    #[test]
    fn a_move_within_a_volume_renames() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let before = inode(&sandbox.home("a.txt"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert_eq!(inode(&sandbox.home("dst/a.txt")), before);
        assert!(!exists(&sandbox.home("a.txt")));
    }

    #[test]
    fn a_move_across_volumes_deletes_the_source_after_the_check() {
        let sandbox = sandbox(&[Node::Folder("far")]);
        fs::write(sandbox.home("a.txt"), "abc").unwrap();
        let (ports, copier) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "far"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert!(copier.calls().contains(&CopierCall::Read(sandbox.home("far/a.txt"))));
        assert!(!exists(&sandbox.home("a.txt")));
        assert_eq!(read(&sandbox.home("far/a.txt")), "abc");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_move_across_volumes_reads_the_facts_of_a_volume_once_for_all_its_files() {
        let facts_read = |items: &[&str]| {
            let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1), Node::File("c.txt", 1)]);
            fs::create_dir(sandbox.home("far")).unwrap();
            let (ports, _) = ports(&sandbox, "far", disk(), false);
            let volumes = Arc::new(Counting::new(
                FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.home("far"), apfs_volume(2)),
            ));
            let ports = DiskPorts { volumes: Arc::<Counting>::clone(&volumes), ..ports };
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);

            let ran = run(&sandbox.executor(ports), &moving(&sandbox, items, "far"), &questions);

            assert_eq!(ran.result.unwrap().items_done, items.len() as u64);
            volumes.read()
        };

        assert_eq!(facts_read(&["a.txt", "b.txt", "c.txt"]), facts_read(&["a.txt"]));
    }

    #[test]
    fn a_folder_moved_across_volumes_leaves_no_source() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/in/b.txt", 2), Node::Folder("far")]);
        let (ports, _) = ports(&sandbox, "far", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "far"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert!(!exists(&sandbox.home("t")));
        assert_eq!(fs::metadata(sandbox.home("far/t/in/b.txt")).unwrap().len(), 2);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn keep_both_names_the_item_kept_beside_and_no_other() {
        for same_volume in [true, false] {
            let sandbox = sandbox(&[Node::Folder("d/in"), Node::Folder("e"), Node::Folder("dst")]);
            fs::write(sandbox.home("dst/d"), "a file").unwrap();
            let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
            let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::KeepBoth)]);

            let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["d", "e"], "dst"), &questions);

            let report = ran.result.unwrap();
            assert_eq!(report.done, [sandbox.home("d"), sandbox.home("e")], "{same_volume}");
            assert_eq!(report.kept_both, [sandbox.home("d")], "{same_volume}");
            assert!(exists(&sandbox.home("dst/d (2)/in")) && exists(&sandbox.home("dst/e")), "{same_volume}");
        }
    }

    #[test]
    fn keep_both_for_all_names_every_item_kept_beside() {
        for same_volume in [true, false] {
            let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1), Node::File("dst/a.txt", 2)]);
            fs::write(sandbox.home("dst/b.txt"), "old").unwrap();
            let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
            let all = ScriptedReply::Answer { answer: AnswerKey::KeepBoth, for_all: true, values: Vec::new() };
            let questions = ScriptedQuestions::new(vec![confirm(&[]), all]);

            let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

            let report = ran.result.unwrap();
            assert_eq!(report.kept_both, [sandbox.home("a.txt"), sandbox.home("b.txt")], "{same_volume}");
            assert_eq!(questions.questions().len(), 2, "one conflict asked, for all");
        }
    }

    #[test]
    fn a_folder_moved_whole_inside_a_merge_that_did_not_finish_is_named() {
        for same_volume in [true, false] {
            let sandbox = sandbox(&[
                Node::File("t/Projects/a.txt", 1),
                Node::File("t/x.txt", 1),
                Node::File("t/z/b.txt", 1),
                Node::File("dst/t/x.txt", 2),
            ]);
            let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
            let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

            let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "dst"), &questions);

            let report = ran.result.unwrap();
            assert_eq!(report.done, none(), "{same_volume}: `x.txt` stayed");
            assert_eq!(report.moved_inside, [sandbox.home("t/Projects"), sandbox.home("t/z")], "{same_volume}");
            assert!(exists(&sandbox.home("dst/t/Projects/a.txt")), "{same_volume}");
            assert!(!exists(&sandbox.home("t/Projects")) && exists(&sandbox.home("t/x.txt")), "{same_volume}");
        }
    }

    #[test]
    fn a_keep_both_inside_a_merged_folder_names_the_inner_item() {
        for same_volume in [true, false] {
            let sandbox = sandbox(&[Node::Folder("t/in"), Node::File("t/x.txt", 1), Node::Folder("dst/t")]);
            fs::write(sandbox.home("dst/t/in"), "a file").unwrap();
            let (ports, _) = ports(&sandbox, "dst", disk(), same_volume);
            let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::KeepBoth)]);

            let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "dst"), &questions);

            let report = ran.result.unwrap();
            assert_eq!(report.done, [sandbox.home("t")], "{same_volume}");
            assert_eq!(report.kept_both, [sandbox.home("t/in")], "{same_volume}");
            assert!(exists(&sandbox.home("dst/t/in (2)")), "{same_volume}");
        }
    }

    #[test]
    fn merges_two_folders_on_one_volume() {
        let sandbox = sandbox(&[Node::File("t/y.txt", 1), Node::File("dst/t/x.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert!(exists(&sandbox.home("dst/t/x.txt")) && exists(&sandbox.home("dst/t/y.txt")));
        assert!(!exists(&sandbox.home("t")));
        assert_eq!(questions.questions().len(), 1);
    }

    #[test]
    fn merges_into_a_folder_that_can_be_written_but_not_read() {
        let sandbox = sandbox(&[Node::File("t/y.txt", 1), Node::File("dst/t/x.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let volumes = ByPath(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)));
        let ports = DiskPorts { volumes: Arc::new(volumes), ..ports };
        let target = sandbox.home("dst/t");
        fs::set_permissions(&target, Permissions::from_mode(0o300)).unwrap();
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["t"], "dst"), &questions);

        fs::set_permissions(&target, Permissions::from_mode(0o755)).unwrap();
        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert!(exists(&sandbox.home("dst/t/x.txt")) && exists(&sandbox.home("dst/t/y.txt")));
        assert!(!exists(&sandbox.home("t")));
    }

    #[test]
    fn replace_on_one_volume_swaps_then_removes_the_old() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        fs::write(sandbox.home("a.txt"), "new").unwrap();
        fs::write(sandbox.home("dst/a.txt"), "old").unwrap();
        let before = inode(&sandbox.home("a.txt"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Replace)]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new");
        assert_eq!(inode(&sandbox.home("dst/a.txt")), before);
        assert!(!exists(&sandbox.home("a.txt")));
        assert_eq!(fs::read_dir(sandbox.home("dst")).unwrap().count(), 1);
    }

    #[test]
    fn a_move_of_a_link_moves_the_link() {
        let sandbox = sandbox(&[Node::File("target.txt", 3), Node::Folder("dst")]);
        symlink("../target.txt", sandbox.home("l")).unwrap();
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &moving(&sandbox, &["l"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(fs::read_link(sandbox.home("dst/l")).unwrap(), Path::new("../target.txt"));
        assert!(!exists(&sandbox.home("l")));
        assert_eq!(fs::metadata(sandbox.home("target.txt")).unwrap().len(), 3);
    }
}
