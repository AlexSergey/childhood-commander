//! The questions of a user command: whether to run its program, and what its asked placeholders are.

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::text::TextArg;
use crate::texts::{
    ANSWER_RUN_KEY, ANSWER_RUN_LABEL, FIELD_ASKED_LABEL, QUESTION_ASKED_TITLE, QUESTION_PROGRAM_NOTE,
    QUESTION_PROGRAM_TITLE, core_text,
};
use crate::user_command::{Invocation, InvocationArg};
use crate::view::Tone;

/// Title `core.question.program.title` (`name`); the body: the program, each argument as text (a path or a literal,
/// lossy), the folder, the note `core.question.program.note`; Run (`AnswerKey::Confirm`, `core.answer.run.label`,
/// letter `core.answer.run.key`, `Tone::Danger`) and Cancel as a button; the default Cancel. It is no confirmation,
/// so no setting skips it.
pub fn program_question(name: &str, invocation: &Invocation) -> Question {
    let args = invocation.args.iter().map(InvocationArg::text).collect();
    let run = Answer {
        key: AnswerKey::Confirm,
        label: core_text(ANSWER_RUN_LABEL),
        letter: Some(core_text(ANSWER_RUN_KEY)),
        tone: Tone::Danger,
    };
    Question::built(QuestionParts {
        body: QuestionBody::Program {
            name: name.to_owned(),
            program: invocation.program.to_string_lossy().into_owned(),
            args,
            folder: invocation.folder.to_string_lossy().into_owned(),
            note: core_text(QUESTION_PROGRAM_NOTE),
        },
        title: core_text(QUESTION_PROGRAM_TITLE).with("name", TextArg::Text(name.to_owned())),
        message: None,
        danger: None,
        answers: vec![run, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Cancel,
        for_all: None,
        fields: Vec::new(),
    })
}

/// Title `core.question.asked.title` (`name`), a `Form` with one text field per prompt: id `asked-<n>` from 1, label
/// `core.field.asked.label` (`prompt`), empty, `TextRule::Any`; Run (`Confirm`, `core.answer.run.label`, no letter)
/// and Cancel as a button; the default Run.
pub fn asked_question(name: &str, prompts: &[&str]) -> Question {
    let fields = prompts
        .iter()
        .enumerate()
        .map(|(at, prompt)| Field {
            id: FieldId::asked(at + 1),
            label: core_text(FIELD_ASKED_LABEL).with("prompt", TextArg::Text((*prompt).to_owned())),
            hint: None,
            kind: FieldKind::Text {
                value: String::new(),
                placeholder: None,
                select: Selection::All,
                rule: TextRule::Any,
                suggestions: Vec::new(),
            },
        })
        .collect();
    let run = Answer { key: AnswerKey::Confirm, label: core_text(ANSWER_RUN_LABEL), letter: None, tone: Tone::Normal };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_ASKED_TITLE).with("name", TextArg::Text(name.to_owned())),
        message: None,
        danger: None,
        answers: vec![run, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields,
    })
}

/// The id of the asked question's `n`-th field, from 1: `asked-<n>`.
pub fn asked_field(n: usize) -> String {
    FieldId::asked(n).as_str().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{FieldAnswer, FieldValue};
    use crate::ids::QuestionId;
    use crate::user_command::Output;
    use std::path::PathBuf;

    fn invocation() -> Invocation {
        Invocation {
            program: PathBuf::from("/bin/write-args.sh"),
            args: vec![
                InvocationArg::Literal("-n".into()),
                InvocationArg::Path(PathBuf::from("/disk/a b \"c\"\nd.txt")),
                InvocationArg::AppFile(PathBuf::from("/app/list.txt")),
            ],
            folder: PathBuf::from("/disk/home"),
            env: Vec::new(),
            output: Output::Hidden,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn cancel_is_the_default_and_run_is_dangerous() {
            let question = program_question("Write args", &invocation());
            assert_eq!(question.default(), AnswerKey::Cancel);
            let run = &question.answers()[0];
            assert_eq!((run.key, run.tone), (AnswerKey::Confirm, Tone::Danger));
            assert_eq!(question.answers()[1].key, AnswerKey::Cancel);
        }

        #[test]
        fn no_setting_skips_the_program_question() {
            assert_eq!(program_question("Write args", &invocation()).confirmation(), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_body_lists_the_program_each_argument_and_the_folder() {
            let view = program_question("Write args", &invocation()).view(QuestionId::new(1));
            assert_eq!(view.title.key().as_str(), "core.question.program.title");
            let expected = QuestionBody::Program {
                name: "Write args".to_owned(),
                program: "/bin/write-args.sh".to_owned(),
                args: vec!["-n".to_owned(), "/disk/a b \"c\"\nd.txt".to_owned(), "/app/list.txt".to_owned()],
                folder: "/disk/home".to_owned(),
                note: core_text(QUESTION_PROGRAM_NOTE),
            };
            assert_eq!(view.body, expected);
        }

        #[test]
        fn run_answers_confirm_with_r() {
            let question = program_question("Write args", &invocation());
            let run = &question.answers()[0];
            assert_eq!(run.label.key().as_str(), "core.answer.run.label");
            assert_eq!(run.letter.as_ref().map(|letter| letter.key().as_str()), Some("core.answer.run.key"));
            assert!(question.check(AnswerKey::Confirm, false, Vec::new()).is_ok());
        }

        #[test]
        fn the_asked_question_has_one_text_field_per_prompt() {
            let question = asked_question("Write args", &["Message", "Count"]);
            let view = question.view(QuestionId::new(2));
            let ids: Vec<&str> = view.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(ids, ["asked-1", "asked-2"]);
            assert_eq!(asked_field(2), "asked-2");
            let prompts: Vec<_> = view.fields.iter().map(|field| field.label.args().get("prompt").cloned()).collect();
            assert_eq!(prompts, [Some(TextArg::Text("Message".to_owned())), Some(TextArg::Text("Count".to_owned()))]);
            assert_eq!(view.default, AnswerKey::Confirm);
            let sent = |field: &str, text: &str| FieldAnswer {
                field: FieldId::new(field).unwrap(),
                value: FieldValue::Text(text.to_owned()),
            };
            let reply = question
                .check(AnswerKey::Confirm, false, vec![sent("asked-1", "hello world"), sent("asked-2", "a\nb")])
                .unwrap();
            assert_eq!(reply.values.text("asked-1"), Some("hello world"));
            assert_eq!(reply.values.text("asked-2"), Some("a\nb"));
        }
    }
}
