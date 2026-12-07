use super::*;
use std::path::Path;

use crate::confirmations::Confirmation;
use crate::conflict::{ConflictPair, ItemFacts, Prefix, conflict_question};
use crate::entry::EntryKind;
use crate::form::{ChoiceOption, FieldId, FieldKind, FieldValue, Selection, TextRule, form_question};
use crate::locale::shipped_locales;
use crate::run_policies::{Why, error_question, protected_question};
use crate::size::Timestamp;
use crate::texts::{
    ANSWER_CANCEL_LABEL, ANSWER_DELETE_KEY, ANSWER_TRASH_KEY, ANSWER_TRASH_LABEL, QUESTION_DELETE_DANGER,
    QUESTION_MORE_NAMES, QUESTION_SIZE, QUESTION_TRASH_TITLE, core_dictionary, core_text,
};

fn parts() -> QuestionParts {
    QuestionParts {
        body: QuestionBody::Delete {
            mode: DeleteMode::Trash,
            count: 1,
            size: None,
            names: vec!["a".to_owned()],
            more: None,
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
    field(id, FieldKind::Text { value: value.to_owned(), placeholder: None, select: Selection::All, rule })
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
            let asked = transfer_question(transfer, count as u64, None, names(count), vec![destination()]);
            questions.push(asked.unwrap());
        }
    }
    questions.push(form(vec![destination()]));
    let mut checked = conflict_pair(file_facts("a", 5), file_facts("a", 9));
    checked.prefix = Prefix::Matches;
    for for_all in [true, false] {
        questions.push(conflict_question(&checked, for_all));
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

fn conflict_pair(existing: ItemFacts, incoming: ItemFacts) -> ConflictPair {
    ConflictPair { existing, incoming, prefix: Prefix::NotChecked }
}

mod negative {
    use super::*;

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
        spoiled.body =
            QuestionBody::Delete { mode: DeleteMode::Permanent, count: 1, size: None, names: Vec::new(), more: None };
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
        let expected =
            QuestionBody::Delete { mode: DeleteMode::Trash, count: 42, size: None, names: kept, more: Some(more) };
        assert_eq!(question.body(), &expected);
    }
}

mod positive {
    use super::*;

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
        let transfer = |transfer| transfer_question(transfer, 1, None, names(1), vec![destination()]).unwrap();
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
        let taken = crate::names::NameSet::new(["Photos".to_owned()]);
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
            let question = transfer_question(transfer, 3, None, names(3), vec![destination()]).unwrap();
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
    }
}
