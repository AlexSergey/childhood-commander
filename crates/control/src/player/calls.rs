//! What a `KeyCommand` calls on the core, as the UI would on the panel it is given.

use commander_core::{
    ActionId, CommandError, CursorMove, KeyCommand, MaskMode, PanelId, SelectHow, SelectRequest, SizeScope, SortKey,
};
use commander_engine::Engine;

use super::end::End;
use super::{PlayError, Played, Player, Witness};

/// What the player calls on the core for a key's command, as the UI would.
#[derive(Clone, Copy)]
enum CoreCall<'a> {
    MoveCursor(&'a CursorMove),
    Open,
    OpenParent,
    SwitchPanel,
    ToggleSelect,
    Select(&'a SelectHow),
    SelectByMask(MaskMode),
    RunAction(&'a ActionId),
    SizeFolders(SizeScope),
    CancelSizing,
    CountEntries,
    ComparePanels,
    LoadSelection,
    SaveSelection,
    SortBy(SortKey),
    ToggleFoldersFirst,
}

/// The core call of a key's command; `None` for a command that is the window's own. A command added later has none
/// until a step gives it one on purpose.
fn core_call(command: &KeyCommand) -> Option<CoreCall<'_>> {
    Some(match command {
        KeyCommand::MoveCursor { to } => CoreCall::MoveCursor(to),
        KeyCommand::Open => CoreCall::Open,
        KeyCommand::OpenParent => CoreCall::OpenParent,
        KeyCommand::SwitchPanel => CoreCall::SwitchPanel,
        KeyCommand::ToggleSelect => CoreCall::ToggleSelect,
        KeyCommand::Select { how } => CoreCall::Select(how),
        KeyCommand::SelectByMask { mode } => CoreCall::SelectByMask(*mode),
        KeyCommand::RunAction { action } => CoreCall::RunAction(action),
        KeyCommand::SizeFolders { which } => CoreCall::SizeFolders(*which),
        KeyCommand::CancelSizing => CoreCall::CancelSizing,
        KeyCommand::CountEntries => CoreCall::CountEntries,
        KeyCommand::ComparePanels => CoreCall::ComparePanels,
        KeyCommand::LoadSelection => CoreCall::LoadSelection,
        KeyCommand::SaveSelection => CoreCall::SaveSelection,
        KeyCommand::SortBy { key } => CoreCall::SortBy(*key),
        KeyCommand::ToggleFoldersFirst => CoreCall::ToggleFoldersFirst,
        _ => return None,
    })
}

/// Whether `command` calls the core: `false` for the window's own commands (`OpenSettings`, `ShowKeys`,
/// `ShowBreakdown`, `UserMenu`, `ShowMenu`, `ContextMenu`, `OpenPalette`, `EjectZone`, `ToggleButtonBar`, `Quit`,
/// `RunUserCommand`), which the player never plays.
pub fn plays(command: &KeyCommand) -> bool {
    core_call(command).is_some()
}

impl Player<'_> {
    /// Calls the core as the UI would for `command` on `panel`; `NotACommand` for the window's own.
    pub(super) fn command(
        &mut self,
        panel: PanelId,
        command: &KeyCommand,
        witness: &mut dyn Witness,
    ) -> Result<Played, PlayError> {
        let Some(call) = core_call(command) else { return Err(PlayError::NotACommand { command: command.clone() }) };
        match call {
            CoreCall::MoveCursor(to) => {
                let result = self.engine.move_cursor(panel, to.clone());
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::Open => match self.cursor_entry(panel)? {
                Some(entry) => self.open(panel, entry, witness),
                None => Ok(Played::Done),
            },
            CoreCall::OpenParent => self.open_parent(panel, witness),
            CoreCall::SwitchPanel => {
                let other = panel.other();
                let result = self.engine.activate_panel(other);
                self.finish(result, &End::Activated { panel: other }, witness)
            }
            CoreCall::ToggleSelect => match self.cursor_entry(panel)? {
                Some(entry) => {
                    self.settled_by(panel, |engine| engine.select(panel, SelectRequest::ToggleByKey { entry }), witness)
                }
                None => Ok(Played::Done),
            },
            CoreCall::Select(how) => {
                let result = self.engine.select(panel, how.clone().into());
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::SelectByMask(mode) => {
                let result = self.engine.select_by_mask(panel, mode);
                self.own_question = result.is_ok();
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::RunAction(action) => {
                self.acting = Some(panel);
                let result = self.engine.run_action(action, panel);
                self.finish(result, &End::ActionDone, witness)
            }
            CoreCall::SizeFolders(which) => self.settled_by(panel, |engine| engine.size_folders(panel, which), witness),
            CoreCall::CountEntries => self.settled_by(panel, |engine| engine.count_entries(panel), witness),
            CoreCall::SortBy(key) => {
                let result = self.engine.sort_by(panel, key);
                self.finish(result, &End::Sorted { panel }, witness)
            }
            CoreCall::ToggleFoldersFirst => {
                let result = self.engine.toggle_folders_first();
                self.finish(result, &End::Sorted { panel: PanelId::Right }, witness)
            }
            CoreCall::CancelSizing => {
                let result = self.engine.cancel_sizing(panel);
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::LoadSelection => match self.cursor_entry(panel)? {
                Some(entry) => self.settled_by(panel, |engine| engine.load_selection(panel, entry), witness),
                None => Ok(Played::Done),
            },
            CoreCall::SaveSelection => {
                self.acting = Some(panel);
                let result = self.engine.save_selection(panel);
                // With nothing to save no form is asked, and no answer is waited for.
                let asked = result.is_ok() && self.engine.peek().is_ok_and(|shown| shown.question.is_some());
                self.saving = asked.then_some(panel);
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::ComparePanels => {
                let result = self.engine.compare_panels();
                self.own_question = result.is_ok();
                self.finish(result, &End::Nothing, witness)
            }
        }
    }

    /// Calls the core and waits for `panel`'s sizing or count to settle, `witness` told it is waited for meanwhile.
    fn settled_by(
        &mut self,
        panel: PanelId,
        call: impl FnOnce(&Engine) -> Result<(), CommandError>,
        witness: &mut dyn Witness,
    ) -> Result<Played, PlayError> {
        witness.settling(Some(panel));
        let result = call(self.engine);
        let finished = self.finish(result, &End::Settled { panel }, witness);
        witness.settling(None);
        finished
    }
}

#[cfg(test)]
mod tests;
