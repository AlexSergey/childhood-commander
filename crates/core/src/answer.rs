//! What a user may answer a question with: the answer keys, an offered answer and the "for all" check box.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::text::Text;
use crate::texts::{
    ANSWER_CANCEL_LABEL, ANSWER_COMPARE_KEY, ANSWER_COMPARE_LABEL, ANSWER_KEEP_BOTH_KEY, ANSWER_KEEP_BOTH_LABEL,
    ANSWER_RENAME_EXISTING_KEY, ANSWER_RENAME_EXISTING_LABEL, ANSWER_REPLACE_IF_OLDER_KEY,
    ANSWER_REPLACE_IF_OLDER_LABEL, ANSWER_REPLACE_IF_SIZE_DIFFERS_KEY, ANSWER_REPLACE_IF_SIZE_DIFFERS_LABEL,
    ANSWER_REPLACE_KEY, ANSWER_REPLACE_LABEL, ANSWER_RESUME_KEY, ANSWER_RESUME_LABEL, ANSWER_RETRY_KEY,
    ANSWER_RETRY_LABEL, ANSWER_SKIP_ALL_KEY, ANSWER_SKIP_ALL_LABEL, ANSWER_SKIP_KEY, ANSWER_SKIP_LABEL, CoreKey,
    QUESTION_FOR_ALL_KEY, QUESTION_FOR_ALL_LABEL, core_text,
};
use crate::view::Tone;

/// What an answer means; the UI sends one of the question's offered keys, never a label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AnswerKey {
    /// Go ahead (every confirmation and form).
    Confirm,
    /// Do nothing (every question).
    Cancel,
    /// Write over the existing item.
    Replace,
    /// Leave this item alone.
    Skip,
    /// Keep the existing item and the incoming one under another name.
    KeepBoth,
    /// Rename the existing item and bring the incoming one in.
    RenameExisting,
    /// Write over the existing item only when it is older.
    ReplaceIfOlder,
    /// Write over the existing item only when the sizes differ.
    ReplaceIfSizeDiffers,
    /// Continue a partly written item.
    Resume,
    /// Look at the two items before deciding.
    Compare,
    /// Try the failed item again.
    Retry,
    /// Skip this and every further failed item.
    SkipAll,
}

impl AnswerKey {
    /// `Replace`, `ReplaceIfOlder`, `ReplaceIfSizeDiffers` and `Resume` write over an existing item.
    pub fn writes_over(self) -> bool {
        matches!(self, Self::Replace | Self::ReplaceIfOlder | Self::ReplaceIfSizeDiffers | Self::Resume)
    }
}

/// One offered answer: its key, its label and its letter as the core's texts, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// What choosing it means.
    pub key: AnswerKey,
    /// The label of its button.
    pub label: Text,
    /// The letter that chooses it, a one-character text of the dictionary; `None` for Cancel (Escape) and a form's
    /// confirm (Enter).
    pub letter: Option<Text>,
    /// How it is drawn.
    pub tone: Tone,
}

/// The "for all" check box: its label and the letter that toggles it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ForAll {
    /// The label of the check box.
    pub label: Text,
    /// The letter that toggles it.
    pub letter: Text,
}

/// Cancel: the core's label, no letter (Escape), drawn normally.
pub(crate) fn cancel_answer() -> Answer {
    Answer { key: AnswerKey::Cancel, label: core_text(ANSWER_CANCEL_LABEL), letter: None, tone: Tone::Normal }
}

/// The label and the letter of the run questions' answers; Confirm's wording belongs to its question and Cancel has no
/// letter.
fn wording(key: AnswerKey) -> Option<(CoreKey, CoreKey)> {
    match key {
        AnswerKey::Replace => Some((ANSWER_REPLACE_LABEL, ANSWER_REPLACE_KEY)),
        AnswerKey::Skip => Some((ANSWER_SKIP_LABEL, ANSWER_SKIP_KEY)),
        AnswerKey::KeepBoth => Some((ANSWER_KEEP_BOTH_LABEL, ANSWER_KEEP_BOTH_KEY)),
        AnswerKey::RenameExisting => Some((ANSWER_RENAME_EXISTING_LABEL, ANSWER_RENAME_EXISTING_KEY)),
        AnswerKey::ReplaceIfOlder => Some((ANSWER_REPLACE_IF_OLDER_LABEL, ANSWER_REPLACE_IF_OLDER_KEY)),
        AnswerKey::ReplaceIfSizeDiffers => {
            Some((ANSWER_REPLACE_IF_SIZE_DIFFERS_LABEL, ANSWER_REPLACE_IF_SIZE_DIFFERS_KEY))
        }
        AnswerKey::Resume => Some((ANSWER_RESUME_LABEL, ANSWER_RESUME_KEY)),
        AnswerKey::Compare => Some((ANSWER_COMPARE_LABEL, ANSWER_COMPARE_KEY)),
        AnswerKey::Retry => Some((ANSWER_RETRY_LABEL, ANSWER_RETRY_KEY)),
        AnswerKey::SkipAll => Some((ANSWER_SKIP_ALL_LABEL, ANSWER_SKIP_ALL_KEY)),
        AnswerKey::Confirm | AnswerKey::Cancel => None,
    }
}

/// The offered answers of a run question: each key with its label and letter, drawn as a danger when it writes over
/// an item, then Cancel. A key with no run wording of its own (Confirm, Cancel) is left out.
pub(crate) fn run_answers(keys: impl IntoIterator<Item = AnswerKey>) -> Vec<Answer> {
    let offered = keys.into_iter().filter_map(|key| {
        let (label, letter) = wording(key)?;
        let tone = if key.writes_over() { Tone::Danger } else { Tone::Normal };
        Some(Answer { key, label: core_text(label), letter: Some(core_text(letter)), tone })
    });
    offered.chain(std::iter::once(cancel_answer())).collect()
}

/// The "for all" check box of a run question.
pub(crate) fn run_for_all() -> ForAll {
    ForAll { label: core_text(QUESTION_FOR_ALL_LABEL), letter: core_text(QUESTION_FOR_ALL_KEY) }
}
