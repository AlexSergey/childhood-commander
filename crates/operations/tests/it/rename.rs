//! The rename and the copy under a new name on a fixture sandbox: `Move` and `Copy` with `Destination::As` in the
//! item's own folder, asked by the name question (never the transfer question), the item's own name left out of the
//! taken names; a rename keeps the inode, a case-only rename renames the same inode.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use crate::copying::key;
use crate::support::{Meanwhile, Sandbox, confirm, fakes, run, run_cancelling, sandbox};
use commander_core::{
    AnswerError, AnswerKey, CopyOptions, Destination, EntryKind, FieldValue, FieldViewKind, NameProblem, NamePurpose,
    NameSet, Operation, OperationReport, QuestionBody, QuestionId, Selection, name_field, name_question,
};
use commander_testing::{Node, ScriptedQuestions, ScriptedReply, TreeSnapshot};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) fn name(value: &str) -> ScriptedReply {
        confirm(&[(name_field().as_str(), FieldValue::Text(value.to_owned()))])
    }

    /// `home/<item>` renamed in `home`, its own name proposed.
    pub(crate) fn rename(sandbox: &Sandbox, item: &str) -> Operation {
        Operation::Move {
            items: vec![sandbox.at(item)],
            to: Destination::As { folder: sandbox.at(""), name: item.into() },
            options: CopyOptions::default(),
        }
    }

    /// `home/<item>` copied in `home` under a new name, its own name proposed.
    pub(crate) fn copy_as(sandbox: &Sandbox, item: &str) -> Operation {
        Operation::Copy {
            items: vec![sandbox.at(item)],
            to: Destination::As { folder: sandbox.at(""), name: item.into() },
            options: CopyOptions::default(),
        }
    }

    pub(crate) fn names(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    pub(crate) fn inode(path: &Path) -> u64 {
        fs::symlink_metadata(path).unwrap().ino()
    }

    pub(crate) fn exists(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    pub(crate) fn listed(sandbox: &Sandbox) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(sandbox.home(""))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        names
    }

    pub(crate) fn snapshot(sandbox: &Sandbox) -> TreeSnapshot {
        TreeSnapshot::take(sandbox.tree.root()).unwrap()
    }

    pub(crate) fn landed(report: &OperationReport) -> Option<&str> {
        report.land_on.as_deref().and_then(|name| name.to_str())
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_rename_to_a_taken_name_is_refused_under_its_field() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 2)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("b.txt"), name("c.txt")]);

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "a.txt"), &questions);

        assert_eq!(landed(&ran.result.unwrap()), Some("c.txt"));
        assert!(matches!(questions.refused()[..], [AnswerError::Fields { .. }]), "{:?}", questions.refused());
        assert_eq!(listed(&sandbox), ["b.txt", "c.txt"]);
    }

    #[test]
    fn a_rename_to_its_own_name_does_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("a.txt")]);

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "a.txt"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (0, 0));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_again() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let taken = sandbox.home("c.txt");
        let questions = Meanwhile::new(vec![name("c.txt"), name("d.txt")], 0, || fs::write(&taken, "x").unwrap());

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "a.txt"), &questions);

        assert_eq!(landed(&ran.result.unwrap()), Some("d.txt"));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = commander_core::FieldProblem { field: name_field(), text: NameProblem::Taken.text("c.txt") };
        let again = name_question(NamePurpose::Rename, "c.txt", EntryKind::File, names(&[".Trash", "c.txt"]));
        assert_eq!(asked[1], again.with_problems(vec![problem]));
        assert_eq!(listed(&sandbox), ["c.txt", "d.txt"]);
    }

    #[test]
    fn a_name_taken_after_the_plan_is_asked_again() {
        let sandbox = sandbox(&[Node::File("a.txt", 3)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("a copy.txt"), name("b.txt")]);
        let taken = sandbox.home("a copy.txt");
        let mut made = false;

        // Right before the act, after the plan found the name free.
        let ran = run_cancelling(&sandbox.executor(ports), &copy_as(&sandbox, "a.txt"), &questions, |told| {
            if !made && told.phase == commander_core::Phase::Acting {
                fs::write(&taken, "x").unwrap();
                made = true;
            }
            false
        });

        assert_eq!(landed(&ran.result.unwrap()), Some("b.txt"));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problem = commander_core::FieldProblem { field: name_field(), text: NameProblem::Taken.text("a copy.txt") };
        let again = name_question(NamePurpose::CopyAs, "a copy.txt", EntryKind::File, names(&[".Trash", "a copy.txt"]));
        assert_eq!(asked[1], again.with_problems(vec![problem]));
        assert_eq!(fs::read_to_string(&taken).unwrap(), "x");
        assert_eq!(listed(&sandbox), ["a copy.txt", "a.txt", "b.txt"]);
    }

    #[test]
    fn a_copy_under_a_new_name_that_is_not_whole_says_whether_it_is_there() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/b.txt", 2), Node::File("c.txt", 3)]);
        for path in ["t/b.txt", "c.txt"] {
            fs::set_permissions(sandbox.home(path), fs::Permissions::from_mode(0o000)).unwrap();
        }
        for (item, partly) in [("t", true), ("c.txt", false)] {
            let new = format!("new {item}");
            let (ports, _, _) = fakes(&sandbox);
            let questions = ScriptedQuestions::new(vec![name(&new), key(AnswerKey::Skip)]);

            let report = run(&sandbox.executor(ports), &copy_as(&sandbox, item), &questions).result.unwrap();

            assert_eq!((report.items_done, report.partly, report.lines.len()), (0, partly, 1), "{item}");
            assert_eq!(sandbox.home(&new).exists(), partly);
            assert_eq!(sandbox.home(&format!("{new}/a.txt")).exists(), partly);
        }
    }

    #[test]
    fn copy_as_never_asks_the_transfer_question() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("a copy.txt")]);

        run(&sandbox.executor(ports), &copy_as(&sandbox, "a.txt"), &questions).result.unwrap();

        let asked = questions.questions();
        assert_eq!(asked, [name_question(NamePurpose::CopyAs, "a.txt", EntryKind::File, names(&[".Trash"]))]);
        assert!(!matches!(asked[0].body(), QuestionBody::Transfer { .. }));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_rename_names_its_item_done() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("b.txt")]);

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "a.txt"), &questions);

        assert_eq!(ran.result.unwrap().done, [sandbox.home("a.txt")]);
    }

    #[test]
    fn rename_is_a_move_as_in_its_own_folder() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let before = inode(&sandbox.home("a.txt"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("b.txt")]);

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "a.txt"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, landed(&report)), (1, Some("b.txt")));
        assert_eq!(inode(&sandbox.home("b.txt")), before);
        assert!(!exists(&sandbox.home("a.txt")));
    }

    #[test]
    fn a_case_only_rename_renames_the_same_inode() {
        let sandbox = sandbox(&[Node::File("photo.jpg", 1)]);
        let before = inode(&sandbox.home("photo.jpg"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("Photo.jpg")]);

        let ran = run(&sandbox.executor(ports), &rename(&sandbox, "photo.jpg"), &questions);

        assert_eq!(landed(&ran.result.unwrap()), Some("Photo.jpg"));
        assert_eq!(listed(&sandbox), ["Photo.jpg"]);
        assert_eq!(inode(&sandbox.home("Photo.jpg")), before);
    }

    #[test]
    fn the_name_is_selected_up_to_its_extension() {
        let sandbox = sandbox(&[Node::File("photo.jpg", 1)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let _ = run(&sandbox.executor(ports), &rename(&sandbox, "photo.jpg"), &questions);

        let view = questions.questions()[0].view(QuestionId::new(1));
        let FieldViewKind::Text { selection, .. } = &view.fields[0].kind else { unreachable!("{view:?}") };
        assert_eq!(*selection, Selection::Stem(EntryKind::File).range("photo.jpg"));
        assert_eq!(selection.end, 5);
    }

    #[test]
    fn copy_under_a_new_name_stays_in_its_folder() {
        let sandbox = sandbox(&[Node::File("a.txt", 3)]);
        let before = inode(&sandbox.home("a.txt"));
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("a copy.txt")]);

        let ran = run(&sandbox.executor(ports), &copy_as(&sandbox, "a.txt"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, landed(&report)), (1, Some("a copy.txt")));
        assert_eq!(report.written_to, None);
        assert_eq!(fs::read(sandbox.home("a copy.txt")).unwrap(), fs::read(sandbox.home("a.txt")).unwrap());
        assert_eq!(inode(&sandbox.home("a.txt")), before);
        assert_eq!(listed(&sandbox), ["a copy.txt", "a.txt"]);
    }

    #[test]
    fn copy_as_of_a_folder_copies_its_tree() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/in/b.txt", 2)]);
        let (ports, _, _) = fakes(&sandbox);
        let questions = ScriptedQuestions::new(vec![name("t2")]);

        let ran = run(&sandbox.executor(ports), &copy_as(&sandbox, "t"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, landed(&report)), (1, Some("t2")));
        assert_eq!(fs::metadata(sandbox.home("t2/a.txt")).unwrap().len(), 1);
        assert_eq!(fs::metadata(sandbox.home("t2/in/b.txt")).unwrap().len(), 2);
        assert!(exists(&sandbox.home("t/in/b.txt")));
    }
}
