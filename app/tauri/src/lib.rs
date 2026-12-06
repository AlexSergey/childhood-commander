//! The Tauri 2 shell of Childhood Commander: the composition root and thin commands over the core.

#![forbid(unsafe_code)]

mod adapters;
mod commands;
mod compose;
mod events;

use std::path::PathBuf;

use commander_engine::Engine;
use commander_store::DataFolder;
use tauri::{Manager, RunEvent};

use crate::compose::{ComposeError, Paths};
use crate::events::EventForwarder;

/// Opens the app's data folder at `path`; a path that is a file, a link or relative is refused.
pub fn open_data_folder(path: PathBuf) -> Result<DataFolder, ComposeError> {
    Ok(DataFolder::open(path)?)
}

/// Builds the engine and the event forwarder and hands both to Tauri as state.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_folder = open_data_folder(app.path().app_data_dir()?)?;
    #[expect(clippy::disallowed_methods, reason = "the one lookup of the home folder (deletion-safety.md)")]
    let home = app.path().home_dir()?;
    let engine = compose::engine(Paths::macos(data_folder, home))?;
    let forwarder = EventForwarder::start(engine.subscribe()).map_err(ComposeError::from)?;
    app.manage(engine);
    app.manage(forwarder);
    Ok(())
}

/// Builds and runs the app until its window is closed.
pub fn run() -> Result<(), tauri::Error> {
    let app = tauri::Builder::default()
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::subscribe,
            commands::hello,
            commands::get_dictionary,
            commands::get_settings,
            commands::update_setting,
            commands::open_zone,
            commands::open_entry,
            commands::open_parent,
            commands::open_ancestor,
            commands::move_cursor,
            commands::show_rows,
            commands::toggle_select,
            commands::activate_panel,
            commands::run_action,
            commands::close_view,
            commands::cancel_operation
        ])
        .build(tauri::generate_context!())?;
    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event
            && let Some(engine) = handle.try_state::<Engine>()
        {
            engine.shutdown();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    mod negative {
        use crate::compose::ComposeError;
        use crate::open_data_folder;

        #[test]
        fn a_data_folder_that_is_a_file_is_refused() {
            let tree = commander_testing::FixtureTree::build(&[commander_testing::Node::File("data", 1)]).unwrap();

            let result = open_data_folder(tree.root().join("data"));

            assert!(matches!(result, Err(ComposeError::DataFolder(_))));
        }
    }
}
