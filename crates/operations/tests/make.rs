//! The executor's new folder and new file on a fixture sandbox: the name asked with the start name proposed, checked
//! against the volume, created exclusively and never replacing.

#[cfg(test)]
#[expect(dead_code, reason = "run_cancelling serves the delete's and the copy's tests")]
mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;

use commander_core::{
    AnswerKey, DestinationLimits, EntryKind, FieldId, FieldProblem, FieldValue, LimitProblem, NameProblem, NamePurpose,
    NameSet, Operation, OperationError, OperationReport, Phase, Question, name_question,
};
use commander_operations::DiskPorts;
use commander_testing::{FakeVolumes, Node, ScriptedQuestions, ScriptedReply, TreeSnapshot, apfs_volume};
use helpers::*;
use support::{Meanwhile, Sandbox, confirm, fakes, run, sandbox};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) fn name(value: &str) -> ScriptedReply {
        confirm(&[("name", FieldValue::Text(value.to_owned()))])
    }

    pub(crate) fn make_folder(sandbox: &Sandbox, parent: &str, start: &str) -> Operation {
        Operation::MakeFolder { parent: sandbox.at(parent), name: start.to_owned() }
    }

    pub(crate) fn make_file(sandbox: &Sandbox, parent: &str, start: &str) -> Operation {
        Operation::MakeFile { parent: sandbox.at(parent), name: start.to_owned() }
    }

    /// The names of `home` now, as the executor reads them.
    pub(crate) fn taken(sandbox: &Sandbox) -> NameSet {
        NameSet::new(
            fs::read_dir(sandbox.home(""))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()),
        )
    }

    pub(crate) fn names(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    /// The same name question asked again with `value` shown and `problem` under `name`.
    pub(crate) fn asked_again(
        purpose: NamePurpose,
        value: &str,
        kind: EntryKind,
        taken: NameSet,
        problem: FieldProblem,
    ) -> Question {
        name_question(purpose, value, kind, taken).with_problems(vec![problem])
    }

    pub(crate) fn under_name(text: commander_core::Text) -> FieldProblem {
        FieldProblem { field: FieldId::new("name").unwrap(), text }
    }

    pub(crate) fn ports_with(sandbox: &Sandbox, volumes: FakeVolumes) -> DiskPorts {
        let (ports, _, _) = fakes(sandbox);
        DiskPorts { volumes: Arc::new(volumes), ..ports }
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
}

mod negative {
    use super::*;

    #[test]
    fn cancel_on_the_name_question_changes_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions);

        assert!(
            matches!(ran.result, Err(OperationError::Cancelled { report }) if report == OperationReport::default())
        );
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_new_file_never_replaces() {
        let sandbox = sandbox(&[]);
        fs::write(sandbox.home("a.txt"), "old").unwrap();
        let questions = ScriptedQuestions::new(vec![name("a.txt"), name("b.txt")]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_file(&sandbox, "", "New file"), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("b.txt".into()));
        assert_eq!(questions.refused().len(), 1);
        assert_eq!(fs::read_to_string(sandbox.home("a.txt")).unwrap(), "old");
        assert_eq!(fs::metadata(sandbox.home("b.txt")).unwrap().len(), 0);
    }

    #[test]
    fn make_folder_asks_again_on_a_taken_name() {
        let sandbox = sandbox(&[]);
        let meanwhile = sandbox.home("new");
        let questions =
            Meanwhile::new(vec![name("new"), name("new (2)")], 0, move || fs::create_dir(meanwhile).unwrap());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("new (2)".into()));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = under_name(NameProblem::Taken.text("new"));
        assert_eq!(problem.text.key().as_str(), "core.field.problem.taken");
        assert_eq!(
            asked[1],
            asked_again(NamePurpose::NewFolder, "new", EntryKind::Folder, names(&[".Trash", "new"]), problem)
        );
        assert!(sandbox.home("new (2)").is_dir());
    }

    #[test]
    fn a_dot_name_is_refused_under_its_field() {
        let sandbox = sandbox(&[]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("."), name("a/b")]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        assert_eq!(questions.refused().len(), 2);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_parent_through_a_link_is_refused() {
        let sandbox = sandbox(&[Node::Folder("docs")]);
        sandbox.tree.rename("sandbox/home/docs", "sandbox/home/real").unwrap();
        symlink(sandbox.home("real"), sandbox.home("docs")).unwrap();
        let questions = ScriptedQuestions::new(vec![name("new")]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "docs", "New folder"), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.through-link"));
        assert_eq!(questions.questions().len(), 0);
        assert!(!sandbox.home("real/new").exists());
    }

    #[test]
    fn a_read_only_volume_refuses_a_new_folder() {
        let sandbox = sandbox(&[]);
        let read_only = commander_core::VolumeFacts { read_only: true, ..apfs_volume(1) };
        let ports = ports_with(&sandbox, FakeVolumes::new().with(sandbox.root.path(), read_only));
        let questions = ScriptedQuestions::new(vec![name("new")]);

        let ran = run(&sandbox.executor(ports), &make_folder(&sandbox, "", "New folder"), &questions);

        assert_eq!(refused_key(ran.result).as_deref(), Some("core.operation.refused.read-only"));
        assert_eq!(questions.questions().len(), 0);
        assert!(!sandbox.home("new").exists());
    }

    #[test]
    fn a_name_the_volume_refuses_is_asked_again() {
        let sandbox = sandbox(&[]);
        let fat = commander_core::VolumeFacts {
            limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)),
            ..apfs_volume(1)
        };
        let ports = ports_with(&sandbox, FakeVolumes::new().with(sandbox.root.path(), fat));
        let questions = ScriptedQuestions::new(vec![name("a:b"), name("ab")]);

        let ran = run(&sandbox.executor(ports), &make_folder(&sandbox, "", "New folder"), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("ab".into()));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = under_name(LimitProblem::InvalidCharacter { character: ':' }.text("a:b"));
        assert_eq!(problem.text.key().as_str(), "core.report.refused.invalid-character");
        assert_eq!(
            asked[1],
            asked_again(NamePurpose::NewFolder, "a:b", EntryKind::Folder, names(&[".Trash"]), problem)
        );
        assert!(!sandbox.home("a:b").exists());
        assert!(sandbox.home("ab").is_dir());
    }
}

mod positive {
    use super::*;

    #[test]
    fn makes_a_folder_and_lands_on_it() {
        let sandbox = sandbox(&[]);
        let questions = ScriptedQuestions::new(vec![name("new")]);

        let report = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions)
            .result
            .unwrap();

        assert_eq!(report.items_done, 1);
        assert_eq!(report.land_on, Some("new".into()));
        let reference = sandbox.tree.root().join("reference");
        fs::create_dir(&reference).unwrap();
        let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777;
        assert!(fs::symlink_metadata(sandbox.home("new")).unwrap().is_dir());
        assert_eq!(mode(&sandbox.home("new")), mode(&reference));
    }

    #[test]
    fn makes_an_empty_file_and_lands_on_it() {
        let sandbox = sandbox(&[]);
        let questions = ScriptedQuestions::new(vec![name("notes.txt")]);

        let report =
            run(&sandbox.executor(fakes(&sandbox).0), &make_file(&sandbox, "", "New file"), &questions).result.unwrap();

        assert_eq!(report.items_done, 1);
        assert_eq!(report.land_on, Some("notes.txt".into()));
        let metadata = fs::symlink_metadata(sandbox.home("notes.txt")).unwrap();
        assert!(metadata.is_file());
        assert_eq!(metadata.len(), 0);
    }

    #[test]
    fn the_phases_are_told_in_order() {
        let sandbox = sandbox(&[]);
        let questions = ScriptedQuestions::new(vec![name("new")]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions);

        let phases: Vec<Phase> = ran.progress.iter().map(|progress| progress.phase).collect();
        assert_eq!(phases, [Phase::Planning, Phase::Confirming, Phase::Acting]);
        assert_eq!(ran.progress[2].current.as_deref(), Some("new"));
        assert!(ran.progress.iter().all(|progress| progress.seconds_left.is_none()));
    }

    #[test]
    fn the_start_name_is_proposed() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let expected = name_question(NamePurpose::NewFolder, "New folder", EntryKind::Folder, taken(&sandbox));
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &make_folder(&sandbox, "", "New folder"), &questions);

        assert_eq!(questions.questions(), [expected]);
        assert_eq!(ran.result.unwrap().land_on, Some("New folder".into()));
        assert!(sandbox.home("New folder").is_dir());
    }
}
