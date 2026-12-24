//! The commands the UI calls. Each is thin: it asks the core and returns its answer.

#![expect(clippy::needless_pass_by_value, reason = "Tauri passes state and inputs by value")]

use commander_core::{
    ActionId, AnswerKey, AppInfo, BreakdownRequest, BuildMode, CommandError, CursorMove, Dictionary, EntryId, Event,
    FavouriteEdit, FavouriteId, FieldAnswer, FilterRequest, KeyEditorView, KeymapEdit, MaskMode, MenuItem, OperationId,
    PaletteEntry, PanelId, PickTarget, PickerRequest, Place, QuestionId, Refusal, SelectRequest, SettingUpdate,
    SettingsView, SizeScope, Snapshot, SortKey, UserCommandId, UserCommandsEdit, UserCommandsView, ViewId, ViewerId,
    ViewerRequest, ZoneAct, ZoneId,
};
use std::sync::Arc;

use commander_engine::Engine;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::control::{AgentSwitch, Deaf, Serve, serve_on};
use crate::events::EventForwarder;

/// The product's name, as the window and the About screen show it.
const PRODUCT_NAME: &str = "Childhood Commander";

/// The app's name, the version of the workspace it was built from and how this build reaches the disk.
#[tauri::command]
pub(crate) fn app_info(build: State<'_, BuildMode>) -> AppInfo {
    AppInfo::new(PRODUCT_NAME, env!("CARGO_PKG_VERSION"), build.inner().clone())
}

/// Sends every event the engine publishes from now on to `channel`, instead of the channel given before.
#[tauri::command(async)]
pub(crate) fn subscribe(forwarder: State<'_, EventForwarder>, channel: Channel<Event>) {
    forwarder.replace(channel);
}

/// The UI's first call: the snapshot of both panels, for the system's `languages`.
#[tauri::command(async)]
pub(crate) fn hello(engine: State<'_, Engine>, languages: Vec<String>) -> Result<Snapshot, Refusal> {
    engine.hello(&languages).map_err(|error| error.refusal())
}

/// The texts for `locale`.
#[tauri::command(async)]
pub(crate) fn get_dictionary(engine: State<'_, Engine>, locale: String) -> Result<Dictionary, Refusal> {
    engine.dictionary(&locale).map_err(|error| error.refusal())
}

/// The settings page: every setting with its value.
#[tauri::command(async)]
pub(crate) fn get_settings(engine: State<'_, Engine>) -> Result<SettingsView, Refusal> {
    engine.settings().map_err(|error| error.refusal())
}

/// Changes one setting; the new value arrives as an event.
#[tauri::command(async)]
pub(crate) fn update_setting(engine: State<'_, Engine>, update: SettingUpdate) -> Result<(), Refusal> {
    engine.update_setting(update).map_err(|error| error.refusal())
}

/// Lists the root of `zone` in `panel`.
#[tauri::command(async)]
pub(crate) fn open_zone(engine: State<'_, Engine>, panel: PanelId, zone: ZoneId) -> Result<(), Refusal> {
    engine.open_zone(panel, zone).map_err(|error| error.refusal())
}

/// Ejects, unmounts or mounts `zone`: accepted or refused at once; the system's answer comes as events.
#[tauri::command(async)]
pub(crate) fn act_on_zone(engine: State<'_, Engine>, zone: ZoneId, act: ZoneAct) -> Result<(), Refusal> {
    engine.act_on_zone(zone, act).map_err(|error| error.refusal())
}

/// Lists the folder `entry` of `panel`.
#[tauri::command(async)]
pub(crate) fn open_entry(engine: State<'_, Engine>, panel: PanelId, entry: EntryId) -> Result<(), Refusal> {
    engine.open_entry(panel, entry).map_err(|error| error.refusal())
}

/// Lists the folder above the one `panel` shows; at the zone's root nothing happens.
#[tauri::command(async)]
pub(crate) fn open_parent(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.open_parent(panel).map_err(|error| error.refusal())
}

/// Lists the folder of `panel`'s path `depth` segments below the zone's root (0: the root).
#[tauri::command(async)]
pub(crate) fn open_ancestor(engine: State<'_, Engine>, panel: PanelId, depth: u32) -> Result<(), Refusal> {
    engine.open_ancestor(panel, depth).map_err(|error| error.refusal())
}

/// Goes back in `panel`'s history.
#[tauri::command(async)]
pub(crate) fn go_back(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.go_back(panel).map_err(|error| error.refusal())
}

/// Goes forward in `panel`'s history.
#[tauri::command(async)]
pub(crate) fn go_forward(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.go_forward(panel).map_err(|error| error.refusal())
}

/// Lists `place` in `panel`.
#[tauri::command(async)]
pub(crate) fn open_place(engine: State<'_, Engine>, panel: PanelId, place: Place) -> Result<(), Refusal> {
    engine.open_place(panel, place).map_err(|error| error.refusal())
}

/// Forgets both panels' back and forward and the recent folders.
#[tauri::command(async)]
pub(crate) fn clear_history(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.clear_history().map_err(|error| error.refusal())
}

/// Lists in the other panel the folder under `panel`'s cursor (`..`: the parent).
#[tauri::command(async)]
pub(crate) fn open_in_other(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.open_in_other(panel).map_err(|error| error.refusal())
}

/// Each panel lists the folder the other shows.
#[tauri::command(async)]
pub(crate) fn swap_panels(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.swap_panels().map_err(|error| error.refusal())
}

/// The other panel lists `panel`'s folder.
#[tauri::command(async)]
pub(crate) fn mirror_panel(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.mirror_panel(panel).map_err(|error| error.refusal())
}

/// Links the panels, or unlinks them.
#[tauri::command(async)]
pub(crate) fn toggle_linked(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.toggle_linked().map_err(|error| error.refusal())
}

/// Asks Go to folder for `panel`; the dialog is a question of the engine's own, answered through `answer_question`.
#[tauri::command(async)]
pub(crate) fn go_to_folder(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.go_to_folder(panel).map_err(|error| error.refusal())
}

/// Completes the typed path of the Go to folder question `question`: the folders come back as `FolderCompletions`.
#[tauri::command(async)]
pub(crate) fn complete_folder(engine: State<'_, Engine>, question: QuestionId, text: String) -> Result<(), Refusal> {
    engine.complete_folder(question, text).map_err(|error| error.refusal())
}

/// Opens, filters, picks from or closes the picker; the view comes by `PickerChanged`.
#[tauri::command(async)]
pub(crate) fn picker(engine: State<'_, Engine>, request: PickerRequest) -> Result<(), Refusal> {
    engine.picker(request).map_err(|error| error.refusal())
}

/// Opens the favourite `favourite` from `panel`'s tab row: in that panel or in the other; a both-panels one sets both.
#[tauri::command(async)]
pub(crate) fn open_favourite(
    engine: State<'_, Engine>,
    panel: PanelId,
    favourite: FavouriteId,
    target: PickTarget,
) -> Result<(), Refusal> {
    engine.open_favourite(panel, favourite, target).map_err(|error| error.refusal())
}

/// Changes the favourites: an add or a rename asks the name; the tabs come by `FavouritesChanged`.
#[tauri::command(async)]
pub(crate) fn edit_favourites(engine: State<'_, Engine>, edit: FavouriteEdit) -> Result<(), Refusal> {
    engine.edit_favourites(edit).map_err(|error| error.refusal())
}

/// The menu of a favourite's tab in `panel`'s row. Nothing moves.
#[tauri::command(async)]
pub(crate) fn favourite_menu(
    engine: State<'_, Engine>,
    panel: PanelId,
    favourite: FavouriteId,
) -> Result<Vec<MenuItem>, Refusal> {
    engine.favourite_menu(panel, favourite).map_err(|error| error.refusal())
}

/// Moves the cursor of `panel`.
#[tauri::command(async)]
pub(crate) fn move_cursor(engine: State<'_, Engine>, panel: PanelId, to: CursorMove) -> Result<(), Refusal> {
    engine.move_cursor(panel, to).map_err(|error| error.refusal())
}

/// Shows `count` rows of `panel` from `first`.
#[tauri::command(async)]
pub(crate) fn show_rows(engine: State<'_, Engine>, panel: PanelId, first: u32, count: u32) -> Result<(), Refusal> {
    engine.show_rows(panel, first, count).map_err(|error| error.refusal())
}

/// Changes `panel`'s selection as `request` says.
#[tauri::command(async)]
pub(crate) fn select(engine: State<'_, Engine>, panel: PanelId, request: SelectRequest) -> Result<(), Refusal> {
    engine.select(panel, request).map_err(|error| error.refusal())
}

/// Asks the compare form; its answer selects in both panels what differs.
#[tauri::command(async)]
pub(crate) fn compare_panels(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.compare_panels().map_err(|error| error.refusal())
}

/// Selects in `panel` the entries the list file `entry` names.
#[tauri::command(async)]
pub(crate) fn load_selection(engine: State<'_, Engine>, panel: PanelId, entry: EntryId) -> Result<(), Refusal> {
    engine.load_selection(panel, entry).map_err(|error| error.refusal())
}

/// Asks the save form; its answer writes the selection of `panel` to a list file.
#[tauri::command(async)]
pub(crate) fn save_selection(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.save_selection(panel).map_err(|error| error.refusal())
}

/// Asks whether to quit (F10).
#[tauri::command(async)]
pub(crate) fn ask_quit(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.ask_quit().map_err(|error| error.refusal())
}

/// Asks for a mask and selects, or unselects, what it matches in `panel`.
#[tauri::command(async)]
pub(crate) fn select_by_mask(engine: State<'_, Engine>, panel: PanelId, mode: MaskMode) -> Result<(), Refusal> {
    engine.select_by_mask(panel, mode).map_err(|error| error.refusal())
}

/// Computes the sizes of `panel`'s selected folders (the cursor's when none is selected) or of every folder.
#[tauri::command(async)]
pub(crate) fn size_folders(engine: State<'_, Engine>, panel: PanelId, which: SizeScope) -> Result<(), Refusal> {
    engine.size_folders(panel, which).map_err(|error| error.refusal())
}

/// Stops every sizing and counting of `panel`.
#[tauri::command(async)]
pub(crate) fn cancel_sizing(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.cancel_sizing(panel).map_err(|error| error.refusal())
}

/// Sorts `panel` by `key`, or reverses it when it is sorted by `key`; the sorted panel arrives as an event. Off the
/// main thread: each press saves the settings file.
#[tauri::command(async)]
pub(crate) fn sort_by(engine: State<'_, Engine>, panel: PanelId, key: SortKey) -> Result<(), Refusal> {
    engine.sort_by(panel, key).map_err(|error| error.refusal())
}

/// Turns "Folders before files" over for both panels; the sorted panels arrive as events. Off the main thread: it
/// saves the settings file.
#[tauri::command(async)]
pub(crate) fn toggle_folders_first(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.toggle_folders_first().map_err(|error| error.refusal())
}

/// Turns "Show hidden files" over for both panels; the panels arrive as events. Off the main thread: it saves the
/// settings file.
#[tauri::command(async)]
pub(crate) fn toggle_hidden(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.toggle_hidden().map_err(|error| error.refusal())
}

/// Changes `panel`'s quick filter or mask; the panel arrives as an event.
#[tauri::command(async)]
pub(crate) fn filter(engine: State<'_, Engine>, panel: PanelId, request: FilterRequest) -> Result<(), Refusal> {
    engine.filter(panel, request).map_err(|error| error.refusal())
}

/// Moves `panel`'s cursor to the first shown name that starts with, else holds, `text`; says whether one did.
#[tauri::command(async)]
pub(crate) fn quick_search(engine: State<'_, Engine>, panel: PanelId, text: String) -> Result<bool, Refusal> {
    engine.quick_search(panel, text).map_err(|error| error.refusal())
}

/// Asks for a mask and shows only the files of `panel` it matches.
#[tauri::command(async)]
pub(crate) fn filter_by_mask(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.filter_by_mask(panel).map_err(|error| error.refusal())
}

/// Counts what `panel`'s selection, or its cursor's entry, holds.
#[tauri::command(async)]
pub(crate) fn count_entries(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.count_entries(panel).map_err(|error| error.refusal())
}

/// The context menu of `entry` (`None`: the background) in `panel`; the cursor moves to it first.
#[tauri::command(async)]
pub(crate) fn context_menu(
    engine: State<'_, Engine>,
    panel: PanelId,
    entry: Option<EntryId>,
) -> Result<Vec<MenuItem>, Refusal> {
    engine.context_menu(panel, entry).map_err(|error| error.refusal())
}

/// The menu of `zone`'s tab: what can be done to the place. Nothing moves.
#[tauri::command(async)]
pub(crate) fn zone_menu(engine: State<'_, Engine>, zone: ZoneId) -> Result<Vec<MenuItem>, Refusal> {
    engine.zone_menu(zone).map_err(|error| error.refusal())
}

/// Gives the focus to `panel`.
#[tauri::command(async)]
pub(crate) fn activate_panel(engine: State<'_, Engine>, panel: PanelId) -> Result<(), Refusal> {
    engine.activate_panel(panel).map_err(|error| error.refusal())
}

/// Runs the action `action` (`<module>.<name>`) on what `panel` shows.
#[tauri::command(async)]
pub(crate) fn run_action(engine: State<'_, Engine>, action: String, panel: PanelId) -> Result<(), Refusal> {
    let id = ActionId::parse(&action).map_err(|_| CommandError::UnknownAction { action }.refusal())?;
    engine.run_action(&id, panel).map_err(|error| error.refusal())
}

/// Closes a module view.
#[tauri::command(async)]
pub(crate) fn close_view(engine: State<'_, Engine>, view: ViewId) -> Result<(), Refusal> {
    engine.close_view(view).map_err(|error| error.refusal())
}

/// Cancels the running operation.
#[tauri::command(async)]
pub(crate) fn cancel_operation(engine: State<'_, Engine>, operation: OperationId) -> Result<(), Refusal> {
    engine.cancel_operation(operation).map_err(|error| error.refusal())
}

/// Answers the question shown.
#[tauri::command(async)]
pub(crate) fn answer_question(
    engine: State<'_, Engine>,
    id: QuestionId,
    answer: AnswerKey,
    for_all: bool,
    values: Vec<FieldAnswer>,
) -> Result<(), Refusal> {
    engine.answer_question(id, answer, for_all, values).map_err(|error| error.refusal())
}

/// The key editor's page.
#[tauri::command(async)]
pub(crate) fn get_key_editor(engine: State<'_, Engine>) -> Result<KeyEditorView, Refusal> {
    engine.key_editor().map_err(|error| error.refusal())
}

/// Binds, unbinds or resets keys.
#[tauri::command(async)]
pub(crate) fn edit_keymap(engine: State<'_, Engine>, edit: KeymapEdit) -> Result<(), Refusal> {
    engine.edit_keymap(edit).map_err(|error| error.refusal())
}

/// The commands' page.
#[tauri::command(async)]
pub(crate) fn get_user_commands(engine: State<'_, Engine>) -> Result<UserCommandsView, Refusal> {
    engine.user_commands().map_err(|error| error.refusal())
}

/// A change of the user commands.
#[tauri::command(async)]
pub(crate) fn edit_user_commands(engine: State<'_, Engine>, edit: UserCommandsEdit) -> Result<(), Refusal> {
    engine.edit_user_commands(edit).map_err(|error| error.refusal())
}

/// Runs a user command on `panel`; returns once it has started.
#[tauri::command(async)]
pub(crate) fn run_user_command(
    engine: State<'_, Engine>,
    command: UserCommandId,
    panel: PanelId,
) -> Result<(), Refusal> {
    engine.run_user_command(command, panel).map_err(|error| error.refusal())
}

/// The command palette's lines for what the user typed.
#[tauri::command(async)]
pub(crate) fn find_commands(engine: State<'_, Engine>, query: String) -> Result<Vec<PaletteEntry>, Refusal> {
    engine.find_commands(&query).map_err(|error| error.refusal())
}

/// Opens, enters, leaves or closes the breakdown.
#[tauri::command(async)]
pub(crate) fn breakdown(engine: State<'_, Engine>, request: BreakdownRequest) -> Result<(), Refusal> {
    engine.breakdown(request).map_err(|error| error.refusal())
}

/// Opens, changes or closes the viewer.
#[tauri::command(async)]
pub(crate) fn viewer(engine: State<'_, Engine>, request: ViewerRequest) -> Result<(), Refusal> {
    engine.viewer(request).map_err(|error| error.refusal())
}

/// The whole text of the file the viewer shows, for the colours of its language: from memory, no disk is read. The text
/// is logged nowhere.
#[tauri::command(async)]
pub(crate) fn read_viewer_text(engine: State<'_, Engine>, viewer: ViewerId) -> Result<String, Refusal> {
    engine.viewer_text(viewer).map_err(|error| error.refusal())
}

/// Turns "Let an agent control this window" on or off for this launch.
#[tauri::command(async)]
pub(crate) fn set_agent_control(
    app: AppHandle,
    engine: State<'_, Engine>,
    switch: State<'_, AgentSwitch>,
    on: bool,
) -> Result<(), Refusal> {
    let switched = if on {
        let place = switch.place();
        // Each connection finds the engine through the app; with none left (the app ending) its stream is dropped.
        let serving = app.clone();
        let serve: Serve = Arc::new(move |stream| {
            if let Some(engine) = serving.try_state::<Engine>() {
                serve_on(&engine, place, stream);
            }
        });
        // A listening that ended by itself turns the menu's check off.
        let deaf: Deaf = Box::new(move || {
            if let Some(engine) = app.try_state::<Engine>() {
                let _ = engine.set_agent_listening(false);
            }
        });
        switch.turn_on(&engine, serve, deaf)
    } else {
        switch.turn_off(&engine)
    };
    switched.map_err(|error| error.refusal())
}

/// Turns the debug journal on or off for this launch.
#[tauri::command(async)]
pub(crate) fn set_debug_journal(engine: State<'_, Engine>, on: bool) -> Result<(), Refusal> {
    engine.set_debug_journal(on).map_err(|error| error.refusal())
}

/// Ends the agent's session; letting an agent in stays on.
#[tauri::command(async)]
pub(crate) fn disconnect_agent(engine: State<'_, Engine>, switch: State<'_, AgentSwitch>) -> Result<(), Refusal> {
    switch.disconnect(&engine).map_err(|error| error.refusal())
}

#[cfg(test)]
mod tests {
    use commander_core::{Event, ListingState, PanelId, PanelView, Snapshot, TextArg};
    use commander_engine::Engine;
    use commander_store::DataFolder;
    use commander_testing::{FixtureTree, Node};
    use tauri::Manager;
    use tauri::test::{MockRuntime, mock_app};

    use crate::commands::hello;
    use crate::compose::{Mode, Paths, compose, test_host};
    use crate::test_support::GUARD;

    /// A mocked app that manages an engine over a temporary data folder and a fixture home.
    struct Setup {
        app: tauri::App<MockRuntime>,
        /// The temporary folder that holds the data folder `data`.
        data: FixtureTree,
        _disk: FixtureTree,
    }

    fn setup() -> Setup {
        let data = FixtureTree::build(&[]).unwrap();
        // The home folder is below the startup disk's root, as a real one is: its listing starts with `..`.
        let disk = FixtureTree::build(&[Node::Folder("home/projects"), Node::File("home/notes.txt", 3)]).unwrap();
        let paths = Paths {
            data_folder: DataFolder::open(data.root().join("data")).unwrap(),
            home: disk.root().join("home"),
            applications: disk.root().join("Applications"),
        };
        let app = mock_app();
        app.manage(compose(paths, test_host(disk.root()), Mode::DryRun { log: None }).unwrap().engine);
        Setup { app, data, _disk: disk }
    }

    /// A command draft of the program at `program`.
    fn draft(program: &str) -> commander_core::UserCommandDraft {
        commander_core::UserCommandDraft {
            id: None,
            name: "Echo".to_owned(),
            program: program.into(),
            args: Vec::new(),
            folder: commander_core::FolderArg::ActiveFolder,
            output: commander_core::Output::Hidden,
            group: None,
        }
    }

    fn english() -> Vec<String> {
        vec!["en".to_owned()]
    }

    /// The snapshot once both panels have listed the home folder and every event of it was sent: whoever subscribes after
    /// this hears only what comes later. A listing is in the snapshot before its event is sent.
    fn ready_snapshot(setup: &Setup) -> Snapshot {
        let engine = setup.app.state::<Engine>();
        let events = engine.subscribe();
        loop {
            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
                break;
            }
            events.recv_timeout(GUARD).unwrap();
        }
        // Events are sent in the order they were queued: once the barrier arrives, every earlier one has.
        engine.activate_panel(PanelId::Left).unwrap();
        while !matches!(events.recv_timeout(GUARD).unwrap(), Event::ActivePanelChanged { .. }) {}
        engine.snapshot().unwrap()
    }

    mod negative {
        use commander_core::{
            ActionId, AnswerKey, CursorMove, EntryId, KeyChord, KeyCommand, KeyContext, KeymapEdit, OperationId,
            PanelId, QuestionId, SelectRequest, SettingUpdate, SettingValue, UserCommandsEdit, ViewId,
        };

        use super::*;
        use crate::commands::{
            answer_question, cancel_operation, close_view, edit_keymap, edit_user_commands, get_dictionary,
            move_cursor, open_entry, run_action, run_user_command, select, update_setting,
        };

        #[test]
        fn filter_clear_all_without_a_filter_is_ok() {
            use commander_core::{FilterRequest, FilterView};

            use crate::commands::filter;

            let setup = setup();
            ready_snapshot(&setup);

            assert_eq!(filter(setup.app.state::<Engine>(), PanelId::Left, FilterRequest::ClearAll), Ok(()));

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            assert_eq!(snapshot.left.filter, FilterView::default());
        }

        #[test]
        fn quick_search_for_a_name_nothing_holds_says_no() {
            use crate::commands::quick_search;

            let setup = setup();
            ready_snapshot(&setup);

            let found = quick_search(setup.app.state::<Engine>(), PanelId::Left, "no such name anywhere".to_owned());
            assert_eq!(found, Ok(false));
        }

        #[test]
        fn breakdown_into_without_one_is_refused_unknown_line() {
            use commander_core::BreakdownRequest;

            let setup = setup();

            let refusal = crate::commands::breakdown(setup.app.state::<Engine>(), BreakdownRequest::Into { line: 0 })
                .unwrap_err();

            assert_eq!(refusal.code, "unknown-line");
        }

        #[test]
        fn viewer_open_on_the_parent_row_is_refused_nothing_to_view() {
            use commander_core::{EntryKind, EntryView, ViewerRequest};

            let setup = setup();
            let snapshot = ready_snapshot(&setup);
            let is_parent = |entry: &&EntryView| entry.kind == EntryKind::Parent;
            let parent = snapshot.left.rows.entries.iter().find(is_parent).unwrap().id;
            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::To { entry: parent }).unwrap();

            let request = ViewerRequest::Open { panel: PanelId::Left };
            let refusal = crate::commands::viewer(setup.app.state::<Engine>(), request).unwrap_err();

            assert_eq!(refusal.code, "nothing-to-view");
        }

        #[test]
        fn viewer_requests_without_one_are_refused_unknown_viewer() {
            use commander_core::{ViewerId, ViewerMode, ViewerRequest};

            let setup = setup();
            let viewer = ViewerId::new(1);
            for request in [ViewerRequest::Reload { viewer }, ViewerRequest::SetMode { viewer, mode: ViewerMode::Info }]
            {
                let refusal = crate::commands::viewer(setup.app.state::<Engine>(), request).unwrap_err();

                assert_eq!(refusal.code, "unknown-viewer");
            }
        }

        #[test]
        fn act_on_zone_refuses_an_unknown_zone() {
            use commander_core::{ZoneAct, ZoneId};

            use crate::commands::act_on_zone;

            let setup = setup();

            let refusal = act_on_zone(setup.app.state::<Engine>(), ZoneId::new(u32::MAX), ZoneAct::Eject).unwrap_err();

            assert_eq!(refusal.code, "unknown-zone");
        }

        #[test]
        fn cancel_sizing_with_nothing_running_changes_nothing() {
            use crate::commands::cancel_sizing;

            let setup = setup();
            let before = ready_snapshot(&setup);

            cancel_sizing(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let after = hello(setup.app.state::<Engine>(), english()).unwrap();
            // The free space is the disk's, which moves on its own: the rows and the status are what cancelling
            // touches.
            assert_eq!((after.left.rows, after.left.status), (before.left.rows, before.left.status));
        }

        #[test]
        fn a_bad_action_id_is_refused_as_unknown() {
            let setup = setup();

            let refusal = run_action(setup.app.state::<Engine>(), "nodot".to_owned(), PanelId::Left).unwrap_err();

            assert_eq!(refusal.code, "unknown-action");
        }

        #[test]
        fn an_action_no_module_offers_is_refused_as_unknown() {
            let setup = setup();

            let refusal = run_action(setup.app.state::<Engine>(), "x.y".to_owned(), PanelId::Left).unwrap_err();

            assert_eq!(refusal.code, "unknown-action");
        }

        #[test]
        fn a_stale_entry_is_refused() {
            let setup = setup();
            ready_snapshot(&setup);
            let stale = EntryId::new(u32::MAX);

            let opened = open_entry(setup.app.state::<Engine>(), PanelId::Left, stale).unwrap_err();
            let toggled =
                select(setup.app.state::<Engine>(), PanelId::Left, SelectRequest::Toggle { entry: stale }).unwrap_err();
            let moved =
                move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::To { entry: stale }).unwrap_err();

            assert_eq!(opened.code, "unknown-entry");
            assert_eq!(toggled.code, "unknown-entry");
            assert_eq!(moved.code, "unknown-entry");
        }

        #[test]
        fn load_selection_of_a_stale_entry_is_refused() {
            use crate::commands::load_selection;

            let setup = setup();
            ready_snapshot(&setup);

            let refusal =
                load_selection(setup.app.state::<Engine>(), PanelId::Left, EntryId::new(u32::MAX)).unwrap_err();

            assert_eq!(refusal.code, "unknown-entry");
        }

        #[test]
        fn context_menu_refuses_a_stale_entry() {
            use crate::commands::context_menu;

            let setup = setup();
            ready_snapshot(&setup);

            let refusal =
                context_menu(setup.app.state::<Engine>(), PanelId::Left, Some(EntryId::new(u32::MAX))).unwrap_err();

            assert_eq!(refusal.code, "unknown-entry");
        }

        #[test]
        fn favourite_menu_refuses_an_unknown_favourite() {
            use commander_core::FavouriteId;

            use crate::commands::favourite_menu;

            let setup = setup();
            ready_snapshot(&setup);

            let refusal =
                favourite_menu(setup.app.state::<Engine>(), PanelId::Left, FavouriteId::new(9_999)).unwrap_err();

            assert_eq!(refusal.code, "unknown-favourite");
        }

        #[test]
        fn zone_menu_refuses_an_unknown_zone() {
            use commander_core::ZoneId;

            use crate::commands::zone_menu;

            let setup = setup();
            ready_snapshot(&setup);

            let refusal = zone_menu(setup.app.state::<Engine>(), ZoneId::new(9_999)).unwrap_err();

            assert_eq!(refusal.code, "unknown-zone");
        }

        #[test]
        fn update_setting_with_a_wrong_type_is_refused() {
            let setup = setup();
            let update = SettingUpdate { key: "core.ui.theme".to_owned(), value: SettingValue::Toggle(true) };

            let refusal = update_setting(setup.app.state::<Engine>(), update).unwrap_err();

            assert_eq!(refusal.code, "setting");
        }

        #[test]
        fn edit_keymap_refuses_a_taken_chord() {
            let setup = setup();
            let edit = KeymapEdit::Bind {
                context: KeyContext::Panels,
                chord: KeyChord::new("F5", &[]).unwrap(),
                command: KeyCommand::RunAction { action: ActionId::parse("file-operations.make-folder").unwrap() },
            };

            let refusal = edit_keymap(setup.app.state::<Engine>(), edit).unwrap_err();

            assert_eq!(refusal.code, "key-taken");
            assert_eq!(refusal.text.key().as_str(), "core.error.key-taken");
            assert_eq!(refusal.text.args().get("chord"), Some(&TextArg::Text("F5".to_owned())));
        }

        #[test]
        fn run_user_command_refuses_an_unknown_command() {
            use commander_core::UserCommandId;

            let setup = setup();

            let refusal =
                run_user_command(setup.app.state::<Engine>(), UserCommandId::new(9), PanelId::Left).unwrap_err();

            assert_eq!(refusal.code, "unknown-command");
        }

        #[test]
        fn edit_user_commands_refuses_an_invalid_command_under_its_fields() {
            let setup = setup();
            let edit = UserCommandsEdit::SaveCommand { command: draft("not-absolute") };

            let refusal = edit_user_commands(setup.app.state::<Engine>(), edit).unwrap_err();

            assert_eq!(refusal.code, "invalid-fields");
            let fields: Vec<&str> = refusal.fields.iter().map(|problem| problem.field.as_str()).collect();
            assert_eq!(fields, ["program"]);
        }

        #[test]
        fn cancelling_with_nothing_running_is_refused() {
            let setup = setup();

            let refusal = cancel_operation(setup.app.state::<Engine>(), OperationId::new(1)).unwrap_err();

            assert_eq!(refusal.code, "not-running");
        }

        #[test]
        fn answering_no_question_is_refused() {
            let setup = setup();

            let refusal =
                answer_question(setup.app.state::<Engine>(), QuestionId::new(7), AnswerKey::Confirm, false, Vec::new())
                    .unwrap_err();

            assert_eq!(refusal.code, "unknown-question");
            assert_eq!(refusal.text.key().as_str(), "core.error.unknown-question");
            assert_eq!(refusal.text.args().get("question"), Some(&TextArg::Count(7)));
            assert_eq!(refusal.fields.len(), 0);
        }

        #[test]
        fn closing_a_view_never_shown_is_refused() {
            let setup = setup();

            let refusal = close_view(setup.app.state::<Engine>(), ViewId::new(1)).unwrap_err();

            assert_eq!(refusal.code, "unknown-view");
        }

        #[test]
        fn get_dictionary_for_an_unknown_locale_is_refused() {
            let setup = setup();

            let refusal = get_dictionary(setup.app.state::<Engine>(), "xx".to_owned()).unwrap_err();

            assert_eq!(refusal.code, "unknown-locale");
        }
    }

    mod positive {
        use commander_core::{
            ActionId, AnswerKey, BuildMode, CursorMove, EntryKind, FieldAnswer, FieldValue, KeyChord, KeyCommand,
            KeyContext, KeymapEdit, Modifier, PanelId, QuestionId, SelectRequest, SettingUpdate, SettingValue,
            UserCommandId, UserCommandsEdit,
        };
        #[cfg(debug_assertions)]
        use commander_core::{FieldId, Secret};

        use super::*;
        use crate::commands::{
            app_info, edit_keymap, edit_user_commands, get_key_editor, get_settings, get_user_commands, move_cursor,
            open_entry, open_parent, select, show_rows, update_setting,
        };

        /// The four parameters of `answer_question`, read the way Tauri reads the arguments the UI sends.
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct AnswerArguments {
            id: QuestionId,
            answer: AnswerKey,
            for_all: bool,
            values: Vec<FieldAnswer>,
        }

        #[test]
        fn sort_by_publishes_the_sorted_panel() {
            use crate::commands::sort_by;
            use commander_core::{Sort, SortDirection, SortKey};

            let setup = setup();
            ready_snapshot(&setup);
            let events = setup.app.state::<Engine>().subscribe();

            sort_by(setup.app.state::<Engine>(), PanelId::Left, SortKey::Size).unwrap();

            let sorted = Sort { key: SortKey::Size, direction: SortDirection::Descending };
            loop {
                match events.recv_timeout(GUARD).unwrap() {
                    Event::PanelChanged { panel: PanelId::Left, view } if view.sort == sorted => break,
                    _ => {}
                }
            }
        }

        #[test]
        fn toggle_folders_first_saves_the_setting() {
            use crate::commands::toggle_folders_first;
            use commander_core::{FOLDERS_FIRST_SETTING, SettingValue};

            let setup = setup();
            ready_snapshot(&setup);

            toggle_folders_first(setup.app.state::<Engine>()).unwrap();

            let settings = get_settings(setup.app.state::<Engine>()).unwrap();
            let folders_first = settings.settings.iter().find(|setting| setting.key == FOLDERS_FIRST_SETTING).unwrap();
            assert_eq!(folders_first.value, SettingValue::Toggle(false));
        }

        #[test]
        fn toggle_hidden_saves_the_setting() {
            use crate::commands::toggle_hidden;
            use commander_core::{SHOW_HIDDEN_SETTING, SettingValue};

            let setup = setup();
            ready_snapshot(&setup);

            toggle_hidden(setup.app.state::<Engine>()).unwrap();

            let settings = get_settings(setup.app.state::<Engine>()).unwrap();
            let show_hidden = settings.settings.iter().find(|setting| setting.key == SHOW_HIDDEN_SETTING).unwrap();
            assert_eq!(show_hidden.value, SettingValue::Toggle(false));
        }

        #[test]
        fn set_debug_journal_turns_the_journal_on_and_off() {
            use crate::commands::set_debug_journal;

            let setup = setup();
            let checked = || {
                let menu = setup.app.state::<Engine>().snapshot().unwrap().menu;
                menu.menus.iter().flat_map(|menu| menu.items.clone()).find_map(|item| match item {
                    commander_core::MenuItem::Command { command: KeyCommand::ToggleDebugJournal, checked, .. } => {
                        checked
                    }
                    _ => None,
                })
            };
            assert_eq!(checked(), Some(false));

            set_debug_journal(setup.app.state::<Engine>(), true).unwrap();
            assert_eq!(checked(), Some(true));
            assert!(setup.data.root().join("data").join(commander_store::JOURNAL_FOLDER).is_dir());

            set_debug_journal(setup.app.state::<Engine>(), false).unwrap();
            assert_eq!(checked(), Some(false));
        }

        #[test]
        fn breakdown_close_without_one_is_ok() {
            use commander_core::BreakdownRequest;

            let setup = setup();

            crate::commands::breakdown(setup.app.state::<Engine>(), BreakdownRequest::Close).unwrap();
        }

        #[test]
        fn viewer_close_without_one_is_ok() {
            use commander_core::ViewerRequest;

            let setup = setup();

            assert_eq!(crate::commands::viewer(setup.app.state::<Engine>(), ViewerRequest::Close), Ok(()));
        }

        #[test]
        fn find_commands_lists_the_palette() {
            let setup = setup();

            let lines = crate::commands::find_commands(setup.app.state::<Engine>(), String::new()).unwrap();

            assert_eq!(lines[0].command, KeyCommand::OpenSettings);
            assert!(lines.len() > 10);
        }

        #[test]
        fn the_arguments_the_ui_sends_deserialize() {
            let sent = r#"{"id":1,"answer":"keep-both","forAll":true,"values":[
                {"field":"name","value":{"kind":"text","value":"a"}},
                {"field":"password","value":{"kind":"secret","value":"x"}},
                {"field":"open","value":{"kind":"check","value":true}}]}"#;

            let arguments: AnswerArguments = serde_json::from_str(sent).unwrap();

            assert_eq!(arguments.id, QuestionId::new(1));
            assert_eq!(arguments.answer, AnswerKey::KeepBoth);
            assert!(arguments.for_all);
            assert_eq!(arguments.values.len(), 3);
            let (name, password, open) = (&arguments.values[0], &arguments.values[1], &arguments.values[2]);
            assert_eq!(name.value, FieldValue::Text("a".to_owned()));
            assert!(matches!(&password.value, FieldValue::Secret(secret) if secret.expose() == "x"));
            assert_eq!(open.value, FieldValue::Check(true));
        }

        #[test]
        fn get_key_editor_lists_the_rows() {
            let setup = setup();

            let editor = get_key_editor(setup.app.state::<Engine>()).unwrap();

            assert_eq!(editor.preset, "classic");
            let copy = ActionId::parse("file-operations.copy").unwrap();
            let row = editor.rows.iter().find(|row| row.command == KeyCommand::RunAction { action: copy.clone() });
            let chords: Vec<&str> = row.unwrap().chords.iter().map(|view| view.chord.key()).collect();
            assert!(chords.contains(&"F5"));
        }

        #[test]
        fn edit_keymap_binds_a_chord() {
            let setup = setup();
            let chord = KeyChord::new("k", &[Modifier::Control, Modifier::Command]).unwrap();
            let make_folder = KeyCommand::RunAction { action: ActionId::parse("file-operations.make-folder").unwrap() };
            let edit =
                KeymapEdit::Bind { context: KeyContext::Panels, chord: chord.clone(), command: make_folder.clone() };

            edit_keymap(setup.app.state::<Engine>(), edit).unwrap();

            let editor = get_key_editor(setup.app.state::<Engine>()).unwrap();
            let row = editor.rows.iter().find(|row| row.command == make_folder).unwrap();
            assert!(row.changed);
            assert!(row.chords.iter().any(|view| view.chord == chord));
        }

        #[test]
        fn get_user_commands_lists_the_placeholders() {
            let setup = setup();

            let page = get_user_commands(setup.app.state::<Engine>()).unwrap();

            assert_eq!(page.commands, Vec::new());
            assert_eq!(page.placeholders, commander_core::placeholder_views());
        }

        #[test]
        fn edit_user_commands_saves_a_command() {
            let setup = setup();
            let edit = UserCommandsEdit::SaveCommand { command: draft("/bin/echo") };

            edit_user_commands(setup.app.state::<Engine>(), edit).unwrap();

            let page = get_user_commands(setup.app.state::<Engine>()).unwrap();
            assert_eq!(page.commands.len(), 1);
            assert_eq!(page.commands[0].id, UserCommandId::new(1));
            assert_eq!(page.commands[0].name, "Echo");
        }

        #[test]
        fn app_info_carries_the_build_mode() {
            let app = mock_app();
            app.manage(BuildMode::Sandbox { path: "/s".into() });

            let info = app_info(app.state());

            assert_eq!(info.name, "Childhood Commander");
            assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
            assert_eq!(info.build, BuildMode::Sandbox { path: "/s".into() });
        }

        #[test]
        fn hello_answers_the_snapshot_of_the_home_folder() {
            let setup = setup();
            let events = setup.app.state::<Engine>().subscribe();

            let snapshot = loop {
                let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
                if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
                    break snapshot;
                }
                events.recv_timeout(GUARD).unwrap();
            };

            let names =
                |panel: &PanelView| panel.rows.entries.iter().map(|entry| entry.name.clone()).collect::<Vec<_>>();
            assert_eq!(names(&snapshot.left), ["..", "projects", "notes.txt"]);
            assert_eq!(names(&snapshot.right), ["..", "projects", "notes.txt"]);
        }

        #[cfg(debug_assertions)]
        #[test]
        fn the_dictionary_has_core_and_demo_keys() {
            let setup = setup();

            let dictionary = crate::commands::get_dictionary(setup.app.state::<Engine>(), "en".to_owned()).unwrap();

            assert!(dictionary.get("demo.peek.title").is_some());
            assert!(dictionary.text_keys().iter().any(|key| key.starts_with("core.")));
        }

        #[test]
        fn move_cursor_publishes_the_panel() {
            let setup = setup();
            ready_snapshot(&setup);
            let events = setup.app.state::<Engine>().subscribe();

            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::Last).unwrap();

            let event = events.recv_timeout(GUARD).unwrap();
            assert!(matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }), "{event:?}");
        }

        #[test]
        fn open_parent_publishes_the_parent_folder() {
            let setup = setup();
            let snapshot = ready_snapshot(&setup);
            let projects = snapshot.left.rows.entries.iter().find(|entry| entry.name == "projects").unwrap().id;
            let events = setup.app.state::<Engine>().subscribe();
            open_entry(setup.app.state::<Engine>(), PanelId::Left, projects).unwrap();
            // A ready panel is sent again when its zone's free space changes: wait for the folder, not any ready view.
            let inside = loop {
                let event = events.recv_timeout(GUARD).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view.listing == ListingState::Ready
                    && view.folder.segments.last().map(String::as_str) == Some("projects")
                {
                    break view;
                }
            };

            open_parent(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let above = loop {
                let event = events.recv_timeout(GUARD).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view.listing == ListingState::Ready
                    && view.folder.segments != inside.folder.segments
                {
                    break view;
                }
            };
            assert_eq!(above.folder.segments, inside.folder.segments[..inside.folder.segments.len() - 1]);
        }

        #[test]
        fn size_folders_sizes_the_cursors_folder() {
            use commander_core::{SizeScope, SizeView};

            use crate::commands::size_folders;

            let setup = setup();
            let snapshot = ready_snapshot(&setup);
            let projects = snapshot.left.rows.entries.iter().find(|entry| entry.name == "projects").unwrap().id;
            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::To { entry: projects }).unwrap();
            let events = setup.app.state::<Engine>().subscribe();

            size_folders(setup.app.state::<Engine>(), PanelId::Left, SizeScope::Selection).unwrap();

            loop {
                let event = events.recv_timeout(GUARD).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view
                        .rows
                        .entries
                        .iter()
                        .any(|entry| entry.name == "projects" && matches!(entry.size, SizeView::Counted { .. }))
                {
                    break;
                }
            }
        }

        #[test]
        fn count_entries_says_the_tally() {
            use commander_core::{ByteSize, TextArg};

            use crate::commands::count_entries;

            let setup = setup();
            let snapshot = ready_snapshot(&setup);
            let notes = snapshot.left.rows.entries.iter().find(|entry| entry.name == "notes.txt").unwrap().id;
            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::To { entry: notes }).unwrap();

            let events = setup.app.state::<Engine>().subscribe();

            count_entries(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let status = loop {
                let event = events.recv_timeout(GUARD).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view.status.key().as_str() == "core.panel.counted"
                {
                    break view.status;
                }
            };
            assert_eq!(status.args().get("files"), Some(&TextArg::Count(1)));
            assert_eq!(status.args().get("size"), Some(&TextArg::Size(ByteSize::new(3))));
        }

        #[test]
        fn select_all_selects_every_entry() {
            let setup = setup();
            let before = ready_snapshot(&setup);

            select(setup.app.state::<Engine>(), PanelId::Left, SelectRequest::All).unwrap();

            let after = hello(setup.app.state::<Engine>(), english()).unwrap();
            let without_parent =
                before.left.rows.entries.iter().filter(|entry| entry.kind != EntryKind::Parent).count();
            assert_eq!(after.left.selected as usize, without_parent);
        }

        #[test]
        fn show_rows_publishes_the_panel() {
            let setup = setup();
            ready_snapshot(&setup);
            let events = setup.app.state::<Engine>().subscribe();

            show_rows(setup.app.state::<Engine>(), PanelId::Left, 1, 1).unwrap();

            // A panel event of an earlier change may still be on its way: wait for the one that shows the new window.
            let shown = loop {
                let event = events.recv_timeout(GUARD).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view.rows.first == 1
                {
                    break view;
                }
            };
            assert_eq!(shown.rows.entries.len(), 1);
        }

        #[test]
        fn select_by_mask_asks_the_mask_question() {
            use commander_core::{FieldId, MASK_FIELD, MASK_FOLDERS_FIELD, MaskMode};

            use crate::commands::select_by_mask;

            let setup = setup();
            ready_snapshot(&setup);

            select_by_mask(setup.app.state::<Engine>(), PanelId::Left, MaskMode::Add).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            let fields: Vec<&FieldId> = question.fields.iter().map(|field| &field.id).collect();
            let (mask, folders) = (FieldId::new(MASK_FIELD).unwrap(), FieldId::new(MASK_FOLDERS_FIELD).unwrap());
            assert_eq!(fields, [&mask, &folders]);
        }

        #[test]
        fn filter_by_mask_asks_the_dialog() {
            use commander_core::{MASK_FIELD, QUESTION_FILTER_BY_MASK_TITLE, core_text};

            use crate::commands::filter_by_mask;

            let setup = setup();
            ready_snapshot(&setup);

            filter_by_mask(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            let fields: Vec<&str> = question.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(fields, [MASK_FIELD]);
            assert_eq!(question.title, core_text(QUESTION_FILTER_BY_MASK_TITLE));
        }

        #[test]
        fn save_selection_asks_the_save_form() {
            use crate::commands::save_selection;

            let setup = setup();
            ready_snapshot(&setup);
            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::Last).unwrap();

            save_selection(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            let fields: Vec<&str> = question.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(fields, ["file", "form"]);
        }

        #[test]
        fn compare_panels_asks_the_compare_form() {
            use crate::commands::compare_panels;

            let setup = setup();
            ready_snapshot(&setup);

            compare_panels(setup.app.state::<Engine>()).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            let fields: Vec<&str> = question.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(fields, ["differ", "folders", "ignore-case"]);
        }

        #[test]
        fn ask_quit_shows_the_quit_question() {
            use commander_core::quit_question;

            use crate::commands::ask_quit;

            let setup = setup();
            ready_snapshot(&setup);

            ask_quit(setup.app.state::<Engine>()).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            assert_eq!(question, quit_question().view(question.id));
        }

        #[test]
        fn context_menu_answers_the_items_of_the_cursor_entry() {
            use commander_core::{EntryKind, KeyCommand, MenuItem};

            use crate::commands::context_menu;

            let setup = setup();
            let snapshot = ready_snapshot(&setup);
            let file = snapshot.left.rows.entries.iter().find(|entry| entry.kind == EntryKind::File).unwrap();

            let items = context_menu(setup.app.state::<Engine>(), PanelId::Left, Some(file.id)).unwrap();

            assert!(matches!(items.first(), Some(MenuItem::Command { command: KeyCommand::Open, .. })), "{items:?}");
        }

        #[test]
        fn update_setting_changes_the_locale() {
            let setup = setup();
            let update = SettingUpdate { key: "core.ui.locale".to_owned(), value: SettingValue::Text("en".to_owned()) };

            update_setting(setup.app.state::<Engine>(), update).unwrap();

            let settings = get_settings(setup.app.state::<Engine>()).unwrap();
            let locale = settings.settings.iter().find(|setting| setting.key == "core.ui.locale").unwrap();
            assert_eq!(locale.value, SettingValue::Text("en".to_owned()));
            let theme = settings.settings.iter().find(|setting| setting.key == "core.ui.theme").unwrap();
            assert_eq!(theme.value, SettingValue::Text("modern".to_owned()));
        }

        #[cfg(debug_assertions)]
        #[test]
        fn run_action_shows_the_demo_view() {
            use std::sync::mpsc::channel;

            use tauri::ipc::{Channel, InvokeResponseBody};

            use crate::commands::run_action;
            use crate::events::EventForwarder;

            let setup = setup();
            ready_snapshot(&setup);
            let forwarder =
                EventForwarder::start(setup.app.state::<Engine>().subscribe(), Box::new(|| {}), Box::new(|_| {}))
                    .unwrap();
            let (received, seen) = channel();
            forwarder.replace(Channel::new(move |body| {
                if let InvokeResponseBody::Json(json) = body {
                    let _ = received.send(json);
                }
                Ok(())
            }));

            // The cursor starts on the parent row, which no action applies to.
            move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::Next).unwrap();
            run_action(setup.app.state::<Engine>(), "demo.peek".to_owned(), PanelId::Left).unwrap();

            let shown = loop {
                let json = seen.recv_timeout(GUARD).unwrap();
                if json.contains("module-shows") {
                    break json;
                }
            };
            assert!(shown.contains("demo.peek.title"), "{shown}");
        }

        #[cfg(debug_assertions)]
        #[test]
        fn answer_question_reaches_the_engine() {
            use std::sync::mpsc::channel;

            use tauri::ipc::{Channel, InvokeResponseBody};

            use crate::commands::{answer_question, run_action};
            use crate::events::EventForwarder;

            let setup = setup();
            ready_snapshot(&setup);
            let forwarder =
                EventForwarder::start(setup.app.state::<Engine>().subscribe(), Box::new(|| {}), Box::new(|_| {}))
                    .unwrap();
            let (received, seen) = channel();
            forwarder.replace(Channel::new(move |body| {
                if let InvokeResponseBody::Json(json) = body {
                    let _ = received.send(json);
                }
                Ok(())
            }));
            let next_event = |kind: &str| -> serde_json::Value {
                loop {
                    let json = seen.recv_timeout(GUARD).unwrap();
                    let event: serde_json::Value = serde_json::from_str(&json).unwrap();
                    if event["type"] == kind {
                        return event;
                    }
                }
            };

            run_action(setup.app.state::<Engine>(), "demo.ask".to_owned(), PanelId::Left).unwrap();
            let asked = next_event("question-asked");
            let id: QuestionId = serde_json::from_value(asked["question"]["id"].clone()).unwrap();
            let value = |field: &str, value| FieldAnswer { field: FieldId::new(field).unwrap(), value };
            let values = vec![
                value("name", FieldValue::Text("albums".to_owned())),
                value("kind", FieldValue::Choice("file".to_owned())),
                value("password", FieldValue::Secret(Secret::new("canary-1f3e".to_owned()))),
                value("open", FieldValue::Check(true)),
            ];

            answer_question(setup.app.state::<Engine>(), id, AnswerKey::Confirm, false, values).unwrap();

            next_event("question-closed");
            let shown = next_event("module-shows").to_string();
            for key in [
                "demo.ask.result.name",
                "demo.ask.result.kind.file",
                "demo.ask.result.password.given",
                "demo.ask.result.open.on",
            ] {
                assert!(shown.contains(key), "{key} in {shown}");
            }
            assert!(!shown.contains("canary-1f3e"), "{shown}");
        }
    }
}
