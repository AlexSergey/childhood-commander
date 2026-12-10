//! The ports a user command's run needs: the program itself and the file listing the selection.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::settings::StoreError;
use crate::text::{Text, TextArg};
use crate::texts::{PROGRAM_FAILED_IO, PROGRAM_FAILED_NOT_EXECUTABLE, PROGRAM_FAILED_NOT_FOUND, core_text};
use crate::user_command::Invocation;

/// How much of each stream a shown output keeps.
pub const OUTPUT_LIMIT: usize = 64 * 1024;

/// Runs a program to its end; never through a shell. `commander-system` runs it, `GuardedPrograms` checks it first.
pub trait Programs: Send + Sync {
    /// Runs the program with exactly the invocation's argument vector and waits for it to end.
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError>;
}

/// How a program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramEnd {
    /// The exit code; `None` when a signal ended it (or for a dry run).
    pub code: Option<i32>,
    /// With `Output::Shown`: standard output then standard error, the first `OUTPUT_LIMIT` bytes of each, lossy UTF-8.
    pub output: Option<String>,
    /// A dry run: nothing was started.
    pub dry_run: bool,
}

/// Why a program could not be run.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ProgramError {
    /// There is no such file.
    #[error("the program is not there")]
    NotFound,
    /// The file is not an executable program.
    #[error("the program cannot be run")]
    NotExecutable,
    /// The reach refused the program, a path argument or the folder.
    #[error("refused: {reason:?}")]
    Refused {
        /// Why, in the core's words.
        reason: Text,
    },
    /// The system could not start it.
    #[error("the program could not be started: {kind}")]
    Io {
        /// What failed.
        kind: std::io::ErrorKind,
    },
}

impl ProgramError {
    /// `core.program.failed.not-found`, `.not-executable`, `.io` with `path` = `TextArg::Path(program)` (so a
    /// report can write it relative to a sandbox, as the reach's refusals are); `Refused` its reason.
    pub fn text(&self, program: &Path) -> Text {
        let failed = |key| core_text(key).with("path", TextArg::Path(program.to_string_lossy().into_owned()));
        match self {
            Self::NotFound => failed(PROGRAM_FAILED_NOT_FOUND),
            Self::NotExecutable => failed(PROGRAM_FAILED_NOT_EXECUTABLE),
            Self::Refused { reason } => reason.clone(),
            Self::Io { .. } => failed(PROGRAM_FAILED_IO),
        }
    }
}

/// Whether every path is one line of the list file: none holds a line break, which would read as two paths.
pub fn listable(paths: &[PathBuf]) -> bool {
    paths.iter().all(|path| !path.as_os_str().as_bytes().contains(&b'\n'))
}

/// The file of `SelectedListFile`: written in the app's data folder (`commander-store`), emptied after the run.
pub trait SelectionList: Send + Sync {
    /// Writes one path per line (the exact bytes, `\n` after each) and answers the file's path. The engine writes
    /// only paths that are `listable`.
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError>;
    /// Empties the file; it is never removed.
    fn clear(&self) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_path_with_a_line_break_is_not_listable() {
            let paths = [PathBuf::from("/home/a.txt"), PathBuf::from("/home/x\n/home/docs")];
            assert!(!listable(&paths));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn plain_paths_are_listable() {
            assert!(listable(&[PathBuf::from("/home/a b.txt"), PathBuf::from("/home/\r\t.txt")]));
            assert!(listable(&[]));
        }

        #[test]
        fn each_failure_names_the_program() {
            let program = Path::new("/bin/tool");
            for (error, key) in [
                (ProgramError::NotFound, "core.program.failed.not-found"),
                (ProgramError::NotExecutable, "core.program.failed.not-executable"),
                (ProgramError::Io { kind: std::io::ErrorKind::PermissionDenied }, "core.program.failed.io"),
            ] {
                let text = error.text(program);
                assert_eq!(text.key().as_str(), key);
                assert_eq!(text.args().get("path"), Some(&TextArg::Path("/bin/tool".to_owned())));
            }
        }

        #[test]
        fn a_refusal_keeps_the_reach_s_reason() {
            let reason = core_text(PROGRAM_FAILED_IO);
            let error = ProgramError::Refused { reason: reason.clone() };
            assert_eq!(error.text(Path::new("/bin/tool")), reason);
        }
    }
}
