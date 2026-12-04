//! The Tauri 2 shell of Childhood Commander: the composition root and thin commands over the core.

#![forbid(unsafe_code)]

mod commands;

/// Builds and runs the app until its window is closed.
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::app_info])
        .run(tauri::generate_context!())
}
