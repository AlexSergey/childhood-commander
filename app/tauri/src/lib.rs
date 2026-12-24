//! The Tauri 2 shell of Childhood Commander: the composition root and thin commands over the core.

#![forbid(unsafe_code)]

mod commands;
mod compose;
mod control;
mod desktop;
mod events;
mod links;
mod menu;
mod mode;
#[cfg(test)]
mod test_support;
mod view_channel;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use commander_control::place::SOCKET_FOLDER;
use commander_core::Event;
use commander_engine::Engine;
use commander_macos::MacDisks;
use commander_mtp::PhoneZones;
use tauri::{Manager, WindowEvent};

pub use crate::compose::{ComposeError, Composition, Host, HostDisks, Mode, Paths, Usb, compose, module_ids};
use crate::compose::{Places, compose_choice, shut_down, tells_the_end};
use crate::control::AgentSwitch;
use crate::events::EventForwarder;
use crate::menu::MenuState;
use crate::mode::{Build, check_identity, choose};

/// Checks the identity, chooses the mode once, composes it and hands the build's mode, the engine, the event
/// forwarder, the native bar's state and the agent's switch (off, its socket's folder in the temporary folder, read
/// here once) to Tauri; a chosen menu item is forwarded as `MenuActivated`. A refused start returns its error: Tauri
/// stops and `main` tells it on stderr.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    check_identity(Build::CURRENT, &app.config().identifier)?;
    let choice = choose(Build::CURRENT, sandbox_variable());
    #[expect(clippy::disallowed_methods, reason = "the one lookup of the home folder (deletion-safety.md)")]
    let home = app.path().home_dir()?;
    let places = Places { data_folder: app.path().app_data_dir()?, home, dev_runs: dev_runs_folder() };
    let composition = compose_choice(choice, places, Host::system(app.handle()).map_err(ComposeError::Disks)?)?;
    app.manage(view_channel::channel_of(app.handle()));
    // The run loop tells the end, which shuts the engine down, as for any quit (`tells_the_end`).
    let handle = app.handle().clone();
    let hearing = app.handle().clone();
    let forwarder = EventForwarder::start(
        composition.engine.subscribe(),
        Box::new(move || handle.exit(0)),
        Box::new(move |event| view_channel::hear(&hearing, event)),
    )
    .map_err(ComposeError::from)?;
    app.manage(composition.build);
    app.manage(composition.engine);
    app.manage(composition.phones);
    app.manage(composition.disks);
    app.manage(forwarder);
    app.manage(MenuState::default());
    app.manage(AgentSwitch::new(std::env::temp_dir().join(SOCKET_FOLDER), composition.agent_place));
    // A chosen item of the native bar goes up the events' channel; a system item never reaches here.
    app.on_menu_event(|handle, event| {
        if let Some(forwarder) = handle.try_state::<EventForwarder>() {
            forwarder.send(Event::MenuActivated { item: event.id().0.clone() });
        }
        menu::restore_check(handle, event.id().0.clone());
    });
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
    let app = view_channel::register(tauri::Builder::default())
        .plugin(links::links())
        .setup(setup)
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(true) = event
                && let Some(engine) = window.try_state::<Engine>()
            {
                engine.app_activated();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::subscribe,
            commands::hello,
            commands::get_dictionary,
            commands::get_settings,
            commands::update_setting,
            commands::open_zone,
            commands::act_on_zone,
            commands::open_entry,
            commands::open_parent,
            commands::open_ancestor,
            commands::go_back,
            commands::go_forward,
            commands::open_place,
            commands::clear_history,
            commands::open_in_other,
            commands::swap_panels,
            commands::mirror_panel,
            commands::toggle_linked,
            commands::go_to_folder,
            commands::complete_folder,
            commands::picker,
            commands::open_favourite,
            commands::edit_favourites,
            commands::favourite_menu,
            commands::move_cursor,
            commands::show_rows,
            commands::select,
            commands::select_by_mask,
            commands::size_folders,
            commands::cancel_sizing,
            commands::sort_by,
            commands::toggle_folders_first,
            commands::toggle_hidden,
            commands::filter,
            commands::filter_by_mask,
            commands::quick_search,
            commands::count_entries,
            commands::compare_panels,
            commands::load_selection,
            commands::save_selection,
            commands::ask_quit,
            commands::activate_panel,
            commands::run_action,
            commands::close_view,
            commands::cancel_operation,
            commands::answer_question,
            commands::get_key_editor,
            commands::edit_keymap,
            menu::set_menu,
            menu::popup_menu,
            commands::context_menu,
            commands::zone_menu,
            commands::get_user_commands,
            commands::edit_user_commands,
            commands::run_user_command,
            commands::find_commands,
            commands::breakdown,
            commands::viewer,
            commands::read_viewer_text,
            commands::set_agent_control,
            commands::disconnect_agent,
            commands::set_debug_journal
        ])
        .build(tauri::generate_context!())?;
    app.run(|handle, event| {
        if tells_the_end(&event)
            && let (Some(engine), Some(phones)) = (handle.try_state::<Engine>(), handle.try_state::<Arc<PhoneZones>>())
        {
            if let Some(switch) = handle.try_state::<AgentSwitch>() {
                switch.quit(&engine);
            }
            let disks = handle.try_state::<Option<Arc<MacDisks>>>();
            shut_down(&engine, &phones, disks.as_ref().and_then(|disks| disks.as_deref()));
        }
    });
    Ok(())
}
