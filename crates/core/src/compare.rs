//! Comparing two listings: which entries differ, and the form that asks how.

use std::collections::HashMap;

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::entry::EntryKind;
use crate::form::{ChoiceOption, Field, FieldId, FieldKind, Values};
use crate::ids::EntryId;
use crate::names::fold_name;
use crate::panel::EntryView;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{
    ANSWER_COMPARE_LABEL, FIELD_DIFFER_LABEL, FIELD_DIFFER_OPTION_DATE, FIELD_DIFFER_OPTION_NEWER,
    FIELD_DIFFER_OPTION_NONE, FIELD_DIFFER_OPTION_SIZE, FIELD_FOLDERS_TOO_LABEL, FIELD_IGNORE_CASE_LABEL,
    QUESTION_COMPARE_TITLE, core_text,
};
use crate::view::Tone;

/// What `Differ` adds to the entries the other side lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Differ {
    /// A file both sides have, when the sizes differ.
    Size,
    /// A file both sides have, when the dates differ.
    Date,
    /// A file both sides have, in the panel whose copy is newer.
    Newer,
}

/// How names are paired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareCase {
    /// Names differing only in case are one name.
    Ignore,
    /// Names are compared as they are.
    Match,
}

/// The compare's options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompareOptions {
    /// What to select among the files both sides have; `None`: only the entries the other side lacks.
    pub differ: Option<Differ>,
    /// Whether folders the other side lacks are taken too.
    pub folders: bool,
    /// How names are paired.
    pub case: CompareCase,
}

impl Default for CompareOptions {
    fn default() -> Self {
        Self { differ: Some(Differ::Newer), folders: false, case: CompareCase::Ignore }
    }
}

/// The id of the compare form's choice of what else to select.
pub const COMPARE_DIFFER_FIELD: &str = "differ";

/// The id of the compare form's check box that takes folders too.
pub const COMPARE_FOLDERS_FIELD: &str = "folders";

/// The id of the compare form's check box that ignores the case of names.
pub const COMPARE_CASE_FIELD: &str = "ignore-case";

const NONE: &str = "none";
const SIZE: &str = "size";
const DATE: &str = "date";
const NEWER: &str = "newer";

fn differ_value(differ: Option<Differ>) -> &'static str {
    match differ {
        None => NONE,
        Some(Differ::Size) => SIZE,
        Some(Differ::Date) => DATE,
        Some(Differ::Newer) => NEWER,
    }
}

/// The form: a choice `differ` (`none`, `size`, `date`, `newer`), check boxes `folders` and `ignore-case`, each set
/// from `options`; Compare and Cancel, the default Compare. It is no confirmation, so no setting skips it.
pub fn compare_question(options: CompareOptions) -> Question {
    let option = |value: &str, label| ChoiceOption { value: value.to_owned(), label: core_text(label) };
    let differ = Field {
        id: FieldId::core(COMPARE_DIFFER_FIELD),
        label: core_text(FIELD_DIFFER_LABEL),
        hint: None,
        kind: FieldKind::Choice {
            options: vec![
                option(NONE, FIELD_DIFFER_OPTION_NONE),
                option(SIZE, FIELD_DIFFER_OPTION_SIZE),
                option(DATE, FIELD_DIFFER_OPTION_DATE),
                option(NEWER, FIELD_DIFFER_OPTION_NEWER),
            ],
            selected: differ_value(options.differ).to_owned(),
        },
    };
    let check = |id: &'static str, label, on| Field {
        id: FieldId::core(id),
        label: core_text(label),
        hint: None,
        kind: FieldKind::Check { on },
    };
    let confirm =
        Answer { key: AnswerKey::Confirm, label: core_text(ANSWER_COMPARE_LABEL), letter: None, tone: Tone::Normal };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_COMPARE_TITLE),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: vec![
            differ,
            check(COMPARE_FOLDERS_FIELD, FIELD_FOLDERS_TOO_LABEL, options.folders),
            check(COMPARE_CASE_FIELD, FIELD_IGNORE_CASE_LABEL, options.case == CompareCase::Ignore),
        ],
    })
}

/// The options of an answered compare form; `None` when a field is missing or a choice is none of the four.
pub fn compare_options(values: &Values) -> Option<CompareOptions> {
    let differ = match values.choice(COMPARE_DIFFER_FIELD)? {
        NONE => None,
        SIZE => Some(Differ::Size),
        DATE => Some(Differ::Date),
        NEWER => Some(Differ::Newer),
        _ => return None,
    };
    let folders = values.check(COMPARE_FOLDERS_FIELD)?;
    let case = if values.check(COMPARE_CASE_FIELD)? { CompareCase::Ignore } else { CompareCase::Match };
    Some(CompareOptions { differ, folders, case })
}

/// The ids to select in each listing, each in its listing's order. No IO. The parent row is never taken. A file or a
/// link is paired with the first file or link of the other side with the same name, a folder with the first folder;
/// one with no pair is selected (a folder only with `folders`). A paired file or link is selected by `differ`:
/// `Size` and `Date` take both copies when the known values differ, `Newer` the copy with the later date. A paired
/// folder is never taken: its size and date are not compared.
pub fn compare_listings(
    left: &[EntryView],
    right: &[EntryView],
    options: CompareOptions,
) -> (Vec<EntryId>, Vec<EntryId>) {
    let left = keyed(left, options.case);
    let right = keyed(right, options.case);
    (selected_in(&left, &right, options), selected_in(&right, &left, options))
}

fn name_key(view: &EntryView, case: CompareCase) -> String {
    match case {
        CompareCase::Ignore => fold_name(&view.name),
        CompareCase::Match => view.name.clone(),
    }
}

fn is_folder(view: &EntryView) -> bool {
    view.kind == EntryKind::Folder
}

/// Each row but the parent with its key (whether it is a folder, its name as compared), the name folded once.
fn keyed(rows: &[EntryView], case: CompareCase) -> Vec<((bool, String), &EntryView)> {
    rows.iter()
        .filter(|view| view.kind != EntryKind::Parent)
        .map(|view| ((is_folder(view), name_key(view, case)), view))
        .collect()
}

fn selected_in(
    own: &[((bool, String), &EntryView)],
    other: &[((bool, String), &EntryView)],
    options: CompareOptions,
) -> Vec<EntryId> {
    let mut first: HashMap<&(bool, String), &EntryView> = HashMap::with_capacity(other.len());
    for (key, view) in other {
        first.entry(key).or_insert(view);
    }
    own.iter()
        .filter(|(key, view)| match first.get(key) {
            None => !is_folder(view) || options.folders,
            Some(_) if is_folder(view) => false,
            Some(pair) => differs(view, pair, options.differ),
        })
        .map(|(_, view)| view.id)
        .collect()
}

fn differs(own: &EntryView, pair: &EntryView, differ: Option<Differ>) -> bool {
    match differ {
        None => false,
        Some(Differ::Size) => matches!((own.size.known(), pair.size.known()), (Some(a), Some(b)) if a != b),
        Some(Differ::Date) => matches!((own.modified, pair.modified), (Some(a), Some(b)) if a != b),
        Some(Differ::Newer) => matches!((own.modified, pair.modified), (Some(a), Some(b)) if a > b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SizeView;
    use crate::form::{AnswerError, FieldAnswer, FieldValue, FieldViewKind};
    use crate::ids::QuestionId;
    use crate::size::{ByteSize, Timestamp};

    fn row(id: u32, name: &str, kind: EntryKind, bytes: u64, modified: Option<u64>) -> EntryView {
        EntryView {
            id: EntryId::new(id),
            name: name.to_owned(),
            kind,
            size: if kind == EntryKind::Folder {
                SizeView::Unknown
            } else {
                SizeView::Bytes { bytes: ByteSize::new(bytes) }
            },
            extension: None,
            modified: modified.map(Timestamp::from_secs),
            hidden: false,
            selected: false,
        }
    }

    fn file(id: u32, name: &str, bytes: u64, modified: u64) -> EntryView {
        row(id, name, EntryKind::File, bytes, Some(modified))
    }

    fn folder(id: u32, name: &str) -> EntryView {
        row(id, name, EntryKind::Folder, 0, None)
    }

    fn ids(values: &[u32]) -> Vec<EntryId> {
        values.iter().map(|id| EntryId::new(*id)).collect()
    }

    fn with(differ: Option<Differ>) -> CompareOptions {
        CompareOptions { differ, ..CompareOptions::default() }
    }

    fn sent(field: &str, value: FieldValue) -> FieldAnswer {
        FieldAnswer { field: FieldId::new(field).unwrap(), value }
    }

    mod negative {
        use super::*;

        #[test]
        fn the_parent_row_is_never_selected() {
            let left = [row(1, "..", EntryKind::Parent, 0, None)];
            let right = [file(2, "..", 1, 1)];
            let options = CompareOptions { folders: true, ..with(Some(Differ::Size)) };
            assert_eq!(compare_listings(&left, &[], options), (Vec::new(), Vec::new()));
            assert_eq!(compare_listings(&left, &right, options), (Vec::new(), ids(&[2])));
        }

        #[test]
        fn a_file_both_sides_have_is_not_selected_without_differ() {
            let left = [file(1, "a", 1, 1)];
            let right = [file(2, "a", 2, 2)];
            assert_eq!(compare_listings(&left, &right, with(None)), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_date_unknown_on_one_side_selects_neither_copy() {
            let left = [row(1, "a", EntryKind::File, 1, None)];
            let right = [file(2, "a", 1, 5)];
            for differ in [Differ::Date, Differ::Newer] {
                assert_eq!(compare_listings(&left, &right, with(Some(differ))), (Vec::new(), Vec::new()));
            }
        }

        #[test]
        fn a_size_unknown_on_one_side_selects_neither_copy() {
            let mut left = file(1, "a", 1, 1);
            left.size = SizeView::Unknown;
            let right = [file(2, "a", 2, 1)];
            assert_eq!(compare_listings(&[left], &right, with(Some(Differ::Size))), (Vec::new(), Vec::new()));
        }

        #[test]
        fn newer_selects_neither_copy_of_one_date() {
            let left = [file(1, "a", 1, 5)];
            let right = [file(2, "a", 2, 5)];
            assert_eq!(compare_listings(&left, &right, with(Some(Differ::Newer))), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_folder_is_not_selected_without_folders_too() {
            let left = [folder(1, "d")];
            assert_eq!(compare_listings(&left, &[], with(None)), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_folder_both_sides_have_is_not_selected_whatever_its_size() {
            let mut left = folder(1, "d");
            left.size = SizeView::Counted { bytes: ByteSize::new(1), partial: false };
            let mut right = folder(2, "d");
            right.size = SizeView::Counted { bytes: ByteSize::new(9), partial: false };
            let options = CompareOptions { folders: true, ..with(Some(Differ::Size)) };
            assert_eq!(compare_listings(&[left], &[right], options), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_file_and_a_folder_of_one_name_are_not_a_pair() {
            let left = [file(1, "x", 1, 1)];
            let right = [folder(2, "x")];
            assert_eq!(compare_listings(&left, &right, with(None)), (ids(&[1]), Vec::new()));
        }

        #[test]
        fn names_differing_in_case_are_one_name_when_case_is_ignored() {
            let left = [file(1, "Readme", 1, 1)];
            let right = [file(2, "README", 1, 1)];
            assert_eq!(compare_listings(&left, &right, with(None)), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_choice_outside_the_options_is_refused() {
            let answers = vec![sent(COMPARE_DIFFER_FIELD, FieldValue::Choice("bigger".to_owned()))];
            let refused = compare_question(CompareOptions::default()).check(AnswerKey::Confirm, false, answers);
            assert!(matches!(refused, Err(AnswerError::BadValues { .. })), "{refused:?}");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn of_ten_common_files_the_eleventh_only_on_the_right_is_selected_alone() {
            let left: Vec<EntryView> = (1..=10).map(|id| file(id, &format!("c{id:02}"), 1, 1)).collect();
            let mut right: Vec<EntryView> = (11..=20).map(|id| file(id, &format!("c{:02}", id - 10), 1, 1)).collect();
            right.push(file(21, "only", 1, 1));
            assert_eq!(compare_listings(&left, &right, with(None)), (Vec::new(), ids(&[21])));
        }

        #[test]
        fn size_selects_both_copies_of_another_size() {
            let left = [file(1, "a", 1, 1), file(2, "b", 1, 1)];
            let right = [file(3, "a", 2, 1), file(4, "b", 1, 1)];
            assert_eq!(compare_listings(&left, &right, with(Some(Differ::Size))), (ids(&[1]), ids(&[3])));
        }

        #[test]
        fn date_selects_both_copies_of_another_date() {
            let left = [file(1, "a", 1, 1), file(2, "b", 1, 1)];
            let right = [file(3, "a", 1, 2), file(4, "b", 1, 1)];
            assert_eq!(compare_listings(&left, &right, with(Some(Differ::Date))), (ids(&[1]), ids(&[3])));
        }

        #[test]
        fn newer_selects_only_the_newer_copy() {
            let left = [file(1, "a", 1, 9), file(2, "b", 1, 1)];
            let right = [file(3, "a", 1, 2), file(4, "b", 1, 7)];
            assert_eq!(compare_listings(&left, &right, with(Some(Differ::Newer))), (ids(&[1]), ids(&[4])));
        }

        #[test]
        fn folders_too_selects_a_folder_the_other_side_lacks() {
            let left = [folder(1, "d"), folder(2, "e")];
            let right = [folder(3, "e")];
            let options = CompareOptions { folders: true, ..with(None) };
            assert_eq!(compare_listings(&left, &right, options), (ids(&[1]), Vec::new()));
        }

        #[test]
        fn names_differing_in_case_are_two_names_when_case_matters() {
            let left = [file(1, "Readme", 1, 1)];
            let right = [file(2, "README", 1, 1)];
            let options = CompareOptions { case: CompareCase::Match, ..with(None) };
            assert_eq!(compare_listings(&left, &right, options), (ids(&[1]), ids(&[2])));
        }

        #[test]
        fn a_link_is_compared_as_a_file() {
            let left = [row(1, "a", EntryKind::Link, 1, Some(1)), file(2, "b", 1, 1)];
            let right = [file(3, "a", 1, 1), row(4, "b", EntryKind::Link, 5, Some(1))];
            assert_eq!(compare_listings(&left, &right, with(Some(Differ::Size))), (ids(&[2]), ids(&[4])));
            assert_eq!(compare_listings(&left, &[], with(None)), (ids(&[1, 2]), Vec::new()));
        }

        #[test]
        fn thousands_of_names_each_side_pair_with_the_first_of_their_key() {
            let count = 20_000;
            let left: Vec<EntryView> = (0..count).map(|n| file(n, &format!("Name{n}"), 1, 1)).collect();
            let mut right: Vec<EntryView> = (0..count).map(|n| file(count + n, &format!("name{n}"), 1, 1)).collect();
            right.push(file(2 * count, "NAME0", 9, 1));
            right.push(folder(2 * count + 1, "name1"));
            let (selected_left, selected_right) = compare_listings(&left, &right, with(Some(Differ::Size)));
            assert_eq!((selected_left, selected_right), (Vec::new(), ids(&[2 * count])));
        }

        #[test]
        fn the_form_starts_from_the_options() {
            let view = compare_question(CompareOptions::default()).view(QuestionId::new(1));
            assert_eq!(view.title, core_text(QUESTION_COMPARE_TITLE));
            let field_ids: Vec<&str> = view.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(field_ids, [COMPARE_DIFFER_FIELD, COMPARE_FOLDERS_FIELD, COMPARE_CASE_FIELD]);
            assert_eq!(view.fields[0].label, core_text(FIELD_DIFFER_LABEL));
            assert_eq!(view.fields[1].label, core_text(FIELD_FOLDERS_TOO_LABEL));
            assert_eq!(view.fields[2].label, core_text(FIELD_IGNORE_CASE_LABEL));
            let FieldViewKind::Choice { options, selected } = &view.fields[0].kind else {
                unreachable!("differ is a choice");
            };
            let values: Vec<&str> = options.iter().map(|option| option.value.as_str()).collect();
            assert_eq!(values, ["none", "size", "date", "newer"]);
            assert_eq!(options[3].label, core_text(FIELD_DIFFER_OPTION_NEWER));
            assert_eq!(selected, "newer");
            assert_eq!(view.fields[1].kind, FieldViewKind::Check { on: false });
            assert_eq!(view.fields[2].kind, FieldViewKind::Check { on: true });
            let keys: Vec<AnswerKey> = view.answers.iter().map(|answer| answer.key).collect();
            assert_eq!(keys, [AnswerKey::Confirm, AnswerKey::Cancel]);
            assert_eq!(view.answers[0].label, core_text(ANSWER_COMPARE_LABEL));
            assert_eq!(view.default, AnswerKey::Confirm);

            let kept = CompareOptions { differ: None, folders: true, case: CompareCase::Match };
            let view = compare_question(kept).view(QuestionId::new(1));
            let FieldViewKind::Choice { selected, .. } = &view.fields[0].kind else {
                unreachable!("differ is a choice");
            };
            assert_eq!(selected, "none");
            assert_eq!(view.fields[1].kind, FieldViewKind::Check { on: true });
            assert_eq!(view.fields[2].kind, FieldViewKind::Check { on: false });
        }

        #[test]
        fn the_answered_form_gives_its_options() {
            let question = compare_question(CompareOptions::default());
            let answers = vec![
                sent(COMPARE_DIFFER_FIELD, FieldValue::Choice("size".to_owned())),
                sent(COMPARE_FOLDERS_FIELD, FieldValue::Check(true)),
                sent(COMPARE_CASE_FIELD, FieldValue::Check(false)),
            ];
            let reply = question.check(AnswerKey::Confirm, false, answers).unwrap();
            assert_eq!(
                compare_options(&reply.values),
                Some(CompareOptions { differ: Some(Differ::Size), folders: true, case: CompareCase::Match })
            );
            let reply = question.check(AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(compare_options(&reply.values), Some(CompareOptions::default()));
        }
    }
}
