//! The copy's and the move's plan on a fixture sandbox: the sources walked without following a link, the specials and
//! the names the destination refuses listed before anything is written, the conflicts and the space said in notes,
//! and the transfer question asked again on an edited destination with the values kept. Nothing is written before
//! the question is answered.

#[cfg(test)]
#[expect(dead_code, reason = "run_cancelling and Meanwhile serve the delete's and the make's tests")]
mod support;

use std::fs::File;
use std::os::unix::fs::symlink;
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CopyOptions, Destination, DestinationLimits, DestinationProblem, Field, FieldId, FieldKind,
    FieldProblem, FieldValue, LimitProblem, LineKind, Operation, OperationError, OperationReport, Phase, Question,
    QuestionBody, REPORT_FAILED_SPECIAL, RefusedView, ReportLine, Text, TextArg, Transfer, TransferFacts, VolumeFacts,
    conflicts_note, core_text, space_note, transfer_fields, transfer_question,
};
use commander_operations::DiskPorts;
use commander_testing::{FakeVolumes, Node, ScriptedQuestions, ScriptedReply, TreeSnapshot, apfs_volume};
use helpers::*;
use support::{Sandbox, confirm, fakes, run, sandbox};

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) fn copy(sandbox: &Sandbox, items: &[&str], to: &str) -> Operation {
        Operation::Copy {
            items: items.iter().map(|item| sandbox.at(item)).collect(),
            to: Destination::Into(sandbox.at(to)),
            options: CopyOptions::default(),
        }
    }

    pub(crate) fn moving(sandbox: &Sandbox, items: &[&str], to: &str) -> Operation {
        Operation::Move {
            items: items.iter().map(|item| sandbox.at(item)).collect(),
            to: Destination::Into(sandbox.at(to)),
            options: CopyOptions::default(),
        }
    }

    /// The sandbox on `apfs_volume(1)`, and each `(home's relative path, facts)` on its own volume.
    pub(crate) fn ports_with(sandbox: &Sandbox, volumes: &[(&str, VolumeFacts)]) -> DiskPorts {
        let (ports, _, _) = fakes(sandbox);
        let mut fake = FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1));
        for (relative, facts) in volumes {
            fake = fake.with(&sandbox.home(relative), facts.clone());
        }
        DiskPorts { volumes: Arc::new(fake), ..ports }
    }

    /// A FAT32 volume on device 2: Windows characters, 255 UTF-16 units, case insensitive, 32 file size bits.
    pub(crate) fn fat() -> VolumeFacts {
        VolumeFacts {
            file_system: "msdos".to_owned(),
            clones: false,
            limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)),
            ..apfs_volume(2)
        }
    }

    /// What a transfer question says.
    #[derive(Debug, PartialEq, Eq)]
    pub(crate) struct Asked {
        pub(crate) count: u64,
        pub(crate) size: Option<ByteSize>,
        pub(crate) names: Vec<String>,
        pub(crate) refused: Vec<RefusedView>,
        pub(crate) notes: Vec<Text>,
    }

    pub(crate) fn asked(question: &Question) -> Asked {
        match question.body() {
            QuestionBody::Transfer { count, size, names, refused, notes, .. } => Asked {
                count: *count,
                size: *size,
                names: names.clone(),
                refused: refused.clone(),
                notes: notes.clone(),
            },
            other => unreachable!("{other:?}"),
        }
    }

    pub(crate) fn refused(name: &str, problem: &LimitProblem) -> RefusedView {
        RefusedView { name: name.to_owned(), reason: problem.text(name) }
    }

    pub(crate) fn special(name: &str) -> RefusedView {
        RefusedView {
            name: name.to_owned(),
            reason: core_text(REPORT_FAILED_SPECIAL).with("name", TextArg::Text(name.to_owned())),
        }
    }

    pub(crate) fn clash(name: &str, with: &str) -> RefusedView {
        refused(name, &LimitProblem::CaseClash { with: with.to_owned() })
    }

    pub(crate) fn snapshot(sandbox: &Sandbox) -> TreeSnapshot {
        TreeSnapshot::take(sandbox.tree.root()).unwrap()
    }

    pub(crate) fn refused_key(result: &Result<OperationReport, OperationError>) -> Option<String> {
        match result {
            Err(OperationError::Refused { reason }) => Some(reason.key().as_str().to_owned()),
            _ => None,
        }
    }

    pub(crate) fn text(value: &str) -> FieldValue {
        FieldValue::Text(value.to_owned())
    }

    pub(crate) fn cancel() -> ScriptedReply {
        ScriptedReply::key(AnswerKey::Cancel)
    }

    /// The question's fields as asked: `destination` showing `shown`, `only` and `verify` as given.
    pub(crate) fn fields(shown: &str, only: &str, verify: bool) -> Vec<Field> {
        let mut fields = transfer_fields(shown);
        for field in &mut fields {
            match &mut field.kind {
                FieldKind::Text { value, .. } if field.id.as_str() == "only" => only.clone_into(value),
                FieldKind::Check { on } => *on = verify,
                _ => {}
            }
        }
        fields
    }

    pub(crate) fn under_destination(text: Text) -> FieldProblem {
        FieldProblem { field: FieldId::new("destination").unwrap(), text }
    }

    pub(crate) fn problems_of(question: &Question) -> Vec<FieldProblem> {
        question.view(commander_core::QuestionId::new(1)).problems
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_into_its_own_child_is_refused() {
        let sandbox = sandbox(&[Node::Folder("t/inner")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["t"], "t/inner"), &questions);

        assert_eq!(refused_key(&ran.result).as_deref(), Some("core.operation.refused.into-itself"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_copy_into_its_own_folder_is_refused() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], ""), &questions);

        assert_eq!(refused_key(&ran.result).as_deref(), Some("core.operation.refused.same-folder"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_read_only_volume_is_refused() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let ports = ports_with(&sandbox, &[("dst", VolumeFacts { read_only: true, ..apfs_volume(2) })]);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(refused_key(&ran.result).as_deref(), Some("core.operation.refused.read-only"));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn refused_names_are_listed_before_anything_is_written() {
        let sandbox =
            sandbox(&[Node::File("a:b.txt", 1), Node::File("CON?", 1), Node::File("ok.txt", 1), Node::Folder("fat")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &["a:b.txt", "CON?", "ok.txt"], "fat");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("fat", fat())])), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(
            asked.refused,
            [
                refused("a:b.txt", &LimitProblem::InvalidCharacter { character: ':' }),
                refused("CON?", &LimitProblem::InvalidCharacter { character: '?' }),
            ]
        );
        assert_eq!(asked.refused[0].reason.key().as_str(), "core.report.refused.invalid-character");
        assert_eq!((asked.count, asked.names), (1, vec!["ok.txt".to_owned()]));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn two_names_that_differ_in_case_clash_on_an_insensitive_volume() {
        let sandbox = sandbox(&[Node::File("a/Photo", 1), Node::File("b/photo", 1), Node::Folder("fat")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &["a/Photo", "b/photo"], "fat");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("fat", fat())])), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.refused, [clash("photo", "Photo")]);
        assert_eq!(asked.refused[0].reason.key().as_str(), "core.report.refused.case-clash");
        assert_eq!(asked.names, ["Photo"]);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_name_that_differs_from_the_listing_only_in_case_is_a_conflict() {
        // On a case-insensitive volume the existing item is the same item for the file system: a conflict, asked in
        // the act; only two incoming names clash.
        let sandbox = sandbox(&[Node::File("Readme.txt", 1), Node::File("ok.txt", 1), Node::File("dst/README.TXT", 1)]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &["Readme.txt", "ok.txt"], "dst");
        let ran = run(&sandbox.executor(fakes(&sandbox).0), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!((asked.count, asked.refused, asked.notes), (2, Vec::new(), vec![conflicts_note(1)]));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_4_gib_file_is_refused_on_fat32() {
        let sandbox = sandbox(&[Node::File("big.iso", 5 << 30), Node::File("ok.txt", 1), Node::Folder("fat")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &["big.iso", "ok.txt"], "fat");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("fat", fat())])), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.refused, [refused("big.iso", &LimitProblem::TooLarge { max: ByteSize::new((1 << 32) - 1) })]);
        assert_eq!(asked.refused[0].reason.key().as_str(), "core.report.refused.too-large");
        assert_eq!((asked.count, asked.size), (1, Some(ByteSize::new(1))));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_long_name_counts_units_on_exfat() {
        let accented = "é".repeat(60);
        let long = "a".repeat(101);
        let sandbox = sandbox(&[Node::File(&accented, 1), Node::File(&long, 1), Node::Folder("ex")]);
        assert_eq!(accented.len(), 120);
        let before = snapshot(&sandbox);
        let exfat = VolumeFacts {
            file_system: "exfat".to_owned(),
            limits: DestinationLimits::of("exfat", Some(100), Some(false), None),
            ..apfs_volume(2)
        };
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &[&accented, &long], "ex");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("ex", exfat)])), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.refused, [refused(&long, &LimitProblem::NameTooLong { max: 100 })]);
        assert_eq!(asked.refused[0].reason.key().as_str(), "core.report.refused.name-too-long");
        assert_eq!(asked.names, [accented]);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_fifo_is_refused_in_the_plan() {
        let sandbox = sandbox(&[Node::File("ok.txt", 1), Node::Folder("dst")]);
        sandbox.tree.fifo("sandbox/home/pipe").unwrap();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["pipe", "ok.txt"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.refused, [special("pipe")]);
        assert_eq!(asked.names, ["ok.txt"]);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn everything_refused_asks_nothing() {
        let sandbox = sandbox(&[Node::File("a:b.txt", 1), Node::Folder("fat")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let operation = copy(&sandbox, &["a:b.txt"], "fat");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("fat", fat())])), &operation, &questions);

        let report = ran.result.unwrap();
        let reason = refused("a:b.txt", &LimitProblem::InvalidCharacter { character: ':' }).reason;
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Refused, text: reason }]);
        assert_eq!(report.items_done, 0);
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn cancel_on_the_question_changes_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert!(
            matches!(ran.result, Err(OperationError::Cancelled { report }) if report == OperationReport::default())
        );
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_missing_typed_destination_is_asked_again_under_its_field() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("destination", text("nowhere"))]), cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(problems_of(&asked[0]), []);
        assert_eq!(problems_of(&asked[1]), [under_destination(DestinationProblem::Missing.text())]);
        assert_eq!(problems_of(&asked[1])[0].text.key().as_str(), "core.field.problem.destination.missing");
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_typed_destination_through_a_link_is_refused() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst"), Node::Folder("other")]);
        symlink(sandbox.home("dst"), sandbox.home("l")).unwrap();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("destination", text("l"))]), cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "other"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        let problems = problems_of(&asked[1]);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].field.as_str(), "destination");
        assert_eq!(problems[0].text.key().as_str(), "core.operation.refused.through-link");
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_bad_mask_is_refused_under_only() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("only", text("a||b"))]), cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        assert_eq!(questions.refused().len(), 1);
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_folder_that_differs_from_the_listing_only_in_case_is_merged() {
        let sandbox = sandbox(&[Node::File("Photos/a.jpg", 1), Node::File("dst/photos/b.jpg", 1)]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["Photos"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!((asked.count, asked.refused, asked.notes), (1, Vec::new(), Vec::new()));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn counts_items_and_bytes_of_a_tree() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 3), Node::File("t/b/c.txt", 4), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["t"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!((asked.count, asked.size, asked.names), (1, Some(ByteSize::new(7)), vec!["t".to_owned()]));
        assert_eq!(ran.progress[0].phase, Phase::Planning);
        assert!(ran.progress.iter().all(|progress| progress.phase != Phase::Acting));
        let confirming = ran.progress.iter().find(|progress| progress.phase == Phase::Confirming).unwrap();
        assert_eq!((confirming.items_total, confirming.bytes_total), (Some(1), Some(ByteSize::new(7))));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_link_is_counted_as_itself() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        let outside = sandbox.tree.root().join("big.bin");
        File::create(&outside).unwrap().set_len(1 << 20).unwrap();
        symlink(&outside, sandbox.home("l")).unwrap();
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["l"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!((asked.count, asked.names, asked.refused), (1, vec!["l".to_owned()], Vec::new()));
        // A link carries no data: the plan counts 0 bytes for it, never its target's.
        assert_eq!(asked.size, Some(ByteSize::new(0)));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn the_mask_keeps_matching_files_and_their_folders() {
        let sandbox = sandbox(&[
            Node::File("t/a.txt", 1),
            Node::File("t/b.jpg", 2),
            Node::File("t/sub/c.txt", 4),
            Node::Folder("t/empty"),
            Node::File("t/other/d.jpg", 8),
            Node::Folder("dst"),
        ]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("only", text("*.txt"))]), cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["t"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(super::asked(&asked[0]).size, Some(ByteSize::new(15)));
        let masked = super::asked(&asked[1]);
        assert_eq!((masked.count, masked.size), (1, Some(ByteSize::new(5))));
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn conflicts_are_counted_in_a_note() {
        let sandbox = sandbox(&[
            Node::File("a.txt", 1),
            Node::File("b.txt", 1),
            Node::File("c.txt", 1),
            Node::File("t/x.txt", 1),
            Node::File("dst/a.txt", 1),
            Node::File("dst/b.txt", 1),
            Node::Folder("dst/t"),
        ]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy(&sandbox, &["a.txt", "b.txt", "c.txt", "t"], "dst");
        let ran = run(&sandbox.executor(fakes(&sandbox).0), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.notes, [conflicts_note(2)]);
        assert_eq!(asked.notes[0].key().as_str(), "core.question.transfer.conflicts");
        assert_eq!(asked.count, 4);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn too_little_space_is_a_note_not_a_refusal() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let small = VolumeFacts { free: Some(ByteSize::new(1)), ..apfs_volume(2) };
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(
            &sandbox.executor(ports_with(&sandbox, &[("dst", small)])),
            &copy(&sandbox, &["a.txt"], "dst"),
            &questions,
        );

        assert_eq!(ran.result.map(|report| report.items_done), Ok(1));
        let asked = asked(&questions.questions()[0]);
        assert_eq!(asked.notes, [space_note(ByteSize::new(3), ByteSize::new(1))]);
        assert_eq!(asked.notes[0].key().as_str(), "core.question.transfer.space");
        assert_eq!(before.diff(&snapshot(&sandbox)), "~ sandbox/home/dst\n+ sandbox/home/dst/a.txt");
    }

    #[test]
    fn nothing_is_needed_within_one_apfs_volume() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let full = VolumeFacts { free: Some(ByteSize::new(0)), ..apfs_volume(1) };
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(
            &sandbox.executor(ports_with(&sandbox, &[("", full.clone()), ("dst", full)])),
            &copy(&sandbox, &["a.txt"], "dst"),
            &questions,
        );

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        assert_eq!(asked(&questions.questions()[0]).notes, []);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn an_edited_destination_is_planned_again() {
        let sandbox = sandbox(&[
            Node::File("src/a.txt", 1),
            Node::File("src/b.txt", 1),
            Node::Folder("dst"),
            Node::File("other/a.txt", 1),
            Node::File("other/b.txt", 1),
        ]);
        let before = snapshot(&sandbox);
        let first =
            confirm(&[("destination", text("../other")), ("only", text("*.txt")), ("verify", FieldValue::Check(true))]);
        let questions = ScriptedQuestions::new(vec![first, cancel()]);

        let operation = copy(&sandbox, &["src/a.txt", "src/b.txt"], "dst");
        let ran = run(&sandbox.executor(fakes(&sandbox).0), &operation, &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(super::asked(&asked[0]).notes, []);
        let shown = sandbox.home("other").to_string_lossy().into_owned();
        let names = vec!["a.txt".to_owned(), "b.txt".to_owned()];
        let facts = TransferFacts { refused: Vec::new(), notes: vec![conflicts_note(2)] };
        let expected =
            transfer_question(Transfer::Copy, 2, Some(ByteSize::new(2)), names, fields(&shown, "*.txt", true), facts)
                .unwrap();
        assert_eq!(asked[1], expected);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn an_unchanged_destination_keeps_its_exact_path() {
        // APFS refuses a name that is not valid UTF-8, so the sandbox cannot hold one; the plan's own test checks the
        // bytes. Here the value shown, sent back unchanged, confirms the proposed folder at once.
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let shown = sandbox.home("dst").to_string_lossy().into_owned();
        let questions = ScriptedQuestions::new(vec![confirm(&[("destination", text(&shown))])]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.map(|report| report.written_to), Ok(None));
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(before.diff(&snapshot(&sandbox)), "~ sandbox/home/dst\n+ sandbox/home/dst/a.txt");
    }

    #[test]
    fn a_typed_destination_is_written_to() {
        let sandbox = sandbox(&[Node::File("a:b.txt", 1), Node::Folder("dst"), Node::Folder("fat")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("destination", text("fat"))])]);

        let operation = copy(&sandbox, &["a:b.txt"], "dst");
        let ran = run(&sandbox.executor(ports_with(&sandbox, &[("fat", fat())])), &operation, &questions);

        // Planned again against `fat`, which takes nothing: no second question, and the run ends with the typed folder.
        let report = ran.result.unwrap();
        assert_eq!(report.written_to, Some(sandbox.home("fat")));
        let reason = refused("a:b.txt", &LimitProblem::InvalidCharacter { character: ':' }).reason;
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Refused, text: reason }]);
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_destination_typed_but_cancelled_is_not_written_to() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst"), Node::Folder("other")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![confirm(&[("destination", text("other"))]), cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let Err(OperationError::Cancelled { report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(report.written_to, None);
        let asked = questions.questions();
        let shown = sandbox.home("other").to_string_lossy().into_owned();
        let names = vec!["a.txt".to_owned()];
        let expected = transfer_question(
            Transfer::Copy,
            1,
            Some(ByteSize::new(3)),
            names,
            fields(&shown, "*", false),
            TransferFacts::default(),
        )
        .unwrap();
        assert_eq!(asked, [asked[0].clone(), expected]);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_move_within_a_volume_does_not_walk() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 3), Node::File("t/b/c.txt", 4), Node::Folder("dst")]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &moving(&sandbox, &["t"], "dst"), &questions);

        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })));
        let asked = asked(&questions.questions()[0]);
        assert_eq!((asked.count, asked.names), (1, vec!["t".to_owned()]));
        assert_eq!(asked.size, None);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn a_move_into_its_own_folder_does_nothing() {
        let sandbox = sandbox(&[Node::File("a.txt", 1)]);
        let before = snapshot(&sandbox);
        let questions = ScriptedQuestions::new(Vec::new());

        let ran = run(&sandbox.executor(fakes(&sandbox).0), &moving(&sandbox, &["a.txt"], ""), &questions);

        assert_eq!(ran.result, Ok(OperationReport::default()));
        assert_eq!(questions.questions().len(), 0);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }
}
