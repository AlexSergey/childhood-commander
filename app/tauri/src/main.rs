#![forbid(unsafe_code)]

fn main() -> Result<(), tauri::Error> {
    commander_app::run()
}
