//! A question as data: what it is about, the answers it offers and the rules every question keeps. The engine asks
//! it, the UI draws its view.

use std::fmt;

use serde::Serialize;
use ts_rs::TS;

use crate::address::{ascii_hosts, is_mail_address};
use crate::answer::{Answer, AnswerKey, ForAll, cancel_answer};
use crate::confirmations::Confirmation;
use crate::conflict::{ItemFacts, Newer};
use crate::form::{
    AnswerError, Field, FieldAnswer, FieldId, FieldKind, FieldProblem, FieldView, Reply, Selection, TextRule, Values,
    check_values,
};
use crate::ids::QuestionId;
use crate::operation::{DeleteMode, LineKind};
use crate::run_policies::Why;
use crate::size::ByteSize;
use crate::text::{Text, TextArg};
use crate::texts::{
    ANSWER_COPY_KEY, ANSWER_COPY_LABEL, ANSWER_DELETE_KEY, ANSWER_DELETE_LABEL, ANSWER_MOVE_KEY, ANSWER_MOVE_LABEL,
    ANSWER_OPEN_ADDRESS_LABEL, ANSWER_QUIT_KEY, ANSWER_QUIT_LABEL, ANSWER_TRASH_KEY, ANSWER_TRASH_LABEL, CoreKey,
    FIELD_DESTINATION_LABEL, FIELD_VERIFY_LABEL, OPERATION_REFUSED_NO_ROOM, QUESTION_COPY_TITLE,
    QUESTION_DELETE_DANGER, QUESTION_DELETE_TITLE, QUESTION_DROP_COPY_TITLE, QUESTION_DROP_MOVE_TITLE,
    QUESTION_MORE_NAMES, QUESTION_MOVE_TITLE, QUESTION_NO_TRASH_DANGER, QUESTION_NO_TRASH_MESSAGE,
    QUESTION_NO_TRASH_TITLE, QUESTION_ONE_FILE, QUESTION_ONE_FILE_MORE, QUESTION_OPEN_ADDRESS_HOST,
    QUESTION_OPEN_ADDRESS_MAIL_TITLE, QUESTION_OPEN_ADDRESS_TEXT, QUESTION_OPEN_ADDRESS_TITLE, QUESTION_QUIT_TITLE,
    QUESTION_SIZE, QUESTION_TRANSFER_CONFLICTS, QUESTION_TRANSFER_KEEP_BOTH_NO_DATES, QUESTION_TRANSFER_MORE_REFUSED,
    QUESTION_TRANSFER_NO_DATES, QUESTION_TRANSFER_ONLY_CONTENT, QUESTION_TRANSFER_SPACE, QUESTION_TRANSFER_ZONE,
    QUESTION_TRASH_TITLE, core_text,
};
use crate::view::Tone;

/// How many names a question lists before "and N more".
pub const FIRST_NAMES: usize = 10;

/// What a copy or a move is: a drop is one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Transfer {
    /// A copy.
    Copy,
    /// A move.
    Move,
    /// A copy by dropping.
    DropCopy,
    /// A move by dropping.
    DropMove,
}

/// What the question is about, drawn by every kit; the facts are data, the wording is the core's texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum QuestionBody {
    /// Before a delete: the count, the total size when known and the first names.
    Delete {
        /// Trash or permanent.
        mode: DeleteMode,
        /// How many items.
        #[ts(type = "number")]
        count: u64,
        /// Their total size, when known.
        size: Option<ByteSize>,
        /// The first names, at most `FIRST_NAMES`.
        names: Vec<String>,
        /// "and {count} more" when names were left out; `None` when every name is listed.
        more: Option<Text>,
        /// Lines under the names (`one_file_note`), in order.
        notes: Vec<Text>,
    },
    /// Before a copy or a move: the same facts, the items the destination refuses and the notes; the destination is
    /// a field.
    Transfer {
        /// Which of the four.
        transfer: Transfer,
        /// How many items.
        #[ts(type = "number")]
        count: u64,
        /// Their total size, when known.
        size: Option<ByteSize>,
        /// The first names, at most `FIRST_NAMES`.
        names: Vec<String>,
        /// "and {count} more" when names were left out; `None` when every name is listed.
        more: Option<Text>,
        /// The first items the destination cannot take, at most `FIRST_NAMES`, each with its reason.
        refused: Vec<RefusedView>,
        /// "and {count} more that cannot be written there" when refused items were left out.
        more_refused: Option<Text>,
        /// Lines under the names (the conflicts, the space), in order.
        notes: Vec<Text>,
    },
    /// A failure on one item: its path and the reason in the core's words.
    Error {
        /// The item's path.
        item: String,
        /// Why it failed.
        reason: Text,
    },
    /// A name already taken at the destination: the two items and which is newer.
    Conflict {
        /// What is there.
        existing: ItemFacts,
        /// What comes in.
        incoming: ItemFacts,
        /// Which is newer; `None` when a date is unknown.
        newer: Option<Newer>,
    },
    /// An item that is locked, read-only or another user's.
    Protected {
        /// The item's path.
        item: String,
        /// Why it is protected.
        why: Why,
    },
    /// Before a user command's first run, or its first after a change.
    Program {
        /// The command's name.
        name: String,
        /// The program's path.
        program: String,
        /// Each argument as text; a path or a literal, lossy.
        args: Vec<String>,
        /// The folder it runs in.
        folder: String,
        /// What the app cannot promise.
        note: Text,
    },
    /// Only the fields.
    Form,
    /// The fields, and what to know before they are answered.
    Notes {
        /// The lines, in order.
        notes: Vec<Text>,
    },
    /// Before the browser is opened. The address is the message, which came from a file; the ASCII form of its host is
    /// the danger.
    Address {
        /// What opens it.
        by: OpenedBy,
    },
}

/// The program that an address is given to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum OpenedBy {
    /// The browser: the address has one host.
    Browser,
    /// The mail program: the address may name many hosts.
    Mail,
}

/// How a question shows Cancel, which every question offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum CancelShown {
    /// A button among the answers; Escape and the dialog's close button answer it too.
    Button,
    /// No button: only Escape and the dialog's close button answer it.
    CloseOnly,
}

/// An item the destination cannot take, with the reason naming it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RefusedView {
    /// The item's name.
    pub name: String,
    /// Why the destination refuses it.
    pub reason: Text,
    /// How the report says it; the question does not.
    #[serde(skip)]
    #[ts(skip)]
    pub left_out: LeftOut,
}

/// How the report says an item a plan left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOut {
    /// The destination refuses it.
    Refused,
    /// It would turn into the marks of another item: it is skipped, so a move keeps its source.
    Skipped,
}

impl LeftOut {
    /// The kind of its report line.
    pub fn line_kind(self) -> LineKind {
        match self {
            LeftOut::Refused => LineKind::Refused,
            LeftOut::Skipped => LineKind::Skipped,
        }
    }
}

/// What the executor found before a copy or a move, said in its question.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferFacts {
    /// The items the destination refuses, every one; the question lists the first `FIRST_NAMES`.
    pub refused: Vec<RefusedView>,
    /// The notes (`conflicts_note`, `space_note`, `zone_note`, `only_content_note`, `no_dates_note`), in order.
    pub notes: Vec<Text>,
}

/// What a question is made of.
#[derive(Clone, PartialEq, Eq)]
pub struct QuestionParts {
    /// What it is about.
    pub body: QuestionBody,
    /// The question itself.
    pub title: Text,
    /// A line under the title.
    pub message: Option<Text>,
    /// The danger said in words (a permanent delete: "This cannot be undone."); `None` for no danger.
    pub danger: Option<Text>,
    /// The offered answers, in order.
    pub answers: Vec<Answer>,
    /// How Cancel, always among the answers, is shown.
    pub cancel: CancelShown,
    /// The answer Enter chooses.
    pub default: AnswerKey,
    /// The "for all" check box, when offered.
    pub for_all: Option<ForAll>,
    /// The fields the user fills in.
    pub fields: Vec<Field>,
}

/// Prints all of it, but of an address that it is there: it is the content of a file.
impl fmt::Debug for QuestionParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuestionParts")
            .field("body", &self.body)
            .field("title", &self.title)
            .field("message", &printed(&self.body, self.message.as_ref()))
            .field("danger", &printed(&self.body, self.danger.as_ref()))
            .field("answers", &self.answers)
            .field("cancel", &self.cancel)
            .field("default", &self.default)
            .field("for_all", &self.for_all)
            .field("fields", &self.fields)
            .finish()
    }
}

/// `text` of a question about `body` as it is printed.
fn printed<'a>(body: &QuestionBody, text: Option<&'a Text>) -> Option<&'a dyn fmt::Debug> {
    let text = text?;
    Some(if matches!(body, QuestionBody::Address { .. }) { text.key() } else { text })
}

/// Why a question was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QuestionError {
    /// No answer is offered.
    #[error("a question offers no answer")]
    NoAnswers,
    /// An answer is offered twice.
    #[error("`{key:?}` is offered twice")]
    AnswerTwice {
        /// The repeated key.
        key: AnswerKey,
    },
    /// Cancel is not offered.
    #[error("a question must offer Cancel")]
    NoCancel,
    /// The default is not among the answers.
    #[error("the default `{key:?}` is not offered")]
    DefaultNotOffered {
        /// The default.
        key: AnswerKey,
    },
    /// The default writes over an item or permanently deletes.
    #[error("the default `{key:?}` is destructive")]
    DestructiveDefault {
        /// The default.
        key: AnswerKey,
    },
    /// "For all" on a question that is not a conflict or a protected item.
    #[error("\"for all\" is offered on a question that is not a conflict or a protected item")]
    ForAllHere,
    /// A field is declared twice.
    #[error("the field `{field}` is declared twice")]
    FieldTwice {
        /// The repeated id.
        field: String,
    },
    /// A choice selects an option it does not have.
    #[error("the choice `{field}` selects an option it does not have")]
    BadSelection {
        /// The choice's id.
        field: String,
    },
}

/// A question as the engine keeps it: the view's data and the fields' rules, which never cross the IPC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    parts: QuestionParts,
    problems: Vec<FieldProblem>,
}

/// The checks of `Question::new`, shared with `built` and the builders' test.
fn invariants(parts: &QuestionParts) -> Result<(), QuestionError> {
    if parts.answers.is_empty() {
        return Err(QuestionError::NoAnswers);
    }
    for (at, answer) in parts.answers.iter().enumerate() {
        if parts.answers[..at].iter().any(|earlier| earlier.key == answer.key) {
            return Err(QuestionError::AnswerTwice { key: answer.key });
        }
    }
    if !parts.answers.iter().any(|answer| answer.key == AnswerKey::Cancel) {
        return Err(QuestionError::NoCancel);
    }
    let key = parts.default;
    if !parts.answers.iter().any(|answer| answer.key == key) {
        return Err(QuestionError::DefaultNotOffered { key });
    }
    let permanent = matches!(parts.body, QuestionBody::Delete { mode: DeleteMode::Permanent, .. });
    if key.writes_over() || (permanent && key == AnswerKey::Confirm) {
        return Err(QuestionError::DestructiveDefault { key });
    }
    let per_item = matches!(parts.body, QuestionBody::Conflict { .. } | QuestionBody::Protected { .. });
    if parts.for_all.is_some() && !per_item {
        return Err(QuestionError::ForAllHere);
    }
    for (at, field) in parts.fields.iter().enumerate() {
        if parts.fields[..at].iter().any(|earlier| earlier.id == field.id) {
            return Err(QuestionError::FieldTwice { field: field.id.as_str().to_owned() });
        }
        if !field.selection_is_offered() {
            return Err(QuestionError::BadSelection { field: field.id.as_str().to_owned() });
        }
    }
    Ok(())
}

impl Question {
    /// Checks, in this order: answers not empty, each key once, Cancel among them, the default offered, the default
    /// neither writing over an item nor the confirm of a permanent delete, "for all" only where it belongs, each field
    /// once, a choice selecting one of its options.
    pub fn new(parts: QuestionParts) -> Result<Self, QuestionError> {
        invariants(&parts)?;
        Ok(Self { parts, problems: Vec::new() })
    }

    /// A builder's question: the same checks in a debug build only; never fails.
    pub(crate) fn built(parts: QuestionParts) -> Self {
        debug_assert_eq!(invariants(&parts), Ok(()));
        Self { parts, problems: Vec::new() }
    }

    /// The same question with refusals preset under its fields (a check that needs IO, made by the asker).
    #[must_use]
    pub fn with_problems(self, problems: Vec<FieldProblem>) -> Self {
        Self { problems, ..self }
    }

    /// A delete's question with `notes` under its names, the first `FIRST_NAMES` and "and {count} more" for the rest; any
    /// other question is as it was.
    #[must_use]
    pub fn with_delete_notes(mut self, notes: Vec<Text>) -> Self {
        if let QuestionBody::Delete { notes: there, .. } = &mut self.parts.body {
            *there = first_notes(notes);
        }
        self
    }

    /// A question of fields alone with `notes` above them; without a note, and any other question, as it was.
    #[must_use]
    pub fn with_form_notes(mut self, notes: Vec<Text>) -> Self {
        if self.parts.body == QuestionBody::Form && !notes.is_empty() {
            self.parts.body = QuestionBody::Notes { notes };
        }
        self
    }

    /// What the question is about.
    pub fn body(&self) -> &QuestionBody {
        &self.parts.body
    }

    /// Which confirmation the question is: a delete to the Trash is `Trash`, a permanent one `PermanentDelete`, a
    /// copy `Copy`, a move `Move`, a dropped copy or move `Drop`, a conflict `Conflict`, a protected item
    /// `Protected`; an error, a program and a form are none.
    pub fn confirmation(&self) -> Option<Confirmation> {
        match &self.parts.body {
            QuestionBody::Delete { mode: DeleteMode::Trash, .. } => Some(Confirmation::Trash),
            QuestionBody::Delete { mode: DeleteMode::Permanent, .. } => Some(Confirmation::PermanentDelete),
            QuestionBody::Transfer { transfer: Transfer::Copy, .. } => Some(Confirmation::Copy),
            QuestionBody::Transfer { transfer: Transfer::Move, .. } => Some(Confirmation::Move),
            QuestionBody::Transfer { transfer: Transfer::DropCopy | Transfer::DropMove, .. } => {
                Some(Confirmation::Drop)
            }
            QuestionBody::Conflict { .. } => Some(Confirmation::Conflict),
            QuestionBody::Protected { .. } => Some(Confirmation::Protected),
            QuestionBody::Error { .. }
            | QuestionBody::Program { .. }
            | QuestionBody::Form
            | QuestionBody::Notes { .. }
            | QuestionBody::Address { .. } => None,
        }
    }

    /// The offered answers, in order.
    pub fn answers(&self) -> &[Answer] {
        &self.parts.answers
    }

    /// The answer Enter chooses.
    pub fn default(&self) -> AnswerKey {
        self.parts.default
    }

    /// What the UI draws.
    pub fn view(&self, id: QuestionId) -> QuestionView {
        let parts = self.parts.clone();
        QuestionView {
            id,
            body: parts.body,
            title: parts.title,
            message: parts.message,
            danger: parts.danger,
            answers: parts.answers,
            cancel: parts.cancel,
            default: parts.default,
            for_all: parts.for_all,
            fields: parts.fields.iter().map(Field::view).collect(),
            problems: self.problems.clone(),
        }
    }

    /// The answer the UI sent, checked. In this order: `NotOffered`; `ForAllNotOffered` (`for_all` set and none
    /// offered); Cancel → a `Reply` with no value, no field checked; `BadValues` (an unknown field, one sent twice, a
    /// value of the wrong kind, a choice not among its options); then each field's rule in field order → `Fields` with
    /// every problem. On success `values` holds every field: as sent, or as shown when not sent.
    pub fn check(&self, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>) -> Result<Reply, AnswerError> {
        if !self.parts.answers.iter().any(|offered| offered.key == answer) {
            return Err(AnswerError::NotOffered { answer });
        }
        if for_all && self.parts.for_all.is_none() {
            return Err(AnswerError::ForAllNotOffered);
        }
        if answer == AnswerKey::Cancel {
            return Ok(Reply { answer, for_all, values: Values::default() });
        }
        let values = check_values(&self.parts.fields, values)?;
        Ok(Reply { answer, for_all, values })
    }

    /// The texts its asker wrote: the title, the message, the danger, each field's label, hint, placeholder and option
    /// labels, and every answer's label but Cancel's.
    pub fn own_texts(&self) -> Vec<&Text> {
        let parts = &self.parts;
        let mut texts = vec![&parts.title];
        texts.extend(parts.message.as_ref());
        texts.extend(parts.danger.as_ref());
        texts.extend(parts.fields.iter().flat_map(Field::texts));
        texts.extend(parts.answers.iter().filter(|answer| answer.key != AnswerKey::Cancel).map(|answer| &answer.label));
        texts
    }
}

/// The view of the question the UI draws.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QuestionView {
    /// Which question.
    pub id: QuestionId,
    /// What it is about.
    pub body: QuestionBody,
    /// The question itself.
    pub title: Text,
    /// A line under the title.
    pub message: Option<Text>,
    /// The danger said in words.
    pub danger: Option<Text>,
    /// The offered answers, in order; Cancel among them even when it is not drawn as a button.
    pub answers: Vec<Answer>,
    /// How Cancel is shown: a button, or only Escape and the dialog's close button.
    pub cancel: CancelShown,
    /// The answer Enter chooses.
    pub default: AnswerKey,
    /// The "for all" check box, when offered.
    pub for_all: Option<ForAll>,
    /// The fields, with no rule and no secret.
    pub fields: Vec<FieldView>,
    /// The refusals preset under the fields.
    pub problems: Vec<FieldProblem>,
}

/// As `QuestionParts` is printed.
impl fmt::Debug for QuestionView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuestionView")
            .field("id", &self.id)
            .field("body", &self.body)
            .field("title", &self.title)
            .field("message", &printed(&self.body, self.message.as_ref()))
            .field("danger", &printed(&self.body, self.danger.as_ref()))
            .field("answers", &self.answers)
            .field("cancel", &self.cancel)
            .field("default", &self.default)
            .field("for_all", &self.for_all)
            .field("fields", &self.fields)
            .field("problems", &self.problems)
            .finish()
    }
}

/// The first `FIRST_NAMES` names and "and {count} more" for the rest.
pub(crate) fn first_names(count: u64, mut names: Vec<String>) -> (Vec<String>, Option<Text>) {
    names.truncate(FIRST_NAMES);
    let left_out = count.saturating_sub(names.len() as u64);
    let more = (left_out > 0).then(|| core_text(QUESTION_MORE_NAMES).with("count", TextArg::Count(left_out)));
    (names, more)
}

/// Before a delete. The names are cut to the first `FIRST_NAMES` and the rest said as "and {count} more"; the size, when
/// known, is said in the message. To the Trash the default is to move; a permanent delete's default is Cancel and its
/// danger is said in words.
pub fn delete_question(mode: DeleteMode, count: u64, size: Option<ByteSize>, names: Vec<String>) -> Question {
    let (kept, left_out) = first_names(count, names);
    let (title, danger, confirm, default) = match mode {
        DeleteMode::Trash => (
            QUESTION_TRASH_TITLE,
            None,
            Answer {
                key: AnswerKey::Confirm,
                label: core_text(ANSWER_TRASH_LABEL),
                letter: Some(core_text(ANSWER_TRASH_KEY)),
                tone: Tone::Normal,
            },
            AnswerKey::Confirm,
        ),
        DeleteMode::Permanent => (
            QUESTION_DELETE_TITLE,
            Some(core_text(QUESTION_DELETE_DANGER)),
            Answer {
                key: AnswerKey::Confirm,
                label: core_text(ANSWER_DELETE_LABEL),
                letter: Some(core_text(ANSWER_DELETE_KEY)),
                tone: Tone::Danger,
            },
            AnswerKey::Cancel,
        ),
    };
    Question::built(QuestionParts {
        body: QuestionBody::Delete { mode, count, size, names: kept, more: left_out, notes: Vec::new() },
        title: core_text(title).with("count", TextArg::Count(count)),
        message: size.map(|size| core_text(QUESTION_SIZE).with("size", TextArg::Size(size))),
        danger,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default,
        for_all: None,
        fields: Vec::new(),
    })
}

/// Before a copy or a move: as `delete_question` for the names, `more` and the size; the answers are Confirm (Copy for
/// a copy and a drop copy, Move for the others) and Cancel, the default Confirm; the fields as given
/// (`transfer_fields`). The facts' refused items are cut to the first `FIRST_NAMES`, the rest said by `more_refused`;
/// the notes are kept as given.
pub fn transfer_question(
    transfer: Transfer,
    count: u64,
    size: Option<ByteSize>,
    names: Vec<String>,
    fields: Vec<Field>,
    facts: TransferFacts,
) -> Result<Question, QuestionError> {
    let (title, label, letter) = match transfer {
        Transfer::Copy => (QUESTION_COPY_TITLE, ANSWER_COPY_LABEL, ANSWER_COPY_KEY),
        Transfer::DropCopy => (QUESTION_DROP_COPY_TITLE, ANSWER_COPY_LABEL, ANSWER_COPY_KEY),
        Transfer::Move => (QUESTION_MOVE_TITLE, ANSWER_MOVE_LABEL, ANSWER_MOVE_KEY),
        Transfer::DropMove => (QUESTION_DROP_MOVE_TITLE, ANSWER_MOVE_LABEL, ANSWER_MOVE_KEY),
    };
    let (kept, left_out) = first_names(count, names);
    let mut refused = facts.refused;
    let refused_out = refused.len().saturating_sub(FIRST_NAMES) as u64;
    refused.truncate(FIRST_NAMES);
    let more_refused =
        (refused_out > 0).then(|| core_text(QUESTION_TRANSFER_MORE_REFUSED).with("count", TextArg::Count(refused_out)));
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(label),
        letter: Some(core_text(letter)),
        tone: Tone::Normal,
    };
    Question::new(QuestionParts {
        body: QuestionBody::Transfer {
            transfer,
            count,
            size,
            names: kept,
            more: left_out,
            refused,
            more_refused,
            notes: facts.notes,
        },
        title: core_text(title).with("count", TextArg::Count(count)),
        message: size.map(|size| core_text(QUESTION_SIZE).with("size", TextArg::Size(size))),
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields,
    })
}

/// The fields of the transfer dialog, worded by the core: `destination` (text, required, the caret at the end) and
/// `verify` (a check box, off).
pub fn transfer_fields(destination: &str) -> Vec<Field> {
    vec![
        Field {
            id: FieldId::core("destination"),
            label: core_text(FIELD_DESTINATION_LABEL),
            hint: None,
            kind: FieldKind::Text {
                value: destination.to_owned(),
                placeholder: None,
                select: Selection::End,
                rule: TextRule::Required,
                suggestions: Vec::new(),
            },
        },
        Field {
            id: FieldId::core("verify"),
            label: core_text(FIELD_VERIFY_LABEL),
            hint: None,
            kind: FieldKind::Check { on: false },
        },
    ]
}

/// When the Trash cannot take items: a permanent delete's question (the names cut as for a delete) with its own
/// title, `detail` as the message and the danger said in words; the only destructive answer is the permanent delete,
/// the default Cancel. Always asked (`PermanentDelete`).
pub fn no_trash_question(count: u64, size: Option<ByteSize>, names: Vec<String>, detail: &str) -> Question {
    let (kept, left_out) = first_names(count, names);
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(ANSWER_DELETE_LABEL),
        letter: Some(core_text(ANSWER_DELETE_KEY)),
        tone: Tone::Danger,
    };
    Question::built(QuestionParts {
        body: QuestionBody::Delete {
            mode: DeleteMode::Permanent,
            count,
            size,
            names: kept,
            more: left_out,
            notes: Vec::new(),
        },
        title: core_text(QUESTION_NO_TRASH_TITLE).with("count", TextArg::Count(count)),
        message: Some(core_text(QUESTION_NO_TRASH_MESSAGE).with("detail", TextArg::Text(detail.to_owned()))),
        danger: Some(core_text(QUESTION_NO_TRASH_DANGER)),
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Cancel,
        for_all: None,
        fields: Vec::new(),
    })
}

/// "Quit Childhood Commander?": a form without fields; Quit (`AnswerKey::Confirm`, letter `core.answer.quit.key`,
/// `Tone::Normal`) and Cancel as a button; the default Quit. It is no confirmation: no setting skips it.
pub fn quit_question() -> Question {
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(ANSWER_QUIT_LABEL),
        letter: Some(core_text(ANSWER_QUIT_KEY)),
        tone: Tone::Normal,
    };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_QUIT_TITLE),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: Vec::new(),
    })
}

/// Whether the browser, or the mail program, is to open `address`: the message is the whole of it, and a host that is not
/// written in ASCII is said in ASCII too, by `danger`. Open or Cancel; Cancel is the default. It is no confirmation: no
/// setting skips it.
pub fn open_address_question(address: &str) -> Question {
    let confirm = Answer {
        key: AnswerKey::Confirm,
        label: core_text(ANSWER_OPEN_ADDRESS_LABEL),
        letter: None,
        tone: Tone::Normal,
    };
    let (title, by) = if is_mail_address(address) {
        (QUESTION_OPEN_ADDRESS_MAIL_TITLE, OpenedBy::Mail)
    } else {
        (QUESTION_OPEN_ADDRESS_TITLE, OpenedBy::Browser)
    };
    let hosts = ascii_hosts(address);
    let host = (!hosts.is_empty())
        .then(|| core_text(QUESTION_OPEN_ADDRESS_HOST).with("host", TextArg::Text(hosts.join(", "))));
    Question::built(QuestionParts {
        body: QuestionBody::Address { by },
        title: core_text(title),
        message: Some(core_text(QUESTION_OPEN_ADDRESS_TEXT).with("address", TextArg::Text(address.to_owned()))),
        danger: host,
        answers: vec![confirm, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Cancel,
        for_all: None,
        fields: Vec::new(),
    })
}

/// The transfer's note on the items already at the destination: `core.question.transfer.conflicts`, `count`.
pub fn conflicts_note(count: u64) -> Text {
    core_text(QUESTION_TRANSFER_CONFLICTS).with("count", TextArg::Count(count))
}

/// The transfer's note on the space: `core.question.transfer.space`, `needed` and `free` as sizes. Said where a zone
/// off the disk may make room as it goes (a phone deletes an old item first); onto a disk a transfer is refused instead
/// (`no_room`).
pub fn space_note(needed: ByteSize, free: ByteSize) -> Text {
    core_text(QUESTION_TRANSFER_SPACE).with("needed", TextArg::Size(needed)).with("free", TextArg::Size(free))
}

/// The refusal of a transfer that needs `needed` bytes where its destination has `free` (the plain available space the
/// zone's tab shows), before anything is written, as Finder refuses: `core.operation.refused.no-room`. `None` when it
/// fits, and when nobody knows the room: then a disk that is full fails the file with its own line.
pub fn no_room(needed: ByteSize, free: Option<ByteSize>) -> Option<Text> {
    let free = free.filter(|free| *free < needed)?;
    Some(core_text(OPERATION_REFUSED_NO_ROOM).with("needed", TextArg::Size(needed)).with("free", TextArg::Size(free)))
}

/// The transfer's note on the zone it goes to.
pub fn zone_note(zone: &str) -> Text {
    note_on(QUESTION_TRANSFER_ZONE, zone)
}

/// The transfer's note on a zone that keeps of an item its name and its content, and none of its marks. Of its date it
/// says nothing, as that is known only after a write.
pub fn only_content_note(zone: &str) -> Text {
    note_on(QUESTION_TRANSFER_ONLY_CONTENT, zone)
}

/// The transfer's note on a zone that was seen to drop the dates of files, or that copies within itself: in the place
/// of `only_content_note`, as it says the rest too.
pub fn no_dates_note(zone: &str) -> Text {
    note_on(QUESTION_TRANSFER_NO_DATES, zone)
}

/// The first `FIRST_NAMES` of `notes`, one for each item, and "and {count} more" for the rest.
pub fn first_notes(mut notes: Vec<Text>) -> Vec<Text> {
    let left_out = notes.len().saturating_sub(FIRST_NAMES) as u64;
    notes.truncate(FIRST_NAMES);
    if left_out > 0 {
        notes.push(core_text(QUESTION_MORE_NAMES).with("count", TextArg::Count(left_out)));
    }
    notes
}

/// The note of a delete or a move on the item `name`, which may be one file with `other`, an item left where it is.
pub fn one_file_note(name: &str, other: &str, zone: &str) -> Text {
    note_on(QUESTION_ONE_FILE, zone)
        .with("name", TextArg::Text(name.to_owned()))
        .with("other", TextArg::Text(other.to_owned()))
}

/// `one_file_note` of the first of several such items, with how many more there are.
pub fn first_one_file_note(name: &str, other: &str, zone: &str, more: u64) -> Text {
    if more == 0 {
        return one_file_note(name, other, zone);
    }
    note_on(QUESTION_ONE_FILE_MORE, zone)
        .with("name", TextArg::Text(name.to_owned()))
        .with("other", TextArg::Text(other.to_owned()))
        .with("count", TextArg::Count(more))
}

/// The transfer's note on a zone that moves its items and cannot rename them, where an item may be kept beside another.
pub fn keep_both_no_dates_note(zone: &str) -> Text {
    note_on(QUESTION_TRANSFER_KEEP_BOTH_NO_DATES, zone)
}

fn note_on(key: CoreKey, zone: &str) -> Text {
    core_text(key).with("zone", TextArg::Text(zone.to_owned()))
}

#[cfg(test)]
mod tests;
