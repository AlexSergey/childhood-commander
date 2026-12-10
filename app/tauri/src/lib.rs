//! The Tauri 2 shell of Childhood Commander: the composition root and thin commands over the core.

#![forbid(unsafe_code)]

mod commands;
mod compose;
mod events;
mod mode;

use std::ffi::OsString;
use std::path::PathBuf;

use commander_engine::Engine;
use tauri::{Manager, RunEvent};

pub use crate::compose::{ComposeError, Composition, Host, Mode, Paths, compose, module_ids};
use crate::compose::{Places, compose_choice};
use crate::events::EventForwarder;
use crate::mode::{Build, check_identity, choose};

/// Checks the identity, chooses the mode once, composes it and hands the build's mode, the engine and the event
/// forwarder to Tauri as state. A refused start returns its error: Tauri stops and `main` tells it on stderr.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    check_identity(Build::CURRENT, &app.config().identifier)?;
    let choice = choose(Build::CURRENT, sandbox_variable());
    #[expect(clippy::disallowed_methods, reason = "the one lookup of the home folder (deletion-safety.md)")]
    let home = app.path().home_dir()?;
    let places = Places::macos(app.path().app_data_dir()?, home, dev_runs_folder());
    let composition = compose_choice(choice, places, Host::system())?;
    let forwarder = EventForwarder::start(composition.engine.subscribe()).map_err(ComposeError::from)?;
    app.manage(composition.build);
    app.manage(composition.engine);
    app.manage(forwarder);
    Ok(())
}

/// The sandbox named at the start; only a debug build reads it.
#[cfg(debug_assertions)]
fn sandbox_variable() -> Option<OsString> {
    std::env::var_os(mode::SANDBOX_VARIABLE)
}

/// A release build never reads the sandbox variable.
#[cfg(not(debug_assertions))]
fn sandbox_variable() -> Option<OsString> {
    None
}

/// `<repository>/NO_COMMIT/dev-runs`: two folders above `CARGO_MANIFEST_DIR` (`app/tauri`), made canonical because
/// the run's log refuses a link anywhere above its folder. A repository that cannot be found is told on stderr and
/// leaves the dry run without a log.
#[cfg(debug_assertions)]
fn dev_runs_folder() -> Option<PathBuf> {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(repository) = manifest.ancestors().nth(2) else {
        compose::tell_no_log(&"the repository is not found");
        return None;
    };
    match std::fs::canonicalize(repository) {
        Ok(repository) => Some(repository.join("NO_COMMIT").join("dev-runs")),
        Err(error) => {
            compose::tell_no_log(&format_args!("the repository is not found: {error}"));
            None
        }
    }
}

/// A release build writes no dry run's log, and never carries the build machine's paths.
#[cfg(not(debug_assertions))]
fn dev_runs_folder() -> Option<PathBuf> {
    None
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
            commands::select_by_mask,
            commands::activate_panel,
            commands::run_action,
            commands::close_view,
            commands::cancel_operation,
            commands::answer_question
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
