//! The dialog that selects or unselects the entries a mask matches.

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::entry::EntryKind;
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::panel::EntryView;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{
    ANSWER_SELECT_LABEL, ANSWER_UNSELECT_LABEL, FIELD_MASK_FOLDERS_LABEL, FIELD_MASK_HINT, FIELD_MASK_LABEL,
    QUESTION_SELECT_BY_MASK_TITLE, QUESTION_UNSELECT_BY_MASK_TITLE, core_text,
};
use crate::view::Tone;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the matches do to the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MaskMode {
    /// The matches join the selection.
    Add,
    /// The matches leave the selection.
    Remove,
}

/// The id of the mask question's text field.
pub const MASK_FIELD: &str = "mask";

/// The id of the mask dialog's check box.
pub const MASK_FOLDERS_FIELD: &str = "folders";

/// The mask the dialog starts with: `*.ext` for a file under the cursor whose extension holds no mask character
/// and no surrounding whitespace, else `*.txt`.
pub fn mask_proposal(cursor: Option<&EntryView>) -> String {
    match cursor {
        Some(EntryView { kind: EntryKind::File, extension: Some(extension), .. })
            if extension.trim() == extension && !extension.contains(['*', '?', ';', '|']) =>
        {
            format!("*.{extension}")
        }
        _ => "*.txt".to_owned(),
    }
}

/// A form with a text field `mask` showing `proposal`, selected whole, checked as a name pattern and suggesting
/// `recent` (newest first), then a check box `folders` (off); Confirm (`Select` or `Unselect` by `mode`) and Cancel,
/// the default Confirm. It is no confirmation, so no setting skips it.
pub fn mask_question(mode: MaskMode, proposal: &str, recent: &[String]) -> Question {
    let (title, label) = match mode {
        MaskMode::Add => (QUESTION_SELECT_BY_MASK_TITLE, ANSWER_SELECT_LABEL),
        MaskMode::Remove => (QUESTION_UNSELECT_BY_MASK_TITLE, ANSWER_UNSELECT_LABEL),
    };
    let confirm = Answer { key: AnswerKey::Confirm, label: core_text(label), letter: None, tone: Tone::Normal };
    let field = Field {
        id: FieldId::core(MASK_FIELD),
        label: core_text(FIELD_MASK_LABEL),
        hint: Some(core_text(FIELD_MASK_HINT)),
        kind: FieldKind::Text {
            value: proposal.to_owned(),
            placeholder: None,
            select: Selection::All,
            rule: TextRule::Pattern,
            suggestions: recent.to_vec(),
        },
    };
    let folders = Field {
        id: FieldId::core(MASK_FOLDERS_FIELD),
        label: core_text(FIELD_MASK_FOLDERS_LABEL),
        hint: None,
        kind: FieldKind::Check { on: false },
    };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(title),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: vec![field, folders],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{AnswerError, FieldAnswer, FieldProblem, FieldValue, FieldViewKind, TextRange};
    use crate::ids::{EntryId, QuestionId};
    use crate::question::QuestionView;
    use crate::texts::{FIELD_PROBLEM_PATTERN_EMPTY, FIELD_PROBLEM_PATTERN_TWO_BARS};

    fn entry(name: &str, kind: EntryKind) -> EntryView {
        let extension = crate::entry::extension_of(name, kind).map(str::to_owned);
        EntryView {
            id: EntryId::new(1),
            name: name.to_owned(),
            kind,
            size: crate::SizeView::Unknown,
            extension,
            modified: None,
            hidden: false,
            selected: false,
        }
    }

    fn proposed(name: &str, kind: EntryKind) -> String {
        mask_proposal(Some(&entry(name, kind)))
    }

    fn sent(value: &str) -> Vec<FieldAnswer> {
        vec![FieldAnswer { field: FieldId::new(MASK_FIELD).unwrap(), value: FieldValue::Text(value.to_owned()) }]
    }

    fn view(mode: MaskMode) -> QuestionView {
        mask_question(mode, "*.jpg", &[]).view(QuestionId::new(1))
    }

    mod negative {
        use super::*;

        #[test]
        fn the_folders_box_is_off() {
            let view = view(MaskMode::Add);
            assert_eq!(view.fields[1].kind, FieldViewKind::Check { on: false });
        }

        #[test]
        fn no_recent_mask_gives_no_suggestion() {
            let FieldViewKind::Text { suggestions, .. } = &view(MaskMode::Add).fields[0].kind else {
                unreachable!("the mask is a text field");
            };
            assert_eq!(suggestions, &Vec::<String>::new());
        }

        #[test]
        fn proposes_txt_for_a_folder_a_link_the_parent_row_and_no_cursor() {
            assert_eq!(proposed("photos.d", EntryKind::Folder), "*.txt");
            assert_eq!(proposed("l.jpg", EntryKind::Link), "*.txt");
            assert_eq!(proposed("..", EntryKind::Parent), "*.txt");
            assert_eq!(mask_proposal(None), "*.txt");
        }

        #[test]
        fn proposes_txt_for_a_file_without_an_extension() {
            assert_eq!(proposed("README", EntryKind::File), "*.txt");
            assert_eq!(proposed(".zshrc", EntryKind::File), "*.txt");
        }

        #[test]
        fn proposes_txt_for_an_extension_holding_a_mask_character() {
            assert_eq!(proposed("a.b;c", EntryKind::File), "*.txt");
            assert_eq!(proposed("a.b*", EntryKind::File), "*.txt");
        }

        #[test]
        fn proposes_txt_for_an_extension_with_surrounding_whitespace() {
            assert_eq!(proposed("a. b", EntryKind::File), "*.txt");
            assert_eq!(proposed("a.b ", EntryKind::File), "*.txt");
            assert_eq!(proposed("a. ", EntryKind::File), "*.txt");
        }

        #[test]
        fn proposes_txt_for_a_name_ending_in_a_dot() {
            assert_eq!(proposed("a.", EntryKind::File), "*.txt");
        }

        #[test]
        fn a_bad_mask_is_refused_under_the_field() {
            let refused = mask_question(MaskMode::Add, "*.txt", &[]).check(AnswerKey::Confirm, false, sent("*|a|b"));
            let problem = FieldProblem {
                field: FieldId::new(MASK_FIELD).unwrap(),
                text: core_text(FIELD_PROBLEM_PATTERN_TWO_BARS),
            };
            assert_eq!(refused, Err(AnswerError::Fields { problems: vec![problem] }));
        }

        #[test]
        fn an_empty_mask_is_refused() {
            let refused = mask_question(MaskMode::Add, "*.txt", &[]).check(AnswerKey::Confirm, false, sent("  "));
            let problem =
                FieldProblem { field: FieldId::new(MASK_FIELD).unwrap(), text: core_text(FIELD_PROBLEM_PATTERN_EMPTY) };
            assert_eq!(refused, Err(AnswerError::Fields { problems: vec![problem] }));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn proposes_the_cursor_files_extension() {
            assert_eq!(proposed("a.jpg", EntryKind::File), "*.jpg");
            assert_eq!(proposed("A.JPG", EntryKind::File), "*.JPG");
        }

        #[test]
        fn proposes_the_last_extension_of_a_dotted_name() {
            assert_eq!(proposed("a.tar.gz", EntryKind::File), "*.gz");
        }

        #[test]
        fn the_question_holds_the_proposal_all_selected() {
            let view = view(MaskMode::Add);
            assert_eq!(view.body, QuestionBody::Form);
            assert_eq!(view.fields.len(), 2);
            let field = &view.fields[0];
            assert_eq!(field.id.as_str(), MASK_FIELD);
            assert_eq!(field.label, core_text(FIELD_MASK_LABEL));
            assert_eq!(field.hint, Some(core_text(FIELD_MASK_HINT)));
            assert_eq!(
                field.kind,
                FieldViewKind::Text {
                    value: "*.jpg".to_owned(),
                    placeholder: None,
                    selection: TextRange { start: 0, end: 5 },
                    suggestions: Vec::new(),
                    completes: false,
                }
            );
            let keys: Vec<AnswerKey> = view.answers.iter().map(|answer| answer.key).collect();
            assert_eq!(keys, [AnswerKey::Confirm, AnswerKey::Cancel]);
            assert_eq!(view.default, AnswerKey::Confirm);
        }

        #[test]
        fn the_recent_masks_are_the_fields_suggestions_newest_first() {
            let recent = ["*.md".to_owned(), "*.jpg".to_owned()];
            let view = mask_question(MaskMode::Add, "*.txt", &recent).view(QuestionId::new(1));
            let FieldViewKind::Text { suggestions, .. } = &view.fields[0].kind else {
                unreachable!("the mask is a text field");
            };
            assert_eq!(suggestions, &recent);
        }

        #[test]
        fn the_question_holds_the_mask_then_the_folders_box() {
            let view = view(MaskMode::Add);
            let ids: Vec<&str> = view.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(ids, [MASK_FIELD, MASK_FOLDERS_FIELD]);
            assert_eq!(view.fields[1].label.key().as_str(), "core.field.mask-folders.label");
        }

        #[test]
        fn a_checked_box_is_answered_true() {
            let mut answers = sent("*.txt");
            answers
                .push(FieldAnswer { field: FieldId::new(MASK_FOLDERS_FIELD).unwrap(), value: FieldValue::Check(true) });
            let reply = mask_question(MaskMode::Add, "*.txt", &[]).check(AnswerKey::Confirm, false, answers).unwrap();
            assert_eq!(reply.values.check(MASK_FOLDERS_FIELD), Some(true));
        }

        #[test]
        fn the_title_and_the_confirm_follow_the_mode() {
            let add = view(MaskMode::Add);
            assert_eq!(add.title.key().as_str(), "core.question.select-by-mask.title");
            assert_eq!(add.answers[0].label.key().as_str(), "core.answer.select.label");
            let remove = view(MaskMode::Remove);
            assert_eq!(remove.title.key().as_str(), "core.question.unselect-by-mask.title");
            assert_eq!(remove.answers[0].label.key().as_str(), "core.answer.unselect.label");
        }

        #[test]
        fn a_good_mask_is_answered_as_typed() {
            let reply = mask_question(MaskMode::Add, "*.txt", &[])
                .check(AnswerKey::Confirm, false, sent("*.txt;*.md"))
                .unwrap();
            assert_eq!(reply.values.text(MASK_FIELD), Some("*.txt;*.md"));
        }

        #[test]
        fn mask_mode_is_kebab_case_on_the_wire() {
            assert_eq!(serde_json::to_string(&MaskMode::Add).unwrap(), r#""add""#);
            assert_eq!(serde_json::to_string(&MaskMode::Remove).unwrap(), r#""remove""#);
            assert_eq!(serde_json::from_str::<MaskMode>(r#""add""#).unwrap(), MaskMode::Add);
            assert_eq!(serde_json::from_str::<MaskMode>(r#""remove""#).unwrap(), MaskMode::Remove);
        }
    }
}
