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
    "open_entry",
    "open_parent",
    "open_ancestor",
    "move_cursor",
    "show_rows",
    "toggle_select",
    "select_by_mask",
    "activate_panel",
    "run_action",
    "close_view",
    "cancel_operation",
    "answer_question",
];

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
