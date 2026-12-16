//! The values of an answer, as a step or a tool gives them, typed by the shown question's fields.

use std::collections::BTreeMap;

use commander_core::{FieldAnswer, FieldId, FieldValue, FieldViewKind, QuestionView, Secret};

use super::PlayError;

/// A field's value as a step or a tool gives it, before it is typed by the field's kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    /// A text: a text field's, a choice's value or a secret.
    Text(String),
    /// A check box's state.
    Check(bool),
}

/// The values, each typed by the kind of the shown field it names: a text, a choice's value, a secret, a check.
pub fn typed(values: &BTreeMap<String, Given>, question: &QuestionView) -> Result<Vec<FieldAnswer>, PlayError> {
    values
        .iter()
        .map(|(id, value)| {
            let not_a_field = || PlayError::NotAField { field: id.clone() };
            let field = question.fields.iter().find(|field| field.id.as_str() == id).ok_or_else(not_a_field)?;
            let typed = match (&field.kind, value) {
                (FieldViewKind::Text { .. }, Given::Text(text)) => FieldValue::Text(text.clone()),
                (FieldViewKind::Choice { .. }, Given::Text(text)) => FieldValue::Choice(text.clone()),
                (FieldViewKind::Secret, Given::Text(text)) => FieldValue::Secret(Secret::new(text.clone())),
                (FieldViewKind::Check { .. }, Given::Check(on)) => FieldValue::Check(*on),
                _ => return Err(PlayError::WrongValue { field: id.clone() }),
            };
            let field = FieldId::new(id).map_err(|_| not_a_field())?;
            Ok(FieldAnswer { field, value: typed })
        })
        .collect()
}
