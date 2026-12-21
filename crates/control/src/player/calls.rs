//! What a `KeyCommand` calls on the core, as the UI would on the panel it is given.

use commander_core::{
    ActionId, CommandError, CursorMove, FavouriteEdit, FilterRequest, KeyCommand, MaskMode, PanelId, PickerKind,
    PickerRequest, Place, SelectHow, SelectRequest, SizeScope, SortKey,
};
use commander_engine::Engine;

use super::end::End;
use super::{PlayError, Played, Player, Witness, go_to_shown};

/// What the player calls on the core for a key's command, as the UI would.
#[derive(Clone, Copy)]
enum CoreCall<'a> {
    MoveCursor(&'a CursorMove),
    Open,
    OpenParent,
    GoBack,
    GoForward,
    OpenPlace(Place),
    ClearHistory,
    OpenInOther,
    SwapPanels,
    MirrorPanel,
    ToggleLinked,
    GoToFolder,
    ShowPicker(PickerKind, Option<PanelId>),
    AddFavourite { both: bool },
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
    ToggleHidden,
    FilterByMask,
    ClearFilters,
}

/// The core call of a key's command; `None` for a command that is the window's own. A command added later has none
/// until a step gives it one on purpose.
fn core_call(command: &KeyCommand) -> Option<CoreCall<'_>> {
    Some(match command {
        KeyCommand::MoveCursor { to } => CoreCall::MoveCursor(to),
        KeyCommand::Open => CoreCall::Open,
        KeyCommand::OpenParent => CoreCall::OpenParent,
        KeyCommand::GoBack => CoreCall::GoBack,
        KeyCommand::GoForward => CoreCall::GoForward,
        KeyCommand::OpenPlace { place } => CoreCall::OpenPlace(*place),
        KeyCommand::ClearHistory => CoreCall::ClearHistory,
        KeyCommand::OpenInOther => CoreCall::OpenInOther,
        KeyCommand::SwapPanels => CoreCall::SwapPanels,
        KeyCommand::MirrorPanel => CoreCall::MirrorPanel,
        KeyCommand::ToggleLinked => CoreCall::ToggleLinked,
        KeyCommand::GoToFolder => CoreCall::GoToFolder,
        KeyCommand::ShowPicker { list, panel } => CoreCall::ShowPicker(*list, *panel),
        KeyCommand::AddFavourite { both } => CoreCall::AddFavourite { both: *both },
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
        KeyCommand::ToggleHidden => CoreCall::ToggleHidden,
        KeyCommand::FilterByMask => CoreCall::FilterByMask,
        KeyCommand::ClearFilters => CoreCall::ClearFilters,
        _ => return None,
    })
}

/// Whether `command` calls the core: `false` for the window's own commands (`OpenSettings`, `ShowKeys`,
/// `ShowBreakdown`, `UserMenu`, `ShowMenu`, `ContextMenu`, `OpenPalette`, `EjectZone`, `ToggleButtonBar`, `Quit`,
/// `RunUserCommand`, `QuickFilter`), which the player never plays.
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
            CoreCall::GoBack => {
                let result = self.engine.go_back(panel);
                self.arrived(result, witness)
            }
            CoreCall::GoForward => {
                let result = self.engine.go_forward(panel);
                self.arrived(result, witness)
            }
            CoreCall::OpenPlace(place) => {
                let result = self.engine.open_place(panel, place);
                self.arrived(result, witness)
            }
            CoreCall::ClearHistory => self.finish(self.engine.clear_history(), &End::Nothing, witness),
            CoreCall::OpenInOther => self.arrived(self.engine.open_in_other(panel), witness),
            CoreCall::SwapPanels => self.arrived(self.engine.swap_panels(), witness),
            CoreCall::MirrorPanel => self.arrived(self.engine.mirror_panel(panel), witness),
            CoreCall::ToggleLinked => self.finish(self.engine.toggle_linked(), &End::Nothing, witness),
            CoreCall::GoToFolder => self.ask_go_to(panel, witness),
            CoreCall::ShowPicker(list, shown) => self.show_picker(shown.unwrap_or(panel), list, witness),
            // The user's alone: the sandbox's runner plays it, a tool refuses it before any lookup (`NOT_EXPOSED`).
            CoreCall::AddFavourite { both } => {
                let result = self.engine.edit_favourites(FavouriteEdit::Add { panel, both });
                self.finish(result, &End::Nothing, witness)
            }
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
            CoreCall::ToggleHidden => {
                let result = self.engine.toggle_hidden();
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::FilterByMask => {
                let result = self.engine.filter_by_mask(panel);
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::ClearFilters => {
                let result = self.engine.filter(panel, FilterRequest::ClearAll);
                self.finish(result, &End::Nothing, witness)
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
                self.finish(result, &End::Nothing, witness)
            }
        }
    }

    /// Opens the picker `list` for `panel`; it waits for nothing (05/03 picks from it).
    fn show_picker(
        &mut self,
        panel: PanelId,
        list: PickerKind,
        witness: &mut dyn Witness,
    ) -> Result<Played, PlayError> {
        let result = self.engine.picker(PickerRequest::Open { panel, list });
        self.finish(result, &End::Nothing, witness)
    }

    /// Asks Go to folder for `panel`; its dialog's answer (`answer`) waits for the panel to go there.
    fn ask_go_to(&mut self, panel: PanelId, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let result = self.engine.go_to_folder(panel);
        if result.is_ok() {
            self.going_to = Some((go_to_shown(&self.engine.peek()?), panel));
        }
        self.finish(result, &End::Nothing, witness)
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
