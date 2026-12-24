//! The core's own commands, described as a module's actions are.

use crate::ids::{ActionId, PanelId};
use crate::keymap::{KeyCommand, ViewerAct};
use crate::keymaps::KeyContext;
use crate::mask_question::MaskMode;
use crate::menu::{ContextPlace, MenuId, MenuPlace};
use crate::module::Applies;
use crate::panel::{CursorMove, SortKey};
use crate::picker::PickerKind;
use crate::place::Place;
use crate::selection::{SelectHow, SizeScope};
use crate::text::Text;
use crate::texts::{self, CoreKey, core_text};
use crate::user_command::UserCommandId;

/// A command of the core's, described as an action is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreCommand {
    /// The kebab-case id: `core.command.<id>.name`, the sandbox's `bind { command = "<id>" }`.
    pub id: &'static str,
    /// The command a key runs.
    pub command: KeyCommand,
    /// The key of its name.
    pub name: CoreKey,
    /// The key of its description.
    pub description: CoreKey,
    /// Where it applies.
    pub applies: Applies,
    /// Its place in the menu bar; `None` keeps it out of the bar.
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
    /// The key context it belongs to.
    pub at: KeyContext,
}

/// A described command: the core's or an action, with its texts and the rule where it applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    /// The command a key runs.
    pub command: KeyCommand,
    /// Its name.
    pub title: Text,
    /// What it does.
    pub description: Text,
    /// Where it applies.
    pub applies: Applies,
    /// Its place in the menu bar; `None` keeps it out of the bar.
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
    /// The key context it belongs to.
    pub at: KeyContext,
}

impl CoreCommand {
    /// The command with its texts.
    pub fn described(&self) -> Described {
        Described {
            command: self.command.clone(),
            title: core_text(self.name),
            description: core_text(self.description),
            applies: self.applies,
            menu: self.menu,
            context: self.context.clone(),
            at: self.at,
        }
    }
}

/// The wire `kind`s of the commands that work on files (`KeyCommand::works_on_files`), in order: the UI reads them
/// from the snapshot.
pub fn file_command_kinds() -> Vec<String> {
    // Every command there is: the core's own, and one of each kind that names a module's or a user's.
    let named = ActionId::parse("any.action")
        .ok()
        .map(|action| KeyCommand::RunAction { action })
        .into_iter()
        .chain([KeyCommand::RunUserCommand { command: UserCommandId::new(0) }]);
    let mut kinds: Vec<String> = named
        .chain(core_commands().into_iter().map(|command| command.command))
        .filter(KeyCommand::works_on_files)
        .filter_map(|command| serde_json::to_value(command).ok()?.get("kind")?.as_str().map(str::to_owned))
        .collect();
    kinds.sort();
    kinds
}

/// Every command of the core's, in the key editor's order.
#[expect(clippy::too_many_lines, reason = "a table: one entry per command")]
pub fn core_commands() -> Vec<CoreCommand> {
    vec![
        CoreCommand {
            id: "move-cursor-previous",
            command: KeyCommand::MoveCursor { to: CursorMove::Previous },
            name: texts::COMMAND_MOVE_CURSOR_PREVIOUS_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PREVIOUS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "move-cursor-next",
            command: KeyCommand::MoveCursor { to: CursorMove::Next },
            name: texts::COMMAND_MOVE_CURSOR_NEXT_NAME,
            description: texts::COMMAND_MOVE_CURSOR_NEXT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "move-cursor-first",
            command: KeyCommand::MoveCursor { to: CursorMove::First },
            name: texts::COMMAND_MOVE_CURSOR_FIRST_NAME,
            description: texts::COMMAND_MOVE_CURSOR_FIRST_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "move-cursor-last",
            command: KeyCommand::MoveCursor { to: CursorMove::Last },
            name: texts::COMMAND_MOVE_CURSOR_LAST_NAME,
            description: texts::COMMAND_MOVE_CURSOR_LAST_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "move-cursor-page-up",
            command: KeyCommand::MoveCursor { to: CursorMove::PageUp },
            name: texts::COMMAND_MOVE_CURSOR_PAGE_UP_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PAGE_UP_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "move-cursor-page-down",
            command: KeyCommand::MoveCursor { to: CursorMove::PageDown },
            name: texts::COMMAND_MOVE_CURSOR_PAGE_DOWN_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PAGE_DOWN_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open",
            command: KeyCommand::Open,
            name: texts::COMMAND_OPEN_NAME,
            description: texts::COMMAND_OPEN_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::File, 0, 0)),
            context: vec![ContextPlace::Entry],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "view",
            command: KeyCommand::View,
            name: texts::COMMAND_VIEW_NAME,
            description: texts::COMMAND_VIEW_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::File, 0, 1)),
            context: vec![ContextPlace::Entry],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "quick-view",
            command: KeyCommand::QuickView,
            name: texts::COMMAND_QUICK_VIEW_NAME,
            description: texts::COMMAND_QUICK_VIEW_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 4, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-parent",
            command: KeyCommand::OpenParent,
            name: texts::COMMAND_OPEN_PARENT_NAME,
            description: texts::COMMAND_OPEN_PARENT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 0, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "switch-panel",
            command: KeyCommand::SwitchPanel,
            name: texts::COMMAND_SWITCH_PANEL_NAME,
            description: texts::COMMAND_SWITCH_PANEL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 0, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "go-back",
            command: KeyCommand::GoBack,
            name: texts::COMMAND_GO_BACK_NAME,
            description: texts::COMMAND_GO_BACK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 1, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "go-forward",
            command: KeyCommand::GoForward,
            name: texts::COMMAND_GO_FORWARD_NAME,
            description: texts::COMMAND_GO_FORWARD_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 1, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-home",
            command: KeyCommand::OpenPlace { place: Place::Home },
            name: texts::COMMAND_OPEN_HOME_NAME,
            description: texts::COMMAND_OPEN_HOME_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-desktop",
            command: KeyCommand::OpenPlace { place: Place::Desktop },
            name: texts::COMMAND_OPEN_DESKTOP_NAME,
            description: texts::COMMAND_OPEN_DESKTOP_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-documents",
            command: KeyCommand::OpenPlace { place: Place::Documents },
            name: texts::COMMAND_OPEN_DOCUMENTS_NAME,
            description: texts::COMMAND_OPEN_DOCUMENTS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 2)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-downloads",
            command: KeyCommand::OpenPlace { place: Place::Downloads },
            name: texts::COMMAND_OPEN_DOWNLOADS_NAME,
            description: texts::COMMAND_OPEN_DOWNLOADS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 3)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-applications",
            command: KeyCommand::OpenPlace { place: Place::Applications },
            name: texts::COMMAND_OPEN_APPLICATIONS_NAME,
            description: texts::COMMAND_OPEN_APPLICATIONS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 4)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-root",
            command: KeyCommand::OpenPlace { place: Place::Root },
            name: texts::COMMAND_OPEN_ROOT_NAME,
            description: texts::COMMAND_OPEN_ROOT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 5)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "clear-history",
            command: KeyCommand::ClearHistory,
            name: texts::COMMAND_CLEAR_HISTORY_NAME,
            description: texts::COMMAND_CLEAR_HISTORY_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 1, 4)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-in-other",
            command: KeyCommand::OpenInOther,
            name: texts::COMMAND_OPEN_IN_OTHER_NAME,
            description: texts::COMMAND_OPEN_IN_OTHER_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::Go, 5, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "swap-panels",
            command: KeyCommand::SwapPanels,
            name: texts::COMMAND_SWAP_PANELS_NAME,
            description: texts::COMMAND_SWAP_PANELS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 1, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "mirror-panel",
            command: KeyCommand::MirrorPanel,
            name: texts::COMMAND_MIRROR_PANEL_NAME,
            description: texts::COMMAND_MIRROR_PANEL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 1, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-linked",
            command: KeyCommand::ToggleLinked,
            name: texts::COMMAND_TOGGLE_LINKED_NAME,
            description: texts::COMMAND_TOGGLE_LINKED_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 5, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "go-to-folder",
            command: KeyCommand::GoToFolder,
            name: texts::COMMAND_GO_TO_FOLDER_NAME,
            description: texts::COMMAND_GO_TO_FOLDER_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 3, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-history",
            command: KeyCommand::ShowPicker { list: PickerKind::History, panel: None },
            name: texts::COMMAND_SHOW_HISTORY_NAME,
            description: texts::COMMAND_SHOW_HISTORY_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 1, 2)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-recent",
            command: KeyCommand::ShowPicker { list: PickerKind::Recent, panel: None },
            name: texts::COMMAND_SHOW_RECENT_NAME,
            description: texts::COMMAND_SHOW_RECENT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 1, 3)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-places",
            command: KeyCommand::ShowPicker { list: PickerKind::Places, panel: None },
            name: texts::COMMAND_SHOW_PLACES_NAME,
            description: texts::COMMAND_SHOW_PLACES_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 2, 6)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-places-left",
            command: KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Left) },
            name: texts::COMMAND_SHOW_PLACES_LEFT_NAME,
            description: texts::COMMAND_SHOW_PLACES_LEFT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-places-right",
            command: KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Right) },
            name: texts::COMMAND_SHOW_PLACES_RIGHT_NAME,
            description: texts::COMMAND_SHOW_PLACES_RIGHT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "add-favourite",
            command: KeyCommand::AddFavourite { both: false },
            name: texts::COMMAND_ADD_FAVOURITE_NAME,
            description: texts::COMMAND_ADD_FAVOURITE_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 4, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "add-favourite-both",
            command: KeyCommand::AddFavourite { both: true },
            name: texts::COMMAND_ADD_FAVOURITE_BOTH_NAME,
            description: texts::COMMAND_ADD_FAVOURITE_BOTH_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 4, 2)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-favourites",
            command: KeyCommand::ShowPicker { list: PickerKind::Favourites, panel: None },
            name: texts::COMMAND_SHOW_FAVOURITES_NAME,
            description: texts::COMMAND_SHOW_FAVOURITES_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 4, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-select",
            command: KeyCommand::ToggleSelect,
            name: texts::COMMAND_TOGGLE_SELECT_NAME,
            description: texts::COMMAND_TOGGLE_SELECT_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::Selection, 0, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "select-by-mask",
            command: KeyCommand::SelectByMask { mode: MaskMode::Add },
            name: texts::COMMAND_SELECT_BY_MASK_NAME,
            description: texts::COMMAND_SELECT_BY_MASK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 1, 0)),
            context: vec![ContextPlace::Background],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "unselect-by-mask",
            command: KeyCommand::SelectByMask { mode: MaskMode::Remove },
            name: texts::COMMAND_UNSELECT_BY_MASK_NAME,
            description: texts::COMMAND_UNSELECT_BY_MASK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 1, 1)),
            context: vec![ContextPlace::Background],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "select-moving-previous",
            command: KeyCommand::Select { how: SelectHow::Sweep { to: CursorMove::Previous } },
            name: texts::COMMAND_SELECT_MOVING_PREVIOUS_NAME,
            description: texts::COMMAND_SELECT_MOVING_PREVIOUS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "select-moving-next",
            command: KeyCommand::Select { how: SelectHow::Sweep { to: CursorMove::Next } },
            name: texts::COMMAND_SELECT_MOVING_NEXT_NAME,
            description: texts::COMMAND_SELECT_MOVING_NEXT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "select-all",
            command: KeyCommand::Select { how: SelectHow::All },
            name: texts::COMMAND_SELECT_ALL_NAME,
            description: texts::COMMAND_SELECT_ALL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 2, 0)),
            context: vec![ContextPlace::Background],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "unselect-all",
            command: KeyCommand::Select { how: SelectHow::None },
            name: texts::COMMAND_UNSELECT_ALL_NAME,
            description: texts::COMMAND_UNSELECT_ALL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 2, 1)),
            context: vec![ContextPlace::Background],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "invert-selection",
            command: KeyCommand::Select { how: SelectHow::Invert },
            name: texts::COMMAND_INVERT_SELECTION_NAME,
            description: texts::COMMAND_INVERT_SELECTION_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 2, 2)),
            context: vec![ContextPlace::Background],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "select-same-extension",
            command: KeyCommand::Select { how: SelectHow::SameExtension },
            name: texts::COMMAND_SELECT_SAME_EXTENSION_NAME,
            description: texts::COMMAND_SELECT_SAME_EXTENSION_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::Selection, 2, 3)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "restore-selection",
            command: KeyCommand::Select { how: SelectHow::Restore },
            name: texts::COMMAND_RESTORE_SELECTION_NAME,
            description: texts::COMMAND_RESTORE_SELECTION_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 2, 4)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "compare-panels",
            command: KeyCommand::ComparePanels,
            name: texts::COMMAND_COMPARE_PANELS_NAME,
            description: texts::COMMAND_COMPARE_PANELS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 3, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "save-selection",
            command: KeyCommand::SaveSelection,
            name: texts::COMMAND_SAVE_SELECTION_NAME,
            description: texts::COMMAND_SAVE_SELECTION_DESCRIPTION,
            applies: Applies::Selection,
            menu: Some(MenuPlace::new(MenuId::Selection, 4, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "load-selection",
            command: KeyCommand::LoadSelection,
            name: texts::COMMAND_LOAD_SELECTION_NAME,
            description: texts::COMMAND_LOAD_SELECTION_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::Selection, 4, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "size-selected-folders",
            command: KeyCommand::SizeFolders { which: SizeScope::Selection },
            name: texts::COMMAND_SIZE_SELECTED_FOLDERS_NAME,
            description: texts::COMMAND_SIZE_SELECTED_FOLDERS_DESCRIPTION,
            applies: Applies::Selection,
            menu: Some(MenuPlace::new(MenuId::View, 1, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "size-all-folders",
            command: KeyCommand::SizeFolders { which: SizeScope::All },
            name: texts::COMMAND_SIZE_ALL_FOLDERS_NAME,
            description: texts::COMMAND_SIZE_ALL_FOLDERS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 1, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "count-entries",
            command: KeyCommand::CountEntries,
            name: texts::COMMAND_COUNT_ENTRIES_NAME,
            description: texts::COMMAND_COUNT_ENTRIES_DESCRIPTION,
            applies: Applies::Selection,
            menu: Some(MenuPlace::new(MenuId::View, 1, 2)),
            context: vec![ContextPlace::Entry, ContextPlace::Selection],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-breakdown",
            command: KeyCommand::ShowBreakdown,
            name: texts::COMMAND_SHOW_BREAKDOWN_NAME,
            description: texts::COMMAND_SHOW_BREAKDOWN_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::View, 1, 3)),
            context: vec![ContextPlace::Entry],
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "cancel-sizing",
            command: KeyCommand::CancelSizing,
            name: texts::COMMAND_CANCEL_SIZING_NAME,
            description: texts::COMMAND_CANCEL_SIZING_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "eject-zone",
            command: KeyCommand::EjectZone,
            name: texts::COMMAND_EJECT_ZONE_NAME,
            description: texts::COMMAND_EJECT_ZONE_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::File, 7, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "sort-by-name",
            command: KeyCommand::SortBy { key: SortKey::Name },
            name: texts::COMMAND_SORT_BY_NAME_NAME,
            description: texts::COMMAND_SORT_BY_NAME_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 2, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "sort-by-extension",
            command: KeyCommand::SortBy { key: SortKey::Extension },
            name: texts::COMMAND_SORT_BY_EXTENSION_NAME,
            description: texts::COMMAND_SORT_BY_EXTENSION_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 2, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "sort-by-size",
            command: KeyCommand::SortBy { key: SortKey::Size },
            name: texts::COMMAND_SORT_BY_SIZE_NAME,
            description: texts::COMMAND_SORT_BY_SIZE_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 2, 2)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "sort-by-modified",
            command: KeyCommand::SortBy { key: SortKey::Modified },
            name: texts::COMMAND_SORT_BY_MODIFIED_NAME,
            description: texts::COMMAND_SORT_BY_MODIFIED_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 2, 3)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-folders-first",
            command: KeyCommand::ToggleFoldersFirst,
            name: texts::COMMAND_TOGGLE_FOLDERS_FIRST_NAME,
            description: texts::COMMAND_TOGGLE_FOLDERS_FIRST_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 2, 4)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-hidden",
            command: KeyCommand::ToggleHidden,
            name: texts::COMMAND_TOGGLE_HIDDEN_NAME,
            description: texts::COMMAND_TOGGLE_HIDDEN_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 3, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "quick-filter",
            command: KeyCommand::QuickFilter,
            name: texts::COMMAND_QUICK_FILTER_NAME,
            description: texts::COMMAND_QUICK_FILTER_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 3, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "filter-by-mask",
            command: KeyCommand::FilterByMask,
            name: texts::COMMAND_FILTER_BY_MASK_NAME,
            description: texts::COMMAND_FILTER_BY_MASK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 3, 2)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "clear-filters",
            command: KeyCommand::ClearFilters,
            name: texts::COMMAND_CLEAR_FILTERS_NAME,
            description: texts::COMMAND_CLEAR_FILTERS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 3, 3)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-settings",
            command: KeyCommand::OpenSettings,
            name: texts::COMMAND_OPEN_SETTINGS_NAME,
            description: texts::COMMAND_OPEN_SETTINGS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::App, 1, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-keys",
            command: KeyCommand::ShowKeys,
            name: texts::COMMAND_SHOW_KEYS_NAME,
            description: texts::COMMAND_SHOW_KEYS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Help, 0, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-agent-control",
            command: KeyCommand::ToggleAgentControl,
            name: texts::COMMAND_TOGGLE_AGENT_CONTROL_NAME,
            description: texts::COMMAND_TOGGLE_AGENT_CONTROL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Help, 1, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-debug-journal",
            command: KeyCommand::ToggleDebugJournal,
            name: texts::COMMAND_TOGGLE_DEBUG_JOURNAL_NAME,
            description: texts::COMMAND_TOGGLE_DEBUG_JOURNAL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Help, 1, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "user-menu",
            command: KeyCommand::UserMenu,
            name: texts::COMMAND_USER_MENU_NAME,
            description: texts::COMMAND_USER_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 0, 1)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "show-menu",
            command: KeyCommand::ShowMenu,
            name: texts::COMMAND_SHOW_MENU_NAME,
            description: texts::COMMAND_SHOW_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "context-menu",
            command: KeyCommand::ContextMenu,
            name: texts::COMMAND_CONTEXT_MENU_NAME,
            description: texts::COMMAND_CONTEXT_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "open-palette",
            command: KeyCommand::OpenPalette,
            name: texts::COMMAND_OPEN_PALETTE_NAME,
            description: texts::COMMAND_OPEN_PALETTE_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 0, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "toggle-button-bar",
            command: KeyCommand::ToggleButtonBar,
            name: texts::COMMAND_TOGGLE_BUTTON_BAR_NAME,
            description: texts::COMMAND_TOGGLE_BUTTON_BAR_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 0, 0)),
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        CoreCommand {
            id: "quit",
            command: KeyCommand::Quit,
            name: texts::COMMAND_QUIT_NAME,
            description: texts::COMMAND_QUIT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
            at: KeyContext::Panels,
        },
        of_the_viewer(
            "viewer-close",
            ViewerAct::Close,
            texts::COMMAND_VIEWER_CLOSE_NAME,
            texts::COMMAND_VIEWER_CLOSE_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-rendered",
            ViewerAct::Rendered,
            texts::COMMAND_VIEWER_RENDERED_NAME,
            texts::COMMAND_VIEWER_RENDERED_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-text",
            ViewerAct::Text,
            texts::COMMAND_VIEWER_TEXT_NAME,
            texts::COMMAND_VIEWER_TEXT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-hex",
            ViewerAct::Hex,
            texts::COMMAND_VIEWER_HEX_NAME,
            texts::COMMAND_VIEWER_HEX_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-info",
            ViewerAct::Info,
            texts::COMMAND_VIEWER_INFO_NAME,
            texts::COMMAND_VIEWER_INFO_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-reload",
            ViewerAct::Reload,
            texts::COMMAND_VIEWER_RELOAD_NAME,
            texts::COMMAND_VIEWER_RELOAD_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-zoom-in",
            ViewerAct::ZoomIn,
            texts::COMMAND_VIEWER_ZOOM_IN_NAME,
            texts::COMMAND_VIEWER_ZOOM_IN_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-zoom-out",
            ViewerAct::ZoomOut,
            texts::COMMAND_VIEWER_ZOOM_OUT_NAME,
            texts::COMMAND_VIEWER_ZOOM_OUT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-actual-size",
            ViewerAct::ActualSize,
            texts::COMMAND_VIEWER_ACTUAL_SIZE_NAME,
            texts::COMMAND_VIEWER_ACTUAL_SIZE_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-fit",
            ViewerAct::Fit,
            texts::COMMAND_VIEWER_FIT_NAME,
            texts::COMMAND_VIEWER_FIT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-rotate-right",
            ViewerAct::RotateRight,
            texts::COMMAND_VIEWER_ROTATE_RIGHT_NAME,
            texts::COMMAND_VIEWER_ROTATE_RIGHT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-rotate-left",
            ViewerAct::RotateLeft,
            texts::COMMAND_VIEWER_ROTATE_LEFT_NAME,
            texts::COMMAND_VIEWER_ROTATE_LEFT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-next",
            ViewerAct::Next,
            texts::COMMAND_VIEWER_NEXT_NAME,
            texts::COMMAND_VIEWER_NEXT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-previous",
            ViewerAct::Previous,
            texts::COMMAND_VIEWER_PREVIOUS_NAME,
            texts::COMMAND_VIEWER_PREVIOUS_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-mark",
            ViewerAct::Mark,
            texts::COMMAND_VIEWER_MARK_NAME,
            texts::COMMAND_VIEWER_MARK_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-slideshow",
            ViewerAct::Slideshow,
            texts::COMMAND_VIEWER_SLIDESHOW_NAME,
            texts::COMMAND_VIEWER_SLIDESHOW_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-wrap",
            ViewerAct::Wrap,
            texts::COMMAND_VIEWER_WRAP_NAME,
            texts::COMMAND_VIEWER_WRAP_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-encoding",
            ViewerAct::Encoding,
            texts::COMMAND_VIEWER_ENCODING_NAME,
            texts::COMMAND_VIEWER_ENCODING_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-find",
            ViewerAct::Find,
            texts::COMMAND_VIEWER_FIND_NAME,
            texts::COMMAND_VIEWER_FIND_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-find-next",
            ViewerAct::FindNext,
            texts::COMMAND_VIEWER_FIND_NEXT_NAME,
            texts::COMMAND_VIEWER_FIND_NEXT_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-find-previous",
            ViewerAct::FindPrevious,
            texts::COMMAND_VIEWER_FIND_PREVIOUS_NAME,
            texts::COMMAND_VIEWER_FIND_PREVIOUS_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-go-to",
            ViewerAct::GoTo,
            texts::COMMAND_VIEWER_GO_TO_NAME,
            texts::COMMAND_VIEWER_GO_TO_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-select-all",
            ViewerAct::SelectAll,
            texts::COMMAND_VIEWER_SELECT_ALL_NAME,
            texts::COMMAND_VIEWER_SELECT_ALL_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-copy",
            ViewerAct::Copy,
            texts::COMMAND_VIEWER_COPY_NAME,
            texts::COMMAND_VIEWER_COPY_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-outline",
            ViewerAct::Outline,
            texts::COMMAND_VIEWER_OUTLINE_NAME,
            texts::COMMAND_VIEWER_OUTLINE_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-back",
            ViewerAct::Back,
            texts::COMMAND_VIEWER_BACK_NAME,
            texts::COMMAND_VIEWER_BACK_DESCRIPTION,
        ),
        of_the_viewer(
            "viewer-quick-look",
            ViewerAct::QuickLook,
            texts::COMMAND_VIEWER_QUICK_LOOK_NAME,
            texts::COMMAND_VIEWER_QUICK_LOOK_DESCRIPTION,
        ),
    ]
}

/// A command of the open viewer: in no menu, as the menu bar is the panels'.
fn of_the_viewer(id: &'static str, act: ViewerAct, name: CoreKey, description: CoreKey) -> CoreCommand {
    CoreCommand {
        id,
        command: KeyCommand::Viewer { act },
        name,
        description,
        applies: Applies::Anywhere,
        menu: None,
        context: Vec::new(),
        at: KeyContext::Viewer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;
    use crate::locale::Locale;
    use crate::mask_question::MaskMode;
    use crate::module::Applies;
    use crate::panel::{CursorMove, SortKey};
    use crate::text::TextKey;
    use crate::texts::core_dictionary;

    mod negative {
        use super::*;

        #[test]
        fn no_core_command_id_is_repeated() {
            let commands = core_commands();
            for (at, command) in commands.iter().enumerate() {
                assert!(commands[..at].iter().all(|earlier| earlier.id != command.id), "{} is repeated", command.id);
            }
        }

        #[test]
        fn no_command_of_the_viewer_is_in_a_menu() {
            for command in core_commands().iter().filter(|command| command.at == KeyContext::Viewer) {
                assert_eq!((command.menu, command.context.len()), (None, 0), "{}", command.id);
            }
        }

        #[test]
        fn no_core_command_is_repeated() {
            let commands = core_commands();
            for (at, command) in commands.iter().enumerate() {
                assert!(commands[..at].iter().all(|earlier| earlier.command != command.command), "{}", command.id);
            }
        }
    }

    mod positive {
        use super::*;

        fn english() -> Dictionary {
            core_dictionary(&Locale::english()).unwrap().unwrap()
        }

        #[test]
        fn the_kinds_that_work_on_files_are_named() {
            assert_eq!(file_command_kinds(), ["run-action", "run-user-command", "save-selection"]);
        }

        #[test]
        fn view_is_after_open_in_the_file_menu() {
            let commands = core_commands();
            let view = commands.iter().find(|command| command.id == "view").unwrap();
            assert_eq!(view.command, KeyCommand::View);
            assert_eq!(view.menu, Some(MenuPlace::new(MenuId::File, 0, 1)));
            assert_eq!(view.context, [ContextPlace::Entry]);
            assert_eq!((view.applies, view.at), (Applies::Entry, KeyContext::Panels));
        }

        #[test]
        fn only_the_viewers_acts_are_of_its_context() {
            for command in core_commands() {
                let act = matches!(command.command, KeyCommand::Viewer { .. });
                assert_eq!(command.at == KeyContext::Viewer, act, "{}", command.id);
                assert_eq!(command.described().at, command.at, "{}", command.id);
                if act {
                    assert_eq!(command.applies, Applies::Anywhere, "{}", command.id);
                }
            }
        }

        #[test]
        #[expect(clippy::too_many_lines, reason = "a table: one line per command")]
        fn the_core_commands_are_in_order() {
            let ids: Vec<&str> = core_commands().iter().map(|command| command.id).collect();
            assert_eq!(
                ids,
                [
                    "move-cursor-previous",
                    "move-cursor-next",
                    "move-cursor-first",
                    "move-cursor-last",
                    "move-cursor-page-up",
                    "move-cursor-page-down",
                    "open",
                    "view",
                    "quick-view",
                    "open-parent",
                    "switch-panel",
                    "go-back",
                    "go-forward",
                    "open-home",
                    "open-desktop",
                    "open-documents",
                    "open-downloads",
                    "open-applications",
                    "open-root",
                    "clear-history",
                    "open-in-other",
                    "swap-panels",
                    "mirror-panel",
                    "toggle-linked",
                    "go-to-folder",
                    "show-history",
                    "show-recent",
                    "show-places",
                    "show-places-left",
                    "show-places-right",
                    "add-favourite",
                    "add-favourite-both",
                    "show-favourites",
                    "toggle-select",
                    "select-by-mask",
                    "unselect-by-mask",
                    "select-moving-previous",
                    "select-moving-next",
                    "select-all",
                    "unselect-all",
                    "invert-selection",
                    "select-same-extension",
                    "restore-selection",
                    "compare-panels",
                    "save-selection",
                    "load-selection",
                    "size-selected-folders",
                    "size-all-folders",
                    "count-entries",
                    "show-breakdown",
                    "cancel-sizing",
                    "eject-zone",
                    "sort-by-name",
                    "sort-by-extension",
                    "sort-by-size",
                    "sort-by-modified",
                    "toggle-folders-first",
                    "toggle-hidden",
                    "quick-filter",
                    "filter-by-mask",
                    "clear-filters",
                    "open-settings",
                    "show-keys",
                    "toggle-agent-control",
                    "toggle-debug-journal",
                    "user-menu",
                    "show-menu",
                    "context-menu",
                    "open-palette",
                    "toggle-button-bar",
                    "quit",
                    "viewer-close",
                    "viewer-rendered",
                    "viewer-text",
                    "viewer-hex",
                    "viewer-info",
                    "viewer-reload",
                    "viewer-zoom-in",
                    "viewer-zoom-out",
                    "viewer-actual-size",
                    "viewer-fit",
                    "viewer-rotate-right",
                    "viewer-rotate-left",
                    "viewer-next",
                    "viewer-previous",
                    "viewer-mark",
                    "viewer-slideshow",
                    "viewer-wrap",
                    "viewer-encoding",
                    "viewer-find",
                    "viewer-find-next",
                    "viewer-find-previous",
                    "viewer-go-to",
                    "viewer-select-all",
                    "viewer-copy",
                    "viewer-outline",
                    "viewer-back",
                    "viewer-quick-look",
                ]
            );
        }

        #[test]
        fn a_core_command_says_what_it_does_and_what_it_applies_to() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            assert_eq!(by_id("move-cursor-page-down").command, KeyCommand::MoveCursor { to: CursorMove::PageDown });
            assert_eq!(by_id("unselect-by-mask").command, KeyCommand::SelectByMask { mode: MaskMode::Remove });
            assert_eq!(by_id("open").applies, Applies::Entry);
            assert_eq!(by_id("open-in-other").applies, Applies::Entry);
            assert_eq!(by_id("swap-panels").applies, Applies::Anywhere);
            assert_eq!(by_id("mirror-panel").applies, Applies::Anywhere);
            assert_eq!(by_id("toggle-linked").applies, Applies::Anywhere);
            assert_eq!(by_id("go-to-folder").applies, Applies::Anywhere);
            assert_eq!(by_id("toggle-select").applies, Applies::Entry);
            assert_eq!(by_id("quit").applies, Applies::Anywhere);
        }

        #[test]
        fn the_open_place_commands_are_in_the_go_menu() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            for (order, (id, place)) in [
                ("open-home", Place::Home),
                ("open-desktop", Place::Desktop),
                ("open-documents", Place::Documents),
                ("open-downloads", Place::Downloads),
                ("open-applications", Place::Applications),
                ("open-root", Place::Root),
            ]
            .into_iter()
            .enumerate()
            {
                assert_eq!(by_id(id).command, KeyCommand::OpenPlace { place }, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
                let at = by_id(id).menu.map(|at| (at.menu, at.group, at.order));
                assert_eq!(at, Some((MenuId::Go, 2, u8::try_from(order).unwrap())), "{id}");
            }
        }

        #[test]
        fn the_commands_of_both_panels_have_the_designs_places() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            let place = |id: &str| by_id(id).menu.map(|place| (place.menu, place.group, place.order));
            assert_eq!(place("open-in-other"), Some((MenuId::Go, 5, 0)));
            assert_eq!(place("swap-panels"), Some((MenuId::Commands, 1, 0)));
            assert_eq!(place("mirror-panel"), Some((MenuId::Commands, 1, 1)));
            assert_eq!(place("toggle-linked"), Some((MenuId::Go, 5, 1)));
            assert_eq!(place("go-to-folder"), Some((MenuId::Go, 3, 0)));
            for id in ["open-in-other", "swap-panels", "mirror-panel", "toggle-linked", "go-to-folder"] {
                assert!(by_id(id).context.is_empty(), "{id}");
            }
        }

        #[test]
        fn the_pickers_have_the_designs_places() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            for (id, list, panel, at) in [
                ("show-history", PickerKind::History, None, Some((MenuId::Go, 1, 2))),
                ("show-recent", PickerKind::Recent, None, Some((MenuId::Go, 1, 3))),
                ("show-places", PickerKind::Places, None, Some((MenuId::Go, 2, 6))),
                ("show-places-left", PickerKind::Places, Some(PanelId::Left), None),
                ("show-places-right", PickerKind::Places, Some(PanelId::Right), None),
                ("show-favourites", PickerKind::Favourites, None, Some((MenuId::Go, 4, 0))),
            ] {
                assert_eq!(by_id(id).command, KeyCommand::ShowPicker { list, panel }, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
                assert_eq!(by_id(id).menu.map(|place| (place.menu, place.group, place.order)), at, "{id}");
            }
        }

        #[test]
        fn the_favourites_commands_have_the_designs_places() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            for (id, both, order) in [("add-favourite", false, 1), ("add-favourite-both", true, 2)] {
                assert_eq!(by_id(id).command, KeyCommand::AddFavourite { both }, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
                assert_eq!(by_id(id).menu, Some(MenuPlace::new(MenuId::Go, 4, order)), "{id}");
            }
            assert_eq!(
                serde_json::to_string(&KeyCommand::AddFavourite { both: false }).unwrap(),
                r#"{"kind":"add-favourite","both":false}"#
            );
        }

        #[test]
        fn the_core_commands_have_the_designs_places() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            let place = |id: &str| by_id(id).menu.map(|place| (place.menu, place.group, place.order));
            assert_eq!(place("open-settings"), Some((MenuId::App, 1, 0)));
            assert_eq!(place("open"), Some((MenuId::File, 0, 0)));
            assert_eq!(place("toggle-select"), Some((MenuId::Selection, 0, 0)));
            assert_eq!(place("select-by-mask"), Some((MenuId::Selection, 1, 0)));
            assert_eq!(place("unselect-by-mask"), Some((MenuId::Selection, 1, 1)));
            assert_eq!(place("open-palette"), Some((MenuId::Commands, 0, 0)));
            assert_eq!(place("user-menu"), Some((MenuId::Commands, 0, 1)));
            assert_eq!(place("toggle-button-bar"), Some((MenuId::View, 0, 0)));
            assert_eq!(place("open-parent"), Some((MenuId::Go, 0, 0)));
            assert_eq!(place("switch-panel"), Some((MenuId::Go, 0, 1)));
            assert_eq!(place("go-back"), Some((MenuId::Go, 1, 0)));
            assert_eq!(place("go-forward"), Some((MenuId::Go, 1, 1)));
            for (id, command) in [("go-back", KeyCommand::GoBack), ("go-forward", KeyCommand::GoForward)] {
                assert_eq!(by_id(id).command, command, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
            }
            assert_eq!(place("show-keys"), Some((MenuId::Help, 0, 0)));
            assert_eq!(place("toggle-agent-control"), Some((MenuId::Help, 1, 0)));
            assert_eq!(place("toggle-debug-journal"), Some((MenuId::Help, 1, 1)));
            for none in ["move-cursor-next", "move-cursor-page-down", "show-menu", "context-menu", "quit"] {
                assert_eq!(place(none), None, "{none}");
            }
            assert_eq!(by_id("open").context, [ContextPlace::Entry]);
            assert_eq!(by_id("select-by-mask").context, [ContextPlace::Background]);
            assert_eq!(by_id("unselect-by-mask").context, [ContextPlace::Background]);
            assert_eq!(by_id("quit").context.len(), 0);
            let selection = [
                ("select-all", 2, 0),
                ("unselect-all", 2, 1),
                ("invert-selection", 2, 2),
                ("select-same-extension", 2, 3),
                ("restore-selection", 2, 4),
                ("compare-panels", 3, 0),
                ("save-selection", 4, 0),
                ("load-selection", 4, 1),
            ];
            for (id, group, order) in selection {
                assert_eq!(place(id), Some((MenuId::Selection, group, order)), "{id}");
            }
            let view =
                [("size-selected-folders", 0), ("size-all-folders", 1), ("count-entries", 2), ("show-breakdown", 3)];
            for (id, order) in view {
                assert_eq!(place(id), Some((MenuId::View, 1, order)), "{id}");
            }
            let sorts = [
                ("sort-by-name", 0, SortKey::Name),
                ("sort-by-extension", 1, SortKey::Extension),
                ("sort-by-size", 2, SortKey::Size),
                ("sort-by-modified", 3, SortKey::Modified),
            ];
            for (id, order, key) in sorts {
                assert_eq!(place(id), Some((MenuId::View, 2, order)), "{id}");
                assert_eq!(by_id(id).command, KeyCommand::SortBy { key }, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
            }
            assert_eq!(place("toggle-folders-first"), Some((MenuId::View, 2, 4)));
            assert_eq!(by_id("toggle-folders-first").command, KeyCommand::ToggleFoldersFirst);
            assert_eq!(by_id("toggle-folders-first").applies, Applies::Anywhere);
            assert_eq!(by_id("toggle-folders-first").context.len(), 0);
            assert_eq!(place("toggle-hidden"), Some((MenuId::View, 3, 0)));
            assert_eq!(by_id("toggle-hidden").command, KeyCommand::ToggleHidden);
            assert_eq!(by_id("toggle-hidden").applies, Applies::Anywhere);
            assert_eq!(by_id("toggle-hidden").context.len(), 0);
            let filters = [
                ("quick-filter", 1, KeyCommand::QuickFilter),
                ("filter-by-mask", 2, KeyCommand::FilterByMask),
                ("clear-filters", 3, KeyCommand::ClearFilters),
            ];
            for (id, order, command) in filters {
                assert_eq!(place(id), Some((MenuId::View, 3, order)), "{id}");
                assert_eq!(by_id(id).command, command, "{id}");
                assert_eq!(by_id(id).applies, Applies::Anywhere, "{id}");
                assert!(by_id(id).context.is_empty(), "{id}");
            }
            for none in ["select-moving-previous", "select-moving-next", "cancel-sizing"] {
                assert_eq!(place(none), None, "{none}");
            }
            for id in ["select-all", "unselect-all", "invert-selection"] {
                assert_eq!(by_id(id).context, [ContextPlace::Background], "{id}");
            }
            assert_eq!(by_id("count-entries").context, [ContextPlace::Entry, ContextPlace::Selection]);
            assert_eq!(by_id("show-breakdown").context, [ContextPlace::Entry]);
            for id in
                ["select-same-extension", "restore-selection", "compare-panels", "save-selection", "load-selection"]
            {
                assert!(by_id(id).context.is_empty(), "{id}");
            }
            assert_eq!(by_id("select-same-extension").applies, Applies::Entry);
            assert_eq!(by_id("save-selection").applies, Applies::Selection);
            assert_eq!(by_id("size-selected-folders").applies, Applies::Selection);
            assert_eq!(by_id("count-entries").applies, Applies::Selection);
            assert_eq!(by_id("load-selection").applies, Applies::Entry);
            assert_eq!(by_id("show-breakdown").applies, Applies::Entry);
            assert_eq!(by_id("open").described().menu, by_id("open").menu);
        }

        #[test]
        fn eject_is_the_last_of_the_file_menu() {
            let eject = core_commands().into_iter().find(|command| command.id == "eject-zone").unwrap();
            assert_eq!(eject.command, KeyCommand::EjectZone);
            assert_eq!(eject.applies, Applies::Anywhere);
            assert_eq!(eject.menu, Some(MenuPlace::new(MenuId::File, 7, 0)));
            assert_eq!(eject.context.len(), 0);
            let last_group = core_commands()
                .iter()
                .filter_map(|command| command.menu)
                .filter(|place| place.menu == MenuId::File)
                .map(|place| place.group)
                .max();
            assert_eq!(last_group, Some(7));
        }

        #[test]
        fn each_core_command_has_its_name_and_description_keys() {
            let english = english();
            for command in core_commands() {
                assert_eq!(command.name.as_str(), format!("core.command.{}.name", command.id));
                assert_eq!(command.description.as_str(), format!("core.command.{}.description", command.id));
                assert!(english.has(&TextKey::new(command.name.as_str()).unwrap()), "{}", command.id);
                assert!(english.has(&TextKey::new(command.description.as_str()).unwrap()), "{}", command.id);
            }
        }

        #[test]
        fn described_resolves_the_core_keys() {
            let open = core_commands().into_iter().find(|command| command.id == "open").unwrap();
            let described = open.described();
            assert_eq!(described.command, KeyCommand::Open);
            assert_eq!(described.title.key().as_str(), "core.command.open.name");
            assert_eq!(described.description.key().as_str(), "core.command.open.description");
            assert_eq!(described.applies, Applies::Entry);
        }
    }
}
