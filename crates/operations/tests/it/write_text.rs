//! The executor's written text on a fixture sandbox: written under a temporary name and renamed into place, an
//! existing file asked about (the protected question first), a folder or a link at the name refusing the run.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::Arc;

use crate::copying::{Unlock, cancelled, flags, key, line, read, set_flags, temporary_names};
use crate::support::{Sandbox, fakes, run, run_cancelling, sandbox};
use commander_core::{
    AnswerKey, ByteSize, DestinationLimits, EntryKind, LineKind, OPERATION_STOPPED, Operation, OperationError,
    OperationReport, Phase, QuestionBody, REPORT_SKIPPED_ANSWERED, SANDBOX_MARKER, VolumeFacts, Why, core_text,
};
use commander_operations::DiskPorts;
use commander_testing::{FakeVolumes, Node, ScriptedQuestions, TreeSnapshot, apfs_volume};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    /// The list `lines` written as `home/<parent>/<name>`.
    pub(crate) fn write(sandbox: &Sandbox, parent: &str, name: &str, lines: &[&str]) -> Operation {
        Operation::WriteText {
            parent: sandbox.at(parent),
            name: name.to_owned(),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    /// `home/selection.txt` holding "old".
    pub(crate) fn with_old_list() -> Sandbox {
        let sandbox = sandbox(&[]);
        fs::write(sandbox.home("selection.txt"), "old").unwrap();
        sandbox
    }

    pub(crate) fn ports_with(sandbox: &Sandbox, facts: VolumeFacts) -> DiskPorts {
        let (ports, _, _) = fakes(sandbox);
        DiskPorts { volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), facts)), ..ports }
    }

    pub(crate) fn refused_key(result: Result<OperationReport, OperationError>) -> Option<String> {
        match result {
            Err(OperationError::Refused { reason }) => Some(reason.key().as_str().to_owned()),
            _ => None,
        }
    }

    pub(crate) fn snapshot(sandbox: &Sandbox) -> TreeSnapshot {
        TreeSnapshot::take(sandbox.tree.root()).unwrap()
    }

    pub(crate) fn phases(progress: &[commander_core::OperationProgress]) -> Vec<Phase> {
        progress.iter().map(|told| told.phase).collect()
    }

    /// The names in `home`, sorted.
    pub(crate) fn home_names(sandbox: &Sandbox) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(sandbox.home(""))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

mod negative {
    use super::*;

    #[test]
    fn cancel_on_the_conflict_changes_nothing() {
        let sandbox = with_old_list();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(cancelled(ran.result), OperationReport::default());
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn skip_leaves_the_existing_file_unchanged() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "selection.txt")]);
        assert_eq!(read(&sandbox.home("selection.txt")), "old");
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_refusal_after_the_existing_file_was_renamed_ends_failed() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::RenameExisting)]);
        let marker = sandbox.root.path().join(SANDBOX_MARKER);
        let list = write(&sandbox, "", "selection.txt", &["a"]);

        let ran = run_cancelling(&sandbox.executor(fakes(&sandbox).0), &list, &questions, |told| {
            if told.phase == Phase::Acting {
                fs::write(&marker, "no marker").unwrap();
            }
            false
        });

        let Err(OperationError::Failed { reason, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
        assert_eq!(read(&sandbox.home("selection (2).txt")), "old");
        assert!(!sandbox.home("selection.txt").exists());
    }

    #[test]
    fn a_folder_at_the_name_refuses_the_run() {
        let sandbox = sandbox(&[Node::Folder("selection.txt")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.not-a-file"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_link_at_the_name_refuses_the_run_and_is_not_followed() {
        let sandbox = sandbox(&[]);
        fs::write(sandbox.home("target.txt"), "theirs").unwrap();
        symlink(sandbox.home("target.txt"), sandbox.home("selection.txt")).unwrap();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.not-a-file"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(read(&sandbox.home("target.txt")), "theirs");
        assert!(fs::symlink_metadata(sandbox.home("selection.txt")).unwrap().file_type().is_symlink());
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_parent_through_a_link_is_refused() {
        let sandbox = sandbox(&[Node::Folder("real")]);
        symlink(sandbox.home("real"), sandbox.home("docs")).unwrap();
        let questions = ScriptedQuestions::new(Vec::new());

        let ran =
            run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "docs", "selection.txt", &["a"]), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.through-link"));
        assert!(!sandbox.home("real/selection.txt").exists());
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_read_only_volume_refuses_the_write() {
        let sandbox = sandbox(&[]);
        let read_only = VolumeFacts { read_only: true, ..apfs_volume(1) };
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(
            &sandbox.executor(ports_with(&sandbox, read_only)),
            &write(&sandbox, "", "selection.txt", &["a"]),
            &questions,
        );

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.read-only"));
        assert!(!sandbox.home("selection.txt").exists());
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_name_the_volume_refuses_is_refused() {
        let sandbox = sandbox(&[]);
        let fat =
            VolumeFacts { limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)), ..apfs_volume(1) };
        let questions = ScriptedQuestions::new(Vec::new());

        let ran =
            run(&sandbox.executor(ports_with(&sandbox, fat)), &write(&sandbox, "", "a:b.txt", &["a"]), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.report.refused.invalid-character"));
        assert_eq!(home_names(&sandbox), [".Trash"]);
    }

    #[test]
    fn a_locked_existing_file_is_asked_as_protected_before_the_conflict() {
        let sandbox = with_old_list();
        let _unlock = Unlock(vec![sandbox.home("selection.txt")]);
        set_flags(&sandbox.home("selection.txt"), commander_macos::UF_IMMUTABLE);
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(ran.result.unwrap().items_done, 0);
        let asked = questions.questions();
        assert_eq!(asked.len(), 1);
        assert!(matches!(asked[0].body(), QuestionBody::Protected { why: Why::Locked, .. }));
        assert_eq!(read(&sandbox.home("selection.txt")), "old");
        assert!(commander_macos::is_locked(flags(&sandbox.home("selection.txt"))));
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }
}

mod positive {
    use super::*;

    #[test]
    fn writes_a_new_file_and_lands_on_it() {
        let sandbox = sandbox(&[]);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(
            &sandbox.executor(fakes(&sandbox).0),
            &write(&sandbox, "", "selection.txt", &["a.txt", "b.txt"]),
            &questions,
        );

        let report = ran.result.unwrap();
        assert_eq!(read(&sandbox.home("selection.txt")), "a.txt\nb.txt\n");
        assert_eq!(report.items_done, 1);
        assert_eq!(report.bytes_done, ByteSize::new(12));
        assert_eq!(report.land_on, Some("selection.txt".into()));
        assert_eq!(report.done, Vec::<PathBuf>::new());
        assert_eq!(report.lines, []);
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn an_empty_list_writes_an_empty_file() {
        let sandbox = sandbox(&[]);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &[]), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(read(&sandbox.home("selection.txt")), "");
    }

    #[test]
    fn the_conflict_question_names_the_existing_file_and_the_texts_size() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Skip)]);

        run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a", "bc"]), &questions)
            .result
            .unwrap();

        let asked = questions.questions();
        assert_eq!(asked.len(), 1);
        let QuestionBody::Conflict { existing, incoming, newer } = asked[0].body() else {
            unreachable!("{:?}", asked[0].body())
        };
        assert_eq!((existing.name.as_str(), existing.kind), ("selection.txt", EntryKind::File));
        assert_eq!(existing.size, Some(ByteSize::new(3)));
        assert_eq!((incoming.name.as_str(), incoming.kind), ("selection.txt", EntryKind::File));
        assert_eq!(incoming.size, Some(ByteSize::new(5)));
        assert_eq!(incoming.modified, None);
        assert_eq!(*newer, None);
        let offered: Vec<AnswerKey> = asked[0].answers().iter().map(|answer| answer.key).collect();
        assert!(!offered.contains(&AnswerKey::Resume));
        assert!(asked[0].check(AnswerKey::Skip, true, Vec::new()).is_err());
    }

    #[test]
    fn replace_writes_over_the_existing_file() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Replace)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.items_done, 1);
        assert_eq!(report.lines, []);
        assert_eq!(read(&sandbox.home("selection.txt")), "a\n");
        assert_eq!(home_names(&sandbox), [".Trash", "selection.txt"]);
    }

    #[test]
    fn keep_both_writes_under_the_free_name() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::KeepBoth)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("selection (2).txt".into()));
        assert_eq!(read(&sandbox.home("selection.txt")), "old");
        assert_eq!(read(&sandbox.home("selection (2).txt")), "a\n");
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn rename_existing_renames_the_old_file_first() {
        let sandbox = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::RenameExisting)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &write(&sandbox, "", "selection.txt", &["a"]), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("selection.txt".into()));
        assert_eq!(read(&sandbox.home("selection (2).txt")), "old");
        assert_eq!(read(&sandbox.home("selection.txt")), "a\n");
        assert_eq!(temporary_names(&sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_phases_are_told_in_order() {
        let existing = with_old_list();
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Replace)]);
        let ran =
            run(&existing.executor(fakes(&existing).0), &write(&existing, "", "selection.txt", &["a"]), &questions);
        ran.result.unwrap();
        assert_eq!(phases(&ran.progress), [Phase::Planning, Phase::Confirming, Phase::Acting]);

        let fresh = sandbox(&[]);
        let questions = ScriptedQuestions::new(Vec::new());
        let ran = run(&fresh.executor(fakes(&fresh).0), &write(&fresh, "", "selection.txt", &["a"]), &questions);
        ran.result.unwrap();
        assert_eq!(phases(&ran.progress), [Phase::Planning, Phase::Acting]);
    }
}
