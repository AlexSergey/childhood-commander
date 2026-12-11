//! A questions port that answers by script and records what was asked.

use std::collections::VecDeque;
use std::sync::Mutex;

use commander_core::{AnswerError, AnswerKey, FieldAnswer, Question, Questions, Reply, Unanswered};

use crate::lock::locked;

/// One scripted reply: an answer the question's `check` judges, or no answer.
#[derive(Clone, Debug)]
pub enum ScriptedReply {
    /// An answer as the UI would send it.
    Answer {
        /// The key chosen.
        answer: AnswerKey,
        /// Whether "for all" is checked.
        for_all: bool,
        /// The values sent.
        values: Vec<FieldAnswer>,
    },
    /// No answer, for this reason.
    Unanswered(Unanswered),
}

impl ScriptedReply {
    /// `answer` without "for all" and without values.
    pub fn key(answer: AnswerKey) -> ScriptedReply {
        ScriptedReply::Answer { answer, for_all: false, values: Vec::new() }
    }
}

/// Answers by script: each question takes the next reply; an answer is checked with `Question::check` — a refused one
/// is recorded and the next reply is tried on the same question; Cancel is `Err(Cancelled)`; no reply left is
/// `Err(Cancelled)`. Implements `Questions`.
#[derive(Debug)]
pub struct ScriptedQuestions {
    replies: Mutex<VecDeque<ScriptedReply>>,
    asked: Mutex<Vec<Question>>,
    refused: Mutex<Vec<AnswerError>>,
}

impl ScriptedQuestions {
    /// Answers with `replies`, in order.
    pub fn new(replies: Vec<ScriptedReply>) -> ScriptedQuestions {
        ScriptedQuestions {
            replies: Mutex::new(replies.into()),
            asked: Mutex::new(Vec::new()),
            refused: Mutex::new(Vec::new()),
        }
    }

    /// Every question asked, in order.
    pub fn questions(&self) -> Vec<Question> {
        locked(&self.asked).clone()
    }

    /// Every scripted answer `check` refused, in order.
    pub fn refused(&self) -> Vec<AnswerError> {
        locked(&self.refused).clone()
    }
}

impl Questions for ScriptedQuestions {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        locked(&self.asked).push(question.clone());
        loop {
            let (answer, for_all, values) = match locked(&self.replies).pop_front() {
                None => return Err(Unanswered::Cancelled),
                Some(ScriptedReply::Unanswered(why)) => return Err(why),
                Some(ScriptedReply::Answer { answer, for_all, values }) => (answer, for_all, values),
            };
            match question.check(answer, for_all, values) {
                Ok(reply) if reply.answer == AnswerKey::Cancel => return Err(Unanswered::Cancelled),
                Ok(reply) => return Ok(reply),
                Err(refusal) => locked(&self.refused).push(refusal),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{
        AnswerError, AnswerKey, DeleteMode, Field, FieldAnswer, FieldId, FieldKind, FieldValue, Question, Questions,
        Selection, Text, TextKey, TextRule, Unanswered, delete_question, form_question,
    };

    use super::{ScriptedQuestions, ScriptedReply};

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    fn named_form() -> Question {
        let field = Field {
            id: FieldId::new("name").unwrap(),
            label: text("demo.form.label"),
            hint: None,
            kind: FieldKind::Text {
                value: String::new(),
                placeholder: None,
                select: Selection::All,
                rule: TextRule::Required,
                suggestions: Vec::new(),
            },
        };
        form_question(text("demo.form.title"), None, vec![field], text("demo.form.confirm")).unwrap()
    }

    fn trash() -> Question {
        delete_question(DeleteMode::Trash, 1, None, vec!["a".to_owned()])
    }

    fn name(value: &str) -> ScriptedReply {
        let values =
            vec![FieldAnswer { field: FieldId::new("name").unwrap(), value: FieldValue::Text(value.to_owned()) }];
        ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_missing_reply_is_cancelled() {
            let script = ScriptedQuestions::new(Vec::new());
            assert_eq!(script.ask(trash()), Err(Unanswered::Cancelled));
            assert_eq!(script.questions().len(), 1);
        }

        #[test]
        fn a_scripted_cancel_is_cancelled() {
            let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Cancel)]);
            assert_eq!(script.ask(trash()), Err(Unanswered::Cancelled));
        }

        #[test]
        fn a_refused_answer_is_recorded_and_the_next_reply_is_tried() {
            let script = ScriptedQuestions::new(vec![name(""), name("Photos")]);
            let reply = script.ask(named_form()).unwrap();
            assert_eq!(reply.values.text("name"), Some("Photos"));
            let refused = script.refused();
            assert_eq!(refused.len(), 1);
            assert!(matches!(refused[0], AnswerError::Fields { .. }));
            assert_eq!(script.questions().len(), 1);
        }

        #[test]
        fn an_answer_that_is_not_offered_is_recorded_as_refused() {
            let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Replace)]);
            assert_eq!(script.ask(trash()), Err(Unanswered::Cancelled));
            assert_eq!(script.refused(), [AnswerError::NotOffered { answer: AnswerKey::Replace }]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn replies_come_in_order_and_each_question_is_recorded() {
            let script = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm), name("Photos")]);
            assert_eq!(script.ask(trash()).unwrap().answer, AnswerKey::Confirm);
            assert_eq!(script.ask(named_form()).unwrap().values.text("name"), Some("Photos"));
            assert_eq!(script.questions(), [trash(), named_form()]);
            assert_eq!(script.refused().len(), 0);
        }

        #[test]
        fn an_unanswered_reply_is_passed_on() {
            let script = ScriptedQuestions::new(vec![ScriptedReply::Unanswered(Unanswered::ShutDown)]);
            assert_eq!(script.ask(trash()), Err(Unanswered::ShutDown));
        }
    }
}
