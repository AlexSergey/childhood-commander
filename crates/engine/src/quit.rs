//! The quit question: asked by the engine itself and answered under the lock.

use commander_core::{AnswerKey, CommandError, Event, QuestionId, Reply, quit_question};

use crate::questions::{Asker, Pending};
use crate::state::State;

/// Queues the quit question as the engine's own; nothing after shutdown, nothing when a quit question is already
/// shown or waiting.
pub(crate) fn ask_quit(state: &mut State) -> Result<(), CommandError> {
    if state.shut_down || state.questions.holds(&Asker::Quit) {
        return Ok(());
    }
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::Quit, quit_question())) {
        state.queue(asked);
    }
    Ok(())
}

/// On Confirm queues `QuitConfirmed`; Cancel changes nothing.
pub(crate) fn apply_quit(state: &mut State, reply: &Reply) {
    if reply.answer == AnswerKey::Confirm {
        state.queue(Event::QuitConfirmed);
    }
}
