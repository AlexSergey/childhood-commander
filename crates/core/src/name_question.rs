//! The name dialog the executor asks before a new folder, a new file, a rename or a copy under a new name.

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::dictionary::DictionaryError;
use crate::entry::EntryKind;
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::locale::Locale;
use crate::names::{NameSet, free_name};
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{
    ANSWER_COPY_KEY, ANSWER_COPY_LABEL, ANSWER_CREATE_KEY, ANSWER_CREATE_LABEL, ANSWER_RENAME_KEY, ANSWER_RENAME_LABEL,
    CoreKey, FIELD_NAME_LABEL, NAME_NEW_FILE, NAME_NEW_FOLDER, QUESTION_NAME_COPY_AS_TITLE,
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
}

impl NamePurpose {
    /// The title, the confirm's label and letter, and what of the name is selected.
    fn wording(self, kind: EntryKind) -> (CoreKey, CoreKey, CoreKey, Selection) {
        match self {
            Self::NewFolder => (QUESTION_NAME_NEW_FOLDER_TITLE, ANSWER_CREATE_LABEL, ANSWER_CREATE_KEY, Selection::All),
            Self::NewFile => (QUESTION_NAME_NEW_FILE_TITLE, ANSWER_CREATE_LABEL, ANSWER_CREATE_KEY, Selection::All),
            Self::Rename => (QUESTION_NAME_RENAME_TITLE, ANSWER_RENAME_LABEL, ANSWER_RENAME_KEY, Selection::Stem(kind)),
            Self::CopyAs => (QUESTION_NAME_COPY_AS_TITLE, ANSWER_COPY_LABEL, ANSWER_COPY_KEY, Selection::Stem(kind)),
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
    let (title, label, letter, select) = purpose.wording(kind);
    let field = Field {
        id: name_field(),
        label: core_text(FIELD_NAME_LABEL),
        hint: None,
        kind: FieldKind::Text { value: value.to_owned(), placeholder: None, select, rule: TextRule::NewName { taken } },
    };
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(label),
        letter: Some(core_text(letter)),
        tone: Tone::Normal,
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
        fields: vec![field],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locale::Locale;

    fn taken(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    mod negative {
        use super::*;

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
        fn the_start_names_are_the_cores_words() {
            let english = Locale::english();
            assert_eq!(start_name(EntryKind::Folder, &english, &NameSet::default()), Ok("New folder".to_owned()));
            assert_eq!(start_name(EntryKind::File, &english, &NameSet::default()), Ok("New file".to_owned()));
        }
    }
}
