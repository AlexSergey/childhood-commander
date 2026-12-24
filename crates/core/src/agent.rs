//! Who answers a question: the window's user or the agent of a session, and which answers are the user's alone.

use serde::Serialize;
use ts_rs::TS;

use crate::answer::AnswerKey;
use crate::operation::DeleteMode;
use crate::question::{Question, QuestionBody};
use crate::text::Text;

/// Who answers a question: the window's user, or the agent of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answerer {
    /// The window's user.
    User,
    /// The agent of a session.
    Agent {
        /// Its session.
        session: AgentSessionId,
    },
}

/// Where an agent's session acts. `Sandbox` only for a sandbox build (`Mode::Sandbox`): every write is in its `home`.
/// A dry run and a release build are `RealDisk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AgentPlace {
    /// A sandbox build: every write is in its home.
    Sandbox,
    /// The user's own disks.
    RealDisk,
}

/// Who asked, as the rule needs it: the engine maps its `Asker` to it (`Mask`, `Compare`, `SaveList` → `Dialog`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy {
    /// A running operation.
    Operation,
    /// A module's action.
    Action,
    /// One of the core's dialogs.
    Dialog,
    /// A user command's program.
    Program,
    /// The quit.
    Quit,
    /// The favourites' name dialog: the user's own list. An agent may only cancel it.
    Favourites,
    /// The viewer: an address taken from the file shown. An agent may only cancel it.
    Viewer,
}

/// The number of an agent's session in this launch, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct AgentSessionId(u32);

impl AgentSessionId {
    /// The session numbered `number`.
    pub fn new(number: u32) -> Self {
        Self(number)
    }

    /// Its number.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// One command of the agent as the window lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentLine {
    /// From 1 in the session.
    pub number: u32,
    /// `core.agent.tool.<tool>`.
    pub tool: Text,
    /// Its arguments as the agent gave them, each cut by `agent_text`: a panel's word, names, an id; a secret field's
    /// value never.
    pub details: Vec<String>,
    /// How it ended, or that it runs.
    pub outcome: AgentOutcome,
}

/// How an agent's command ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum AgentOutcome {
    /// It was done.
    Done,
    /// It was refused.
    Refused {
        /// Why, in the core's words.
        reason: Text,
    },
    /// It runs.
    Running,
    /// The session ended before it was done.
    NotReached,
}

/// The session the window shows: its lines, the newest last, at most `AGENT_LINES`; `dropped` older ones not kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentView {
    /// The session.
    pub session: AgentSessionId,
    /// Where it acts.
    pub place: AgentPlace,
    /// Its commands, the newest last.
    pub lines: Vec<AgentLine>,
    /// How many older lines are not kept.
    pub dropped: u32,
}

/// The most lines a session keeps.
pub const AGENT_LINES: usize = 500;

/// The most characters of a text an agent gave that a session keeps: a detail of its line, a name in a refusal.
pub const AGENT_TEXT_CHARS: usize = 200;

/// `text` as a session keeps it: its first `AGENT_TEXT_CHARS` characters and an ellipsis when it is longer.
pub fn agent_text(mut text: String) -> String {
    if let Some((end, _)) = text.char_indices().nth(AGENT_TEXT_CHARS) {
        text.truncate(end);
        text.push('…');
    }
    text
}

/// Pure: whether an agent may give `answer` to `question`, asked by `asked_by`, in `place`. It does not check that
/// the answer is offered: `Question::check` does, after it.
pub fn agent_may_answer(question: &Question, asked_by: AskedBy, answer: AnswerKey, place: AgentPlace) -> bool {
    if answer == AnswerKey::Cancel {
        return true;
    }
    if matches!(asked_by, AskedBy::Program | AskedBy::Quit | AskedBy::Favourites | AskedBy::Viewer) {
        return false;
    }
    let sandbox = place == AgentPlace::Sandbox;
    // An arm for every body and no `_`: a new kind of question must be decided here.
    #[expect(clippy::match_same_arms, reason = "one arm per row of the design's table")]
    match question.body() {
        QuestionBody::Delete { mode: DeleteMode::Permanent, .. } => false,
        QuestionBody::Delete { mode: DeleteMode::Trash, .. } => sandbox && answer == AnswerKey::Confirm,
        QuestionBody::Protected { .. } => matches!(answer, AnswerKey::Skip | AnswerKey::SkipAll),
        QuestionBody::Conflict { .. } if answer.writes_over() => sandbox,
        QuestionBody::Conflict { .. } => matches!(
            answer,
            AnswerKey::Skip | AnswerKey::SkipAll | AnswerKey::KeepBoth | AnswerKey::RenameExisting | AnswerKey::Compare
        ),
        QuestionBody::Error { .. } => matches!(answer, AnswerKey::Retry | AnswerKey::Skip | AnswerKey::SkipAll),
        QuestionBody::Transfer { .. } | QuestionBody::Form | QuestionBody::Notes { .. } => answer == AnswerKey::Confirm,
        QuestionBody::Program { .. } => false,
        QuestionBody::Address { .. } => false,
    }
}

#[cfg(test)]
mod tests;
