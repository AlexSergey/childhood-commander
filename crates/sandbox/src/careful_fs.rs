//! The checked writes: the only code of the crate that writes to a disk. Nothing here removes, renames or replaces;
//! every folder on a path is looked at first and a link is never written through.

use std::fs::{self, File, FileTimes, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use commander_core::Timestamp;
use commander_macos::{UF_IMMUTABLE, set_flags};

use crate::generate::GenerateError;

/// What a write found: it made the entry, or the entry was already there and was left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    Written,
    Kept,
}

/// What a file is written with.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Content<'a> {
    Text(&'a str),
    /// Bytes written as they are.
    Bytes(&'a [u8]),
    /// A sparse file of this logical size.
    Size(u64),
    Empty,
}

fn write_error(path: &Path) -> impl FnOnce(io::Error) -> GenerateError + '_ {
    move |source| GenerateError::Write { path: path.to_path_buf(), source }
}

/// Makes the folders of `relative` below `base`, one by one, each looked at with `symlink_metadata` first. Every
/// component is pushed to `out` with whether it was made or was already there.
pub(crate) fn make_folders(base: &Path, relative: &Path, out: &mut Vec<(PathBuf, Made)>) -> Result<(), GenerateError> {
    let mut current = base.to_path_buf();
    for component in relative.components() {
        if component == Component::CurDir {
            continue;
        }
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) if meta.is_symlink() => return Err(GenerateError::ThroughLink { path: current }),
            Ok(meta) if !meta.is_dir() => return Err(GenerateError::NotAFolder { path: current }),
            Ok(_) => out.push((current.clone(), Made::Kept)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(write_error(&current))?;
                out.push((current.clone(), Made::Written));
            }
            Err(source) => return Err(GenerateError::Write { path: current, source }),
        }
    }
    Ok(())
}

/// What is at `path` without following it: `None` when nothing is.
fn look(path: &Path) -> Result<Option<fs::Metadata>, GenerateError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(GenerateError::Write { path: path.to_path_buf(), source }),
    }
}

/// Writes a new file; anything already at `path` is kept untouched, a link there is refused.
pub(crate) fn write_file(path: &Path, content: Content<'_>) -> Result<Made, GenerateError> {
    if let Some(meta) = look(path)? {
        return if meta.is_symlink() {
            Err(GenerateError::ThroughLink { path: path.to_path_buf() })
        } else {
            Ok(Made::Kept)
        };
    }
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(Made::Kept),
        Err(source) => return Err(GenerateError::Write { path: path.to_path_buf(), source }),
    };
    match content {
        Content::Text(text) => file.write_all(text.as_bytes()),
        Content::Bytes(bytes) => file.write_all(bytes),
        Content::Size(size) => file.set_len(size),
        Content::Empty => Ok(()),
    }
    .map_err(write_error(path))?;
    Ok(Made::Written)
}

/// Makes a symbolic link to `target`; anything already at `path`, a link included, is kept untouched.
pub(crate) fn make_link(path: &Path, target: &str) -> Result<Made, GenerateError> {
    if look(path)?.is_some() {
        return Ok(Made::Kept);
    }
    match symlink(target, path) {
        Ok(()) => Ok(Made::Written),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(Made::Kept),
        Err(source) => Err(GenerateError::Write { path: path.to_path_buf(), source }),
    }
}

/// Sets the modified and the accessed time of a file or a folder; never of a link.
pub(crate) fn set_time(path: &Path, at: Timestamp) -> Result<(), GenerateError> {
    let moment = UNIX_EPOCH + Duration::from_secs(at.secs());
    let times = FileTimes::new().set_modified(moment).set_accessed(moment);
    File::open(path).and_then(|file| file.set_times(times)).map_err(write_error(path))
}

/// Sets the permission bits of a file or a folder.
pub(crate) fn set_mode(path: &Path, mode: u32) -> Result<(), GenerateError> {
    fs::set_permissions(path, Permissions::from_mode(mode)).map_err(write_error(path))
}

/// Makes a FIFO with `/usr/bin/mkfifo` (rustix has no `mknodat` on macOS), the path after `--`, its complaint kept in
/// the error rather than printed; anything already at `path`, a link included, is kept untouched. The FIFO is never
/// opened.
pub(crate) fn make_fifo(path: &Path) -> Result<Made, GenerateError> {
    if look(path)?.is_some() {
        return Ok(Made::Kept);
    }
    match Command::new("/usr/bin/mkfifo").arg("-m").arg("644").arg("--").arg(path).output() {
        Ok(output) if output.status.success() => Ok(Made::Written),
        Ok(output) => {
            let said = String::from_utf8_lossy(&output.stderr);
            let source = io::Error::other(format!("{}: {}", output.status, said.trim()));
            Err(GenerateError::Write { path: path.to_path_buf(), source })
        }
        Err(source) => Err(GenerateError::Write { path: path.to_path_buf(), source }),
    }
}

/// Sets the `uchg` flag of a file the generator wrote.
pub(crate) fn lock(path: &Path) -> Result<(), GenerateError> {
    File::open(path).and_then(|file| set_flags(file.as_fd(), UF_IMMUTABLE)).map_err(write_error(path))
}
