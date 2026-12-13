//! The name dialog the executor asks before a new folder, a new file, a rename, a copy under a new name or a move into
//! a new folder.

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::dictionary::DictionaryError;
use crate::entry::EntryKind;
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::locale::Locale;
use crate::names::{NameSet, free_name};
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::text::{Text, TextArg};
use crate::texts::{
    ANSWER_COPY_KEY, ANSWER_COPY_LABEL, ANSWER_CREATE_KEY, ANSWER_CREATE_LABEL, ANSWER_MOVE_KEY, ANSWER_MOVE_LABEL,
    ANSWER_RENAME_KEY, ANSWER_RENAME_LABEL, CoreKey, FIELD_NAME_LABEL, NAME_NEW_FILE, NAME_NEW_FOLDER,
    QUESTION_NAME_COPY_AS_TITLE, QUESTION_NAME_MOVE_TO_NEW_FOLDER_MESSAGE, QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE,
    QUESTION_NAME_NEW_FILE_TITLE, QUESTION_NAME_NEW_FOLDER_TITLE, QUESTION_NAME_RENAME_TITLE, core_dictionary,
    core_text,
};
use crate::view::Tone;

/// What the name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamePurpose {
    /// A new folder.
    NewFolder,
    /// A new file.
    NewFile,
    /// A new name for an item in its own folder.
    Rename,
    /// The name of a copy in the item's own folder.
    CopyAs,
    /// The new folder a move puts its items into.
    MoveToNewFolder,
}

impl NamePurpose {
    /// The title, the confirm's label and letter, and what of the name is selected.
    fn wording(self, kind: EntryKind) -> (CoreKey, CoreKey, CoreKey, Selection) {
        match self {
            Self::NewFolder => (QUESTION_NAME_NEW_FOLDER_TITLE, ANSWER_CREATE_LABEL, ANSWER_CREATE_KEY, Selection::All),
            Self::NewFile => (QUESTION_NAME_NEW_FILE_TITLE, ANSWER_CREATE_LABEL, ANSWER_CREATE_KEY, Selection::All),
            Self::Rename => (QUESTION_NAME_RENAME_TITLE, ANSWER_RENAME_LABEL, ANSWER_RENAME_KEY, Selection::Stem(kind)),
            Self::CopyAs => (QUESTION_NAME_COPY_AS_TITLE, ANSWER_COPY_LABEL, ANSWER_COPY_KEY, Selection::Stem(kind)),
            Self::MoveToNewFolder => {
                (QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE, ANSWER_MOVE_LABEL, ANSWER_MOVE_KEY, Selection::All)
            }
        }
    }
}

/// The id of the name question's one field, `name`.
pub fn name_field() -> FieldId {
    FieldId::core("name")
}

/// `core.name.new-folder` (`Folder`) or `core.name.new-file` (any other kind) in `locale`, English when the locale
/// has no core dictionary; the name itself when `taken` does not hold it, else `free_name(name, kind, taken)`, else
/// the name (the executor's field then says it is taken).
pub fn start_name(kind: EntryKind, locale: &Locale, taken: &NameSet) -> Result<String, DictionaryError> {
    let key = if kind == EntryKind::Folder { NAME_NEW_FOLDER } else { NAME_NEW_FILE };
    let wording = match core_dictionary(locale)? {
        Some(dictionary) => dictionary,
        None => core_dictionary(&Locale::english())?.unwrap_or_default(),
    };
    let name = wording.get(key.as_str()).unwrap_or(key.as_str()).to_owned();
    if !taken.contains(&name) {
        return Ok(name);
    }
    Ok(free_name(&name, kind, taken).unwrap_or(name))
}

/// A form in the core's texts with one text field `name` showing `value` (`TextRule::NewName { taken }`), selected
/// whole for a new item and up to the extension for a rename or a copy; Confirm with the purpose's label and Cancel,
/// the default Confirm. It is no confirmation, so no setting skips it.
pub fn name_question(purpose: NamePurpose, value: &str, kind: EntryKind, taken: NameSet) -> Question {
    Question::built(name_parts(purpose, value, kind, taken))
}

/// The name question of a move into a new folder: `name_question(MoveToNewFolder, value, Folder, taken)` with a
/// message naming the items: `core.question.name.move-to-new-folder.message` with `count` (plural) and `name`, the
/// first item's; no message for no item. `danger` says what else the move may take.
pub fn into_new_folder_question(value: &str, taken: NameSet, items: &[String], danger: Option<Text>) -> Question {
    let message = items.first().map(|first| {
        core_text(QUESTION_NAME_MOVE_TO_NEW_FOLDER_MESSAGE)
            .with("count", TextArg::Count(u64::try_from(items.len()).unwrap_or(u64::MAX)))
            .with("name", TextArg::Text(first.clone()))
    });
    let parts = name_parts(NamePurpose::MoveToNewFolder, value, EntryKind::Folder, taken);
    Question::built(QuestionParts { message, danger, ..parts })
}

/// The name question's parts, no message.
fn name_parts(purpose: NamePurpose, value: &str, kind: EntryKind, taken: NameSet) -> QuestionParts {
    let (title, label, letter, select) = purpose.wording(kind);
    let field = Field {
        id: name_field(),
        label: core_text(FIELD_NAME_LABEL),
        hint: None,
        kind: FieldKind::Text {
            value: value.to_owned(),
            placeholder: None,
            select,
            rule: TextRule::NewName { taken },
            suggestions: Vec::new(),
        },
    };
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(label),
        letter: Some(core_text(letter)),
        tone: Tone::Normal,
    };
    QuestionParts {
        body: QuestionBody::Form,
        title: core_text(title),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: vec![field],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{FieldViewKind, TextRange};
    use crate::ids::QuestionId;
    use crate::locale::Locale;
    use crate::question::{QuestionView, one_file_note};

    fn taken(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    fn moved(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn view(question: &Question) -> QuestionView {
        question.view(QuestionId::new(1))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_move_into_a_new_folder_of_no_item_has_no_message() {
            let question = into_new_folder_question("batch", NameSet::default(), &[], None);
            assert_eq!(view(&question).message, None);
            assert_eq!(view(&question).title, core_text(QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE));
        }

        #[test]
        fn a_move_into_a_new_folder_says_what_else_it_may_take() {
            let note = one_file_note("a.txt", "A.TXT", "My phone");
            let asked = |danger| view(&into_new_folder_question("b", NameSet::default(), &moved(&["a.txt"]), danger));
            assert_eq!(asked(Some(note.clone())).danger, Some(note));
            assert_eq!(asked(None).danger, None);
        }

        #[test]
        fn a_taken_start_name_is_numbered() {
            let started = start_name(EntryKind::Folder, &Locale::english(), &taken(&["New folder"]));
            assert_eq!(started, Ok("New folder (2)".to_owned()));
        }

        #[test]
        fn an_unknown_locale_falls_back_to_english() {
            let unknown = Locale::parse("xx").unwrap();
            assert_eq!(start_name(EntryKind::File, &unknown, &NameSet::default()), Ok("New file".to_owned()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_move_into_a_new_folder_question_names_its_one_item() {
            let question = into_new_folder_question("batch", taken(&["a.txt"]), &moved(&["a.txt"]), None);
            let shown = view(&question);
            let message = shown.message.unwrap();
            assert_eq!(message.key().as_str(), "core.question.name.move-to-new-folder.message");
            assert_eq!(message.args()["count"], TextArg::Count(1));
            assert_eq!(message.args()["name"], TextArg::Text("a.txt".to_owned()));
            assert_eq!(shown.title.key().as_str(), "core.question.name.move-to-new-folder.title");
            assert_eq!(shown.body, QuestionBody::Form);
            let confirm = &shown.answers[0];
            assert_eq!(confirm.key, AnswerKey::Confirm);
            assert_eq!(confirm.label.key().as_str(), "core.answer.move.label");
            assert_eq!(confirm.letter, Some(core_text(ANSWER_MOVE_KEY)));
            assert_eq!(shown.default, AnswerKey::Confirm);
            assert_eq!(shown.fields.len(), 1);
            assert_eq!(shown.fields[0].id, name_field());
            assert!(matches!(
                &shown.fields[0].kind,
                FieldViewKind::Text { value, selection: TextRange { start: 0, end: 5 }, .. } if value == "batch"
            ));
        }

        #[test]
        fn the_move_into_a_new_folder_question_names_the_count_and_the_first() {
            let items = moved(&["b.txt", "a.txt", "c"]);
            let question = into_new_folder_question("New folder", NameSet::default(), &items, None);
            let message = view(&question).message.unwrap();
            assert_eq!(message.args()["count"], TextArg::Count(3));
            assert_eq!(message.args()["name"], TextArg::Text("b.txt".to_owned()));
        }

        #[test]
        fn the_start_names_are_the_cores_words() {
            let english = Locale::english();
            assert_eq!(start_name(EntryKind::Folder, &english, &NameSet::default()), Ok("New folder".to_owned()));
            assert_eq!(start_name(EntryKind::File, &english, &NameSet::default()), Ok("New file".to_owned()));
        }
    }
}
