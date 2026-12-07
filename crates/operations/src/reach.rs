//! How far the file operations may reach, and the token of a path admitted for one act.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use commander_core::{
    OPERATION_DRY_RUN, OPERATION_REFUSED_MISSING, OPERATION_REFUSED_NOT_PLAIN, OPERATION_REFUSED_OUTSIDE_SANDBOX,
    OPERATION_REFUSED_SANDBOX_MARKER, OPERATION_REFUSED_SANDBOX_OWN, OPERATION_REFUSED_THROUGH_LINK,
    OPERATION_REFUSED_UNREADABLE, Text, TextArg, core_text,
};

use crate::sandbox_root::same_file;
use crate::{DryRun, SandboxRoot};

/// How far the file operations may reach. Made once, in the app's composition.
#[derive(Clone, Debug)]
pub enum Reach {
    /// Strictly inside a sandbox's `home` whose marker is still valid, checked again before each act.
    Sandbox(SandboxRoot),
    /// Everything is checked from `/`, nothing is admitted and each operation's acts are logged.
    DryRun(DryRun),
    /// The real disk. The variant exists only in a release build.
    #[cfg(not(debug_assertions))]
    RealDisk,
}

/// What an act is about to do to its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// An item that must be there.
    Existing,
    /// A path to be made: its folder must be there.
    New,
}

/// A path admitted for one act: the only way to reach `path()` for a change.
#[derive(Debug, PartialEq, Eq)]
pub struct Admitted {
    path: PathBuf,
}

impl Admitted {
    /// The admitted path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Why the reach refuses a path.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReachError {
    /// The path is relative, holds `..`, or is not spelled as its own components joined again.
    #[error("{path} is not a plain absolute path")]
    NotPlain {
        /// The path.
        path: PathBuf,
    },
    /// The path is not strictly inside the sandbox.
    #[error("{path} is outside the sandbox")]
    OutsideSandbox {
        /// The path.
        path: PathBuf,
    },
    /// The path is one of the sandbox's own: not strictly inside its `home`, or its Trash itself.
    #[error("{path} belongs to the sandbox itself")]
    SandboxOwn {
        /// The path.
        path: PathBuf,
    },
    /// A folder on the way to the path is a link.
    #[error("{path} is reached through the link {link}")]
    ThroughLink {
        /// The path.
        path: PathBuf,
        /// The link on the way.
        link: PathBuf,
    },
    /// The path, or a folder on its way, is not there.
    #[error("{path} is not there")]
    Missing {
        /// What is not there.
        path: PathBuf,
    },
    /// The path, or a folder on its way, could not be read, or is not a folder where one is needed.
    #[error("{path} could not be checked")]
    Unreadable {
        /// What could not be checked.
        path: PathBuf,
        /// Why.
        kind: ErrorKind,
    },
    /// The sandbox's marker is gone or damaged.
    #[error("the sandbox's marker is missing or damaged")]
    Marker,
    /// A dry run acts on nothing.
    #[error("a dry run acts on nothing")]
    DryRun,
}

impl ReachError {
    /// The refusal's stable code.
    pub fn code(&self) -> &'static str {
        match self {
            ReachError::NotPlain { .. } => "not-plain",
            ReachError::OutsideSandbox { .. } => "outside-sandbox",
            ReachError::SandboxOwn { .. } => "sandbox-own",
            ReachError::ThroughLink { .. } => "through-link",
            ReachError::Missing { .. } => "missing",
            ReachError::Unreadable { .. } => "unreadable",
            ReachError::Marker => "sandbox-marker",
            ReachError::DryRun => "dry-run",
        }
    }

    /// The refusal's text, with the path where it has one.
    pub fn text(&self) -> Text {
        let (key, path) = match self {
            ReachError::NotPlain { path } => (OPERATION_REFUSED_NOT_PLAIN, path),
            ReachError::OutsideSandbox { path } => (OPERATION_REFUSED_OUTSIDE_SANDBOX, path),
            ReachError::SandboxOwn { path } => (OPERATION_REFUSED_SANDBOX_OWN, path),
            ReachError::ThroughLink { path, .. } => (OPERATION_REFUSED_THROUGH_LINK, path),
            ReachError::Missing { path } => (OPERATION_REFUSED_MISSING, path),
            ReachError::Unreadable { path, .. } => (OPERATION_REFUSED_UNREADABLE, path),
            ReachError::Marker => return core_text(OPERATION_REFUSED_SANDBOX_MARKER),
            ReachError::DryRun => return core_text(OPERATION_DRY_RUN),
        };
        core_text(key).with("path", TextArg::Path(path.to_string_lossy().into_owned()))
    }
}

impl Reach {
    /// The checks of every reach: a plain absolute path, no link on the way, there (or its folder, for `New`).
    pub fn check(&self, path: &Path, role: Role) -> Result<(), ReachError> {
        plain(path)?;
        no_link_on_the_way(path, self.walk_start(path))?;
        there(path, role)
    }

    /// `Sandbox`: plain, the marker again, strictly inside the root, strictly inside `<root>/home` and not
    /// `home/.Trash` itself (by name, then by identity after the walk), no link on the way, there; `RealDisk`:
    /// `check`, then the path; `DryRun`: `check`, then always `ReachError::DryRun`.
    pub fn admit(&self, path: &Path, role: Role) -> Result<Admitted, ReachError> {
        match self {
            Reach::Sandbox(root) => {
                plain(path)?;
                root.check_marker().map_err(|_| ReachError::Marker)?;
                inside(path, root)?;
                not_the_sandboxs_own(path, root)?;
                no_link_on_the_way(path, root.path())?;
                not_the_trash_itself(path, root)?;
                there(path, role)?;
            }
            Reach::DryRun(_) => {
                self.check(path, role)?;
                return Err(ReachError::DryRun);
            }
            #[cfg(not(debug_assertions))]
            Reach::RealDisk => self.check(path, role)?,
        }
        Ok(Admitted { path: path.to_path_buf() })
    }

    /// Where the link walk starts: the root for a path strictly inside a sandbox, `/` otherwise.
    fn walk_start(&self, path: &Path) -> &Path {
        match self {
            Reach::Sandbox(root) if strictly_below(path, root.path()) => root.path(),
            Reach::Sandbox(_) | Reach::DryRun(_) => Path::new(FILE_SYSTEM_ROOT),
            #[cfg(not(debug_assertions))]
            Reach::RealDisk => Path::new(FILE_SYSTEM_ROOT),
        }
    }
}

const FILE_SYSTEM_ROOT: &str = "/";

/// Absolute, no `..`, and spelled as its own components joined again (so no `.`, `//` or trailing `/`).
fn plain(path: &Path) -> Result<(), ReachError> {
    let rejoined: PathBuf = path.components().collect();
    let plain = path.is_absolute()
        && !path.components().any(|component| component == Component::ParentDir)
        && path.as_os_str() == rejoined.as_os_str();
    if plain { Ok(()) } else { Err(ReachError::NotPlain { path: path.to_path_buf() }) }
}

/// `path` starts with `folder` by whole components and is not `folder` itself.
fn strictly_below(path: &Path, folder: &Path) -> bool {
    path.starts_with(folder) && path != folder
}

fn inside(path: &Path, root: &SandboxRoot) -> Result<(), ReachError> {
    if strictly_below(path, root.path()) {
        Ok(())
    } else {
        Err(ReachError::OutsideSandbox { path: path.to_path_buf() })
    }
}

/// Only a path strictly inside `<root>/home` and not its Trash itself is not the sandbox's own. The Trash's name is
/// compared ignoring ASCII case: the volume may not tell `.TRASH` from `.Trash`.
fn not_the_sandboxs_own(path: &Path, root: &SandboxRoot) -> Result<(), ReachError> {
    let home = root.home();
    let trash = root.trash();
    let names_the_trash = path.parent() == Some(home.as_path())
        && path.file_name().zip(trash.file_name()).is_some_and(|(name, own)| name.eq_ignore_ascii_case(own));
    if strictly_below(path, &home) && !names_the_trash {
        Ok(())
    } else {
        Err(ReachError::SandboxOwn { path: path.to_path_buf() })
    }
}

/// A name in `home` that the volume resolves to the Trash (a Unicode case fold) is the Trash itself: the same file.
fn not_the_trash_itself(path: &Path, root: &SandboxRoot) -> Result<(), ReachError> {
    if path.parent() != Some(root.home().as_path()) {
        return Ok(());
    }
    let item = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_refusal(path.to_path_buf(), &error)),
    };
    let trash = match fs::symlink_metadata(root.trash()) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_refusal(root.trash(), &error)),
    };
    if same_file(&item, &trash) { Err(ReachError::SandboxOwn { path: path.to_path_buf() }) } else { Ok(()) }
}

/// Every component below `start` down to the path's folder must be a folder and not a link; the path itself is never
/// followed. A path with no folder (`/`) or whose folder is not below `start` is refused.
fn no_link_on_the_way(path: &Path, start: &Path) -> Result<(), ReachError> {
    let Some(below) = path.parent().and_then(|folder| folder.strip_prefix(start).ok()) else {
        return Err(ReachError::NotPlain { path: path.to_path_buf() });
    };
    let mut current = start.to_path_buf();
    for component in below.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(ReachError::ThroughLink { path: path.to_path_buf(), link: current });
            }
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(ReachError::Unreadable { path: current, kind: ErrorKind::NotADirectory }),
            Err(error) => return Err(io_refusal(current, &error)),
        }
    }
    Ok(())
}

/// `Existing`: the path is there (a link as itself); `New`: its folder was walked, the path may or may not exist.
fn there(path: &Path, role: Role) -> Result<(), ReachError> {
    match role {
        Role::Existing => fs::symlink_metadata(path).map(drop).map_err(|error| io_refusal(path.to_path_buf(), &error)),
        Role::New => Ok(()),
    }
}

fn io_refusal(path: PathBuf, error: &std::io::Error) -> ReachError {
    match error.kind() {
        ErrorKind::NotFound => ReachError::Missing { path },
        kind => ReachError::Unreadable { path, kind },
    }
}

#[cfg(test)]
mod tests;
