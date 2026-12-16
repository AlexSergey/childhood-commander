//! `answer`: the agent's answer to the shown question, always as the agent of its own session. The engine checks on
//! the shown question whether the agent may give it; `agentMay` is advice, never the guard.

use std::collections::BTreeMap;

use commander_core::{AnswerKey, Answerer, CommandError, FieldViewKind, QuestionId, QuestionView};
use serde_json::{Map, Value};

use super::refused::{self, ToolRefusal, of_play};
use super::{Answered, acts};
use crate::player::{Call, Given, Witness, typed};
use crate::session::Session;

/// What a field's value is written as in the session's list when it must not be shown.
const HIDDEN: &str = "<secret>";

/// `answer`: refused `no-question` when none is shown, `bad-answer` when a value does not fit the shown question's
/// fields; else played as `Answerer::Agent` of this session, whatever the arguments say.
pub(super) fn answer(session: &mut Session<'_>, arguments: &Map<String, Value>, witness: &mut dyn Witness) -> Answered {
    let snapshot = session.engine().peek().map_err(|error| ToolRefusal::of_error(&error))?;
    let shown = snapshot.question.ok_or_else(refused::no_question)?;
    let question = arguments
        .get("question")
        .and_then(Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
        .map(QuestionId::new)
        .ok_or_else(|| ToolRefusal::of_error(&CommandError::BadAnswer))?;
    let answer = key(arguments).ok_or_else(|| ToolRefusal::of_error(&CommandError::BadAnswer))?;
    let for_all = arguments.get("forAll").and_then(Value::as_bool).unwrap_or(false);
    let values = typed(&given(arguments), &shown).map_err(|error| of_play(&error))?;
    let by = Answerer::Agent { session: session.id() };
    acts::play(session, Call::Answer { by, question, answer, for_all, values }, witness)
}

/// The answer's key, as the schema allows it.
fn key(arguments: &Map<String, Value>) -> Option<AnswerKey> {
    serde_json::from_value(arguments.get("answer")?.clone()).ok()
}

/// The values as the agent gave them: a text or a check's state.
fn given(arguments: &Map<String, Value>) -> BTreeMap<String, Given> {
    let Some(Value::Object(values)) = arguments.get("values") else { return BTreeMap::new() };
    values
        .iter()
        .filter_map(|(field, value)| {
            let given = match value {
                Value::String(text) => Given::Text(text.clone()),
                Value::Bool(on) => Given::Check(*on),
                _ => return None,
            };
            Some((field.clone(), given))
        })
        .collect()
}

/// The note's details: the question's id, the answer's key, `for-all` when set, then `field=value` for each value in
/// the shown question's field order, a secret's and a field the question does not show as `field=<secret>`.
pub(super) fn details(arguments: &Map<String, Value>, shown: Option<&QuestionView>) -> Vec<String> {
    let mut details: Vec<String> = ["question", "answer"]
        .iter()
        .filter_map(|name| match arguments.get(*name)? {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .collect();
    if arguments.get("forAll").and_then(Value::as_bool) == Some(true) {
        details.push("for-all".to_owned());
    }
    let values = given(arguments);
    let fields = shown.map_or(&[][..], |question| question.fields.as_slice());
    for field in fields {
        if let Some(value) = values.get(field.id.as_str()) {
            let written = match (&field.kind, value) {
                (FieldViewKind::Secret, _) => HIDDEN.to_owned(),
                (_, Given::Text(text)) => text.clone(),
                (_, Given::Check(on)) => on.to_string(),
            };
            details.push(format!("{}={written}", field.id.as_str()));
        }
    }
    let is_shown = |id: &str| fields.iter().any(|field| field.id.as_str() == id);
    details.extend(values.keys().filter(|id| !is_shown(id)).map(|id| format!("{id}={HIDDEN}")));
    details
}
