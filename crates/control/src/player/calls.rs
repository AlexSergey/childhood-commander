//! What a `KeyCommand` calls on the core, as the UI would on the panel it is given.

use commander_core::{
    ActionId, BrowseStep, CommandError, CursorMove, FavouriteEdit, FilterRequest, KeyCommand, MaskMode, PanelId,
    PickerKind, PickerRequest, Place, SelectHow, SelectRequest, SizeScope, SortKey, ViewerAct, ViewerMode,
    ViewerRequest, ViewerView,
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
    View,
    QuickView,
    Viewer(ViewerAct),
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
        KeyCommand::View => CoreCall::View,
        KeyCommand::QuickView => CoreCall::QuickView,
        // How a picture is drawn, a slideshow, the wrap, the list of the encodings, the search and the field of Go To
        // are the window's own, and Quick Look is a panel of macOS.
        KeyCommand::Viewer {
            act:
                ViewerAct::ZoomIn
                | ViewerAct::ZoomOut
                | ViewerAct::ActualSize
                | ViewerAct::Fit
                | ViewerAct::RotateRight
                | ViewerAct::RotateLeft
                | ViewerAct::Slideshow
                | ViewerAct::Wrap
                | ViewerAct::Encoding
                | ViewerAct::Find
                | ViewerAct::FindNext
                | ViewerAct::FindPrevious
                | ViewerAct::GoTo
                | ViewerAct::SelectAll
                | ViewerAct::Copy
                | ViewerAct::Outline
                | ViewerAct::QuickLook,
        } => return None,
        KeyCommand::Viewer { act } => CoreCall::Viewer(*act),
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
            CoreCall::SaveSelection => self.save_selection(panel, witness),
            CoreCall::ComparePanels => {
                let result = self.engine.compare_panels();
                self.finish(result, &End::Nothing, witness)
            }
            CoreCall::View => self.finish(self.engine.viewer(ViewerRequest::Open { panel }), &End::Viewed, witness),
            CoreCall::QuickView => self.turn_quick_view(witness),
            CoreCall::Viewer(act) => self.act_in_viewer(act, witness),
        }
    }

    /// Turns the quick view on or off, which follows the active panel whatever panel the command names. On, it ends
    /// once its file is read.
    fn turn_quick_view(&mut self, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let result = self.engine.viewer(ViewerRequest::ToggleQuickView);
        let is_on = result.is_ok() && self.engine.peek()?.quick_view.is_some();
        let end = if is_on { End::QuickViewed } else { End::Nothing };
        self.finish(result, &end, witness)
    }

    /// Does `act` on the open viewer, as its key would: refused with none open; an act that does nothing on what is
    /// shown is done.
    fn act_in_viewer(&mut self, act: ViewerAct, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let Some(view) = self.engine.peek()?.viewer else {
            return self.finish(Err(CommandError::UnknownViewer), &End::Nothing, witness);
        };
        let Some(request) = viewer_request(act, &view) else { return Ok(Played::Done) };
        self.ask_viewer(request, witness)
    }

    /// Asks the viewer for `request`; it ends once what it asks for is shown.
    fn ask_viewer(&mut self, request: ViewerRequest, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let end = match request {
            ViewerRequest::Close
            | ViewerRequest::Mark { .. }
            | ViewerRequest::Show { .. }
            | ViewerRequest::Find { .. }
            | ViewerRequest::EndFind { .. }
            | ViewerRequest::SortTable { .. }
            | ViewerRequest::Fold { .. }
            | ViewerRequest::GoTo { .. }
            | ViewerRequest::Follow { .. }
            | ViewerRequest::Copy { .. }
            | ViewerRequest::QuickLook { .. }
            | ViewerRequest::ToggleQuickView => End::Nothing,
            ViewerRequest::Open { .. }
            | ViewerRequest::SetMode { .. }
            | ViewerRequest::SetEncoding { .. }
            | ViewerRequest::Reload { .. }
            | ViewerRequest::Browse { .. }
            | ViewerRequest::Back { .. } => End::Viewed,
        };
        let result = self.engine.viewer(request);
        self.finish(result, &end, witness)
    }

    /// Asks the form that saves `panel`'s selection to a file.
    fn save_selection(&mut self, panel: PanelId, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        self.acting = Some(panel);
        let result = self.engine.save_selection(panel);
        // With nothing to save no form is asked, and no answer is waited for.
        let asked = result.is_ok() && self.engine.peek().is_ok_and(|shown| shown.question.is_some());
        self.saving = asked.then_some(panel);
        self.finish(result, &End::Nothing, witness)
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

/// The request `act` makes of the viewer shown; `None` when it does nothing there: no such mode, or the mode shown
/// already, or no place among the pictures of a folder. The rendered mode is the first of the file's that comes before
/// the text's.
fn viewer_request(act: ViewerAct, view: &ViewerView) -> Option<ViewerRequest> {
    let viewer = view.viewer;
    let browse = |step| view.browse.map(|_| ViewerRequest::Browse { viewer, step });
    let mode = match act {
        ViewerAct::Close => return Some(ViewerRequest::Close),
        ViewerAct::Reload => return Some(ViewerRequest::Reload { viewer }),
        ViewerAct::Next => return browse(BrowseStep::Next),
        ViewerAct::Previous => return browse(BrowseStep::Previous),
        ViewerAct::Back => return view.can_go_back.then_some(ViewerRequest::Back { viewer }),
        ViewerAct::Mark => return view.browse.map(|_| ViewerRequest::Mark { viewer }),
        ViewerAct::Rendered => *view.modes.iter().find(|mode| {
            matches!(
                mode,
                ViewerMode::Image | ViewerMode::Markdown | ViewerMode::Html | ViewerMode::Table | ViewerMode::Tree
            )
        })?,
        ViewerAct::Text => ViewerMode::Text,
        ViewerAct::Hex => ViewerMode::Hex,
        ViewerAct::Info => ViewerMode::Info,
        ViewerAct::ZoomIn
        | ViewerAct::ZoomOut
        | ViewerAct::ActualSize
        | ViewerAct::Fit
        | ViewerAct::RotateRight
        | ViewerAct::RotateLeft
        | ViewerAct::Slideshow
        | ViewerAct::Wrap
        | ViewerAct::Encoding
        | ViewerAct::Find
        | ViewerAct::FindNext
        | ViewerAct::FindPrevious
        | ViewerAct::GoTo
        | ViewerAct::SelectAll
        | ViewerAct::Copy
        | ViewerAct::Outline
        | ViewerAct::QuickLook => return None,
    };
    (view.modes.contains(&mode) && view.mode != mode).then_some(ViewerRequest::SetMode { viewer, mode })
}

#[cfg(test)]
mod tests;
