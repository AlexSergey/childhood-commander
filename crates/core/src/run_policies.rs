//! The answers given "for all" during one run, and the asking of the run's three questions: a conflict, an error and a
//! protected item.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::answer::{AnswerKey, run_answers, run_for_all};
use crate::conflict::{ConflictAnswer, ConflictDecision, ConflictPair, ConflictPolicy, conflict_question};
use crate::question::{Question, QuestionBody, QuestionParts};
use crate::questions::{Questions, Unanswered};
use crate::text::{Text, TextArg};
use crate::texts::{
    QUESTION_ERROR_TITLE, QUESTION_PROTECTED_TITLE, QUESTION_PROTECTED_WHY_LOCKED, QUESTION_PROTECTED_WHY_NOT_OWNER,
    QUESTION_PROTECTED_WHY_READ_ONLY, core_text,
};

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

/// The answers given "for all" during one run.
#[derive(Clone, Debug, Default)]
pub struct RunPolicies {
    conflict: Option<ConflictPolicy>,
    skip_errors: bool,
    locked: Option<ProtectedDecision>,
    read_only: Option<ProtectedDecision>,
}

impl RunPolicies {
    /// With a stored policy: decides without asking. Else asks `conflict_question` (with "for all" while `more`
    /// items remain); an answer that is not a conflict answer, Cancel included, is `Cancelled`; an answer given "for
    /// all" is stored. The decision is always made per item.
    pub fn conflict(
        &mut self,
        pair: &ConflictPair,
        more: bool,
        questions: &dyn Questions,
    ) -> Result<ConflictDecision, Unanswered> {
        if let Some(policy) = self.conflict {
            return Ok(policy.decide(pair));
        }
        let reply = questions.ask(conflict_question(pair, more))?;
        let answer = ConflictAnswer::try_from(reply.answer).map_err(|_| Unanswered::Cancelled)?;
        let policy = ConflictPolicy::new(answer);
        if reply.for_all {
            self.conflict = Some(policy);
        }
        Ok(policy.decide(pair))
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
        default: AnswerKey::Retry,
        for_all: None,
        fields: Vec::new(),
    })
}

/// The question for a protected item: Replace (a danger) unless the item is another user's, Skip and Cancel, the
/// default Skip; the "for all" box when `for_all`.
pub fn protected_question(item: &Path, why: Why, for_all: bool) -> Question {
    let (reason, keys) = match why {
        Why::Locked => (QUESTION_PROTECTED_WHY_LOCKED, vec![AnswerKey::Replace, AnswerKey::Skip]),
        Why::ReadOnly => (QUESTION_PROTECTED_WHY_READ_ONLY, vec![AnswerKey::Replace, AnswerKey::Skip]),
        Why::NotOwner => (QUESTION_PROTECTED_WHY_NOT_OWNER, vec![AnswerKey::Skip]),
    };
    Question::built(QuestionParts {
        body: QuestionBody::Protected { item: item.to_string_lossy().into_owned(), why },
        title: core_text(QUESTION_PROTECTED_TITLE).with("name", TextArg::Text(name_of(item))),
        message: Some(core_text(reason)),
        danger: None,
        answers: run_answers(keys),
        default: AnswerKey::Skip,
        for_all: for_all.then(run_for_all),
        fields: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
