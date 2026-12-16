//! The debug journal in `<data folder>/journal/`: one `NNNNNN.jsonl` per run, written only while the user has it on;
//! never a file's contents, never a time.

mod line;
mod read;
mod rotate;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use commander_core::{
    Journal, JournalError, JournalPage, JournalRead, OperationKind, Trace, TraceEnd, TraceRun, TraceStep,
};

use crate::DataFolder;
use line::Body;

/// The journal's folder in the data folder.
pub const JOURNAL_FOLDER: &str = "journal";
/// The most files kept: before a run's file is made, the oldest go until one fewer is left.
pub const JOURNAL_FILES: usize = 20;
/// A file stops at this size with its `cut` line.
pub const JOURNAL_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// The most lines one read gives.
pub const JOURNAL_READ_LINES: u32 = 500;

const PRIVATE_FOLDER: u32 = 0o700;
const PRIVATE_FILE: u32 = 0o600;
/// The highest number of a run: its name has six digits.
const LAST_RUN: u64 = 999_999;

/// The debug journal in `<data folder>/journal/`: one `NNNNNN.jsonl` per run. Off when made; nothing is made on the
/// disk before `set_on(true)`.
pub struct FileJournal {
    folder: PathBuf,
    /// The journal's own lock, held while a line is written; never the engine's.
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    on: bool,
    runs: HashMap<TraceRun, OpenRun>,
}

/// A run's file being written.
struct OpenRun {
    file: File,
    /// Lines written, the last line's `n`.
    lines: u64,
    bytes: u64,
}

impl FileJournal {
    /// The journal in `data`'s `journal/`, off.
    #[expect(clippy::needless_pass_by_value, reason = "given the data folder itself, as every file of it is")]
    pub fn new(data: DataFolder) -> FileJournal {
        FileJournal { folder: data.path().join(JOURNAL_FOLDER), state: Mutex::default() }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next run's file, made with its `begin` line; `None` when the folder, the rotation or the file fails. Such a
    /// run is not written at all and nothing tells it: it has no file to hold a `Failed` step, and the journal writes
    /// nothing anywhere else; `read_trace` then shows no run of it.
    fn open(&self, kind: OperationKind, items: u64) -> Option<(TraceRun, OpenRun)> {
        ready(&self.folder).ok()?;
        rotate::rotate(&self.folder).ok()?;
        let next = numbered(&self.folder).ok()?.last().map_or(1, |(number, _)| number + 1);
        if next > LAST_RUN {
            return None;
        }
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(PRIVATE_FILE)
            .open(self.folder.join(file_name(next)))
            .ok()?;
        let run = TraceRun::new(next);
        let mut open = OpenRun { file, lines: 0, bytes: 0 };
        open.write(&Body::Begin { run, operation: kind, items }).then_some((run, open))
    }
}

impl OpenRun {
    /// Writes `body` as the next line, by one `write_all`; `false` when the run's file is done: the line would take it
    /// past `JOURNAL_FILE_BYTES` (its `cut` line is written instead) or the write failed.
    fn write(&mut self, body: &Body<'_>) -> bool {
        let n = self.lines + 1;
        let Ok(line) = line::encode(n, body) else { return false };
        let bytes = self.bytes + line.len() as u64;
        if bytes > JOURNAL_FILE_BYTES {
            if let Ok(cut) = line::encode(n, &Body::Cut) {
                // The run's file ends here whether its cut line is written or not.
                let _written = self.file.write_all(&cut);
            }
            return false;
        }
        if self.file.write_all(&line).is_err() {
            return false;
        }
        self.lines = n;
        self.bytes = bytes;
        true
    }
}

impl Trace for FileJournal {
    fn begin(&self, kind: OperationKind, items: u64) -> Option<TraceRun> {
        let mut state = self.state();
        if !state.on {
            return None;
        }
        let (run, open) = self.open(kind, items)?;
        state.runs.insert(run, open);
        Some(run)
    }

    fn step(&self, run: TraceRun, step: TraceStep) {
        let mut state = self.state();
        let Some(open) = state.runs.get_mut(&run) else { return };
        if !open.write(&Body::Step(&step)) {
            state.runs.remove(&run);
        }
    }

    fn end(&self, run: TraceRun, end: TraceEnd) {
        if let Some(mut open) = self.state().runs.remove(&run) {
            open.write(&Body::End { outcome: end });
        }
    }
}

impl Journal for FileJournal {
    fn set_on(&self, on: bool) -> Result<(), JournalError> {
        let mut state = self.state();
        if on {
            ready(&self.folder)?;
        } else {
            state.runs.clear();
        }
        state.on = on;
        Ok(())
    }

    fn is_on(&self) -> bool {
        self.state().on
    }

    fn read(&self, read: JournalRead) -> Result<JournalPage, JournalError> {
        read::page(&self.folder, self.is_on(), read)
    }
}

impl fmt::Debug for FileJournal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileJournal").field("folder", &self.folder).finish_non_exhaustive()
    }
}

/// What the journal's folder is, looked at by `symlink_metadata`, never followed.
enum Found {
    Folder,
    Missing,
}

fn look(folder: &Path) -> Result<Found, JournalError> {
    match fs::symlink_metadata(folder) {
        Ok(meta) if meta.file_type().is_symlink() => Err(unreadable("a-link")),
        Ok(meta) if !meta.is_dir() => Err(unreadable("not-a-folder")),
        Ok(_) => Ok(Found::Folder),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Found::Missing),
        Err(error) => Err(io_error(&error)),
    }
}

/// The journal's folder, made `0700` when missing; refused when a link or not a folder.
fn ready(folder: &Path) -> Result<(), JournalError> {
    match look(folder)? {
        Found::Folder => Ok(()),
        Found::Missing => {
            DirBuilder::new().mode(PRIVATE_FOLDER).create(folder).map_err(|error| io_error(&error))?;
            // The umask can clear bits of the creation mode.
            fs::set_permissions(folder, Permissions::from_mode(PRIVATE_FOLDER)).map_err(|error| io_error(&error))
        }
    }
}

/// The entries of `folder` named as a run's file (six ASCII digits and `.jsonl`), whatever they are, by number.
fn numbered(folder: &Path) -> io::Result<Vec<(u64, PathBuf)>> {
    let mut numbered = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if let Some(number) = number_of(&entry.file_name()) {
            numbered.push((number, entry.path()));
        }
    }
    numbered.sort_unstable_by_key(|(number, _)| *number);
    Ok(numbered)
}

fn number_of(name: &OsStr) -> Option<u64> {
    let digits = name.to_str()?.strip_suffix(".jsonl")?;
    if digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_digit()) { digits.parse().ok() } else { None }
}

fn file_name(run: u64) -> String {
    format!("{run:06}.jsonl")
}

fn unreadable(detail: &str) -> JournalError {
    JournalError::Unreadable { detail: detail.to_owned() }
}

/// The error's kind in kebab case (`permission-denied`), never its message.
fn io_error(error: &io::Error) -> JournalError {
    let mut detail = String::new();
    for character in format!("{:?}", error.kind()).chars() {
        if character.is_ascii_uppercase() && !detail.is_empty() {
            detail.push('-');
        }
        detail.push(character.to_ascii_lowercase());
    }
    JournalError::Unreadable { detail }
}
