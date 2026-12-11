//! A value typed in a secret field (a password).

use std::fmt;

use serde::Deserialize;
use ts_rs::TS;

/// Typed in a secret field. Never logged, journaled, shown or sent back: no `Serialize`, no `Display`.
#[derive(Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct Secret(String);

impl Secret {
    /// Wraps a typed value.
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The one way to read it; the caller must not log, journal or show what it reads.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(…)")
    }
}

#[cfg(test)]
mod tests {
    use crate::answer::AnswerKey;
    use crate::form::{
        AnswerError, Field, FieldAnswer, FieldId, FieldKind, FieldValue, Selection, TextRule, form_question,
    };
    use crate::ids::QuestionId;
    use crate::secret::Secret;
    use crate::text::{Text, TextKey};

    const CANARY: &str = "canary-7f3a";

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    fn field(id: &str, kind: FieldKind) -> Field {
        Field { id: FieldId::new(id).unwrap(), label: text("demo.form.label"), hint: None, kind }
    }

    fn required_text(id: &str) -> Field {
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        field(id, kind)
    }

    fn sent(id: &str, value: FieldValue) -> FieldAnswer {
        FieldAnswer { field: FieldId::new(id).unwrap(), value }
    }

    fn canary() -> Secret {
        Secret::new(CANARY.to_owned())
    }

    mod negative {
        use super::*;

        #[test]
        fn debug_never_shows_a_secret() {
            assert_eq!(format!("{:?}", canary()), "Secret(…)");
            assert_eq!(format!("{:#?}", canary()), "Secret(…)");
        }

        #[test]
        fn values_debug_never_shows_a_secret() {
            let fields = vec![field("password", FieldKind::Secret)];
            let question = form_question(text("demo.form.title"), None, fields, text("demo.form.confirm")).unwrap();
            let reply = question
                .check(AnswerKey::Confirm, false, vec![sent("password", FieldValue::Secret(canary()))])
                .unwrap();
            assert!(!format!("{reply:?}").contains(CANARY));
            assert!(!format!("{:?}", sent("password", FieldValue::Secret(canary()))).contains(CANARY));
        }

        #[test]
        fn a_refusal_under_a_secret_never_quotes_it() {
            let fields = vec![field("password", FieldKind::Secret), required_text("name")];
            let question = form_question(text("demo.form.title"), None, fields, text("demo.form.confirm")).unwrap();
            let refused = question
                .check(AnswerKey::Confirm, false, vec![sent("password", FieldValue::Secret(canary()))])
                .unwrap_err();
            assert!(!format!("{refused:?}").contains(CANARY));
            let AnswerError::Fields { problems } = refused else { unreachable!() };
            assert_eq!(problems.len(), 1);
            for problem in problems {
                assert!(!serde_json::to_string(&problem).unwrap().contains(CANARY));
            }
        }

        #[test]
        fn a_view_of_a_secret_field_has_no_value() {
            let fields = vec![field("password", FieldKind::Secret)];
            let question = form_question(text("demo.form.title"), None, fields, text("demo.form.confirm")).unwrap();
            let json = serde_json::to_value(question.view(QuestionId::new(1))).unwrap();
            assert_eq!(json["fields"][0]["kind"]["kind"], "secret");
            assert!(json["fields"][0]["kind"].get("value").is_none());
            assert!(!json.to_string().contains(CANARY));
        }

        #[test]
        fn a_bad_values_reason_never_quotes_a_secret() {
            let fields = vec![required_text("name"), field("password", FieldKind::Secret)];
            let question = form_question(text("demo.form.title"), None, fields, text("demo.form.confirm")).unwrap();
            let wrong_kinds = [
                sent("name", FieldValue::Secret(canary())),
                sent("password", FieldValue::Text(CANARY.to_owned())),
                sent("password", FieldValue::Choice(CANARY.to_owned())),
            ];
            for wrong in wrong_kinds {
                let refused = question.check(AnswerKey::Confirm, false, vec![wrong]).unwrap_err();
                let AnswerError::BadValues { reason } = &refused else { unreachable!() };
                assert!(!reason.contains(CANARY));
                assert!(!format!("{refused:?}").contains(CANARY));
                assert!(!refused.to_string().contains(CANARY));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn expose_reads_it() {
            assert_eq!(canary().expose(), CANARY);
            let read: FieldValue = serde_json::from_str(r#"{"kind":"secret","value":"x"}"#).unwrap();
            assert_eq!(read, FieldValue::Secret(Secret::new("x".to_owned())));
        }
    }
}
