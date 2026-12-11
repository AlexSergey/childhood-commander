//! The executor's move into a new folder on a fixture sandbox: the name question names the items and is the
//! confirmation, the folder is made exclusively, then the items are planned into it and moved.

#[cfg(test)]
#[expect(dead_code, reason = "run_cancelling serves the delete's and the copy's tests")]
mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;

use commander_core::{
    AnswerKey, CancelToken, DestinationLimits, FieldId, FieldProblem, FieldValue, LimitProblem, NameProblem, NameSet,
    Operation, OperationError, OperationProgress, OperationReport, Operations, Phase, ProgressSink, Question,
    QuestionBody, SANDBOX_MARKER, VolumeFacts, into_new_folder_question,
};
use commander_operations::DiskPorts;
use commander_testing::{FakeVolumes, Node, ScriptedQuestions, ScriptedReply, TreeSnapshot, apfs_volume};
use helpers::*;
use support::{Meanwhile, Sandbox, confirm, fakes, run, sandbox};

#[cfg(test)]
mod helpers {
    use super::*;

    /// `home/a.txt` "a", `home/b.txt` "b", `home/c.txt` "c", `home/photos/p.jpg` "p" and the link `home/to-c` →
    /// `c.txt`.
    pub(crate) fn fixture() -> Sandbox {
        let sandbox = sandbox(&[Node::Folder("photos")]);
        for (name, text) in [("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c"), ("photos/p.jpg", "p")] {
            fs::write(sandbox.home(name), text).unwrap();
        }
        symlink("c.txt", sandbox.home("to-c")).unwrap();
        sandbox
    }

    pub(crate) fn name(value: &str) -> ScriptedReply {
        confirm(&[("name", FieldValue::Text(value.to_owned()))])
    }

    /// The items of `home` named `items` moved into a new folder in `home`, "New folder" proposed.
    pub(crate) fn into_new(sandbox: &Sandbox, items: &[&str]) -> Operation {
        Operation::MoveToNewFolder {
            items: items.iter().map(|item| sandbox.at(item)).collect(),
            parent: sandbox.at(""),
            name: "New folder".to_owned(),
        }
    }

    /// The names of `home` now, as the executor reads them.
    pub(crate) fn taken(sandbox: &Sandbox) -> NameSet {
        NameSet::new(
            fs::read_dir(sandbox.home(""))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()),
        )
    }

    pub(crate) fn moved(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    pub(crate) fn under_name(text: commander_core::Text) -> FieldProblem {
        FieldProblem { field: FieldId::new("name").unwrap(), text }
    }

    pub(crate) fn asked_again(value: &str, taken: NameSet, items: &[&str], problem: FieldProblem) -> Question {
        into_new_folder_question(value, taken, &moved(items)).with_problems(vec![problem])
    }

    pub(crate) fn ports_with(sandbox: &Sandbox, facts: VolumeFacts) -> DiskPorts {
        let (ports, _, _) = fakes(sandbox);
        DiskPorts { volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), facts)), ..ports }
    }

    pub(crate) fn refused_key(result: &Result<OperationReport, OperationError>) -> Option<String> {
        match result {
            Err(OperationError::Refused { reason }) => Some(reason.key().as_str().to_owned()),
            _ => None,
        }
    }

    pub(crate) fn snapshot(sandbox: &Sandbox) -> TreeSnapshot {
        TreeSnapshot::take(sandbox.tree.root()).unwrap()
    }

    pub(crate) fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// Runs `change` once, when the item `name` is told `Acting`.
    pub(crate) struct OnActing<F: FnOnce()> {
        pub(crate) name: &'static str,
        pub(crate) change: Option<F>,
    }

    impl<F: FnOnce()> ProgressSink for OnActing<F> {
        fn progress(&mut self, progress: OperationProgress) {
            if progress.phase == Phase::Acting
                && progress.current.as_deref() == Some(self.name)
                && let Some(change) = self.change.take()
            {
                change();
            }
        }
    }

    /// Runs `change` once, at the first `Planning` told after an `Acting`: the folder is made, the plan starts.
    pub(crate) struct OnceMade<F: FnOnce()> {
        pub(crate) acted: bool,
        pub(crate) change: Option<F>,
    }

    impl<F: FnOnce()> ProgressSink for OnceMade<F> {
        fn progress(&mut self, progress: OperationProgress) {
            match progress.phase {
                Phase::Acting => self.acted = true,
                Phase::Planning if self.acted => {
                    if let Some(change) = self.change.take() {
                        change();
                    }
                }
                _ => {}
            }
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn cancel_on_the_name_question_makes_nothing_and_moves_nothing() {
        let sandbox = fixture();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &into_new(&sandbox, &["a.txt", "b.txt"]), &questions);

        assert!(
            matches!(ran.result, Err(OperationError::Cancelled { report }) if report == OperationReport::default())
        );
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_taken_name_is_asked_again_with_the_items_named() {
        let sandbox = fixture();
        let before = taken(&sandbox);
        // `photos` is away while the question is built, so the field takes it, and back by the act.
        sandbox.tree.rename("sandbox/home/photos", "sandbox/photos-away").unwrap();
        let tree = &sandbox.tree;
        let questions = Meanwhile::new(vec![name("photos"), name("batch")], 0, || {
            tree.rename("sandbox/photos-away", "sandbox/home/photos").unwrap();
        });

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &into_new(&sandbox, &["a.txt"]), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("batch".into()));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = under_name(NameProblem::Taken.text("photos"));
        assert_eq!(problem.text.key().as_str(), "core.field.problem.taken");
        assert_eq!(asked[1], asked_again("photos", before, &["a.txt"], problem));
        assert_eq!(read(&sandbox.home("batch/a.txt")), "a");
        assert_eq!(read(&sandbox.home("photos/p.jpg")), "p");
    }

    #[test]
    fn a_name_the_volume_refuses_is_asked_again() {
        let sandbox = fixture();
        let fat =
            VolumeFacts { limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)), ..apfs_volume(1) };
        let before = taken(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("a:b"), name("ab")]);

        let ran = run(&sandbox.executor(ports_with(&sandbox, fat)), &into_new(&sandbox, &["a.txt"]), &questions);

        assert_eq!(ran.result.unwrap().land_on, Some("ab".into()));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = under_name(LimitProblem::InvalidCharacter { character: ':' }.text("a:b"));
        assert_eq!(asked[1], asked_again("a:b", before, &["a.txt"], problem));
        assert!(!sandbox.home("a:b").exists());
        assert_eq!(read(&sandbox.home("ab/a.txt")), "a");
    }

    #[test]
    fn a_read_only_volume_is_refused_before_the_question() {
        let sandbox = fixture();
        let before = snapshot(&sandbox);
        let read_only = VolumeFacts { read_only: true, ..apfs_volume(1) };
        let questions = ScriptedQuestions::new(vec![name("batch")]);

        let ran = run(&sandbox.executor(ports_with(&sandbox, read_only)), &into_new(&sandbox, &["a.txt"]), &questions);

        assert_eq!(refused_key(&ran.result).as_deref(), Some("core.operation.refused.read-only"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_parent_through_a_link_is_refused() {
        let sandbox = fixture();
        symlink(sandbox.home("photos"), sandbox.home("docs")).unwrap();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("batch")]);
        let operation = Operation::MoveToNewFolder {
            items: vec![sandbox.at("docs/p.jpg")],
            parent: sandbox.at("docs"),
            name: "New folder".to_owned(),
        };

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &operation, &questions);

        assert_eq!(refused_key(&ran.result).as_deref(), Some("core.operation.refused.through-link"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn an_item_gone_once_the_folder_is_made_fails_the_move_and_leaves_the_folder() {
        let sandbox = fixture();
        let questions = ScriptedQuestions::new(vec![name("batch")]);
        // `b.txt` leaves `home` once the folder is made, as the plan of the items starts.
        let tree = &sandbox.tree;
        let mut sink = OnceMade {
            acted: false,
            change: Some(|| tree.rename("sandbox/home/b.txt", "sandbox/b-aside.txt").unwrap()),
        };
        let operation = into_new(&sandbox, &["a.txt", "b.txt"]);

        let result = sandbox.executor(fakes(&sandbox).0).run(&operation, &CancelToken::new(), &mut sink, &questions);

        let failed = match result {
            Err(OperationError::Failed { reason, report }) => Some((reason, report)),
            _ => None,
        };
        let (reason, report) = failed.unwrap();
        assert_eq!(reason.key().as_str(), "core.operation.refused.missing");
        assert_eq!(report.land_on, Some("batch".into()));
        assert_eq!(report.items_done, 0);
        assert!(sandbox.home("batch").is_dir());
        assert_eq!(fs::read_dir(sandbox.home("batch")).unwrap().count(), 0);
        assert_eq!(read(&sandbox.home("a.txt")), "a");
        assert_eq!(read(&sandbox.tree.root().join("sandbox/b-aside.txt")), "b");
    }

    #[test]
    fn a_refusal_while_moving_fails_the_run_with_its_report() {
        let sandbox = fixture();
        let questions = ScriptedQuestions::new(vec![name("batch")]);
        // The sandbox's marker is moved aside as `b.txt` is about to move: the reach refuses it after `a.txt` moved.
        let (tree, marker) = (&sandbox.tree, format!("sandbox/{SANDBOX_MARKER}"));
        let mut sink = OnActing { name: "b.txt", change: Some(|| tree.rename(&marker, "marker-aside").unwrap()) };
        let operation = into_new(&sandbox, &["a.txt", "b.txt"]);

        let result = sandbox.executor(fakes(&sandbox).0).run(&operation, &CancelToken::new(), &mut sink, &questions);

        let Err(OperationError::Failed { report, .. }) = result else {
            unreachable!("a refusal after the folder was made fails the run: {result:?}");
        };
        assert_eq!(report.land_on, Some("batch".into()));
        assert_eq!((report.items_done, report.done.clone()), (1, vec![sandbox.home("a.txt")]));
        assert_eq!(read(&sandbox.home("batch/a.txt")), "a");
        assert_eq!(read(&sandbox.home("b.txt")), "b");
    }
}

mod positive {
    use super::*;

    #[test]
    fn moves_the_items_into_the_new_folder_and_lands_on_it() {
        let sandbox = fixture();
        let questions = ScriptedQuestions::new(vec![name("batch")]);

        let report = run(&sandbox.executor(fakes(&sandbox).0), &into_new(&sandbox, &["a.txt", "photos"]), &questions)
            .result
            .unwrap();

        assert_eq!(report.items_done, 2);
        assert_eq!(report.land_on, Some("batch".into()));
        assert_eq!(report.done, vec![sandbox.home("a.txt"), sandbox.home("photos")]);
        assert!(report.lines.is_empty(), "{:?}", report.lines);
        assert_eq!(read(&sandbox.home("batch/a.txt")), "a");
        assert_eq!(read(&sandbox.home("batch/photos/p.jpg")), "p");
        assert!(!sandbox.home("a.txt").exists());
        assert!(!sandbox.home("photos").exists());
        assert_eq!(read(&sandbox.home("b.txt")), "b");
        assert_eq!(read(&sandbox.home("c.txt")), "c");
    }

    #[test]
    fn only_the_name_question_is_asked() {
        let sandbox = fixture();
        let before = taken(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("batch")]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &into_new(&sandbox, &["a.txt", "b.txt"]), &questions);

        assert_eq!(ran.result.unwrap().items_done, 2);
        let asked = questions.questions();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].body(), &QuestionBody::Form);
        assert_eq!(asked[0].confirmation(), None);
        assert_eq!(asked[0], into_new_folder_question("New folder", before, &moved(&["a.txt", "b.txt"])));
    }

    #[test]
    fn a_link_moves_as_the_link() {
        let sandbox = fixture();
        let questions = ScriptedQuestions::new(vec![name("batch")]);

        let report =
            run(&sandbox.executor(fakes(&sandbox).0), &into_new(&sandbox, &["to-c"]), &questions).result.unwrap();

        assert_eq!(report.items_done, 1);
        let moved = sandbox.home("batch/to-c");
        assert!(fs::symlink_metadata(&moved).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_link(&moved).unwrap(), Path::new("c.txt"));
        assert!(!sandbox.home("to-c").exists() && fs::symlink_metadata(sandbox.home("to-c")).is_err());
        assert_eq!(read(&sandbox.home("c.txt")), "c");
    }
}
