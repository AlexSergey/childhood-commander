//! The commands the UI calls. Each is thin: it asks the core and returns its answer.

#![expect(clippy::needless_pass_by_value, reason = "Tauri passes state and inputs by value")]

use commander_core::{
    ActionId, AnswerKey, AppInfo, BuildMode, CommandError, CursorMove, Dictionary, EntryId, Event, FieldAnswer,
    MaskMode, OperationId, PanelId, QuestionId, Refusal, SettingUpdate, SettingsView, Snapshot, ViewId, ZoneId,
};
use commander_engine::Engine;
use tauri::State;
use tauri::ipc::Channel;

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

/// Selects or unselects `entry` of `panel`.
#[tauri::command(async)]
pub(crate) fn toggle_select(engine: State<'_, Engine>, panel: PanelId, entry: EntryId) -> Result<(), Refusal> {
    engine.toggle_select(panel, entry).map_err(|error| error.refusal())
}

/// Asks for a mask and selects, or unselects, what it matches in `panel`.
#[tauri::command(async)]
pub(crate) fn select_by_mask(engine: State<'_, Engine>, panel: PanelId, mode: MaskMode) -> Result<(), Refusal> {
    engine.select_by_mask(panel, mode).map_err(|error| error.refusal())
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use commander_core::{Event, ListingState, PanelView, Snapshot, TextArg};
    use commander_engine::Engine;
    use commander_store::DataFolder;
    use commander_testing::{FixtureTree, Node};
    use tauri::Manager;
    use tauri::test::{MockRuntime, mock_app};

    use crate::commands::hello;
    use crate::compose::{Mode, Paths, compose, test_host};

    /// A mocked app that manages an engine over a temporary data folder and a fixture home.
    struct Setup {
        app: tauri::App<MockRuntime>,
        _data: FixtureTree,
        _disk: FixtureTree,
    }

    fn setup() -> Setup {
        let data = FixtureTree::build(&[]).unwrap();
        // The home folder is below the startup disk's root, as a real one is: its listing starts with `..`.
        let disk = FixtureTree::build(&[
            Node::Folder("Volumes"),
            Node::Folder("home/projects"),
            Node::File("home/notes.txt", 3),
        ])
        .unwrap();
        let paths = Paths {
            data_folder: DataFolder::open(data.root().join("data")).unwrap(),
            home: disk.root().join("home"),
            volumes: disk.root().join("Volumes"),
            startup_root: disk.root().to_path_buf(),
        };
        let app = mock_app();
        app.manage(compose(paths, test_host(), Mode::DryRun { log: None }).unwrap().engine);
        Setup { app, _data: data, _disk: disk }
    }

    fn english() -> Vec<String> {
        vec!["en".to_owned()]
    }

    /// The snapshot once both panels have listed the home folder.
    fn ready_snapshot(setup: &Setup) -> Snapshot {
        let events = setup.app.state::<Engine>().subscribe();
        loop {
            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
                return snapshot;
            }
            events.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }

    mod negative {
        use commander_core::{
            AnswerKey, CursorMove, EntryId, OperationId, PanelId, QuestionId, SettingUpdate, SettingValue, ViewId,
        };

        use super::*;
        use crate::commands::{
            answer_question, cancel_operation, close_view, get_dictionary, move_cursor, open_entry, run_action,
            toggle_select, update_setting,
        };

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
            let toggled = toggle_select(setup.app.state::<Engine>(), PanelId::Left, stale).unwrap_err();
            let moved =
                move_cursor(setup.app.state::<Engine>(), PanelId::Left, CursorMove::To { entry: stale }).unwrap_err();

            assert_eq!(opened.code, "unknown-entry");
            assert_eq!(toggled.code, "unknown-entry");
            assert_eq!(moved.code, "unknown-entry");
        }

        #[test]
        fn update_setting_with_a_wrong_type_is_refused() {
            let setup = setup();
            let update = SettingUpdate { key: "core.ui.theme".to_owned(), value: SettingValue::Toggle(true) };

            let refusal = update_setting(setup.app.state::<Engine>(), update).unwrap_err();

            assert_eq!(refusal.code, "setting");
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
            AnswerKey, BuildMode, CursorMove, FieldAnswer, FieldValue, PanelId, QuestionId, SettingUpdate, SettingValue,
        };
        #[cfg(debug_assertions)]
        use commander_core::{FieldId, Secret};

        use super::*;
        use crate::commands::{
            app_info, get_settings, move_cursor, open_entry, open_parent, show_rows, update_setting,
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
                events.recv_timeout(Duration::from_secs(5)).unwrap();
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

            let event = events.recv_timeout(Duration::from_secs(5)).unwrap();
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
                let event = events.recv_timeout(Duration::from_secs(5)).unwrap();
                if let Event::PanelChanged { panel: PanelId::Left, view } = event
                    && view.listing == ListingState::Ready
                    && view.folder.segments.last().map(String::as_str) == Some("projects")
                {
                    break view;
                }
            };

            open_parent(setup.app.state::<Engine>(), PanelId::Left).unwrap();

            let above = loop {
                let event = events.recv_timeout(Duration::from_secs(5)).unwrap();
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
        fn show_rows_publishes_the_panel() {
            let setup = setup();
            ready_snapshot(&setup);
            let events = setup.app.state::<Engine>().subscribe();

            show_rows(setup.app.state::<Engine>(), PanelId::Left, 1, 1).unwrap();

            // A panel event of an earlier change may still be on its way: wait for the one that shows the new window.
            let shown = loop {
                let event = events.recv_timeout(Duration::from_secs(5)).unwrap();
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
            use commander_core::{FieldId, MASK_FIELD, MaskMode};

            use crate::commands::select_by_mask;

            let setup = setup();
            ready_snapshot(&setup);

            select_by_mask(setup.app.state::<Engine>(), PanelId::Left, MaskMode::Add).unwrap();

            let snapshot = hello(setup.app.state::<Engine>(), english()).unwrap();
            let question = snapshot.question.unwrap();
            let fields: Vec<&FieldId> = question.fields.iter().map(|field| &field.id).collect();
            assert_eq!(fields, [&FieldId::new(MASK_FIELD).unwrap()]);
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
            let forwarder = EventForwarder::start(setup.app.state::<Engine>().subscribe()).unwrap();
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
                let json = seen.recv_timeout(Duration::from_secs(5)).unwrap();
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
            let forwarder = EventForwarder::start(setup.app.state::<Engine>().subscribe()).unwrap();
            let (received, seen) = channel();
            forwarder.replace(Channel::new(move |body| {
                if let InvokeResponseBody::Json(json) = body {
                    let _ = received.send(json);
                }
                Ok(())
            }));
            let next_event = |kind: &str| -> serde_json::Value {
                loop {
                    let json = seen.recv_timeout(Duration::from_secs(5)).unwrap();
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
