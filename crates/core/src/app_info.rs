//! What the app says about itself.

use serde::Serialize;
use ts_rs::TS;

/// How this build reaches the disk, as the window's banner says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BuildMode {
    /// A release build: the real disk.
    Release,
    /// A development build outside a sandbox: every operation is checked and logged, nothing is done.
    DryRun,
    /// A development build inside the sandbox at `path`.
    Sandbox {
        /// The sandbox's canonical folder.
        path: String,
    },
}

/// The app's answer to "which build is this".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct AppInfo {
    /// The product's name, as the window shows it.
    pub name: String,
    /// The version of the workspace the app was built from.
    pub version: String,
    /// How this build reaches the disk.
    pub build: BuildMode,
}

impl AppInfo {
    /// An `AppInfo` with the given name, version and build.
    pub fn new(name: impl Into<String>, version: impl Into<String>, build: BuildMode) -> Self {
        Self { name: name.into(), version: version.into(), build }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use crate::{AppInfo, BuildMode};

        #[test]
        fn serializes_its_name_and_version() {
            let info = AppInfo::new("Childhood Commander", "1.2.3", BuildMode::Release);

            let json = serde_json::to_string(&info).unwrap();

            assert_eq!(json, r#"{"name":"Childhood Commander","version":"1.2.3","build":{"kind":"release"}}"#);
        }

        #[test]
        fn serializes_each_build_mode_by_its_kind() {
            let modes = [BuildMode::Release, BuildMode::DryRun, BuildMode::Sandbox { path: "/s".to_owned() }];

            let json: Vec<String> = modes.iter().map(|mode| serde_json::to_string(mode).unwrap()).collect();

            assert_eq!(json, [r#"{"kind":"release"}"#, r#"{"kind":"dry-run"}"#, r#"{"kind":"sandbox","path":"/s"}"#]);
        }
    }
}
