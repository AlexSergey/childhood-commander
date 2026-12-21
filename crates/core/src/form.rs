//! The fields of a question: what the UI draws, what it sends back and how the core checks it.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::entry::{EntryKind, split_extension};
use crate::go_to::{GoToProblem, check_folder};
use crate::ids::{IdError, check_kebab};
use crate::name_pattern::{NamePattern, PatternProblem};
use crate::names::{NameSet, check_new_name};
use crate::question::{CancelShown, Question, QuestionBody, QuestionError, QuestionParts};
use crate::secret::Secret;
use crate::text::Text;
use crate::texts::{FIELD_PROBLEM_EMPTY, core_text};
use crate::view::Tone;

/// A field's id: kebab-case, unique within its question.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct FieldId(String);

impl FieldId {
    /// A kebab-case id.
    pub fn new(id: &str) -> Result<Self, IdError> {
        check_kebab(id)?;
        Ok(Self(id.to_owned()))
    }

    /// One of the core's own ids, a kebab-case literal, so it is well formed.
    pub(crate) fn core(id: &'static str) -> Self {
        debug_assert!(check_kebab(id).is_ok(), "`{id}` is not a kebab-case field id");
        Self(id.to_owned())
    }

    /// The id of the asked question's `n`-th field: `asked-<n>`.
    pub(crate) fn asked(n: usize) -> Self {
        Self(format!("asked-{n}"))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for FieldId {
    type Error = IdError;

    fn try_from(id: String) -> Result<Self, IdError> {
        Self::new(&id)
    }
}

impl From<FieldId> for String {
    fn from(id: FieldId) -> String {
        id.0
    }
}

impl Borrow<str> for FieldId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// One field of a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its id.
    pub id: FieldId,
    /// What it is called.
    pub label: Text,
    /// A line under it.
    pub hint: Option<Text>,
    /// What it holds.
    pub kind: FieldKind,
}

/// What a field holds and how it is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// A line of text.
    Text {
        /// The value shown first.
        value: String,
        /// Shown while the value is empty.
        placeholder: Option<Text>,
        /// What of the value is selected when the dialog opens.
        select: Selection,
        /// How the core checks it; never sent to the UI.
        rule: TextRule,
        /// Texts the user may pick instead of typing, in order; empty for every field but the mask.
        suggestions: Vec<String>,
    },
    /// One of a few options.
    Choice {
        /// The options, in order.
        options: Vec<ChoiceOption>,
        /// The `value` of the option chosen first.
        selected: String,
    },
    /// A value that is never shown, logged or sent back (a password).
    Secret,
    /// A check box.
    Check {
        /// Whether it is checked first.
        on: bool,
    },
}

/// What of a text field's value is selected when the dialog opens; never sent: the view carries the range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// Nothing selected, the caret at the end.
    End,
    /// All of it.
    All,
    /// The name without its extension (`extension_of(value, kind)`).
    Stem(EntryKind),
}

/// A text field's selection as the browser takes it (`setSelectionRange`), in UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextRange {
    /// Where it starts.
    pub start: u32,
    /// Where it ends.
    pub end: u32,
}

fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

impl Selection {
    /// The selected part of `value` in UTF-16 code units: End → [len, len]; All → [0, len]; Stem(kind) → [0, the
    /// length of the name before `.` + `extension_of(value, kind)`], or All's range without an extension.
    pub fn range(self, value: &str) -> TextRange {
        let len = units(value);
        match self {
            Self::End => TextRange { start: len, end: len },
            Self::All => TextRange { start: 0, end: len },
            Self::Stem(kind) => TextRange { start: 0, end: units(split_extension(value, kind).0) },
        }
    }
}

/// One option of a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceOption {
    /// What the answer carries.
    pub value: String,
    /// What the option is called.
    pub label: Text,
}

/// How the core checks a text; never sent to the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextRule {
    /// Every text is accepted.
    Any,
    /// An empty or blank text is refused.
    Required,
    /// A name for a new item: `check_new_name` against the names taken.
    NewName {
        /// The names already in the folder.
        taken: NameSet,
    },
    /// A name pattern (the mask dialog's field): refused as `NamePattern::parse` refuses it.
    Pattern,
    /// A folder's path (Go to folder): `expand_path(text, folder, home)`, then `OutsideZones` unless a root of `roots`
    /// is above the path (`Path::starts_with`); each problem is `GoToProblem::text`.
    Folder {
        /// The folder a relative path starts from.
        folder: PathBuf,
        /// The home folder `~` stands for.
        home: PathBuf,
        /// The roots of the disk zones when asked.
        roots: Vec<PathBuf>,
    },
}

/// The field as the UI draws it: a secret has no value, a rule is not sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldView {
    /// Its id.
    pub id: FieldId,
    /// What it is called.
    pub label: Text,
    /// A line under it.
    pub hint: Option<Text>,
    /// What it holds.
    pub kind: FieldViewKind,
}

/// What a field holds, as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FieldViewKind {
    /// A line of text.
    Text {
        /// The value shown first.
        value: String,
        /// Shown while the value is empty.
        placeholder: Option<Text>,
        /// What is selected when the dialog opens.
        selection: TextRange,
        /// Texts the user may pick instead of typing, in order.
        suggestions: Vec<String>,
        /// The field completes a folder's path as typed (`complete_folder`): true for `TextRule::Folder` alone.
        completes: bool,
    },
    /// One of a few options.
    Choice {
        /// The options, in order.
        options: Vec<ChoiceOption>,
        /// The `value` of the option chosen first.
        selected: String,
    },
    /// A value that is never shown.
    Secret,
    /// A check box.
    Check {
        /// Whether it is checked first.
        on: bool,
    },
}

impl Field {
    /// What the UI draws.
    pub(crate) fn view(&self) -> FieldView {
        let kind = match &self.kind {
            FieldKind::Text { value, placeholder, select, suggestions, rule } => FieldViewKind::Text {
                value: value.clone(),
                placeholder: placeholder.clone(),
                selection: select.range(value),
                suggestions: suggestions.clone(),
                completes: matches!(rule, TextRule::Folder { .. }),
            },
            FieldKind::Choice { options, selected } => {
                FieldViewKind::Choice { options: options.clone(), selected: selected.clone() }
            }
            FieldKind::Secret => FieldViewKind::Secret,
            FieldKind::Check { on } => FieldViewKind::Check { on: *on },
        };
        FieldView { id: self.id.clone(), label: self.label.clone(), hint: self.hint.clone(), kind }
    }

    /// The texts the field's asker wrote.
    pub(crate) fn texts(&self) -> Vec<&Text> {
        let mut texts = vec![&self.label];
        texts.extend(self.hint.as_ref());
        match &self.kind {
            FieldKind::Text { placeholder, .. } => texts.extend(placeholder.as_ref()),
            FieldKind::Choice { options, .. } => texts.extend(options.iter().map(|option| &option.label)),
            FieldKind::Secret | FieldKind::Check { .. } => {}
        }
        texts
    }

    /// Whether a choice's first selection is one of its options (true for every other kind).
    pub(crate) fn selection_is_offered(&self) -> bool {
        match &self.kind {
            FieldKind::Choice { options, selected } => options.iter().any(|option| &option.value == selected),
            _ => true,
        }
    }

    /// The value as shown, for a field the UI did not send.
    fn shown(&self) -> FieldValue {
        match &self.kind {
            FieldKind::Text { value, .. } => FieldValue::Text(value.clone()),
            FieldKind::Choice { selected, .. } => FieldValue::Choice(selected.clone()),
            FieldKind::Secret => FieldValue::Secret(Secret::new(String::new())),
            FieldKind::Check { on } => FieldValue::Check(*on),
        }
    }

    /// Whether `value` is of the kind of this field and, for a choice, one of its options; the refusal names the field
    /// and what is wrong, never the value.
    fn fits(&self, value: &FieldValue) -> Result<(), String> {
        let id = self.id.as_str();
        match (&self.kind, value) {
            (FieldKind::Text { .. }, FieldValue::Text(_))
            | (FieldKind::Secret, FieldValue::Secret(_))
            | (FieldKind::Check { .. }, FieldValue::Check(_)) => Ok(()),
            (FieldKind::Choice { options, .. }, FieldValue::Choice(chosen)) => {
                if options.iter().any(|option| &option.value == chosen) {
                    Ok(())
                } else {
                    Err(format!("the choice `{id}` is not one of its options"))
                }
            }
            (kind, _) => {
                let expected = match kind {
                    FieldKind::Text { .. } => "a text",
                    FieldKind::Choice { .. } => "a choice",
                    FieldKind::Secret => "a secret",
                    FieldKind::Check { .. } => "a check",
                };
                Err(format!("the field `{id}` expects {expected}"))
            }
        }
    }

    /// The refusal of the field's rule for this value, if any.
    fn refusal(&self, value: &FieldValue) -> Option<Text> {
        let (FieldKind::Text { rule, .. }, FieldValue::Text(text)) = (&self.kind, value) else {
            return None;
        };
        match rule {
            TextRule::Any => None,
            TextRule::Required => text.trim().is_empty().then(|| core_text(FIELD_PROBLEM_EMPTY)),
            TextRule::NewName { taken } => check_new_name(text, taken).err().map(|problem| problem.text(text)),
            TextRule::Pattern => NamePattern::parse(text).err().map(PatternProblem::text),
            TextRule::Folder { folder, home, roots } => {
                check_folder(text, folder, home, roots).err().map(GoToProblem::text)
            }
        }
    }
}

/// One value the UI sends back.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldAnswer {
    /// Which field.
    pub field: FieldId,
    /// What was typed or chosen.
    pub value: FieldValue,
}

/// A value of one field.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum FieldValue {
    /// A text.
    Text(String),
    /// The `value` of the option chosen.
    Choice(String),
    /// A secret.
    Secret(#[ts(type = "string")] Secret),
    /// A check box.
    Check(bool),
}

/// A refusal under one field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldProblem {
    /// Which field.
    pub field: FieldId,
    /// Why, in the core's words.
    pub text: Text,
}

/// The checked answer handed to the asker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// The answer chosen.
    pub answer: AnswerKey,
    /// Whether "for all" was checked.
    pub for_all: bool,
    /// The checked values.
    pub values: Values,
}

/// The checked values by field; a field the UI did not send keeps its value as shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values(BTreeMap<FieldId, FieldValue>);

impl Values {
    /// The text of a text field.
    pub fn text(&self, field: &str) -> Option<&str> {
        match self.0.get(field) {
            Some(FieldValue::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The `value` of the option chosen in a choice field.
    pub fn choice(&self, field: &str) -> Option<&str> {
        match self.0.get(field) {
            Some(FieldValue::Choice(chosen)) => Some(chosen),
            _ => None,
        }
    }

    /// The secret of a secret field.
    pub fn secret(&self, field: &str) -> Option<&Secret> {
        match self.0.get(field) {
            Some(FieldValue::Secret(secret)) => Some(secret),
            _ => None,
        }
    }

    /// Whether a check field is checked.
    pub fn check(&self, field: &str) -> Option<bool> {
        match self.0.get(field) {
            Some(FieldValue::Check(on)) => Some(*on),
            _ => None,
        }
    }
}

/// Why an answer was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AnswerError {
    /// The answer is not among the offered ones.
    #[error("`{answer:?}` is not offered")]
    NotOffered {
        /// The answer sent.
        answer: AnswerKey,
    },
    /// "For all" is checked on a question that does not offer it.
    #[error("\"for all\" is not offered")]
    ForAllNotOffered,
    /// The values do not fit the fields; the reason names the field, never a value.
    #[error("the values do not fit the fields: {reason}")]
    BadValues {
        /// What is wrong, without any value sent.
        reason: String,
    },
    /// Fields the rules refuse.
    #[error("{} fields are refused", problems.len())]
    Fields {
        /// One refusal per field, in field order.
        problems: Vec<FieldProblem>,
    },
}

/// Checks what the UI sent against the fields: the shape first (`BadValues`), then each field's rule in field order
/// (`Fields` with every refusal). On success every field has a value: as sent, or as shown when not sent.
pub(crate) fn check_values(fields: &[Field], sent: Vec<FieldAnswer>) -> Result<Values, AnswerError> {
    let mut sent_by_field: BTreeMap<FieldId, FieldValue> = BTreeMap::new();
    for FieldAnswer { field, value } in sent {
        let Some(known) = fields.iter().find(|known| known.id == field) else {
            return Err(AnswerError::BadValues { reason: format!("there is no field `{}`", field.as_str()) });
        };
        known.fits(&value).map_err(|reason| AnswerError::BadValues { reason })?;
        if sent_by_field.contains_key(&field) {
            return Err(AnswerError::BadValues { reason: format!("the field `{}` is sent twice", field.as_str()) });
        }
        sent_by_field.insert(field, value);
    }
    let mut values = BTreeMap::new();
    let mut problems = Vec::new();
    for field in fields {
        let value = sent_by_field.remove(field.id.as_str()).unwrap_or_else(|| field.shown());
        if let Some(text) = field.refusal(&value) {
            problems.push(FieldProblem { field: field.id.clone(), text });
        }
        values.insert(field.id.clone(), value);
    }
    if problems.is_empty() { Ok(Values(values)) } else { Err(AnswerError::Fields { problems }) }
}

/// A module's form: Confirm (label `confirm`, no letter, `Normal`) and Cancel, default Confirm, body `Form`, no
/// "for all"; refused as `Question::new` refuses (a field twice, a choice selecting no option).
pub fn form_question(
    title: Text,
    message: Option<Text>,
    fields: Vec<Field>,
    confirm: Text,
) -> Result<Question, QuestionError> {
    let confirm = Answer { key: AnswerKey::Confirm, label: confirm, letter: None, tone: Tone::Normal };
    Question::new(QuestionParts {
        body: QuestionBody::Form,
        title,
        message,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextKey;

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    /// A Go to folder field from `/r/home/work`, home `/r/home`, over `roots`.
    fn folder_field(roots: &[&str]) -> Field {
        let rule = TextRule::Folder {
            folder: PathBuf::from("/r/home/work"),
            home: PathBuf::from("/r/home"),
            roots: roots.iter().map(PathBuf::from).collect(),
        };
        Field {
            id: FieldId::new("folder").unwrap(),
            label: text("core.field.go-to.label"),
            hint: None,
            kind: FieldKind::Text {
                value: String::new(),
                placeholder: None,
                select: Selection::All,
                rule,
                suggestions: Vec::new(),
            },
        }
    }

    fn folder_sent(typed: &str) -> Vec<FieldAnswer> {
        vec![FieldAnswer { field: FieldId::new("folder").unwrap(), value: FieldValue::Text(typed.to_owned()) }]
    }

    mod negative {
        use super::*;

        #[test]
        fn a_field_id_must_be_kebab_case() {
            assert!(FieldId::new("Name").is_err());
            assert!(FieldId::new("a_b").is_err());
            assert!(FieldId::new("").is_err());
        }

        #[test]
        fn deserializing_a_bad_field_id_fails() {
            assert!(serde_json::from_str::<FieldId>("\"Name\"").is_err());
            assert!(serde_json::from_str::<FieldId>("\"\"").is_err());
            let answer = r#"{"field":"a_b","value":{"kind":"check","value":true}}"#;
            assert!(serde_json::from_str::<FieldAnswer>(answer).is_err());
        }

        #[test]
        fn a_folders_stem_keeps_its_dot() {
            let range = Selection::Stem(EntryKind::Folder).range("my.photos");
            assert_eq!(range, TextRange { start: 0, end: 9 });
        }

        #[test]
        fn a_folder_rule_refuses_a_path_outside_every_root() {
            let fields = [folder_field(&["/r"])];
            let refused = check_values(&fields, folder_sent("/etc")).unwrap_err();
            let AnswerError::Fields { problems } = refused else { unreachable!("{refused:?}") };
            assert_eq!(
                problems,
                [FieldProblem { field: fields[0].id.clone(), text: text("core.field.problem.go-to.outside-zones") }]
            );
        }

        #[test]
        fn a_folder_rule_says_each_problem_under_the_field() {
            let fields = [folder_field(&["/"])];
            for (typed, key) in [
                (" ", "core.field.problem.go-to.empty"),
                ("~root", "core.field.problem.go-to.other-user"),
                ("smb://s/x", "core.field.problem.go-to.url"),
            ] {
                let refused = check_values(&fields, folder_sent(typed)).unwrap_err();
                let AnswerError::Fields { problems } = refused else { unreachable!("{refused:?}") };
                assert_eq!(problems, [FieldProblem { field: fields[0].id.clone(), text: text(key) }], "{typed:?}");
            }
        }

        #[test]
        fn a_dot_file_has_no_extension_to_leave_out() {
            let range = Selection::Stem(EntryKind::File).range(".profile");
            assert_eq!(range, TextRange { start: 0, end: 8 });
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_folder_rule_takes_a_path_below_a_root() {
            let fields = [folder_field(&["/r", "/Volumes/Stick"])];
            for typed in ["/r", "~/docs", "../x", "/Volumes/Stick/a/"] {
                let values = check_values(&fields, folder_sent(typed)).unwrap();
                assert_eq!(values.text("folder"), Some(typed), "{typed:?}");
            }
        }

        #[test]
        fn a_text_view_carries_its_suggestions() {
            let field = Field {
                id: FieldId::new("mask").unwrap(),
                label: text("demo.field.label"),
                hint: None,
                kind: FieldKind::Text {
                    value: String::new(),
                    placeholder: None,
                    select: Selection::All,
                    rule: TextRule::Any,
                    suggestions: vec!["*.md".to_owned(), "*.jpg".to_owned()],
                },
            };
            let FieldViewKind::Text { suggestions, .. } = field.view().kind else {
                unreachable!("a text field shows as a text view");
            };
            assert_eq!(suggestions, ["*.md", "*.jpg"]);
        }

        #[test]
        fn suggestions_are_sent_on_the_wire() {
            let kind = FieldViewKind::Text {
                value: "a".to_owned(),
                placeholder: None,
                selection: TextRange { start: 0, end: 1 },
                suggestions: vec!["*.md".to_owned()],
                completes: false,
            };
            assert_eq!(
                serde_json::to_string(&kind).unwrap(),
                r#"{"kind":"text","value":"a","placeholder":null,"selection":{"start":0,"end":1},"suggestions":["*.md"],"completes":false}"#
            );
        }

        #[test]
        fn only_a_folder_field_completes() {
            let field = |rule| Field {
                id: FieldId::new("f").unwrap(),
                label: text("demo.field.label"),
                hint: None,
                kind: FieldKind::Text {
                    value: String::new(),
                    placeholder: None,
                    select: Selection::All,
                    rule,
                    suggestions: Vec::new(),
                },
            };
            let completes = |rule| match field(rule).view().kind {
                FieldViewKind::Text { completes, .. } => completes,
                other => unreachable!("{other:?}"),
            };
            let folder = TextRule::Folder { folder: "/a".into(), home: "/h".into(), roots: vec!["/".into()] };
            assert!(!completes(TextRule::Any));
            assert!(completes(folder));
        }

        #[test]
        fn a_field_id_round_trips_as_a_string() {
            let id = FieldId::new("new-name").unwrap();
            assert_eq!(serde_json::to_string(&id).unwrap(), "\"new-name\"");
            assert_eq!(serde_json::from_str::<FieldId>("\"new-name\"").unwrap(), id);
        }

        #[test]
        fn a_form_has_confirm_then_cancel() {
            let question = form_question(text("demo.form.title"), None, Vec::new(), text("demo.form.confirm")).unwrap();
            let keys: Vec<AnswerKey> = question.answers().iter().map(|answer| answer.key).collect();
            assert_eq!(keys, [AnswerKey::Confirm, AnswerKey::Cancel]);
            assert_eq!(question.default(), AnswerKey::Confirm);
            assert_eq!(question.answers()[0].letter, None);
            assert_eq!(question.body(), &QuestionBody::Form);
        }

        #[test]
        fn each_selection_gives_its_range() {
            assert_eq!(Selection::End.range("photo.jpg"), TextRange { start: 9, end: 9 });
            assert_eq!(Selection::All.range("photo.jpg"), TextRange { start: 0, end: 9 });
            assert_eq!(Selection::Stem(EntryKind::File).range("photo.jpg"), TextRange { start: 0, end: 5 });
            assert_eq!(Selection::Stem(EntryKind::Folder).range("docs"), TextRange { start: 0, end: 4 });
        }

        #[test]
        fn a_range_counts_utf16_code_units() {
            let range = Selection::Stem(EntryKind::File).range("é😀.txt");
            assert_eq!(range, TextRange { start: 0, end: 3 });
        }
    }
}
