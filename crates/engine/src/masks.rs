//! The mask dialog: a question of the engine's own, asked for a panel and answered under the lock.

use commander_core::{
    CommandError, Location, MASK_FIELD, MASK_FOLDERS_FIELD, MaskMode, NamePattern, PanelId, QuestionId, RecentLists,
    Reply, mask_proposal, mask_question,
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
    let question = mask_question(mode, &mask_proposal(shown.cursor_entry()), &state.recent_lists.masks);
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::Mask(MaskAsk { panel, mode, folder }), question))
    {
        state.queue(asked);
    }
    Ok(())
}

/// Selects or unselects what the answered mask matches (folders too when the box is on), remembers the mask and
/// returns the lists to save; `None` when nothing was applied (the panel left the folder, the listing is not in).
pub(crate) fn apply_mask(state: &mut State, ask: &MaskAsk, reply: &Reply) -> Option<RecentLists> {
    let shown = state.panels.get_mut(ask.panel);
    if shown.location() != &ask.folder || !shown.is_ready() {
        return None;
    }
    let text = reply.values.text(MASK_FIELD).map(str::trim)?;
    // The field's rule refused a mask that does not parse, so this never returns.
    let pattern = NamePattern::parse(text).ok()?;
    let folders = reply.values.check(MASK_FOLDERS_FIELD).unwrap_or(false);
    shown.select_by_mask(&pattern, ask.mode, text, folders);
    state.queue_panel(ask.panel);
    state.recent_lists.remember_mask(text);
    Some(state.recent_lists.clone())
}
