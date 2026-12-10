//! The run's log: one JSON line per operation or program, in a file made for the run and never overwritten.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use commander_core::Timestamp;
use serde::Serialize;

/// The name of one run: `run-<seconds>-<pid>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunId(String);

impl RunId {
    /// The run that started at `started` in the process `process`.
    pub fn new(started: Timestamp, process: u32) -> RunId {
        RunId(format!("run-{}-{process}", started.secs()))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A run's log file, opened for appending.
#[derive(Debug)]
pub struct JsonlRunLog {
    file: Mutex<File>,
    path: PathBuf,
}

/// Why a log could not be made or written.
#[derive(Debug, thiserror::Error)]
pub enum RunLogError {
    /// Making the folder or the file, or writing a line, failed.
    #[error("the run log {path} could not be written: {source}")]
    Write {
        /// The path that failed.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
}

impl JsonlRunLog {
    /// Makes `folder` (and the missing folders above it, one `create_dir` each, never through a link) and a new file
    /// `<folder>/<run>.jsonl` in it; an existing file is never opened.
    pub fn create(folder: &Path, run: &RunId) -> Result<JsonlRunLog, RunLogError> {
        make_folder(folder)?;
        let path = folder.join(format!("{}.jsonl", run.as_str()));
        let file = OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(&path)
            .map_err(|source| RunLogError::Write { path: path.clone(), source })?;
        Ok(JsonlRunLog { file: Mutex::new(file), path })
    }

    /// The log file's path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `record` as one line of JSON and flushes it.
    pub fn append<T: Serialize>(&self, record: &T) -> Result<(), RunLogError> {
        let write_error = |source| RunLogError::Write { path: self.path.clone(), source };
        let mut line = serde_json::to_vec(record).map_err(|error| write_error(io::Error::other(error)))?;
        line.push(b'\n');
        // A poisoned lock is taken as it is: the line was written whole or the write failed.
        let mut file = self.file.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        file.write_all(&line).and_then(|()| file.flush()).map_err(write_error)
    }

    #[cfg(test)]
    pub(crate) fn over(file: File, path: PathBuf) -> JsonlRunLog {
        JsonlRunLog { file: Mutex::new(file), path }
    }
}

/// Every component of `folder` is a folder and not a link; a missing one is made.
fn make_folder(folder: &Path) -> Result<(), RunLogError> {
    let fail = |path: &Path, source| RunLogError::Write { path: path.to_path_buf(), source };
    let mut current = PathBuf::new();
    for component in folder.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(fail(
                    &current,
                    io::Error::new(ErrorKind::InvalidInput, "the log folder is reached through a link"),
                ));
            }
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(fail(&current, io::Error::new(ErrorKind::InvalidInput, "not a folder"))),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|source| fail(&current, source))?;
            }
            Err(source) => return Err(fail(&current, source)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
