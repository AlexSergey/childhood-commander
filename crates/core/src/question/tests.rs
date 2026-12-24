use super::*;
use std::path::Path;

use crate::confirmations::{ALWAYS_ASKED, Confirmation};
use crate::conflict::{ConflictPair, ItemFacts, Prefix, conflict_question, delete_first_question};
use crate::entry::EntryKind;
use crate::form::{
    ChoiceOption, FieldId, FieldKind, FieldValue, FieldViewKind, Selection, TextRange, TextRule, form_question,
};
use crate::locale::shipped_locales;
use crate::name_question::{NamePurpose, name_question};
use crate::names::NameSet;
use crate::run_policies::{Why, error_question, protected_question};
use crate::size::Timestamp;
use crate::texts::{
    ANSWER_CANCEL_LABEL, ANSWER_COPY_LABEL, ANSWER_CREATE_LABEL, ANSWER_DELETE_FIRST_KEY, ANSWER_DELETE_FIRST_LABEL,
    ANSWER_DELETE_KEY, ANSWER_OPEN_ADDRESS_LABEL, ANSWER_QUIT_KEY, ANSWER_QUIT_LABEL, ANSWER_RENAME_LABEL,
    ANSWER_TRASH_KEY, ANSWER_TRASH_LABEL, FIELD_PROBLEM_DOT_NAME, FIELD_PROBLEM_SLASH, FIELD_PROBLEM_TAKEN,
    OPERATION_REFUSED_NO_ROOM, QUESTION_DELETE_DANGER, QUESTION_MORE_NAMES, QUESTION_NO_TRASH_MESSAGE,
    QUESTION_OPEN_ADDRESS_HOST, QUESTION_OPEN_ADDRESS_MAIL_TITLE, QUESTION_OPEN_ADDRESS_TEXT,
    QUESTION_OPEN_ADDRESS_TITLE, QUESTION_QUIT_TITLE, QUESTION_SIZE, QUESTION_TRANSFER_CONFLICTS,
    QUESTION_TRANSFER_MORE_REFUSED, QUESTION_TRANSFER_SPACE, QUESTION_TRASH_TITLE, core_dictionary, core_text,
};

const PURPOSES: [NamePurpose; 4] =
    [NamePurpose::NewFolder, NamePurpose::NewFile, NamePurpose::Rename, NamePurpose::CopyAs];

fn parts() -> QuestionParts {
    QuestionParts {
        body: QuestionBody::Delete {
            mode: DeleteMode::Trash,
            count: 1,
            size: None,
            names: vec!["a".to_owned()],
            more: None,
            notes: Vec::new(),
        },
        title: core_text(QUESTION_TRASH_TITLE),
        message: None,
        danger: None,
        answers: vec![
            Answer {
                key: AnswerKey::Confirm,
                label: core_text(ANSWER_TRASH_LABEL),
                letter: Some(core_text(ANSWER_TRASH_KEY)),
                tone: Tone::Normal,
            },
            cancel_answer(),
        ],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: Vec::new(),
    }
}

fn text(key: &str) -> Text {
    Text::new(crate::text::TextKey::new(key).unwrap())
}

fn field(id: &str, kind: FieldKind) -> Field {
    Field { id: FieldId::new(id).unwrap(), label: text("demo.form.label"), hint: None, kind }
}

fn text_field(id: &str, value: &str, rule: TextRule) -> Field {
    field(
        id,
        FieldKind::Text {
            value: value.to_owned(),
            placeholder: None,
            select: Selection::All,
            rule,
            suggestions: Vec::new(),
        },
    )
}

fn choice_field(id: &str, selected: &str) -> Field {
    let options = ["a", "b"]
        .into_iter()
        .map(|value| ChoiceOption { value: value.to_owned(), label: text("demo.form.option") })
        .collect();
    field(id, FieldKind::Choice { options, selected: selected.to_owned() })
}

fn sent(id: &str, value: FieldValue) -> FieldAnswer {
    FieldAnswer { field: FieldId::new(id).unwrap(), value }
}

fn form(fields: Vec<Field>) -> Question {
    form_question(text("demo.form.title"), None, fields, text("demo.form.confirm")).unwrap()
}

fn destination() -> Field {
    text_field("destination", "/Users/me", TextRule::Required)
}

fn offering(key: AnswerKey) -> Answer {
    Answer { key, label: core_text(ANSWER_TRASH_LABEL), letter: None, tone: Tone::Normal }
}

fn names(count: usize) -> Vec<String> {
    (0..count).map(|number| format!("item-{number}")).collect()
}

fn copy(fields: Vec<Field>, facts: TransferFacts) -> Question {
    transfer_question(Transfer::Copy, 1, None, names(1), fields, facts).unwrap()
}

fn refused(count: usize) -> Vec<RefusedView> {
    (0..count)
        .map(|number| RefusedView {
            name: format!("bad-{number}:"),
            reason: text("demo.form.problem"),
            left_out: LeftOut::Refused,
        })
        .collect()
}

fn notes() -> Vec<Text> {
    vec![conflicts_note(3), space_note(ByteSize::new(4096), ByteSize::new(1024))]
}

fn every_builder() -> Vec<Question> {
    let mut questions = Vec::new();
    for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
        for count in [0, 1, 10, 42] {
            for size in [None, Some(ByteSize::new(2048))] {
                questions.push(delete_question(mode, count as u64, size, names(count)));
            }
        }
    }
    for transfer in [Transfer::Copy, Transfer::Move, Transfer::DropCopy, Transfer::DropMove] {
        for count in [1_usize, 42] {
            let asked = transfer_question(
                transfer,
                count as u64,
                None,
                names(count),
                vec![destination()],
                TransferFacts::default(),
            );
            questions.push(asked.unwrap());
            let facts = TransferFacts { refused: refused(count), notes: notes() };
            let asked = transfer_question(transfer, count as u64, None, names(count), transfer_fields("/to"), facts);
            questions.push(asked.unwrap());
        }
    }
    for purpose in PURPOSES {
        for kind in [EntryKind::File, EntryKind::Folder] {
            questions.push(name_question(purpose, "notes.txt", kind, NameSet::new(["a".to_owned()])));
        }
    }
    for count in [1_usize, 42] {
        for size in [None, Some(ByteSize::new(2048))] {
            questions.push(no_trash_question(count as u64, size, names(count), "The volume has no Trash."));
        }
    }
    questions.push(form(vec![destination()]));
    let mut checked = conflict_pair(file_facts("a", 5), file_facts("a", 9));
    checked.prefix = Prefix::Matches;
    for for_all in [true, false] {
        questions.push(conflict_question(&checked, for_all));
        questions.push(delete_first_question(&checked, "My phone", for_all));
        questions.push(conflict_question(&conflict_pair(file_facts("a", 5), folder_facts("a")), for_all));
        for why in [Why::Locked, Why::ReadOnly, Why::NotOwner] {
            questions.push(error_question(Path::new("/x/a"), text("demo.form.problem"), for_all));
            questions.push(protected_question(Path::new("/x/a"), why, for_all));
        }
    }
    questions
}

fn file_facts(name: &str, size: u64) -> ItemFacts {
    let modified = Some(Timestamp::from_secs(size));
    ItemFacts { name: name.to_owned(), kind: EntryKind::File, size: Some(ByteSize::new(size)), modified }
}

fn folder_facts(name: &str) -> ItemFacts {
    ItemFacts { name: name.to_owned(), kind: EntryKind::Folder, size: None, modified: None }
}

fn name_selection(question: &Question) -> TextRange {
    match &question.view(QuestionId::new(1)).fields[0].kind {
        FieldViewKind::Text { selection, .. } => *selection,
        other => unreachable!("{other:?}"),
    }
}

fn conflict_pair(existing: ItemFacts, incoming: ItemFacts) -> ConflictPair {
    ConflictPair { existing, incoming, prefix: Prefix::NotChecked }
}

mod negative {
    use super::*;

    #[test]
    fn open_address_has_cancel_as_its_default() {
        let question = open_address_question("https://ok.example");

        assert_eq!(question.default(), AnswerKey::Cancel);
    }

    #[test]
    fn no_setting_skips_open_address() {
        assert_eq!(open_address_question("https://ok.example").confirmation(), None);
    }

    #[test]
    fn an_address_that_is_asked_about_is_never_printed() {
        let question = open_address_question("https://secret.пример.рф");

        for printed in [format!("{question:?}"), format!("{:?}", question.view(QuestionId::new(1)))] {
            assert!(!printed.contains("secret") && !printed.contains("xn--"), "{printed}");
        }
    }

    #[test]
    fn a_transfer_that_fits_or_whose_room_nobody_knows_is_never_refused() {
        assert_eq!(no_room(ByteSize::new(4096), Some(ByteSize::new(4096))), None);
        assert_eq!(no_room(ByteSize::new(4096), Some(ByteSize::new(9000))), None);
        assert_eq!(no_room(ByteSize::new(4096), None), None);
        assert_eq!(no_room(ByteSize::new(0), Some(ByteSize::new(0))), None);
    }

    #[test]
    fn an_item_left_out_is_said_by_its_kind_never_by_its_words() {
        let reason = core_text(crate::texts::REPORT_SKIPPED_SIDECAR);

        let view = RefusedView { name: "._a".to_owned(), reason, left_out: LeftOut::Refused };

        assert_eq!(view.left_out.line_kind(), LineKind::Refused);
    }

    #[test]
    fn refuses_a_question_without_answers() {
        let spoiled = QuestionParts { answers: Vec::new(), ..parts() };
        assert_eq!(Question::new(spoiled), Err(QuestionError::NoAnswers));
    }

    #[test]
    fn refuses_an_answer_twice() {
        let mut spoiled = parts();
        spoiled.answers.push(offering(AnswerKey::Skip));
        spoiled.answers.push(offering(AnswerKey::Skip));
        assert_eq!(Question::new(spoiled), Err(QuestionError::AnswerTwice { key: AnswerKey::Skip }));
    }

    #[test]
    fn refuses_a_question_without_cancel() {
        let mut spoiled = parts();
        spoiled.answers.retain(|answer| answer.key != AnswerKey::Cancel);
        assert_eq!(Question::new(spoiled), Err(QuestionError::NoCancel));
    }

    #[test]
    fn refuses_a_default_not_offered() {
        let spoiled = QuestionParts { default: AnswerKey::Retry, ..parts() };
        assert_eq!(Question::new(spoiled), Err(QuestionError::DefaultNotOffered { key: AnswerKey::Retry }));
    }

    #[test]
    fn refuses_a_destructive_default() {
        for key in [AnswerKey::Replace, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers, AnswerKey::Resume] {
            let mut spoiled = parts();
            spoiled.answers.push(offering(key));
            spoiled.default = key;
            assert_eq!(Question::new(spoiled), Err(QuestionError::DestructiveDefault { key }));
        }
    }

    #[test]
    fn refuses_the_permanent_delete_as_default() {
        let mut spoiled = parts();
        spoiled.body = delete_question(DeleteMode::Permanent, 1, None, Vec::new()).body().clone();
        assert_eq!(Question::new(spoiled), Err(QuestionError::DestructiveDefault { key: AnswerKey::Confirm }));
    }

    #[test]
    fn refuses_for_all_on_a_form() {
        let for_all = Some(ForAll { label: core_text(ANSWER_CANCEL_LABEL), letter: core_text(ANSWER_TRASH_KEY) });
        let on_form = QuestionParts { body: QuestionBody::Form, for_all: for_all.clone(), ..parts() };
        assert_eq!(Question::new(on_form), Err(QuestionError::ForAllHere));
        let on_delete = QuestionParts { for_all, ..parts() };
        assert_eq!(Question::new(on_delete), Err(QuestionError::ForAllHere));
    }

    #[test]
    fn refuses_a_field_twice() {
        let result = form_question(
            text("demo.form.title"),
            None,
            vec![destination(), text_field("destination", "", TextRule::Any)],
            text("demo.form.confirm"),
        );
        assert_eq!(result, Err(QuestionError::FieldTwice { field: "destination".to_owned() }));
    }

    #[test]
    fn refuses_a_choice_selecting_no_option() {
        let result =
            form_question(text("demo.form.title"), None, vec![choice_field("mode", "c")], text("demo.form.confirm"));
        assert_eq!(result, Err(QuestionError::BadSelection { field: "mode".to_owned() }));
    }

    #[test]
    fn check_refuses_an_answer_not_offered() {
        let result = form(Vec::new()).check(AnswerKey::Replace, false, Vec::new());
        assert_eq!(result, Err(AnswerError::NotOffered { answer: AnswerKey::Replace }));
    }

    #[test]
    fn check_refuses_for_all_not_offered() {
        let result = form(Vec::new()).check(AnswerKey::Confirm, true, Vec::new());
        assert_eq!(result, Err(AnswerError::ForAllNotOffered));
    }

    #[test]
    fn check_refuses_an_unknown_field() {
        let result =
            form(vec![destination()]).check(AnswerKey::Confirm, false, vec![sent("other", FieldValue::Check(true))]);
        assert!(matches!(result, Err(AnswerError::BadValues { .. })));
    }

    #[test]
    fn check_refuses_a_field_sent_twice() {
        let twice = vec![
            sent("destination", FieldValue::Text("a".to_owned())),
            sent("destination", FieldValue::Text("b".to_owned())),
        ];
        let result = form(vec![destination()]).check(AnswerKey::Confirm, false, twice);
        assert!(matches!(result, Err(AnswerError::BadValues { .. })));
    }

    #[test]
    fn check_refuses_a_value_of_the_wrong_kind() {
        let question = form(vec![destination(), field("password", FieldKind::Secret)]);
        let wrong = [sent("destination", FieldValue::Check(true)), sent("password", FieldValue::Text("x".to_owned()))];
        for value in wrong {
            let result = question.check(AnswerKey::Confirm, false, vec![value]);
            assert!(matches!(result, Err(AnswerError::BadValues { .. })));
        }
    }

    #[test]
    fn check_refuses_a_choice_not_offered() {
        let result = form(vec![choice_field("mode", "a")]).check(
            AnswerKey::Confirm,
            false,
            vec![sent("mode", FieldValue::Choice("c".to_owned()))],
        );
        assert!(matches!(result, Err(AnswerError::BadValues { .. })));
    }

    #[test]
    fn check_lists_every_refused_field_in_order() {
        let question = form(vec![
            text_field("one", "", TextRule::Required),
            choice_field("mode", "a"),
            text_field("two", " ", TextRule::Required),
        ]);
        let refused = question.check(AnswerKey::Confirm, false, Vec::new()).unwrap_err();
        let AnswerError::Fields { problems } = refused else { unreachable!("{refused:?}") };
        let ids: Vec<&str> = problems.iter().map(|problem| problem.field.as_str()).collect();
        assert_eq!(ids, ["one", "two"]);
    }

    #[test]
    fn the_permanent_delete_never_defaults_to_delete() {
        let question = delete_question(DeleteMode::Permanent, 3, None, names(3));
        assert_eq!(question.default(), AnswerKey::Cancel);
        let confirm = question.answers().iter().find(|answer| answer.key == AnswerKey::Confirm).unwrap();
        assert_eq!(confirm.tone, Tone::Danger);
    }

    #[test]
    fn a_long_delete_lists_only_the_first_names() {
        let question = delete_question(DeleteMode::Trash, 42, None, names(42));
        let more = core_text(QUESTION_MORE_NAMES).with("count", TextArg::Count(32));
        let kept = names(42)[..FIRST_NAMES].to_vec();
        let expected = QuestionBody::Delete {
            mode: DeleteMode::Trash,
            count: 42,
            size: None,
            names: kept,
            more: Some(more),
            notes: Vec::new(),
        };
        assert_eq!(question.body(), &expected);
    }

    #[test]
    fn a_delete_lists_only_the_first_notes() {
        let given: Vec<Text> = (0..12).map(|n| one_file_note(&format!("{n}.jpg"), "x", "My phone")).collect();
        let noted = |count: usize| {
            let question = delete_question(DeleteMode::Permanent, 12, None, names(12));
            match question.with_delete_notes(given[..count].to_vec()).body() {
                QuestionBody::Delete { notes, .. } => notes.clone(),
                other => unreachable!("{other:?}"),
            }
        };
        assert_eq!(noted(FIRST_NAMES), given[..FIRST_NAMES]);
        let more = core_text(QUESTION_MORE_NAMES).with("count", TextArg::Count(2));
        assert_eq!(noted(12), [&given[..FIRST_NAMES], &[more]].concat());
    }

    #[test]
    fn a_question_of_another_kind_gets_no_notes_of_a_delete() {
        let question = quit_question();
        let note = one_file_note("a.jpg", "A.JPG", "My phone");
        assert_eq!(question.clone().with_delete_notes(vec![note]), question);
    }

    #[test]
    fn only_a_question_of_fields_gets_notes_above_them() {
        let note = no_dates_note("My phone");
        let name = || name_question(NamePurpose::CopyAs, "a", EntryKind::File, NameSet::default());
        assert_eq!(name().with_form_notes(Vec::new()), name());
        let noted = name().with_form_notes(vec![note.clone()]);
        assert_eq!(noted.body(), &QuestionBody::Notes { notes: vec![note.clone()] });
        let question = delete_question(DeleteMode::Permanent, 1, None, names(1));
        assert_eq!(question.clone().with_form_notes(vec![note]), question);
    }

    #[test]
    fn the_name_question_is_never_skipped() {
        for purpose in PURPOSES {
            let question = name_question(purpose, "a", EntryKind::Folder, NameSet::default());
            assert_eq!(question.confirmation(), None, "{purpose:?}");
            assert_eq!(question.body(), &QuestionBody::Form);
        }
    }

    #[test]
    fn the_quit_question_is_no_confirmation() {
        assert_eq!(quit_question().confirmation(), None);
    }

    #[test]
    fn the_no_trash_question_defaults_to_cancel() {
        let question = no_trash_question(3, None, names(3), "The volume has no Trash.");
        assert_eq!(question.default(), AnswerKey::Cancel);
        assert_eq!(question.confirmation(), Some(Confirmation::PermanentDelete));
        let confirm = question.answers().iter().find(|answer| answer.key == AnswerKey::Confirm).unwrap();
        assert_eq!(confirm.tone, Tone::Danger);
        assert!(question.parts.danger.is_some());
        let message =
            core_text(QUESTION_NO_TRASH_MESSAGE).with("detail", TextArg::Text("The volume has no Trash.".to_owned()));
        assert_eq!(question.parts.message, Some(message));
    }

    #[test]
    fn every_new_builder_defaults_to_an_answer_that_destroys_nothing() {
        let label_of_default = |question: &Question| {
            let default = question.answers().iter().find(|answer| answer.key == question.default()).unwrap();
            (default.key, default.label.key().as_str().to_owned(), default.tone)
        };
        let expected = [
            (NamePurpose::NewFolder, ANSWER_CREATE_LABEL),
            (NamePurpose::NewFile, ANSWER_CREATE_LABEL),
            (NamePurpose::Rename, ANSWER_RENAME_LABEL),
            (NamePurpose::CopyAs, ANSWER_COPY_LABEL),
        ];
        for (purpose, label) in expected {
            let question = name_question(purpose, "a", EntryKind::File, NameSet::default());
            assert_eq!(label_of_default(&question), (AnswerKey::Confirm, label.as_str().to_owned(), Tone::Normal));
        }
        let no_trash = no_trash_question(1, None, names(1), "detail");
        assert_eq!(label_of_default(&no_trash).0, AnswerKey::Cancel);
        let transfer = copy(transfer_fields("/to"), TransferFacts { refused: refused(2), notes: notes() });
        assert_eq!(
            label_of_default(&transfer),
            (AnswerKey::Confirm, ANSWER_COPY_LABEL.as_str().to_owned(), Tone::Normal)
        );
    }

    #[test]
    fn delete_first_defaults_to_skip_and_has_no_setting() {
        let pair = conflict_pair(file_facts("a", 5), file_facts("a", 9));
        let question = delete_first_question(&pair, "My phone", true);

        assert_eq!(question.default(), AnswerKey::Skip);
        assert_eq!(question.confirmation(), Some(Confirmation::Conflict));
        assert!(ALWAYS_ASKED.contains(&Confirmation::Conflict));
        let keys: Vec<AnswerKey> = question.answers().iter().map(|answer| answer.key).collect();
        assert_eq!(keys, [AnswerKey::Replace, AnswerKey::KeepBoth, AnswerKey::Skip, AnswerKey::Cancel]);
        let delete = &question.answers()[0];
        assert_eq!((delete.tone, &delete.label), (Tone::Danger, &core_text(ANSWER_DELETE_FIRST_LABEL)));
        assert_eq!(delete.letter, Some(core_text(ANSWER_DELETE_FIRST_KEY)));
        assert_eq!(question.view(QuestionId::new(1)).cancel, CancelShown::Button);
        assert!(question.parts.for_all.is_some());
        assert!(delete_first_question(&pair, "My phone", false).parts.for_all.is_none());
    }

    #[test]
    fn a_new_folder_named_dot_is_refused() {
        let question =
            name_question(NamePurpose::NewFolder, "New folder", EntryKind::Folder, NameSet::new(["Photos".to_owned()]));
        let cases = [
            (".", core_text(FIELD_PROBLEM_DOT_NAME)),
            ("a/b", core_text(FIELD_PROBLEM_SLASH)),
            ("Photos", core_text(FIELD_PROBLEM_TAKEN).with("name", TextArg::Text("Photos".to_owned()))),
        ];
        for (typed, expected) in cases {
            let refused =
                question.check(AnswerKey::Confirm, false, vec![sent("name", FieldValue::Text(typed.to_owned()))]);
            let problem = FieldProblem { field: FieldId::new("name").unwrap(), text: expected };
            assert_eq!(refused, Err(AnswerError::Fields { problems: vec![problem] }), "{typed}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn open_address_names_the_whole_address() {
        for (address, title, by) in [
            (format!("https://ok.example/{}", "a".repeat(2_000)), QUESTION_OPEN_ADDRESS_TITLE, OpenedBy::Browser),
            ("mailto:a@ok.example?bcc=b@c.example".to_owned(), QUESTION_OPEN_ADDRESS_MAIL_TITLE, OpenedBy::Mail),
        ] {
            let view = open_address_question(&address).view(QuestionId::new(1));

            assert_eq!(view.body, QuestionBody::Address { by });
            assert_eq!(view.title, core_text(title));
            assert_eq!(
                view.message,
                Some(core_text(QUESTION_OPEN_ADDRESS_TEXT).with("address", TextArg::Text(address)))
            );
            assert_eq!(view.danger, None);
            assert_eq!(view.cancel, CancelShown::Button);
            assert_eq!((view.for_all, view.fields), (None, Vec::new()));
            let answers: Vec<_> = view.answers.iter().map(|answer| (answer.key, answer.letter.clone())).collect();
            assert_eq!(answers, [(AnswerKey::Confirm, None), (AnswerKey::Cancel, None)]);
            assert_eq!(view.answers[0].label, core_text(ANSWER_OPEN_ADDRESS_LABEL));
        }
    }

    #[test]
    fn open_address_says_the_ascii_form_of_a_host_that_is_not_ascii() {
        let host = |address: &str| open_address_question(address).view(QuestionId::new(1)).danger;
        let said =
            |host: &str| Some(core_text(QUESTION_OPEN_ADDRESS_HOST).with("host", TextArg::Text(host.to_owned())));

        // The first letter is a Cyrillic one.
        assert_eq!(host("https://\u{430}pple.example/"), said("xn--pple-43d.example"));
        assert_eq!(host("mailto:a@пример.рф,b@bücher.example"), said("xn--e1afmkfd.xn--p1ai, xn--bcher-kva.example"));
        assert_eq!(host("mailto:a@пример.рф,b@пример.рф"), said("xn--e1afmkfd.xn--p1ai"));
    }

    #[test]
    fn an_item_that_would_be_the_marks_of_another_is_said_skipped() {
        assert_eq!(LeftOut::Skipped.line_kind(), LineKind::Skipped);
    }

    #[test]
    fn the_quit_question_offers_quit_and_cancel_with_quit_by_default() {
        let question = quit_question();
        assert_eq!(question.body(), &QuestionBody::Form);
        assert_eq!(question.default(), AnswerKey::Confirm);
        let view = question.view(QuestionId::new(1));
        assert_eq!(view.title, core_text(QUESTION_QUIT_TITLE));
        assert_eq!(view.cancel, CancelShown::Button);
        let keys: Vec<AnswerKey> = question.answers().iter().map(|answer| answer.key).collect();
        assert_eq!(keys, [AnswerKey::Confirm, AnswerKey::Cancel]);
        let quit = &question.answers()[0];
        assert_eq!(quit.label, core_text(ANSWER_QUIT_LABEL));
        assert_eq!(quit.letter, Some(core_text(ANSWER_QUIT_KEY)));
        assert_eq!(quit.tone, Tone::Normal);
    }

    #[test]
    fn writes_over_is_the_four_replacing_answers() {
        let all = [
            AnswerKey::Confirm,
            AnswerKey::Cancel,
            AnswerKey::Replace,
            AnswerKey::Skip,
            AnswerKey::KeepBoth,
            AnswerKey::RenameExisting,
            AnswerKey::ReplaceIfOlder,
            AnswerKey::ReplaceIfSizeDiffers,
            AnswerKey::Resume,
            AnswerKey::Compare,
            AnswerKey::Retry,
            AnswerKey::SkipAll,
        ];
        let replacing: Vec<AnswerKey> = all.into_iter().filter(|key| key.writes_over()).collect();
        assert_eq!(
            replacing,
            [AnswerKey::Replace, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers, AnswerKey::Resume]
        );
    }

    #[test]
    fn for_all_is_allowed_on_a_conflict_and_a_protected_item() {
        let for_all = Some(ForAll { label: core_text(ANSWER_CANCEL_LABEL), letter: core_text(ANSWER_TRASH_KEY) });
        let pair = conflict_pair(file_facts("a", 1), file_facts("a", 2));
        let conflict = QuestionBody::Conflict { existing: pair.existing, incoming: pair.incoming, newer: None };
        let protected = QuestionBody::Protected { item: "/x/a".to_owned(), why: Why::Locked };
        for body in [conflict, protected] {
            let parts = QuestionParts { body, for_all: for_all.clone(), ..parts() };
            assert_eq!(Question::new(parts).map(|question| question.default()), Ok(AnswerKey::Confirm));
        }
    }

    #[test]
    fn each_question_names_its_confirmation() {
        let transfer = |transfer| {
            transfer_question(transfer, 1, None, names(1), vec![destination()], TransferFacts::default()).unwrap()
        };
        let mut checked = conflict_pair(file_facts("a", 5), file_facts("a", 9));
        checked.prefix = Prefix::Matches;
        let cases = [
            (delete_question(DeleteMode::Trash, 1, None, names(1)), Some(Confirmation::Trash)),
            (delete_question(DeleteMode::Permanent, 1, None, names(1)), Some(Confirmation::PermanentDelete)),
            (transfer(Transfer::Copy), Some(Confirmation::Copy)),
            (transfer(Transfer::Move), Some(Confirmation::Move)),
            (transfer(Transfer::DropCopy), Some(Confirmation::Drop)),
            (transfer(Transfer::DropMove), Some(Confirmation::Drop)),
            (conflict_question(&checked, false), Some(Confirmation::Conflict)),
            (protected_question(Path::new("/x/a"), Why::Locked, false), Some(Confirmation::Protected)),
            (error_question(Path::new("/x/a"), text("demo.form.problem"), false), None),
            (form(vec![destination()]), None),
        ];
        for (question, confirmation) in cases {
            assert_eq!(question.confirmation(), confirmation);
        }
    }

    #[test]
    fn transfer_fields_are_worded_by_the_core() {
        let fields: Vec<FieldView> = transfer_fields("/Users/me/to").iter().map(Field::view).collect();
        let ids: Vec<&str> = fields.iter().map(|field| field.id.as_str()).collect();
        assert_eq!(ids, ["destination", "verify"]);
        let labels: Vec<&str> = fields.iter().map(|field| field.label.key().as_str()).collect();
        assert_eq!(labels, ["core.field.destination.label", "core.field.verify.label"]);
        assert!(fields.iter().all(|field| field.hint.is_none()));
        let end = TextRange { start: 12, end: 12 };
        assert_eq!(
            fields[0].kind,
            FieldViewKind::Text {
                value: "/Users/me/to".to_owned(),
                placeholder: None,
                selection: end,
                suggestions: Vec::new(),
                completes: false,
            }
        );
        assert_eq!(fields[1].kind, FieldViewKind::Check { on: false });
        let reply = copy(transfer_fields("/to"), TransferFacts::default()).check(AnswerKey::Confirm, false, Vec::new());
        assert_eq!(reply.map(|reply| reply.values.check("verify")), Ok(Some(false)));
    }

    #[test]
    fn refused_names_stop_at_ten() {
        let question = copy(transfer_fields("/to"), TransferFacts { refused: refused(12), notes: Vec::new() });
        let QuestionBody::Transfer { refused: kept, more_refused, .. } = question.body() else {
            unreachable!("{:?}", question.body())
        };
        assert_eq!(kept, &refused(12)[..FIRST_NAMES]);
        assert_eq!(more_refused, &Some(core_text(QUESTION_TRANSFER_MORE_REFUSED).with("count", TextArg::Count(2))));
    }

    #[test]
    fn a_rename_selects_the_stem() {
        let taken = NameSet::default();
        let rename = name_question(NamePurpose::Rename, "notes.txt", EntryKind::File, taken.clone());
        assert_eq!(name_selection(&rename), TextRange { start: 0, end: 5 });
        let copy_as = name_question(NamePurpose::CopyAs, "notes.txt", EntryKind::File, taken.clone());
        assert_eq!(name_selection(&copy_as), TextRange { start: 0, end: 5 });
        let new_file = name_question(NamePurpose::NewFile, "notes.txt", EntryKind::File, taken);
        assert_eq!(name_selection(&new_file), TextRange { start: 0, end: 9 });
        let view = rename.view(QuestionId::new(1));
        assert_eq!(view.title.key().as_str(), "core.question.name.rename.title");
        assert_eq!(view.fields[0].label.key().as_str(), "core.field.name.label");
    }

    #[test]
    fn the_notes_are_given_in_order() {
        let question = copy(transfer_fields("/to"), TransferFacts { refused: Vec::new(), notes: notes() });
        let QuestionBody::Transfer { notes: given, refused, more_refused, .. } = question.body() else {
            unreachable!("{:?}", question.body())
        };
        assert_eq!(given, &notes());
        assert_eq!(refused, &[]);
        assert_eq!(more_refused, &None);
        assert_eq!(conflicts_note(3), core_text(QUESTION_TRANSFER_CONFLICTS).with("count", TextArg::Count(3)));
        let space = core_text(QUESTION_TRANSFER_SPACE)
            .with("needed", TextArg::Size(ByteSize::new(4096)))
            .with("free", TextArg::Size(ByteSize::new(1024)));
        assert_eq!(given[1], space);
    }

    #[test]
    fn a_transfer_that_cannot_fit_is_refused_naming_both_sizes() {
        let refused = no_room(ByteSize::new(4096), Some(ByteSize::new(1024))).unwrap();

        let words = core_text(OPERATION_REFUSED_NO_ROOM)
            .with("needed", TextArg::Size(ByteSize::new(4096)))
            .with("free", TextArg::Size(ByteSize::new(1024)));
        assert_eq!(refused, words);
        let english = core_dictionary(&crate::locale::Locale::english()).unwrap().unwrap();
        assert!(english.has(refused.key()));
    }

    #[test]
    fn delete_first_names_the_item_and_the_zone() {
        let pair = conflict_pair(file_facts("old.txt", 5), file_facts("OLD.txt", 9));
        let question = delete_first_question(&pair, "My phone", false);

        let body = QuestionBody::Conflict {
            existing: pair.existing.clone(),
            incoming: pair.incoming.clone(),
            newer: Some(Newer::Incoming),
        };
        assert_eq!(question.body(), &body);
        let english = core_dictionary(&crate::locale::Locale::english()).unwrap().unwrap();
        assert_eq!(english.words(&question.parts.title), "“old.txt” has to be deleted first");
        assert_eq!(
            question.parts.message.as_ref().map(|message| english.words(message)).unwrap(),
            "My phone cannot rename, so the old “old.txt” is deleted before the new one is written. If the copy stops, \
             the only copy left is the one you are copying from."
        );
    }

    #[test]
    fn the_notes_of_a_delete_name_both_items_and_the_zone() {
        let note = one_file_note("a.jpg", "A.JPG", "My phone");
        let question = delete_question(DeleteMode::Permanent, 1, None, names(1)).with_delete_notes(vec![note.clone()]);

        let QuestionBody::Delete { notes, .. } = question.body() else { unreachable!("{question:?}") };
        assert_eq!(notes, &[note]);
        assert_eq!(question.default(), AnswerKey::Cancel);
        let english = core_dictionary(&crate::locale::Locale::english()).unwrap().unwrap();
        assert_eq!(
            english.words(&notes[0]),
            "“a.jpg” and “A.JPG” may be one file on My phone: deleting or moving one may take both."
        );
    }

    #[test]
    fn the_first_of_several_shared_items_is_named_and_the_others_counted() {
        let first = |more| first_one_file_note("a.jpg", "A.JPG", "My phone", more);
        assert_eq!(first(0), one_file_note("a.jpg", "A.JPG", "My phone"));
        let several = first(2);
        assert_eq!(several.key().as_str(), QUESTION_ONE_FILE_MORE.as_str());
        assert_eq!(several.args()["count"], TextArg::Count(2));
        assert_eq!(several.args()["name"], TextArg::Text("a.jpg".to_owned()));
    }

    #[test]
    fn the_notes_of_a_zone_name_it() {
        let english = core_dictionary(&crate::locale::Locale::english()).unwrap().unwrap();
        let words = [zone_note("My phone"), only_content_note("My phone"), no_dates_note("My phone")];
        assert_eq!(
            words.map(|note| english.words(&note)),
            [
                "To My phone.",
                "My phone keeps the name and the content, not tags, permissions or other marks.",
                "My phone keeps the name and the content of files, not their dates or other marks.",
            ]
        );
    }

    #[test]
    fn every_builder_makes_a_valid_question() {
        for question in every_builder() {
            assert_eq!(invariants(&question.parts), Ok(()));
        }
        assert_eq!(Question::new(parts()).map(|question| question.default()), Ok(AnswerKey::Confirm));
    }

    #[test]
    fn the_letters_of_every_question_differ_in_every_locale() {
        let english = core_dictionary(&crate::locale::Locale::english()).unwrap().unwrap();
        for locale in shipped_locales() {
            let mut dictionary = core_dictionary(&locale).unwrap().unwrap_or_else(|| english.clone());
            dictionary.fill_from(&english);
            for question in every_builder() {
                let letters: Vec<String> = question
                    .answers()
                    .iter()
                    .filter_map(|answer| answer.letter.as_ref())
                    .chain(question.parts.for_all.iter().map(|for_all| &for_all.letter))
                    .map(|text| dictionary.get(text.key().as_str()).unwrap().to_lowercase())
                    .collect();
                assert!(letters.iter().all(|letter| letter.chars().count() == 1), "{letters:?}");
                let distinct: std::collections::BTreeSet<&String> = letters.iter().collect();
                assert_eq!(distinct.len(), letters.len(), "{letters:?}");
            }
        }
    }

    #[test]
    fn cancel_checks_no_field() {
        let question = form(vec![text_field("name", "", TextRule::Required)]);
        let reply = question.check(AnswerKey::Cancel, false, vec![sent("name", FieldValue::Check(true))]).unwrap();
        assert_eq!(reply, Reply { answer: AnswerKey::Cancel, for_all: false, values: Values::default() });
    }

    #[test]
    fn a_field_not_sent_keeps_its_shown_value() {
        let fields = vec![
            text_field("name", "photo.jpg", TextRule::Required),
            choice_field("mode", "b"),
            field("on", FieldKind::Check { on: true }),
            field("password", FieldKind::Secret),
        ];
        let reply = form(fields).check(AnswerKey::Confirm, false, Vec::new()).unwrap();
        assert_eq!(reply.values.text("name"), Some("photo.jpg"));
        assert_eq!(reply.values.choice("mode"), Some("b"));
        assert_eq!(reply.values.check("on"), Some(true));
        assert_eq!(reply.values.secret("password").map(crate::secret::Secret::expose), Some(""));
    }

    #[test]
    fn a_sent_value_replaces_the_shown_one() {
        let question = form(vec![text_field("name", "old", TextRule::Any)]);
        let reply =
            question.check(AnswerKey::Confirm, false, vec![sent("name", FieldValue::Text("new".to_owned()))]).unwrap();
        assert_eq!(reply.values.text("name"), Some("new"));
    }

    #[test]
    fn a_view_holds_no_rule_and_no_taken_name() {
        let taken = NameSet::new(["Photos".to_owned()]);
        let question = form(vec![text_field("name", "new", TextRule::NewName { taken })]);
        let json = serde_json::to_string(&question.view(QuestionId::new(1))).unwrap();
        assert!(!json.contains("Photos"));
        assert!(!json.contains("rule"));
    }

    #[test]
    fn with_problems_shows_them_in_the_view() {
        let problem = FieldProblem { field: FieldId::new("name").unwrap(), text: text("demo.form.problem") };
        let question = form(vec![text_field("name", "", TextRule::Any)]).with_problems(vec![problem.clone()]);
        assert_eq!(question.view(QuestionId::new(1)).problems, vec![problem]);
    }

    #[test]
    fn own_texts_leave_out_the_cores_cancel() {
        let question = form(vec![choice_field("mode", "a")]);
        let keys: Vec<&str> = question.own_texts().iter().map(|text| text.key().as_str()).collect();
        assert_eq!(
            keys,
            ["demo.form.title", "demo.form.label", "demo.form.option", "demo.form.option", "demo.form.confirm"]
        );
    }

    #[test]
    fn a_transfer_asks_its_own_title_and_confirm() {
        let cases = [
            (Transfer::Copy, "core.question.copy.title", "core.answer.copy.label"),
            (Transfer::DropCopy, "core.question.drop-copy.title", "core.answer.copy.label"),
            (Transfer::Move, "core.question.move.title", "core.answer.move.label"),
            (Transfer::DropMove, "core.question.drop-move.title", "core.answer.move.label"),
        ];
        for (transfer, title, label) in cases {
            let question =
                transfer_question(transfer, 3, None, names(3), vec![destination()], TransferFacts::default()).unwrap();
            let view = question.view(QuestionId::new(1));
            assert_eq!(view.title.key().as_str(), title);
            assert_eq!(view.answers[0].label.key().as_str(), label);
            assert_eq!(view.default, AnswerKey::Confirm);
            assert_eq!(view.fields.len(), 1);
            assert!(matches!(view.body, QuestionBody::Transfer { transfer: found, count: 3, .. } if found == transfer));
        }
    }

    #[test]
    fn the_permanent_delete_says_its_danger_in_words() {
        let permanent = delete_question(DeleteMode::Permanent, 1, None, names(1));
        assert_eq!(permanent.parts.danger, Some(core_text(QUESTION_DELETE_DANGER)));
        assert_eq!(delete_question(DeleteMode::Trash, 1, None, names(1)).parts.danger, None);
        assert_eq!(ANSWER_DELETE_KEY.as_str(), "core.answer.delete.key");
    }

    #[test]
    fn a_known_size_is_said_in_the_message() {
        let size = ByteSize::new(4096);
        let known = delete_question(DeleteMode::Trash, 2, Some(size), names(2));
        assert_eq!(known.parts.message, Some(core_text(QUESTION_SIZE).with("size", TextArg::Size(size))));
        assert_eq!(delete_question(DeleteMode::Trash, 2, None, names(2)).parts.message, None);
    }

    #[test]
    fn views_serialize_tagged_and_camel_case() {
        let view = delete_question(DeleteMode::Permanent, 2, None, names(2)).view(QuestionId::new(7));
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["body"]["kind"], "delete");
        assert_eq!(json["body"]["mode"], "permanent");
        assert!(json["forAll"].is_null());
        assert_eq!(json["answers"][0]["key"], "confirm");
        assert_eq!(json["answers"][0]["tone"], "danger");
        assert_eq!(json["default"], "cancel");
        assert_eq!(json["id"], 7);
        assert_eq!(json["fields"], serde_json::json!([]));
        assert_eq!(json["problems"], serde_json::json!([]));
        let fields = vec![text_field("name", "albums", TextRule::Any), field("password", FieldKind::Secret)];
        let json = serde_json::to_value(form(fields).view(QuestionId::new(8))).unwrap();
        assert_eq!(json["body"]["kind"], "form");
        assert_eq!(json["fields"][0]["kind"]["kind"], "text");
        assert_eq!(json["fields"][0]["kind"]["selection"], serde_json::json!({"start": 0, "end": 6}));
        assert!(json["fields"][0]["kind"].get("select").is_none());
        assert_eq!(json["fields"][1]["kind"]["kind"], "secret");
        assert!(json["fields"][1]["kind"].get("value").is_none());
        let secret: FieldValue = serde_json::from_str(r#"{"kind":"secret","value":"x"}"#).unwrap();
        assert_eq!(secret, FieldValue::Secret(crate::secret::Secret::new("x".to_owned())));
        let check: FieldValue = serde_json::from_str(r#"{"kind":"check","value":true}"#).unwrap();
        assert_eq!(check, FieldValue::Check(true));
        assert_eq!(serde_json::to_string(&AnswerKey::KeepBoth).unwrap(), "\"keep-both\"");
        assert_eq!(serde_json::from_str::<AnswerKey>("\"keep-both\"").unwrap(), AnswerKey::KeepBoth);
        let refusing = copy(transfer_fields("/to"), TransferFacts { refused: refused(11), notes: notes() });
        let json = serde_json::to_value(refusing.view(QuestionId::new(9))).unwrap();
        assert_eq!(json["body"]["kind"], "transfer");
        assert_eq!(json["body"]["refused"][0]["name"], "bad-0:");
        assert_eq!(json["body"]["moreRefused"]["key"], "core.question.transfer.more-refused");
        assert_eq!(json["body"]["notes"][0]["key"], "core.question.transfer.conflicts");
    }
}
