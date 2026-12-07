//! How this build reaches the disk: the build, the choice made once at the start, and the identity check.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::compose::ComposeError;

/// Which build this is: a debug build reads the sandbox variable and may not run as the released app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Build {
    /// A development build.
    Debug,
    /// The released app.
    Release,
}

impl Build {
    /// This binary's build, by `cfg!(debug_assertions)`.
    pub(crate) const CURRENT: Build = if cfg!(debug_assertions) { Build::Debug } else { Build::Release };
}

/// How the app reaches the disk, chosen once at the start.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The real disk.
    Release,
    /// Every operation checked and logged, nothing done.
    DryRun,
    /// Every operation strictly inside the sandbox at this path.
    Sandbox(PathBuf),
}

/// The released app's bundle identifier; a development build runs as `<RELEASE_IDENTIFIER>.dev`.
pub(crate) const RELEASE_IDENTIFIER: &str = "io.github.alexsergey.childhood-commander";
/// Read only by a debug build, so it exists only there (a release build would warn of an unused constant).
#[cfg(debug_assertions)]
pub(crate) const SANDBOX_VARIABLE: &str = "COMMANDER_SANDBOX";

/// The variable is read only by a debug build; a release build ignores it whatever it holds.
/// Release → `Release`; Debug and `None` or an empty value → `DryRun`; Debug and a value → `Sandbox(value)`.
pub(crate) fn choose(build: Build, sandbox: Option<OsString>) -> Choice {
    match (build, sandbox) {
        (Build::Release, _) => Choice::Release,
        (Build::Debug, Some(path)) if !path.is_empty() => Choice::Sandbox(PathBuf::from(path)),
        (Build::Debug, _) => Choice::DryRun,
    }
}

/// A debug build under the release identifier refuses to start: `Err(ComposeError::ReleaseIdentity)`.
pub(crate) fn check_identity(build: Build, identifier: &str) -> Result<(), ComposeError> {
    if build == Build::Debug && identifier == RELEASE_IDENTIFIER { Err(ComposeError::ReleaseIdentity) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::ffi::OsString;

        use crate::compose::ComposeError;
        use crate::mode::{Build, Choice, RELEASE_IDENTIFIER, check_identity, choose};

        #[test]
        fn a_release_build_ignores_the_sandbox_variable() {
            assert_eq!(choose(Build::Release, Some(OsString::from("/tmp/s"))), Choice::Release);
        }

        #[test]
        fn an_empty_variable_is_a_dry_run() {
            assert_eq!(choose(Build::Debug, Some(OsString::new())), Choice::DryRun);
        }

        #[test]
        fn a_debug_build_under_the_release_identifier_is_refused() {
            let result = check_identity(Build::Debug, RELEASE_IDENTIFIER);

            assert!(matches!(result, Err(ComposeError::ReleaseIdentity)));
            assert!(result.unwrap_err().to_string().contains("npm run dev"));
        }

        #[test]
        fn a_debug_build_under_the_configured_identifier_is_refused() {
            let configured = super::configured_identifier();

            assert!(matches!(check_identity(Build::Debug, configured), Err(ComposeError::ReleaseIdentity)));
        }
    }

    mod positive {
        use std::ffi::OsString;
        use std::path::PathBuf;

        use crate::mode::{Build, Choice, RELEASE_IDENTIFIER, check_identity, choose};

        #[test]
        fn a_debug_build_without_the_variable_is_a_dry_run() {
            assert_eq!(choose(Build::Debug, None), Choice::DryRun);
        }

        #[test]
        fn a_debug_build_with_the_variable_is_a_sandbox() {
            assert_eq!(choose(Build::Debug, Some(OsString::from("/tmp/s"))), Choice::Sandbox(PathBuf::from("/tmp/s")));
        }

        #[test]
        fn the_development_identifier_is_accepted() {
            assert!(check_identity(Build::Debug, &format!("{RELEASE_IDENTIFIER}.dev")).is_ok());
        }

        #[test]
        fn a_release_build_under_the_release_identifier_is_accepted() {
            assert!(check_identity(Build::Release, RELEASE_IDENTIFIER).is_ok());
        }

        #[test]
        fn the_release_identifier_is_the_one_in_the_tauri_config() {
            assert_eq!(super::configured_identifier(), RELEASE_IDENTIFIER);
        }
    }

    /// The `"identifier"` of `tauri.conf.json`, the config a release build is bundled with.
    fn configured_identifier() -> &'static str {
        let config = include_str!("../tauri.conf.json");
        let (_, rest) = config.split_once("\"identifier\": \"").expect("the config names an identifier");
        rest.split_once('"').expect("the identifier is closed").0
    }
}
