//! The app manifest allowlists exactly the app's own commands; `capabilities/default.json` grants each one.

/// Every command in `tauri::generate_handler!` (`src/lib.rs`), in the same order.
const COMMANDS: &[&str] = &[
    "app_info",
    "subscribe",
    "hello",
    "get_dictionary",
    "get_settings",
    "update_setting",
    "open_zone",
    "act_on_zone",
    "open_entry",
    "open_parent",
    "open_ancestor",
    "move_cursor",
    "show_rows",
    "select",
    "select_by_mask",
    "size_folders",
    "cancel_sizing",
    "sort_by",
    "toggle_folders_first",
    "count_entries",
    "compare_panels",
    "load_selection",
    "save_selection",
    "ask_quit",
    "activate_panel",
    "run_action",
    "close_view",
    "cancel_operation",
    "answer_question",
    "get_key_editor",
    "edit_keymap",
    "set_menu",
    "popup_menu",
    "context_menu",
    "zone_menu",
    "get_user_commands",
    "edit_user_commands",
    "run_user_command",
    "find_commands",
    "breakdown",
    "set_agent_control",
    "disconnect_agent",
    "set_debug_journal",
];

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
