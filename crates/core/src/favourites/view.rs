//! The favourites as the UI draws them and changes them: the tabs, the edits it sends, the name dialog.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FavouriteId;
use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::form::{Field, FieldKind, Selection, TextRule};
use crate::ids::PanelId;
use crate::name_question::name_field;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{
    ANSWER_ADD_KEY, ANSWER_ADD_LABEL, ANSWER_CREATE_KEY, ANSWER_CREATE_LABEL, ANSWER_RENAME_KEY, ANSWER_RENAME_LABEL,
    CoreKey, FIELD_NAME_LABEL, QUESTION_FAVOURITE_ADD_TITLE, QUESTION_FAVOURITE_GROUP_TITLE,
    QUESTION_FAVOURITE_RENAME_TITLE, core_text,
};
use crate::view::Tone;

/// A change of the list the UI asks for.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FavouriteEdit {
    /// Asks the name (`favourite_question`); `both`: both panels' folders.
    Add {
        /// The panel whose folder is added.
        panel: PanelId,
        /// Both panels' folders, as one favourite.
        both: bool,
    },
    /// Asks the new name.
    Rename {
        /// The favourite or the group renamed.
        favourite: FavouriteId,
    },
    /// Gives the favourite a letter, or takes it away.
    SetLetter {
        /// The favourite or the group.
        favourite: FavouriteId,
        /// Its letter; `None`: none.
        letter: Option<char>,
    },
    /// Moves the favourite to `index` of the top level or of `group`.
    Move {
        /// The favourite or the group moved.
        favourite: FavouriteId,
        /// The group it goes into; `None`: the top level.
        group: Option<FavouriteId>,
        /// Its place there.
        index: u32,
    },
    /// Asks the group's name.
    NewGroup,
    /// Removes the favourite, or the group with its folders.
    Remove {
        /// The favourite or the group removed.
        favourite: FavouriteId,
    },
}

/// A tab of the row: a folder, both panels' folders, or a group (its menu).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouriteTabView {
    /// The favourite's or the group's id.
    pub id: FavouriteId,
    /// Its name.
    pub name: String,
    /// What it opens.
    pub kind: FavouriteKind,
    /// Whether its folder (both, for a both-panels one) is on a zone listed and mounted; a group always is.
    pub available: bool,
}

/// What a tab opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum FavouriteKind {
    /// One folder.
    Folder,
    /// A folder in each panel.
    Both,
    /// A group: its menu of folders.
    Group,
}

/// The favourites' tabs and whether the list may be changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FavouritesView {
    /// The top level, in order.
    pub tabs: Vec<FavouriteTabView>,
    /// Saved by a newer version, or not read: nothing may change.
    pub read_only: bool,
}

/// Which name the dialog asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteName {
    /// A new favourite's.
    Add,
    /// A favourite's or a group's new name.
    Rename,
    /// A new group's.
    Group,
}

impl FavouriteName {
    /// The title, the confirm's label and its letter.
    fn wording(self) -> (CoreKey, CoreKey, CoreKey) {
        match self {
            Self::Add => (QUESTION_FAVOURITE_ADD_TITLE, ANSWER_ADD_LABEL, ANSWER_ADD_KEY),
            Self::Rename => (QUESTION_FAVOURITE_RENAME_TITLE, ANSWER_RENAME_LABEL, ANSWER_RENAME_KEY),
            Self::Group => (QUESTION_FAVOURITE_GROUP_TITLE, ANSWER_CREATE_LABEL, ANSWER_CREATE_KEY),
        }
    }
}

/// The name dialog: title `core.question.favourite.<add|rename|group>.title`, a text field `name` (`name_field()`,
/// label `core.field.name.label`, `proposal`, all selected, rule `Required`); Add, Rename or Create (Confirm) and
/// Cancel, the default the Confirm. No setting skips it.
pub fn favourite_question(name: FavouriteName, proposal: &str) -> Question {
    let (title, label, letter) = name.wording();
    let field = Field {
        id: name_field(),
        label: core_text(FIELD_NAME_LABEL),
        hint: None,
        kind: FieldKind::Text {
            value: proposal.to_owned(),
            placeholder: None,
            select: Selection::All,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        },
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
