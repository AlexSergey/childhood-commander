//! The commands the UI calls. Each is thin: it asks the core and returns its answer.

use commander_core::AppInfo;

/// The product's name, as the window and the About screen show it.
const PRODUCT_NAME: &str = "Childhood Commander";

/// The app's name and the version of the workspace it was built from.
#[tauri::command]
pub(crate) fn app_info() -> AppInfo {
    AppInfo::new(PRODUCT_NAME, env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    mod positive {
        use crate::commands::app_info;

        #[test]
        fn answers_with_the_product_name_and_the_workspace_version() {
            let info = app_info();

            assert_eq!(info.name, "Childhood Commander");
            assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        }
    }
}
