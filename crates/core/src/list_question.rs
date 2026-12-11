//! The lists of a selection: which listed entries a loaded list names, and the form that saves one.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::entry::EntryKind;
use crate::form::{ChoiceOption, Field, FieldId, FieldKind, Selection, TextRule, Values};
use crate::ids::EntryId;
use crate::names::NameSet;
use crate::panel::EntryView;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{
    ANSWER_SAVE_LABEL, FIELD_FILE_LABEL, FIELD_LIST_FORM_LABEL, FIELD_LIST_FORM_OPTION_NAMES,
    FIELD_LIST_FORM_OPTION_PATHS, QUESTION_SAVE_SELECTION_TITLE, core_text,
};
use crate::view::Tone;

/// The most a loaded list may hold: 1 MiB.
pub const LIST_LIMIT: u64 = 1_048_576;

/// What a saved list holds per line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListForm {
    /// The entry's name.
    Names,
    /// The entry's full path.
    Paths,
}

/// The name proposed for a saved list.
pub const LIST_FILE: &str = "selection.txt";

/// The id of the save form's file name field.
pub const SAVE_FILE_FIELD: &str = "file";

/// The id of the save form's choice of what each line holds.
pub const SAVE_FORM_FIELD: &str = "form";

const NAMES: &str = "names";
const PATHS: &str = "paths";

/// The save form: a text field `file` (`LIST_FILE`, its stem selected, a plain name, no name taken) and a choice
/// `form` (`names` selected, or `paths`); Save and Cancel, the default Save. It is no confirmation, so no setting
/// skips it.
pub fn save_question() -> Question {
    let file = Field {
        id: FieldId::core(SAVE_FILE_FIELD),
        label: core_text(FIELD_FILE_LABEL),
        hint: None,
        kind: FieldKind::Text {
            value: LIST_FILE.to_owned(),
            placeholder: None,
            select: Selection::Stem(EntryKind::File),
            rule: TextRule::NewName { taken: NameSet::new(Vec::<String>::new()) },
            suggestions: Vec::new(),
        },
    };
    let option = |value: &str, label| ChoiceOption { value: value.to_owned(), label: core_text(label) };
    let form = Field {
        id: FieldId::core(SAVE_FORM_FIELD),
        label: core_text(FIELD_LIST_FORM_LABEL),
        hint: None,
        kind: FieldKind::Choice {
            options: vec![option(NAMES, FIELD_LIST_FORM_OPTION_NAMES), option(PATHS, FIELD_LIST_FORM_OPTION_PATHS)],
            selected: NAMES.to_owned(),
        },
    };
    let confirm =
        Answer { key: AnswerKey::Confirm, label: core_text(ANSWER_SAVE_LABEL), letter: None, tone: Tone::Normal };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_SAVE_SELECTION_TITLE),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: vec![file, form],
    })
}

/// The file name and the form of an answered save form; `None` when a field is missing or the choice is neither.
pub fn saved_list(values: &Values) -> Option<(String, ListForm)> {
    let form = match values.choice(SAVE_FORM_FIELD)? {
        NAMES => ListForm::Names,
        PATHS => ListForm::Paths,
        _ => return None,
    };
    Some((values.text(SAVE_FILE_FIELD)?.to_owned(), form))
}

/// Pure: the lines of a loaded list matched against a listing: a bare name (no `/`), or an absolute path whose parent
/// is `folder`, selects the row whose path's file name is exactly it (the parent row never); a line empty or only
/// whitespace is skipped and not counted; one `\r` before `\n` (and at the end) dropped; no other trimming. Returns the
/// ids in the listing's order, each once, and how many non-blank lines matched nothing.
pub fn match_list(text: &str, folder: &Path, rows: &[(EntryView, PathBuf)]) -> (Vec<EntryId>, u64) {
    let listed: HashSet<&str> = rows.iter().filter_map(listed_name).collect();
    let mut named: HashSet<&str> = HashSet::new();
    let mut unmatched = 0;
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            continue;
        }
        match name_in(line, folder) {
            Some(name) if listed.contains(name) => {
                named.insert(name);
            }
            _ => unmatched += 1,
        }
    }
    let ids = rows
        .iter()
        .filter(|row| listed_name(row).is_some_and(|name| named.contains(name)))
        .map(|(view, _)| view.id)
        .collect();
    (ids, unmatched)
}

/// The name a line stands for in `folder`: the line itself when it holds no `/`, the file name of an absolute path
/// whose parent is `folder`.
fn name_in<'a>(line: &'a str, folder: &Path) -> Option<&'a str> {
    if !line.contains('/') {
        return Some(line);
    }
    let path = Path::new(line);
    if !path.is_absolute() || path.parent() != Some(folder) {
        return None;
    }
    path.file_name()?.to_str()
}

/// The file name of a row's path, the parent row never.
fn listed_name((view, path): &(EntryView, PathBuf)) -> Option<&str> {
    if view.kind == EntryKind::Parent {
        return None;
    }
    path.file_name()?.to_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{AnswerError, FieldAnswer, FieldProblem, FieldValue, FieldViewKind, TextRange};
    use crate::ids::QuestionId;
    use crate::size::ByteSize;
    use crate::size_view::SizeView;
    use crate::texts::FIELD_PROBLEM_SLASH;

    fn row(id: u32, name: &str, kind: EntryKind) -> (EntryView, PathBuf) {
        let view = EntryView {
            id: EntryId::new(id),
            name: name.to_owned(),
            kind,
            size: SizeView::Bytes { bytes: ByteSize::new(1) },
            extension: None,
            modified: None,
            hidden: false,
            selected: false,
        };
        let path = if kind == EntryKind::Parent { PathBuf::from("/home/..") } else { Path::new("/home").join(name) };
        (view, path)
    }

    fn rows() -> Vec<(EntryView, PathBuf)> {
        vec![
            row(1, "..", EntryKind::Parent),
            row(2, "a.txt", EntryKind::File),
            row(3, "b.txt", EntryKind::File),
            row(4, "notes", EntryKind::File),
            row(5, "docs", EntryKind::Folder),
        ]
    }

    fn ids(values: &[u32]) -> Vec<EntryId> {
        values.iter().map(|value| EntryId::new(*value)).collect()
    }

    fn matched(text: &str) -> (Vec<EntryId>, u64) {
        match_list(text, Path::new("/home"), &rows())
    }

    fn sent(file: &str, form: &str) -> Vec<FieldAnswer> {
        vec![
            FieldAnswer { field: FieldId::new(SAVE_FILE_FIELD).unwrap(), value: FieldValue::Text(file.to_owned()) },
            FieldAnswer { field: FieldId::new(SAVE_FORM_FIELD).unwrap(), value: FieldValue::Choice(form.to_owned()) },
        ]
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_name_that_is_not_plain_is_refused_under_its_field() {
            for name in ["a/b", "..", "  "] {
                let refused = save_question().check(AnswerKey::Confirm, false, sent(name, "names"));
                let Err(AnswerError::Fields { problems }) = refused else {
                    unreachable!("{name:?} is no plain name");
                };
                assert_eq!(problems.iter().map(|problem| problem.field.as_str()).collect::<Vec<_>>(), ["file"]);
            }
            let refused = save_question().check(AnswerKey::Confirm, false, sent("a/b", "names"));
            let problem =
                FieldProblem { field: FieldId::new(SAVE_FILE_FIELD).unwrap(), text: core_text(FIELD_PROBLEM_SLASH) };
            assert_eq!(refused, Err(AnswerError::Fields { problems: vec![problem] }));
        }

        #[test]
        fn a_choice_outside_the_options_is_refused() {
            let refused = save_question().check(AnswerKey::Confirm, false, sent("a.txt", "lines"));
            assert!(matches!(refused, Err(AnswerError::BadValues { .. })));
        }

        #[test]
        fn a_blank_line_is_skipped_and_not_counted() {
            assert_eq!(matched("\n  \t\n\r\na.txt\n\n"), (ids(&[2]), 0));
        }

        #[test]
        fn a_path_in_another_folder_matches_nothing() {
            assert_eq!(matched("/tmp/a.txt\n/home/docs/a.txt\n"), (ids(&[]), 2));
        }

        #[test]
        fn a_relative_path_matches_nothing() {
            assert_eq!(matched("docs/a.txt\n./a.txt\n"), (ids(&[]), 2));
        }

        #[test]
        fn the_parent_row_is_never_matched() {
            assert_eq!(matched("..\n/home/..\n"), (ids(&[]), 2));
        }

        #[test]
        fn names_are_matched_exactly() {
            assert_eq!(matched("A.TXT\na.txt \n"), (ids(&[]), 2));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_form_proposes_selection_txt_with_its_stem_selected() {
            let view = save_question().view(QuestionId::new(1));
            assert_eq!(view.title, core_text(QUESTION_SAVE_SELECTION_TITLE));
            assert_eq!(view.default, AnswerKey::Confirm);
            let answers: Vec<_> = view.answers.iter().map(|answer| answer.key).collect();
            assert_eq!(answers, [AnswerKey::Confirm, AnswerKey::Cancel]);
            assert_eq!(view.answers[0].label, core_text(ANSWER_SAVE_LABEL));
            let FieldViewKind::Text { value, selection, .. } = &view.fields[0].kind else {
                unreachable!("the file is a text field");
            };
            assert_eq!((value.as_str(), *selection), ("selection.txt", TextRange { start: 0, end: 9 }));
            let FieldViewKind::Choice { selected, .. } = &view.fields[1].kind else {
                unreachable!("the form is a choice");
            };
            assert_eq!(selected, "names");
        }

        #[test]
        fn the_answered_form_gives_the_name_and_the_form() {
            let paths = save_question().check(AnswerKey::Confirm, false, sent("kept.txt", "paths")).unwrap();
            assert_eq!(saved_list(&paths.values), Some(("kept.txt".to_owned(), ListForm::Paths)));
            let nothing = save_question().check(AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(saved_list(&nothing.values), Some((LIST_FILE.to_owned(), ListForm::Names)));
        }

        #[test]
        fn a_bare_name_selects_its_entry() {
            assert_eq!(matched("b.txt\n"), (ids(&[3]), 0));
        }

        #[test]
        fn a_full_path_selects_its_entry() {
            assert_eq!(matched("/home/notes\n"), (ids(&[4]), 0));
        }

        #[test]
        fn a_folder_is_selected_by_its_name() {
            assert_eq!(matched("docs\n"), (ids(&[5]), 0));
        }

        #[test]
        fn crlf_line_ends_are_taken() {
            assert_eq!(matched("a.txt\r\nb.txt\r"), (ids(&[2, 3]), 0));
        }

        #[test]
        fn a_name_listed_twice_selects_it_once() {
            assert_eq!(matched("a.txt\n/home/a.txt\na.txt\n"), (ids(&[2]), 0));
        }

        #[test]
        fn a_list_of_thousands_of_names_matches_a_listing_of_thousands() {
            let count: u32 = 40_000;
            let listing: Vec<(EntryView, PathBuf)> =
                (0..count).map(|n| row(n, &format!("f{n}"), EntryKind::File)).collect();
            let text = (0..count).rev().map(|n| format!("f{}", n * 2)).collect::<Vec<_>>().join("\n");
            let (matched, unmatched) = match_list(&text, Path::new("/home"), &listing);
            let even: Vec<EntryId> = (0..count).filter(|n| n % 2 == 0).map(EntryId::new).collect();
            assert_eq!((matched, unmatched), (even, u64::from(count / 2)));
        }

        #[test]
        fn the_ids_come_in_the_listings_order() {
            assert_eq!(matched("docs\nb.txt\nzzz\na.txt\n"), (ids(&[2, 3, 5]), 1));
        }
    }
}
