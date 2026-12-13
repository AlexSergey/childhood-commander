//! The answers given "for all" during one run, and the asking of the run's four questions: a conflict, an old item to be
//! deleted first, an error and a protected item.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::answer::{Answer, AnswerKey, cancel_answer, run_answers, run_for_all};
use crate::conflict::{
    ConflictAnswer, ConflictDecision, ConflictPair, ConflictPolicy, conflict_question_without, delete_first_question,
    is_left_out,
};
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::questions::{Questions, Unanswered};
use crate::text::{Text, TextArg};
use crate::texts::{
    QUESTION_ERROR_TITLE, QUESTION_PROTECTED_LOCKED_MESSAGE, QUESTION_PROTECTED_LOCKED_TITLE,
    QUESTION_PROTECTED_NO_KEY, QUESTION_PROTECTED_NO_LABEL, QUESTION_PROTECTED_NOT_OWNER_MESSAGE,
    QUESTION_PROTECTED_NOT_OWNER_TITLE, QUESTION_PROTECTED_READ_ONLY_MESSAGE, QUESTION_PROTECTED_READ_ONLY_TITLE,
    QUESTION_PROTECTED_YES_KEY, QUESTION_PROTECTED_YES_LABEL, core_text,
};
use crate::view::Tone;

/// What the user may answer an error with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAnswer {
    /// Try again.
    Retry,
    /// Leave this item.
    Skip,
    /// Leave this and every further failed item.
    SkipAll,
    /// End the run.
    Cancel,
}

impl TryFrom<AnswerKey> for ErrorAnswer {
    /// The key that is not an error answer.
    type Error = AnswerKey;

    fn try_from(key: AnswerKey) -> Result<Self, AnswerKey> {
        match key {
            AnswerKey::Retry => Ok(Self::Retry),
            AnswerKey::Skip => Ok(Self::Skip),
            AnswerKey::SkipAll => Ok(Self::SkipAll),
            AnswerKey::Cancel => Ok(Self::Cancel),
            _ => Err(key),
        }
    }
}

/// What a run does with one failed item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorDecision {
    /// Try again.
    Retry,
    /// Leave it.
    Skip,
}

/// Why an item is protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Locked against change.
    Locked,
    /// Read-only.
    ReadOnly,
    /// Another user's; the app never elevates.
    NotOwner,
}

/// What a run does with one protected item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectedDecision {
    /// Write over it.
    Replace,
    /// Leave it.
    Skip,
}

/// What a run does when the old item has to go before the new one is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteFirstDecision {
    /// Delete the old one, then write the new one.
    DeleteOld,
    /// Keep both, the new one under another name.
    KeepBoth,
    /// Leave the new one out.
    Skip,
}

/// The answers given "for all" during one run.
#[derive(Clone, Debug, Default)]
pub struct RunPolicies {
    conflict: Option<ConflictAnswer>,
    delete_first: Option<DeleteFirstDecision>,
    /// No answer to that question is for all any more.
    is_each_delete_asked: bool,
    skip_errors: bool,
    locked: Option<ProtectedDecision>,
    read_only: Option<ProtectedDecision>,
}

impl RunPolicies {
    /// A conflict is decided by an answer given "for all": none is asked about any more.
    pub fn is_conflict_answered(&self) -> bool {
        self.conflict.is_some()
    }

    /// With a stored policy: decides without asking. Else asks `conflict_question` (with "for all" while `more`
    /// items remain); an answer that is not a conflict answer, Cancel included, is `Cancelled`; an answer given "for
    /// all" is stored. The decision is always made per item.
    pub fn conflict(
        &mut self,
        pair: &ConflictPair,
        more: bool,
        questions: &dyn Questions,
    ) -> Result<ConflictDecision, Unanswered> {
        self.conflict_without(pair, &[], more, questions)
    }

    /// As `conflict`, the answers of `without` not offered. A stored answer that is among them skips the item. Skip, the
    /// default, is always offered.
    pub fn conflict_without(
        &mut self,
        pair: &ConflictPair,
        without: &[ConflictAnswer],
        more: bool,
        questions: &dyn Questions,
    ) -> Result<ConflictDecision, Unanswered> {
        if let Some(answer) = self.conflict {
            let answer = if is_left_out(answer, without) { ConflictAnswer::Skip } else { answer };
            return Ok(ConflictPolicy::new(answer).decide(pair));
        }
        let reply = questions.ask(conflict_question_without(pair, without, more))?;
        let answer = ConflictAnswer::try_from(reply.answer).map_err(|_| Unanswered::Cancelled)?;
        if is_left_out(answer, without) {
            return Err(Unanswered::Cancelled);
        }
        if reply.for_all {
            self.conflict = Some(answer);
        }
        Ok(ConflictPolicy::new(answer).decide(pair))
    }

    /// Whether the old item may be deleted before the new one is written. Only its own "for all" is reused: no answer to
    /// a conflict or to a protected item ever decides it.
    pub fn delete_first(
        &mut self,
        pair: &ConflictPair,
        zone: &str,
        more: bool,
        questions: &dyn Questions,
    ) -> Result<DeleteFirstDecision, Unanswered> {
        if let Some(decision) = self.delete_first {
            return Ok(decision);
        }
        let more = more && !self.is_each_delete_asked;
        let reply = questions.ask(delete_first_question(pair, zone, more))?;
        let decision = match reply.answer {
            AnswerKey::Replace => DeleteFirstDecision::DeleteOld,
            AnswerKey::KeepBoth => DeleteFirstDecision::KeepBoth,
            AnswerKey::Skip => DeleteFirstDecision::Skip,
            _ => return Err(Unanswered::Cancelled),
        };
        if reply.for_all {
            self.delete_first = Some(decision);
        }
        Ok(decision)
    }

    /// An old item was deleted and its new one was not written: from now on no answer is reused, and each further
    /// delete is asked on its own.
    pub fn delete_first_each_time(&mut self) {
        self.delete_first = None;
        self.is_each_delete_asked = true;
    }

    /// After Skip all: `Skip` without asking. Retry is never stored.
    pub fn error(
        &mut self,
        item: &Path,
        reason: Text,
        more: bool,
        questions: &dyn Questions,
    ) -> Result<ErrorDecision, Unanswered> {
        if self.skip_errors {
            return Ok(ErrorDecision::Skip);
        }
        let reply = questions.ask(error_question(item, reason, more))?;
        match ErrorAnswer::try_from(reply.answer) {
            Ok(ErrorAnswer::Retry) => Ok(ErrorDecision::Retry),
            Ok(ErrorAnswer::Skip) => Ok(ErrorDecision::Skip),
            Ok(ErrorAnswer::SkipAll) => {
                self.skip_errors = true;
                Ok(ErrorDecision::Skip)
            }
            Ok(ErrorAnswer::Cancel) | Err(_) => Err(Unanswered::Cancelled),
        }
    }

    /// `NotOwner` is `Skip` without asking (the app never elevates); a decision stored for the same `Why` is reused;
    /// else asked, and stored for that `Why` only when given "for all" (Replace given for a locked item never decides
    /// a read-only one). A conflict policy never decides here.
    pub fn protected(
        &mut self,
        item: &Path,
        why: Why,
        more: bool,
        questions: &dyn Questions,
    ) -> Result<ProtectedDecision, Unanswered> {
        let stored = match why {
            Why::NotOwner => return Ok(ProtectedDecision::Skip),
            Why::Locked => &mut self.locked,
            Why::ReadOnly => &mut self.read_only,
        };
        if let Some(decision) = *stored {
            return Ok(decision);
        }
        let reply = questions.ask(protected_question(item, why, more))?;
        let decision = match reply.answer {
            AnswerKey::Replace => ProtectedDecision::Replace,
            AnswerKey::Skip => ProtectedDecision::Skip,
            _ => return Err(Unanswered::Cancelled),
        };
        if reply.for_all {
            *stored = Some(decision);
        }
        Ok(decision)
    }
}

/// The item's file name, or its whole path when it has none.
fn name_of(item: &Path) -> String {
    item.file_name().unwrap_or(item.as_os_str()).to_string_lossy().into_owned()
}

/// The question for a failed item: Retry, Skip, Skip all (when `for_all`) and Cancel, the default Retry; no "for all"
/// box.
pub fn error_question(item: &Path, reason: Text, for_all: bool) -> Question {
    let mut keys = vec![AnswerKey::Retry, AnswerKey::Skip];
    if for_all {
        keys.push(AnswerKey::SkipAll);
    }
    Question::built(QuestionParts {
        body: QuestionBody::Error { item: item.to_string_lossy().into_owned(), reason },
        title: core_text(QUESTION_ERROR_TITLE).with("name", TextArg::Text(name_of(item))),
        message: None,
        danger: None,
        answers: run_answers(keys),
        cancel: CancelShown::Button,
        default: AnswerKey::Retry,
        for_all: None,
        fields: Vec::new(),
    })
}

/// "Yes, replace" (a danger, Replace), "No" (Skip) and Cancel, shown only as Escape and the dialog's close button.
fn yes_or_no() -> Vec<Answer> {
    let yes = Answer {
        key: AnswerKey::Replace,
        label: core_text(QUESTION_PROTECTED_YES_LABEL),
        letter: Some(core_text(QUESTION_PROTECTED_YES_KEY)),
        tone: Tone::Danger,
    };
    let no = Answer {
        key: AnswerKey::Skip,
        label: core_text(QUESTION_PROTECTED_NO_LABEL),
        letter: Some(core_text(QUESTION_PROTECTED_NO_KEY)),
        tone: Tone::Normal,
    };
    vec![yes, no, cancel_answer()]
}

/// The question for a protected item. A locked or read-only one asks "Replace it anyway?" with "Yes, replace" (a
/// danger) and "No" (Skip, the default); its Cancel is offered but not drawn as a button (`CancelShown::CloseOnly`).
/// Another user's item offers Skip, the default, and a Cancel button. The "for all" box when `for_all`.
pub fn protected_question(item: &Path, why: Why, for_all: bool) -> Question {
    let (title, message, answers, cancel) = match why {
        Why::Locked => {
            (QUESTION_PROTECTED_LOCKED_TITLE, QUESTION_PROTECTED_LOCKED_MESSAGE, yes_or_no(), CancelShown::CloseOnly)
        }
        Why::ReadOnly => (
            QUESTION_PROTECTED_READ_ONLY_TITLE,
            QUESTION_PROTECTED_READ_ONLY_MESSAGE,
            yes_or_no(),
            CancelShown::CloseOnly,
        ),
        Why::NotOwner => (
            QUESTION_PROTECTED_NOT_OWNER_TITLE,
            QUESTION_PROTECTED_NOT_OWNER_MESSAGE,
            run_answers([AnswerKey::Skip]),
            CancelShown::Button,
        ),
    };
    Question::built(QuestionParts {
        body: QuestionBody::Protected { item: item.to_string_lossy().into_owned(), why },
        title: core_text(title).with("name", TextArg::Text(name_of(item))),
        message: Some(core_text(message)),
        danger: None,
        answers,
        cancel,
        default: AnswerKey::Skip,
        for_all: for_all.then(run_for_all),
        fields: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
