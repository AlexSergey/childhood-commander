//! The `answer` step of the runner: its values typed by the shown field's kind, its report words and its JSON, a
//! secret written `<secret>` in both and never read from the raw map.

use std::collections::BTreeMap;

use commander_core::{AnswerKey, FieldAnswer, FieldId, FieldValue, FieldView, FieldViewKind, QuestionView, Secret};
use commander_sandbox::{CaseValue, Step};
use serde::Deserialize;
use serde::de::value::StrDeserializer;

/// What stands for a secret in a report line and in the JSON.
pub(crate) const MASK: &str = "<secret>";

fn field_of<'a>(question: &'a QuestionView, id: &str) -> Option<&'a FieldView> {
    question.fields.iter().find(|field| field.id.as_str() == id)
}

/// The values of an `answer` step, each typed by the kind of the field it names.
pub(crate) fn typed(values: &BTreeMap<String, CaseValue>, question: &QuestionView) -> Result<Vec<FieldAnswer>, String> {
    values
        .iter()
        .map(|(id, value)| {
            let field = field_of(question, id).ok_or_else(|| format!("`{id}` is not a field of the question"))?;
            let typed = match (&field.kind, value) {
                (FieldViewKind::Text { .. }, CaseValue::Text(text)) => FieldValue::Text(text.clone()),
                (FieldViewKind::Choice { .. }, CaseValue::Text(text)) => FieldValue::Choice(text.clone()),
                (FieldViewKind::Secret, CaseValue::Text(text)) => FieldValue::Secret(Secret::new(text.clone())),
                (FieldViewKind::Check { .. }, CaseValue::Check(on)) => FieldValue::Check(*on),
                _ => return Err(format!("`{id}` is given a value of another shape than the field takes")),
            };
            let field = FieldId::new(id).map_err(|error| format!("`{id}`: {error}"))?;
            Ok(FieldAnswer { field, value: typed })
        })
        .collect()
}

/// A step as its report line writes it: `answer confirm name=albums kind=file password=<secret> open=true`, the
/// values in the fields' order. With no question shown, only the key.
pub(crate) fn answer_words(
    answer: &str,
    for_all: bool,
    values: &BTreeMap<String, CaseValue>,
    question: Option<&QuestionView>,
) -> String {
    let mut words = vec!["answer".to_owned(), answer.to_owned()];
    if for_all {
        words.push("for-all".to_owned());
    }
    for field in question.map_or(&[][..], |question| question.fields.as_slice()) {
        let Some(value) = values.get(field.id.as_str()) else { continue };
        let shown = match (&field.kind, value) {
            (FieldViewKind::Secret, _) => MASK.to_owned(),
            (_, CaseValue::Text(text)) => text.clone(),
            (_, CaseValue::Check(on)) => on.to_string(),
        };
        words.push(format!("{}={shown}", field.id.as_str()));
    }
    words.join(" ")
}

/// The step as the JSON holds it: every secret value replaced by `<secret>`. A text of a field the question does not
/// show is masked too.
pub(crate) fn masked(step: &Step, question: Option<&QuestionView>) -> Step {
    let Step::Answer { answer, for_all, values } = step else { return step.clone() };
    let values = values
        .iter()
        .map(|(id, value)| {
            let secret = question
                .and_then(|question| field_of(question, id))
                .is_none_or(|field| matches!(field.kind, FieldViewKind::Secret));
            let value = match value {
                CaseValue::Text(_) if secret => CaseValue::Text(MASK.to_owned()),
                other => other.clone(),
            };
            (id.clone(), value)
        })
        .collect();
    Step::Answer { answer: answer.clone(), for_all: *for_all, values }
}

/// The secret values of an `answer` step: what no golden may hold.
pub(crate) fn secrets(step: &Step, question: Option<&QuestionView>) -> Vec<String> {
    let Step::Answer { values, .. } = step else { return Vec::new() };
    let secret = |id: &str| {
        question
            .and_then(|question| field_of(question, id))
            .is_none_or(|field| matches!(field.kind, FieldViewKind::Secret))
    };
    values
        .iter()
        .filter_map(|(id, value)| match value {
            CaseValue::Text(text) if secret(id) && !text.is_empty() => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The key an `answer` step names; the case file's reader already refused any other.
pub(crate) fn key(answer: &str) -> Result<AnswerKey, String> {
    AnswerKey::deserialize(StrDeserializer::<serde::de::value::Error>::new(answer))
        .map_err(|error| format!("`{answer}` is not an answer: {error}"))
}
