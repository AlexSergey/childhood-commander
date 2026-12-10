//! The mask dialog: a question of the engine's own, asked for a panel and answered under the lock.

use commander_core::{
    CommandError, Location, MASK_FIELD, MaskMode, NamePattern, PanelId, QuestionId, Reply, mask_proposal, mask_question,
};

use crate::questions::{Asker, Pending};
use crate::state::State;

/// What a mask question was asked for: the panel, what the matches do, and the folder the panel showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MaskAsk {
    pub(crate) panel: PanelId,
    pub(crate) mode: MaskMode,
    pub(crate) folder: Location,
}

/// Queues the mask question with the proposal of `panel`'s cursor; after shutdown asks nothing.
pub(crate) fn ask_mask(state: &mut State, panel: PanelId, mode: MaskMode) -> Result<(), CommandError> {
    if state.shut_down {
        return Ok(());
    }
    let shown = state.panels.get(panel);
    let folder = shown.location().clone();
    let question = mask_question(mode, &mask_proposal(shown.cursor_entry()));
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::Mask(MaskAsk { panel, mode, folder }), question))
    {
        state.queue(asked);
    }
    Ok(())
}

/// Selects or unselects what the answered mask matches and queues the panel; nothing when the panel left the folder
/// it was asked about or its listing is not in.
pub(crate) fn apply_mask(state: &mut State, ask: &MaskAsk, reply: &Reply) {
    let shown = state.panels.get_mut(ask.panel);
    if shown.location() != &ask.folder || !shown.is_ready() {
        return;
    }
    let Some(text) = reply.values.text(MASK_FIELD).map(str::trim) else {
        return;
    };
    // The field's rule refused a mask that does not parse, so this never returns.
    let Ok(pattern) = NamePattern::parse(text) else {
        return;
    };
    shown.select_by_mask(&pattern, ask.mode, text);
    state.queue_panel(ask.panel);
}
