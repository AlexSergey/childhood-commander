//! The demo's form: a name, a kind, a password and a check box, asked through the core and shown back.

use commander_core::{
    ChoiceOption, ERROR_INTERNAL, Entry, Field, FieldId, FieldKind, ListItem, ModuleContext, ModuleError, ModuleView,
    NameSet, Outcomes, Question, Selection, SourceError, Target, TextArg, TextRule, ViewBody, core_text, form_question,
};

use crate::text;

const FOLDER: &str = "folder";
const FILE: &str = "file";

/// Lists the panel's folder, asks the form, shows what was answered; Cancel ends the action with nothing shown.
pub(crate) fn ask(target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes) -> Result<(), ModuleError> {
    let mut entries: Vec<Entry> = Vec::new();
    cx.folders.list(&target.folder.path, cx.cancel, &mut entries).map_err(|error| match error {
        SourceError::Cancelled => ModuleError::Cancelled,
        other => ModuleError::Source(other),
    })?;
    let taken = NameSet::new(entries.into_iter().map(|entry| entry.name));
    let reply = cx.ask(form(taken)?)?;
    let Some(name) = reply.values.text("name") else { return Err(internal()) };
    let kind = if reply.values.choice("kind") == Some(FILE) {
        "demo.ask.result.kind.file"
    } else {
        "demo.ask.result.kind.folder"
    };
    let password = match reply.values.secret("password") {
        Some(secret) if !secret.expose().is_empty() => "demo.ask.result.password.given",
        _ => "demo.ask.result.password.none",
    };
    let open =
        if reply.values.check("open") == Some(true) { "demo.ask.result.open.on" } else { "demo.ask.result.open.off" };
    let items = vec![
        ListItem { text: text("demo.ask.result.name")?.with("name", TextArg::Text(name.to_owned())) },
        ListItem { text: text(kind)? },
        ListItem { text: text(password)? },
        ListItem { text: text(open)? },
    ];
    out.show(ModuleView { title: text("demo.ask.title")?, body: ViewBody::List { items } });
    Ok(())
}

fn internal() -> ModuleError {
    ModuleError::Failed { reason: core_text(ERROR_INTERNAL) }
}

/// The form's ids and texts are this module's constants: a refusal is an internal failure.
fn form(taken: NameSet) -> Result<Question, ModuleError> {
    let id = |id: &str| FieldId::new(id).map_err(|_| internal());
    let field = |name: &str, label: &str, kind: FieldKind| -> Result<Field, ModuleError> {
        Ok(Field { id: id(name)?, label: text(label)?, hint: None, kind })
    };
    let option = |value: &str, label: &str| -> Result<ChoiceOption, ModuleError> {
        Ok(ChoiceOption { value: value.to_owned(), label: text(label)? })
    };
    let name = FieldKind::Text {
        value: String::new(),
        placeholder: None,
        select: Selection::All,
        rule: TextRule::NewName { taken },
        suggestions: Vec::new(),
    };
    let kind = FieldKind::Choice {
        options: vec![option(FOLDER, "demo.ask.kind.folder")?, option(FILE, "demo.ask.kind.file")?],
        selected: FOLDER.to_owned(),
    };
    let fields = vec![
        field("name", "demo.ask.name.label", name)?,
        field("kind", "demo.ask.kind.label", kind)?,
        field("password", "demo.ask.password.label", FieldKind::Secret)?,
        field("open", "demo.ask.open.label", FieldKind::Check { on: false })?,
    ];
    form_question(text("demo.ask.title")?, None, fields, text("demo.ask.confirm")?).map_err(|_| internal())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{
        AnswerError, AnswerKey, FieldAnswer, FieldId, FieldValue, FieldViewKind, ListItem, ModuleView, Outcome,
        QuestionId, Secret, SourceError, Text, TextArg, TextKey, ViewBody,
    };
    use commander_testing::{FakeFolderSource, HarnessRun, ModuleHarness, Node, ScriptedReply, check_outcome_texts};

    use crate::DemoModule;

    const CANARY: &str = "canary-1f3e";

    fn root() -> PathBuf {
        PathBuf::from("/fixture")
    }

    fn module() -> DemoModule {
        DemoModule::new().unwrap()
    }

    fn source() -> FakeFolderSource {
        FakeFolderSource::new(&root(), &[Node::Folder("Photos"), Node::File("notes.txt", 3)]).unwrap()
    }

    fn key(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    fn values(name: &str, kind: &str, password: &str, open: bool) -> Vec<FieldAnswer> {
        let answer = |field: &str, value| FieldAnswer { field: FieldId::new(field).unwrap(), value };
        vec![
            answer("name", FieldValue::Text(name.to_owned())),
            answer("kind", FieldValue::Choice(kind.to_owned())),
            answer("password", FieldValue::Secret(Secret::new(password.to_owned()))),
            answer("open", FieldValue::Check(open)),
        ]
    }

    fn confirm(values: Vec<FieldAnswer>) -> ScriptedReply {
        ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
    }

    /// The run of a first, unanswered ask: it records the question and is cancelled.
    fn unanswered() -> HarnessRun {
        let module = module();
        ModuleHarness::new(&module, source(), &root()).run("ask").unwrap()
    }

    fn answered(replies: Vec<ScriptedReply>) -> HarnessRun {
        let module = module();
        ModuleHarness::new(&module, source(), &root()).answering(replies).run("ask").unwrap()
    }

    fn lines(run: &HarnessRun) -> Vec<(String, Option<String>)> {
        let [Outcome::Show(ModuleView { body: ViewBody::List { items }, .. })] = run.outcomes.as_slice() else {
            unreachable!("one list is shown: {:?}", run.outcomes)
        };
        items
            .iter()
            .map(|ListItem { text }| {
                let name = match text.args().get("name") {
                    Some(TextArg::Text(name)) => Some(name.clone()),
                    _ => None,
                };
                (text.key().as_str().to_owned(), name)
            })
            .collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_name_is_refused_by_the_core() {
            let run = unanswered();
            let error = run.questions[0].check(AnswerKey::Confirm, false, values("", "folder", "", false)).unwrap_err();
            let AnswerError::Fields { problems } = error else { unreachable!("fields are refused: {error:?}") };
            assert_eq!(problems.len(), 1);
            assert_eq!(problems[0].field.as_str(), "name");
            assert_eq!(problems[0].text.key().as_str(), "core.field.problem.empty");
        }

        #[test]
        fn a_taken_name_is_refused_case_ignored() {
            let run = unanswered();
            let error =
                run.questions[0].check(AnswerKey::Confirm, false, values("photos", "folder", "", false)).unwrap_err();
            let AnswerError::Fields { problems } = error else { unreachable!("fields are refused: {error:?}") };
            assert_eq!(problems[0].field.as_str(), "name");
            assert_eq!(problems[0].text.key().as_str(), "core.field.problem.taken");
        }

        #[test]
        fn cancel_shows_nothing() {
            let run = unanswered();
            assert!(matches!(run.result, Err(commander_core::ModuleError::Cancelled)), "{:?}", run.result);
            assert_eq!(run.outcomes, []);
            assert_eq!(run.questions.len(), 1);
        }

        #[test]
        fn the_result_never_holds_the_password() {
            let run = answered(vec![confirm(values("albums", "file", CANARY, true))]);
            assert!(run.result.is_ok(), "{:?}", run.result);
            assert!(!format!("{:?}", run.outcomes).contains(CANARY));
            assert!(!run.report().contains(CANARY));
        }

        #[test]
        fn the_result_does_not_show_the_passwords_length() {
            let short = answered(vec![confirm(values("albums", "file", "x", true))]);
            let long = answered(vec![confirm(values("albums", "file", CANARY, true))]);
            assert!(short.result.is_ok() && long.result.is_ok(), "{:?} {:?}", short.result, long.result);
            assert!(matches!(short.outcomes.as_slice(), [Outcome::Show(_)]), "{:?}", short.outcomes);
            assert_eq!(short.outcomes, long.outcomes);
            assert_eq!(short.report(), long.report());
        }

        #[test]
        fn an_unreadable_folder_asks_nothing() {
            let module = module();
            let run =
                ModuleHarness::new(&module, source(), &root()).listing_fails(SourceError::Gone).run("ask").unwrap();
            assert!(
                matches!(run.result, Err(commander_core::ModuleError::Source(SourceError::Gone))),
                "{:?}",
                run.result
            );
            assert_eq!(run.outcomes, []);
            assert_eq!(run.questions, []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_form_has_four_fields() {
            let run = unanswered();
            let view = run.questions[0].view(QuestionId::new(1));
            let shapes: Vec<String> = view
                .fields
                .iter()
                .map(|field| {
                    let kind = match field.kind {
                        FieldViewKind::Text { .. } => "text",
                        FieldViewKind::Choice { .. } => "choice",
                        FieldViewKind::Secret => "secret",
                        FieldViewKind::Check { .. } => "check",
                    };
                    format!("{}:{kind}", field.id.as_str())
                })
                .collect();
            assert_eq!(shapes, ["name:text", "kind:choice", "password:secret", "open:check"]);
            assert_eq!(view.title, key("demo.ask.title"));
            let keys: Vec<AnswerKey> = view.answers.iter().map(|answer| answer.key).collect();
            assert_eq!(keys, [AnswerKey::Confirm, AnswerKey::Cancel]);
            assert_eq!(view.default, AnswerKey::Confirm);
        }

        #[test]
        fn a_taken_name_comes_from_the_listing() {
            let run = unanswered();
            let question = &run.questions[0];
            assert!(question.check(AnswerKey::Confirm, false, values("Docs", "folder", "", false)).is_ok());
            assert!(question.check(AnswerKey::Confirm, false, values("notes.txt", "folder", "", false)).is_err());
        }

        #[test]
        fn a_valid_answer_shows_the_values() {
            let run = answered(vec![confirm(values("albums", "file", CANARY, true))]);
            assert!(run.result.is_ok(), "{:?}", run.result);
            assert_eq!(
                lines(&run),
                [
                    ("demo.ask.result.name".to_owned(), Some("albums".to_owned())),
                    ("demo.ask.result.kind.file".to_owned(), None),
                    ("demo.ask.result.password.given".to_owned(), None),
                    ("demo.ask.result.open.on".to_owned(), None),
                ]
            );
            assert_eq!(check_outcome_texts(&module(), &run), []);
        }

        #[test]
        fn an_empty_password_says_none() {
            let run = answered(vec![confirm(values("albums", "folder", "", false))]);
            let keys: Vec<String> = lines(&run).into_iter().map(|(key, _)| key).collect();
            assert_eq!(
                keys,
                [
                    "demo.ask.result.name",
                    "demo.ask.result.kind.folder",
                    "demo.ask.result.password.none",
                    "demo.ask.result.open.off",
                ]
            );
        }
    }
}
