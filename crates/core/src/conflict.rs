//! A name already taken at the destination: what the pair offers, what each answer does to it, and the question.

use serde::Serialize;
use ts_rs::TS;

use crate::answer::{Answer, AnswerKey, run_answers, run_for_all};
use crate::entry::EntryKind;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::size::{ByteSize, Timestamp};
use crate::text::{Text, TextArg};
use crate::texts::{
    ANSWER_DELETE_FIRST_KEY, ANSWER_DELETE_FIRST_LABEL, QUESTION_CONFLICT_TITLE, QUESTION_DELETE_FIRST_MESSAGE,
    QUESTION_DELETE_FIRST_TITLE, REPORT_SKIPPED_DATE_UNKNOWN, REPORT_SKIPPED_KIND_DIFFERS, REPORT_SKIPPED_NOT_OLDER,
    REPORT_SKIPPED_NOT_RESUMABLE, REPORT_SKIPPED_SAME_SIZE, REPORT_SKIPPED_SIZE_UNKNOWN, core_text,
};
use crate::view::Tone;

/// What the user needs to know about one of the two items.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ItemFacts {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// Its size, when known.
    pub size: Option<ByteSize>,
    /// Its last change, when known.
    pub modified: Option<Timestamp>,
}

/// Which of the two items was changed last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Newer {
    /// The item already there.
    Existing,
    /// The item coming in.
    Incoming,
    /// Both at the same time.
    Same,
}

/// Whether the existing file's bytes are the incoming file's first bytes; checked by the executor before it asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefix {
    /// Not checked.
    NotChecked,
    /// The existing file is the start of the incoming one.
    Matches,
    /// It is not.
    Differs,
}

/// The two items of one conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictPair {
    /// What is there.
    pub existing: ItemFacts,
    /// What comes in.
    pub incoming: ItemFacts,
    /// Whether the existing file starts the incoming one.
    pub prefix: Prefix,
}

/// What the user may answer a conflict with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictAnswer {
    /// Write over the existing item.
    Replace,
    /// Leave the incoming item out.
    Skip,
    /// Keep both, the incoming one under another name.
    KeepBoth,
    /// Rename the existing item and bring the incoming one in.
    RenameExisting,
    /// Write over the existing item when it is older.
    ReplaceIfOlder,
    /// Write over the existing item when the sizes differ.
    ReplaceIfSizeDiffers,
    /// Continue the partly written existing file.
    Resume,
    /// Look at the two before deciding; never offered yet.
    Compare,
}

impl From<ConflictAnswer> for AnswerKey {
    fn from(answer: ConflictAnswer) -> Self {
        match answer {
            ConflictAnswer::Replace => Self::Replace,
            ConflictAnswer::Skip => Self::Skip,
            ConflictAnswer::KeepBoth => Self::KeepBoth,
            ConflictAnswer::RenameExisting => Self::RenameExisting,
            ConflictAnswer::ReplaceIfOlder => Self::ReplaceIfOlder,
            ConflictAnswer::ReplaceIfSizeDiffers => Self::ReplaceIfSizeDiffers,
            ConflictAnswer::Resume => Self::Resume,
            ConflictAnswer::Compare => Self::Compare,
        }
    }
}

impl TryFrom<AnswerKey> for ConflictAnswer {
    /// The key that is not a conflict answer.
    type Error = AnswerKey;

    fn try_from(key: AnswerKey) -> Result<Self, AnswerKey> {
        match key {
            AnswerKey::Replace => Ok(Self::Replace),
            AnswerKey::Skip => Ok(Self::Skip),
            AnswerKey::KeepBoth => Ok(Self::KeepBoth),
            AnswerKey::RenameExisting => Ok(Self::RenameExisting),
            AnswerKey::ReplaceIfOlder => Ok(Self::ReplaceIfOlder),
            AnswerKey::ReplaceIfSizeDiffers => Ok(Self::ReplaceIfSizeDiffers),
            AnswerKey::Resume => Ok(Self::Resume),
            AnswerKey::Compare => Ok(Self::Compare),
            AnswerKey::Confirm | AnswerKey::Cancel | AnswerKey::Retry | AnswerKey::SkipAll => Err(key),
        }
    }
}

impl ConflictPair {
    /// By `modified`; `None` when either date is unknown.
    pub fn newer(&self) -> Option<Newer> {
        let (existing, incoming) = (self.existing.modified?, self.incoming.modified?);
        Some(match existing.cmp(&incoming) {
            std::cmp::Ordering::Greater => Newer::Existing,
            std::cmp::Ordering::Less => Newer::Incoming,
            std::cmp::Ordering::Equal => Newer::Same,
        })
    }

    /// Whether the incoming item may be written over the existing one: the same kind, and not a folder.
    fn may_replace(&self) -> bool {
        self.existing.kind == self.incoming.kind && self.existing.kind != EntryKind::Folder
    }

    /// Whether the existing file is a shorter, checked start of the incoming one.
    fn may_resume(&self) -> bool {
        let shorter = match (self.existing.size, self.incoming.size) {
            (Some(existing), Some(incoming)) => existing < incoming,
            _ => false,
        };
        self.existing.kind == EntryKind::File
            && self.incoming.kind == EntryKind::File
            && shorter
            && self.prefix == Prefix::Matches
    }

    /// The answers that make sense for the pair, in the dialog's order: `Replace`, `KeepBoth`, `RenameExisting`,
    /// `ReplaceIfOlder`, `ReplaceIfSizeDiffers`, `Resume`, `Skip`. Two items of one kind, not a folder, offer `Replace`,
    /// `KeepBoth`, `RenameExisting` and `Skip`, `ReplaceIfOlder` with both dates, `ReplaceIfSizeDiffers` with both sizes and
    /// `Resume` when `may_resume`. Two folders or two kinds offer `KeepBoth`, `RenameExisting` and `Skip`. Never `Compare`.
    pub fn offered(&self) -> Vec<ConflictAnswer> {
        if !self.may_replace() {
            return vec![ConflictAnswer::KeepBoth, ConflictAnswer::RenameExisting, ConflictAnswer::Skip];
        }
        let dated = self.existing.modified.is_some() && self.incoming.modified.is_some();
        let sized = self.existing.size.is_some() && self.incoming.size.is_some();
        let optional = [
            (ConflictAnswer::ReplaceIfOlder, dated),
            (ConflictAnswer::ReplaceIfSizeDiffers, sized),
            (ConflictAnswer::Resume, self.may_resume()),
        ];
        let mut offered = vec![ConflictAnswer::Replace, ConflictAnswer::KeepBoth, ConflictAnswer::RenameExisting];
        offered.extend(optional.into_iter().filter(|(_, fits)| *fits).map(|(answer, _)| answer));
        offered.push(ConflictAnswer::Skip);
        offered
    }
}

/// The answer given "for all", kept on the running operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConflictPolicy(ConflictAnswer);

impl ConflictPolicy {
    /// A policy that applies `answer` to every conflict.
    pub fn new(answer: ConflictAnswer) -> ConflictPolicy {
        ConflictPolicy(answer)
    }

    /// What the answer does to this pair, checked per item, the same for a single answer and a stored one.
    /// `Skip` and `Compare` skip without a reason; `KeepBoth` and `RenameExisting` stand. `Replace`, `ReplaceIfOlder` and
    /// `ReplaceIfSizeDiffers` on two kinds or two folders skip as `KindDiffers`; otherwise `Replace` replaces,
    /// `ReplaceIfOlder` replaces when the existing item is older and `ReplaceIfSizeDiffers` when the sizes differ,
    /// each else skipping with its reason (a missing date or size included). `Resume` resumes when offered for the
    /// pair, else skips as `NotResumable`.
    pub fn decide(self, pair: &ConflictPair) -> ConflictDecision {
        let skip = |reason| ConflictDecision::Skip(Some(reason));
        match self.0 {
            ConflictAnswer::Skip | ConflictAnswer::Compare => ConflictDecision::Skip(None),
            ConflictAnswer::KeepBoth => ConflictDecision::KeepBoth,
            ConflictAnswer::RenameExisting => ConflictDecision::RenameExisting,
            ConflictAnswer::Resume if pair.offered().contains(&ConflictAnswer::Resume) => ConflictDecision::Resume,
            ConflictAnswer::Resume => skip(SkipReason::NotResumable),
            _ if !pair.may_replace() => skip(SkipReason::KindDiffers),
            ConflictAnswer::Replace => ConflictDecision::Replace,
            ConflictAnswer::ReplaceIfOlder => match pair.newer() {
                None => skip(SkipReason::DateUnknown),
                Some(Newer::Incoming) => ConflictDecision::Replace,
                Some(Newer::Existing | Newer::Same) => skip(SkipReason::NotOlder),
            },
            ConflictAnswer::ReplaceIfSizeDiffers => match (pair.existing.size, pair.incoming.size) {
                (Some(existing), Some(incoming)) if existing != incoming => ConflictDecision::Replace,
                (Some(_), Some(_)) => skip(SkipReason::SameSize),
                _ => skip(SkipReason::SizeUnknown),
            },
        }
    }
}

/// What a run does with one conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictDecision {
    /// Write over the existing item.
    Replace,
    /// Leave the incoming item out, with the reason a stored rule gives, if any.
    Skip(Option<SkipReason>),
    /// Keep both.
    KeepBoth,
    /// Rename the existing item and bring the incoming one in.
    RenameExisting,
    /// Continue the existing file.
    Resume,
}

/// Why a stored rule left an item out; the report says it. `SizeUnknown` is for a stored "replace if the size
/// differs" meeting an item of unknown size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The existing item is not older.
    NotOlder,
    /// A date is unknown.
    DateUnknown,
    /// The sizes are the same.
    SameSize,
    /// A size is unknown.
    SizeUnknown,
    /// The existing file is not a checked start of the incoming one.
    NotResumable,
    /// A folder against a file, or two folders.
    KindDiffers,
}

impl SkipReason {
    /// The report's words for the item `name`.
    pub fn text(self, name: &str) -> Text {
        let key = match self {
            Self::NotOlder => REPORT_SKIPPED_NOT_OLDER,
            Self::DateUnknown => REPORT_SKIPPED_DATE_UNKNOWN,
            Self::SameSize => REPORT_SKIPPED_SAME_SIZE,
            Self::SizeUnknown => REPORT_SKIPPED_SIZE_UNKNOWN,
            Self::NotResumable => REPORT_SKIPPED_NOT_RESUMABLE,
            Self::KindDiffers => REPORT_SKIPPED_KIND_DIFFERS,
        };
        core_text(key).with("name", TextArg::Text(name.to_owned()))
    }
}

/// The question for one conflict: the answers the pair offers (those that write over an item are dangers), Cancel,
/// the default `Skip`, and the "for all" check box when `for_all`.
pub fn conflict_question(pair: &ConflictPair, for_all: bool) -> Question {
    conflict_question_without(pair, &[], for_all)
}

/// Whether `answer` is not to be given when those of `without` are left out; Skip, the default, always may be.
pub(crate) fn is_left_out(answer: ConflictAnswer, without: &[ConflictAnswer]) -> bool {
    answer != ConflictAnswer::Skip && without.contains(&answer)
}

/// As `conflict_question`, the answers of `without` left out; Skip stays, as it is the default.
pub fn conflict_question_without(pair: &ConflictPair, without: &[ConflictAnswer], for_all: bool) -> Question {
    let offered = pair.offered().into_iter().filter(|answer| !is_left_out(*answer, without));
    let title = core_text(QUESTION_CONFLICT_TITLE).with("name", TextArg::Text(pair.existing.name.clone()));
    question_of(pair, title, None, run_answers(offered.map(AnswerKey::from)), for_all)
}

/// Before an item is deleted to make room for the one that replaces it, on a zone that cannot rename. It is a conflict
/// like the one before it, so no setting skips it: Delete the old one (a danger, `AnswerKey::Replace`), Keep both, Skip,
/// the default, and Cancel.
pub fn delete_first_question(pair: &ConflictPair, zone: &str, for_all: bool) -> Question {
    let named = |key| core_text(key).with("name", TextArg::Text(pair.existing.name.clone()));
    let delete = Answer {
        key: AnswerKey::Replace,
        label: core_text(ANSWER_DELETE_FIRST_LABEL),
        letter: Some(core_text(ANSWER_DELETE_FIRST_KEY)),
        tone: Tone::Danger,
    };
    let mut answers = vec![delete];
    answers.extend(run_answers([AnswerKey::KeepBoth, AnswerKey::Skip]));
    let message = named(QUESTION_DELETE_FIRST_MESSAGE).with("zone", TextArg::Text(zone.to_owned()));
    question_of(pair, named(QUESTION_DELETE_FIRST_TITLE), Some(message), answers, for_all)
}

/// A question on the two items of `pair`, its default Skip.
fn question_of(
    pair: &ConflictPair,
    title: Text,
    message: Option<Text>,
    answers: Vec<Answer>,
    for_all: bool,
) -> Question {
    Question::built(QuestionParts {
        body: QuestionBody::Conflict {
            existing: pair.existing.clone(),
            incoming: pair.incoming.clone(),
            newer: pair.newer(),
        },
        title,
        message,
        danger: None,
        answers,
        cancel: CancelShown::Button,
        default: AnswerKey::Skip,
        for_all: for_all.then(run_for_all),
        fields: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
