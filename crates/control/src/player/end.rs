//! What a played command waits for after the engine took it, before the barrier.

use commander_core::{
    Event, ListingState, PANEL_COUNTING, PANEL_LIST_READING, PANEL_SAVE_UNLISTABLE, PanelId, PanelView, SizeView,
    ZoneId, ZoneView,
};

/// What a command waits for after it was taken, before the barrier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Nothing: the command published what it changes before it returned.
    Nothing,
    /// The panel's listing `Ready` on a folder other than `from`, or its `OpenFailed`.
    Listed { panel: PanelId, from: Vec<String> },
    /// The panel `Ready` in `zone`, or its `OpenFailed`. Two roots have the same segments, so `Listed` cannot tell them
    /// apart.
    Entered { panel: PanelId, zone: ZoneId },
    /// A module's view, an action's failure, an operation's end or a question.
    ActionDone,
    /// A question's end: its `QuestionClosed` when cancelled; else what follows it, a next question, a module's
    /// view, an action's failure or an operation's end.
    Answered { cancel: bool },
    /// The panel's own `ActivePanelChanged`.
    Activated { panel: PanelId },
    /// A user command's run: a question (the next command answers it) or, with none, both panels listed again.
    Program,
    /// An operation's end: its `OperationFinished`, then a `Ready` `PanelChanged` of each panel whose folder the
    /// operation touched (read from the snapshot taken when the operation started), when it changed anything.
    Operation,
    /// A sizing's or a count's end: a `Ready` `PanelChanged` of `panel` whose rows hold no `Counting` size and whose
    /// status is neither `core.panel.counting` nor `core.panel.list.reading`.
    Settled { panel: PanelId },
    /// A saved list's end: the operation's question (the list file exists), its `OperationFinished`, or the
    /// `PanelChanged` of `panel` that says the list cannot be written. The answer's own events are all sent before
    /// it returns: when none of them is an end and no operation was started, nothing more comes (the panel left the
    /// folder, nothing was left to save, or the operation ids ran out) and the command ends there.
    Saved { panel: PanelId },
    /// A sort's end: the next `PanelChanged` of `panel`. The folders' setting sorts the left panel, then the right
    /// one, so it waits for the right.
    Sorted { panel: PanelId },
    /// An act on a zone's end: its `ZoneActFailed`, or a `ZonesChanged` in which `zone` is gone or its volume is
    /// mounted or not otherwise than `was_mounted`, as it was before the act. An unmount or a mount makes another zone
    /// of the volume, so the one acted on is gone; a change of another zone ends nothing.
    ZoneActed { zone: ZoneId, was_mounted: bool },
    /// Each of `panels` `Ready` again (a failed open is `Ready` over its old rows, before its `OpenFailed`), or
    /// `Failed` when it had no rows; waited for by `finish` through `listed_again_from`, after each panel's own
    /// `Loading`, so the left panel's lines come first. `reached` names the same ends to a reader of one event: the
    /// `OpenFailed` arm never ends `finish`'s wait, as the panel's `Ready` always comes first.
    Arrived { panels: Vec<PanelId> },
    /// An answer to Go to folder: the panel listed (`Ready`, or `Failed` when it had no rows), its `OpenFailed`, or the
    /// dialog asked again (`QuestionAsked`). The panel's `Loading` comes first, so a `Ready` is the listing's own.
    GoneTo { panel: PanelId },
}

impl End {
    /// Whether `event` ends the wait.
    pub(super) fn reached(&self, event: &Event) -> bool {
        match self {
            End::Nothing => true,
            End::Listed { panel, from } => match event {
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.listing == ListingState::Ready && &view.folder.segments != from
                }
                Event::OpenFailed { panel: failed, .. } => failed == panel,
                _ => false,
            },
            End::Entered { panel, zone } => match event {
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.listing == ListingState::Ready && view.zone == *zone
                }
                Event::OpenFailed { panel: failed, .. } => failed == panel,
                _ => false,
            },
            End::ActionDone => matches!(
                event,
                Event::ModuleShows { .. }
                    | Event::ActionFailed { .. }
                    | Event::OperationFinished { .. }
                    | Event::QuestionAsked { .. }
            ),
            End::Answered { cancel: true } => matches!(event, Event::QuestionClosed { .. }),
            End::Answered { cancel: false } => matches!(
                event,
                Event::QuestionAsked { .. }
                    | Event::ModuleShows { .. }
                    | Event::ActionFailed { .. }
                    | Event::OperationFinished { .. }
            ),
            End::Activated { panel } => {
                matches!(event, Event::ActivePanelChanged { panel: activated } if activated == panel)
            }
            End::Operation => matches!(event, Event::OperationFinished { .. }),
            End::Program => matches!(event, Event::QuestionAsked { .. }),
            End::Settled { panel } => match event {
                Event::PanelChanged { panel: changed, view } => changed == panel && settled(view),
                _ => false,
            },
            End::Saved { panel } => match event {
                Event::QuestionAsked { .. } | Event::OperationFinished { .. } => true,
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.status.key().as_str() == PANEL_SAVE_UNLISTABLE.as_str()
                }
                _ => false,
            },
            End::Sorted { panel } => matches!(event, Event::PanelChanged { panel: changed, .. } if changed == panel),
            End::ZoneActed { zone, was_mounted } => match event {
                Event::ZoneActFailed { zone: failed, .. } => failed == zone,
                Event::ZonesChanged { zones } => {
                    zones.iter().find(|shown| shown.id == *zone).is_none_or(|shown| is_mounted(shown) != *was_mounted)
                }
                _ => false,
            },
            End::Arrived { panels } => match event {
                Event::PanelChanged { panel, view } => {
                    panels.contains(panel) && matches!(view.listing, ListingState::Ready | ListingState::Failed)
                }
                Event::OpenFailed { panel, .. } => panels.contains(panel),
                _ => false,
            },
            End::GoneTo { panel } => match event {
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && matches!(view.listing, ListingState::Ready | ListingState::Failed)
                }
                Event::OpenFailed { panel: failed, .. } => failed == panel,
                Event::QuestionAsked { .. } => true,
                _ => false,
            },
        }
    }
}

/// Whether `zone` is mounted: a zone that is no volume always is.
pub(super) fn is_mounted(zone: &ZoneView) -> bool {
    zone.volume.as_ref().is_none_or(|volume| volume.mounted)
}

/// Whether a panel's view shows no sizing or counting under way and no list being read: what ends the wait for a
/// sizing or a count.
pub fn settled(view: &PanelView) -> bool {
    view.listing == ListingState::Ready
        && [PANEL_COUNTING, PANEL_LIST_READING].iter().all(|key| view.status.key().as_str() != key.as_str())
        && view.rows.entries.iter().all(|entry| entry.size != SizeView::Counting)
}

#[cfg(test)]
mod tests;
