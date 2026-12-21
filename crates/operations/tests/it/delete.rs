//! The executor's delete on a fixture sandbox: to the Trash first, the no-Trash question before any permanent delete,
//! the permanent delete post-order on exactly the walked entries, never following a link, never unlocking.

use std::fs;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::{FileTypeExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support::{Counting, Meanwhile, Sandbox, confirm, fakes, run, run_cancelling, sandbox};
use commander_core::{
    AnswerKey, ByteSize, CoreKey, DeleteMode, LineKind, Operation, OperationError, OperationReport, Phase, Question,
    Questions, REPORT_DELETED_PERMANENTLY, REPORT_FAILED_LOCKED, REPORT_FAILED_SPECIAL, REPORT_KEPT_NEW_ITEMS,
    REPORT_SKIPPED_CHANGED, REPORT_TRASH_UNAVAILABLE, Reply, ReportLine, TextArg, Unanswered, core_text,
    delete_question, no_trash_question,
};
use commander_operations::{DiskPorts, RefusingTrash, SandboxTrash};
use commander_testing::{FakeTrash, FakeVolumes, Node, ScriptedQuestions, ScriptedReply, TreeSnapshot, apfs_volume};
use helpers::*;

#[cfg(test)]
mod helpers {
    use std::fs::File;
    use std::os::fd::AsFd;
    use std::sync::Mutex;

    use super::*;

    pub(crate) fn delete(sandbox: &Sandbox, items: &[&str], mode: DeleteMode) -> Operation {
        Operation::Delete { items: items.iter().map(|item| sandbox.at(item)).collect(), mode }
    }

    pub(crate) fn key(reply: AnswerKey) -> ScriptedReply {
        ScriptedReply::key(reply)
    }

    pub(crate) fn snapshot(sandbox: &Sandbox) -> TreeSnapshot {
        TreeSnapshot::take(sandbox.tree.root()).unwrap()
    }

    pub(crate) fn line(kind: LineKind, key: CoreKey, name: &str) -> ReportLine {
        ReportLine { kind, text: core_text(key).with("name", TextArg::Text(name.to_owned())) }
    }

    pub(crate) fn cancelled(result: Result<OperationReport, OperationError>) -> OperationReport {
        match result.unwrap_err() {
            OperationError::Cancelled { report } => *report,
            other => unreachable!("{other:?}"),
        }
    }

    pub(crate) fn refused(result: Result<OperationReport, OperationError>) -> commander_core::Text {
        match result.unwrap_err() {
            OperationError::Refused { reason } => reason,
            other => unreachable!("{other:?}"),
        }
    }

    pub(crate) fn exists(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    /// The fakes, with a Trash that answers `Unavailable { detail }` for `items`.
    pub(crate) fn ports_unavailable_for(
        sandbox: &Sandbox,
        items: &[PathBuf],
        detail: &str,
    ) -> (DiskPorts, Arc<FakeTrash>) {
        let (ports, _, _) = fakes(sandbox);
        let items: Vec<&Path> = items.iter().map(PathBuf::as_path).collect();
        let trash = Arc::new(FakeTrash::new().unavailable_for(&items, detail));
        (DiskPorts { trash: Arc::<FakeTrash>::clone(&trash), ..ports }, trash)
    }

    pub(crate) fn ten_files() -> Vec<Node<'static>> {
        ["f0.txt", "f1.txt", "f2.txt", "f3.txt", "f4.txt", "f5.txt", "f6.txt", "f7.txt", "f8.txt", "f9.txt"]
            .into_iter()
            .map(|name| Node::File(name, 1))
            .collect()
    }

    pub(crate) fn file_names(range: std::ops::Range<usize>) -> Vec<String> {
        range.map(|index| format!("f{index}.txt")).collect()
    }

    /// Answers every question with its default answer, as Enter does; records what was asked.
    #[derive(Default)]
    pub(crate) struct Enter {
        asked: Mutex<Vec<Question>>,
    }

    impl Enter {
        pub(crate) fn questions(&self) -> Vec<Question> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl Questions for Enter {
        fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
            self.asked.lock().unwrap().push(question.clone());
            let reply = question.check(question.default(), false, Vec::new()).unwrap();
            if reply.answer == AnswerKey::Cancel { Err(Unanswered::Cancelled) } else { Ok(reply) }
        }
    }

    /// Sets `flags` on `path`; the drop clears them, so the fixture tree can be removed.
    pub(crate) struct Flagged(File);

    impl Flagged {
        pub(crate) fn set(path: &Path, flags: u32) -> Flagged {
            let file = File::open(path).unwrap();
            commander_macos::set_flags(file.as_fd(), flags).unwrap();
            Flagged(file)
        }
    }

    impl Drop for Flagged {
        fn drop(&mut self) {
            let _ = commander_macos::set_flags(self.0.as_fd(), 0);
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_volume_that_cannot_be_read_is_taken_for_one_with_sidecars() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        fs::write(sandbox.home("._a.txt"), "mine").unwrap();
        let (mut ports, _, _) = fakes(&sandbox);
        ports.volumes = Arc::new(FakeVolumes::new());
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines.len(), 1, "{:?}", report.lines);
        assert_eq!(report.lines[0].text.key().as_str(), "core.report.failed.beside-sidecar");
        assert!(exists(&sandbox.home("a.txt")) && exists(&sandbox.home("._a.txt")));
    }

    #[test]
    fn an_item_after_the_no_trash_cancel_is_not_done() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1)]);
        let (ports, _) = ports_unavailable_for(&sandbox, &[sandbox.home("b.txt")], "no Trash here");
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt", "b.txt"], DeleteMode::Trash), &questions);

        assert_eq!(cancelled(ran.result).done, [sandbox.home("a.txt")]);
    }

    #[test]
    fn an_item_the_trash_refused_is_not_done() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let ports = DiskPorts { trash: Arc::new(RefusingTrash), ..ports };
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt"], DeleteMode::Trash), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.done, Vec::<PathBuf>::new());
        assert_eq!(report.lines.len(), 1);
        assert_eq!(report.lines[0].kind, LineKind::Failed);
        assert!(exists(&sandbox.home("a.txt")));
    }

    #[test]
    fn cancel_on_the_question_changes_nothing() {
        for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
            let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("docs/b.txt", 1)]);
            let before = snapshot(&sandbox);
            let (ports, trash, _) = fakes(&sandbox);
            let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

            let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt", "docs"], mode), &questions);

            assert!(
                matches!(ran.result, Err(OperationError::Cancelled { ref report }) if **report == OperationReport::default()),
                "{mode:?}: {:?}",
                ran.result
            );
            assert_eq!(questions.questions().len(), 1);
            assert_eq!(before.diff(&snapshot(&sandbox)), "");
            assert_eq!(trash.trashed().len(), 0);
        }
    }

    #[test]
    fn the_permanent_delete_defaults_to_cancel() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let before = snapshot(&sandbox);
        let questions = Enter::default();

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["a.txt"], DeleteMode::Permanent), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = questions.questions();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].default(), AnswerKey::Cancel);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_trash_unavailable_deletes_nothing_on_cancel() {
        let sandbox = sandbox(&ten_files());
        let all: Vec<PathBuf> = file_names(0..10).iter().map(|name| sandbox.home(name)).collect();
        let (ports, trash) = ports_unavailable_for(&sandbox, &all, "no Trash here");
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Cancel)]);
        let items: Vec<String> = file_names(0..10);
        let items: Vec<&str> = items.iter().map(String::as_str).collect();

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &items, DeleteMode::Trash), &questions);

        let report = cancelled(ran.result);
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let expected = no_trash_question(10, Some(ByteSize::new(10)), file_names(0..10), "no Trash here");
        assert_eq!(asked[1], expected);
        assert_eq!(asked[1].default(), AnswerKey::Cancel);
        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines.len(), 1);
        assert_eq!(report.lines[0].kind, LineKind::Failed);
        assert_eq!(report.lines[0].text.key().as_str(), REPORT_TRASH_UNAVAILABLE.as_str());
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
        assert_eq!(trash.trashed().len(), 0);
    }

    #[test]
    fn a_trash_unavailable_after_three_asks_for_the_seven_left() {
        let sandbox = sandbox(&ten_files());
        let left: Vec<PathBuf> = file_names(3..10).iter().map(|name| sandbox.home(name)).collect();
        let (ports, trash) = ports_unavailable_for(&sandbox, &left, "no Trash here");
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Cancel)]);
        let items: Vec<String> = file_names(0..10);
        let items: Vec<&str> = items.iter().map(String::as_str).collect();

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &items, DeleteMode::Trash), &questions);

        let report = cancelled(ran.result);
        assert_eq!(report.items_done, 3);
        let recorded: Vec<PathBuf> = file_names(0..3).iter().map(|name| sandbox.home(name)).collect();
        assert_eq!(trash.trashed(), recorded);
        let asked = questions.questions();
        assert_eq!(asked[1], no_trash_question(7, Some(ByteSize::new(7)), file_names(3..10), "no Trash here"));
        assert!(left.iter().all(|path| exists(path)));
    }

    #[test]
    fn a_permanent_delete_keeps_a_folder_that_gained_an_item() {
        let sandbox = sandbox(&[Node::File("old/a.txt", 1)]);
        let added = sandbox.home("old/new.txt");
        let questions = Meanwhile::new(vec![confirm(&[])], 0, move || fs::write(added, "new").unwrap());

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["old"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        assert!(!exists(&sandbox.home("old/a.txt")));
        assert!(sandbox.home("old").is_dir());
        assert!(exists(&sandbox.home("old/new.txt")));
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "old")]);
        assert_eq!(report.items_done, 0);
    }

    #[test]
    fn a_changed_source_is_skipped() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, trash, _) = fakes(&sandbox);
        let new = sandbox.home("a.txt");
        let tree = &sandbox.tree;
        let questions = Meanwhile::new(vec![confirm(&[])], 0, move || {
            tree.rename("sandbox/home/a.txt", "sandbox/home/aside.txt").unwrap();
            fs::write(new, "new").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt"], DeleteMode::Trash), &questions);

        let report = ran.result.unwrap();
        assert_eq!(trash.trashed().len(), 0);
        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
        assert_eq!(fs::read_to_string(sandbox.home("a.txt")).unwrap(), "new");
    }

    #[test]
    fn a_locked_file_is_never_unlocked() {
        let sandbox = sandbox(&[Node::File("box/locked.txt", 1)]);
        let locked = sandbox.home("box/locked.txt");
        let _flag = Flagged::set(&locked, commander_macos::UF_IMMUTABLE);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["box"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_LOCKED, "locked.txt")]);
        assert_eq!(report.items_done, 0);
        assert!(commander_macos::is_locked(fs::symlink_metadata(&locked).unwrap().st_flags()));
        assert!(sandbox.home("box").is_dir());
    }

    #[test]
    fn a_fifo_is_never_opened() {
        for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
            let sandbox = sandbox(&[]);
            sandbox.tree.fifo("sandbox/home/pipe").unwrap();
            let (ports, trash, _) = fakes(&sandbox);
            let questions = ScriptedQuestions::new(Vec::new());

            let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["pipe"], mode), &questions);

            let report = ran.result.unwrap();
            assert_eq!(report.lines, [line(LineKind::Refused, REPORT_FAILED_SPECIAL, "pipe")]);
            assert_eq!(questions.questions().len(), 0);
            assert_eq!(trash.trashed().len(), 0);
            assert!(fs::symlink_metadata(sandbox.home("pipe")).unwrap().file_type().is_fifo());
        }
    }

    #[test]
    fn a_link_is_removed_never_followed() {
        let sandbox = sandbox(&[]);
        let outside = sandbox.tree.root().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("keep.txt"), "keep").unwrap();
        symlink(&outside, sandbox.home("out")).unwrap();
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["out"], DeleteMode::Permanent), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert!(!exists(&sandbox.home("out")));
        assert_eq!(fs::read_to_string(outside.join("keep.txt")).unwrap(), "keep");
    }

    #[test]
    fn the_sandboxs_trash_is_never_an_item() {
        for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
            let sandbox = sandbox(&[Node::File(".Trash/old.txt", 1)]);
            let before = snapshot(&sandbox);
            let (ports, trash, _) = fakes(&sandbox);
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);

            let ran = run(&sandbox.executor(ports), &delete(&sandbox, &[".Trash"], mode), &questions);

            let reason = refused(ran.result);
            assert_eq!(reason.key().as_str(), "core.operation.refused.sandbox-own");
            assert_eq!(questions.questions().len(), 0);
            assert_eq!(trash.trashed().len(), 0);
            assert_eq!(before.diff(&snapshot(&sandbox)), "");
        }
    }

    #[test]
    fn the_permanent_delete_after_no_trash_keeps_a_folder_that_gained_an_item() {
        let sandbox = sandbox(&[Node::File("old/a.txt", 1)]);
        let (ports, trash) = ports_unavailable_for(&sandbox, &[sandbox.home("old")], "no Trash here");
        let added = sandbox.home("old/new.txt");
        let questions = Meanwhile::new(vec![confirm(&[]), confirm(&[])], 1, move || fs::write(added, "new").unwrap());

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["old"], DeleteMode::Trash), &questions);

        let report = ran.result.unwrap();
        assert_eq!(questions.questions().len(), 2);
        assert_eq!(trash.trashed().len(), 0);
        assert!(!exists(&sandbox.home("old/a.txt")));
        assert!(sandbox.home("old").is_dir());
        assert!(exists(&sandbox.home("old/new.txt")));
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "old")]);
        assert_eq!(report.items_done, 0);
    }

    #[test]
    fn a_retry_never_removes_an_item_replaced_during_the_error_question() {
        let sandbox = sandbox(&[Node::File("ro/f.txt", 1)]);
        let folder = sandbox.home("ro");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        let writable = folder.clone();
        let tree = &sandbox.tree;
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, move || {
            fs::set_permissions(&writable, fs::Permissions::from_mode(0o700)).unwrap();
            tree.rename("sandbox/home/ro/f.txt", "sandbox/home/aside.txt").unwrap();
            fs::write(writable.join("f.txt"), "new").unwrap();
        });

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["ro"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        assert_eq!(questions.questions().len(), 2);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "f.txt")]);
        assert_eq!(fs::read_to_string(folder.join("f.txt")).unwrap(), "new");
        assert_eq!(report.items_done, 0);
    }

    #[test]
    fn cancel_between_two_items_keeps_the_rest() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1)]);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run_cancelling(
            &sandbox.executor(fakes(&sandbox).0),
            &delete(&sandbox, &["a.txt", "b.txt"], DeleteMode::Permanent),
            &questions,
            |progress| progress.phase == Phase::Acting && progress.items_done == 1,
        );

        let report = cancelled(ran.result);
        assert_eq!(report.items_done, 1);
        assert!(!exists(&sandbox.home("a.txt")));
        assert!(exists(&sandbox.home("b.txt")));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_permanent_delete_reads_the_facts_of_a_folder_once_for_all_its_items() {
        let facts_read = |items: &[&str]| {
            let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1), Node::File("c.txt", 1)]);
            let (mut ports, _, _) = fakes(&sandbox);
            let volumes = Arc::new(Counting::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))));
            ports.volumes = Arc::<Counting>::clone(&volumes);
            let questions = ScriptedQuestions::new(vec![confirm(&[])]);

            let ran = run(&sandbox.executor(ports), &delete(&sandbox, items, DeleteMode::Permanent), &questions);

            assert_eq!(ran.result.unwrap().items_done, items.len() as u64);
            volumes.read()
        };

        // How an item is held is read once per folder, and whether its volume has `._` files once per volume.
        assert_eq!(facts_read(&["a.txt", "b.txt", "c.txt"]), facts_read(&["a.txt"]));
    }

    #[test]
    fn the_trash_names_each_item_it_took() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("docs/b.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt", "docs"], DeleteMode::Trash), &questions);

        assert_eq!(ran.result.unwrap().done, [sandbox.home("a.txt"), sandbox.home("docs")]);
    }

    #[test]
    fn a_permanent_delete_names_each_root_removed() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("docs/b.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran =
            run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt", "docs"], DeleteMode::Permanent), &questions);

        assert_eq!(ran.result.unwrap().done, [sandbox.home("a.txt"), sandbox.home("docs")]);
    }

    #[test]
    fn moves_items_to_the_trash() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("docs/b.txt", 1)]);
        let (ports, trash, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt", "docs"], DeleteMode::Trash), &questions);

        let report = ran.result.unwrap();
        assert_eq!(trash.trashed(), [sandbox.home("a.txt"), sandbox.home("docs")]);
        assert_eq!(report.items_done, 2);
        assert_eq!(report.lines.len(), 0);
    }

    #[test]
    fn the_trash_question_shows_a_size_only_for_files() {
        let cases: [(&[&str], Option<ByteSize>); 2] =
            [(&["a.txt", "b.txt"], Some(ByteSize::new(3))), (&["a.txt", "docs"], None)];
        for (items, size) in cases {
            let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 2), Node::File("docs/c.txt", 4)]);
            let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, items, DeleteMode::Trash), &questions);

            let names = items.iter().map(|item| (*item).to_owned()).collect();
            assert_eq!(questions.questions(), [delete_question(DeleteMode::Trash, 2, size, names)]);
        }
    }

    #[test]
    fn trash_then_permanent_after_the_no_trash_answer() {
        let sandbox = sandbox(&[Node::File("f0.txt", 1), Node::File("f1.txt", 1), Node::File("f2.txt", 1)]);
        let left = [sandbox.home("f1.txt"), sandbox.home("f2.txt")];
        let (ports, trash) = ports_unavailable_for(&sandbox, &left, "no Trash here");
        let questions = ScriptedQuestions::new(vec![confirm(&[]), confirm(&[])]);

        let ran = run(
            &sandbox.executor(ports),
            &delete(&sandbox, &["f0.txt", "f1.txt", "f2.txt"], DeleteMode::Trash),
            &questions,
        );

        let report = ran.result.unwrap();
        assert_eq!(trash.trashed(), [sandbox.home("f0.txt")]);
        assert!(left.iter().all(|path| !exists(path)));
        assert_eq!(report.items_done, 3);
        assert_eq!(
            report.lines,
            [
                line(LineKind::DeletedPermanently, REPORT_DELETED_PERMANENTLY, "f1.txt"),
                line(LineKind::DeletedPermanently, REPORT_DELETED_PERMANENTLY, "f2.txt"),
            ]
        );
        assert_eq!(
            questions.questions()[1],
            no_trash_question(2, Some(ByteSize::new(2)), file_names(1..3), "no Trash here")
        );
    }

    #[test]
    fn deletes_a_tree_post_order() {
        let sandbox = sandbox(&[Node::File("t/a/b.txt", 3), Node::File("t/c.txt", 5)]);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["t"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        assert!(!exists(&sandbox.home("t")));
        assert_eq!(report.items_done, 1);
        assert_eq!(report.bytes_done, ByteSize::new(8));
        let phases: Vec<Phase> = ran.progress.iter().map(|progress| progress.phase).collect();
        assert_eq!(phases, [Phase::Planning, Phase::Confirming, Phase::Acting]);
        assert_eq!(report.lines.len(), 0);
        assert_eq!(
            questions.questions(),
            [delete_question(DeleteMode::Permanent, 1, Some(ByteSize::new(8)), vec!["t".to_owned()])]
        );
    }

    #[test]
    fn a_permission_error_asks_and_retries() {
        let sandbox = sandbox(&[Node::File("ro/f.txt", 1)]);
        let folder = sandbox.home("ro");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        let writable = folder.clone();
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, move || {
            fs::set_permissions(writable, fs::Permissions::from_mode(0o700)).unwrap();
        });

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &delete(&sandbox, &["ro"], DeleteMode::Permanent), &questions);

        let report = ran.result.unwrap();
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert!(matches!(asked[1].body(), commander_core::QuestionBody::Error { .. }), "{:?}", asked[1]);
        assert!(!exists(&folder));
        assert_eq!(report.items_done, 1);
        assert_eq!(report.lines.len(), 0);
    }

    #[test]
    fn real_sandbox_trash_receives_an_item() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let volumes = Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)));
        let trash = Arc::new(SandboxTrash::new(sandbox.root.clone(), volumes));
        let ports = DiskPorts { trash, ..ports };
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &delete(&sandbox, &["a.txt"], DeleteMode::Trash), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert!(!exists(&sandbox.home("a.txt")));
        assert_eq!(fs::metadata(sandbox.home(".Trash/a.txt")).unwrap().len(), 1);
    }
}
