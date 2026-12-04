//! What the app says about itself.

use serde::Serialize;
use ts_rs::TS;

/// The app's answer to "which build is this".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct AppInfo {
    /// The product's name, as the window shows it.
    pub name: String,
    /// The version of the workspace the app was built from.
    pub version: String,
}

impl AppInfo {
    /// An `AppInfo` with the given name and version.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self { name: name.into(), version: version.into() }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use crate::AppInfo;

        #[test]
        fn serializes_its_name_and_version() {
            let info = AppInfo::new("Childhood Commander", "1.2.3");

            let json = serde_json::to_string(&info).unwrap();

            assert_eq!(json, r#"{"name":"Childhood Commander","version":"1.2.3"}"#);
        }
    }
}
