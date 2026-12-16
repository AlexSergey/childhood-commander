//! A page of the journal, read on or off: the files are the app's own, written only while the user had it on.

use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use commander_core::{JournalError, JournalPage, JournalRead};

use super::{Found, JOURNAL_READ_LINES, io_error, look, numbered, unreadable};

/// The page `read` asks of the journal in `folder`.
pub(super) fn page(folder: &Path, on: bool, read: JournalRead) -> Result<JournalPage, JournalError> {
    let mut numbered = match look(folder)? {
        Found::Folder => numbered(folder).map_err(|error| io_error(&error))?,
        Found::Missing => Vec::new(),
    };
    let runs: Vec<u64> = numbered.iter().map(|(number, _)| *number).collect();
    let (run, path) = match read.run {
        Some(run) => numbered.into_iter().find(|(number, _)| *number == run).ok_or(JournalError::NoRun { run })?,
        None => match numbered.pop() {
            Some(newest) => newest,
            None => return Ok(JournalPage { on, runs, ..JournalPage::default() }),
        },
    };
    let bytes = contents(&path)?;
    // A last line without its `\n` is being written: it is not given.
    let all: Vec<&[u8]> = match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(end) => bytes[..end].split(|byte| *byte == b'\n').collect(),
        None => Vec::new(),
    };
    let first = read.from.max(1);
    let limit = read.limit.clamp(1, JOURNAL_READ_LINES);
    let lines: Vec<String> = all
        .iter()
        .skip(usize::try_from(first - 1).unwrap_or(usize::MAX))
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect();
    let last = first - 1 + lines.len() as u64;
    let next = (last < all.len() as u64).then_some(last + 1);
    Ok(JournalPage { on, runs, run: Some(run), lines, next })
}

/// The file's bytes, when it is a regular file and the one looked at.
fn contents(path: &Path) -> Result<Vec<u8>, JournalError> {
    let not_a_file = || unreadable("not-a-file");
    let looked = fs::symlink_metadata(path).map_err(|error| io_error(&error))?;
    if !looked.file_type().is_file() {
        return Err(not_a_file());
    }
    let mut file = File::open(path).map_err(|error| io_error(&error))?;
    let opened = file.metadata().map_err(|error| io_error(&error))?;
    if (opened.dev(), opened.ino()) != (looked.dev(), looked.ino()) || !opened.is_file() {
        return Err(not_a_file());
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|error| io_error(&error))?;
    Ok(bytes)
}
