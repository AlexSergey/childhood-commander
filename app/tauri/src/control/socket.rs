//! The socket at its path: what lies there, its bind, and its one removal (only a socket of this user).

use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use commander_core::CommandError;
use commander_macos::effective_uid;

/// Why the socket cannot be offered. Told to the user as `CommandError::ControlUnavailable { detail }`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SocketError {
    #[error("the socket's path is {bytes} bytes long; at most 103 fit")]
    TooLong { bytes: usize },
    #[error("{} is a link", path.display())]
    Link { path: PathBuf },
    #[error("{} is not a folder", path.display())]
    NotAFolder { path: PathBuf },
    #[error("{} belongs to another user", path.display())]
    NotOurs { path: PathBuf },
    #[error("{} may be opened by others (mode {mode:o}, not 700)", path.display())]
    NotPrivate { path: PathBuf, mode: u32 },
    #[error("{} may be changed by others", path.display())]
    SharedParent { path: PathBuf },
    #[error("{} is not a socket and is left as it is", path.display())]
    NotASocket { path: PathBuf },
    #[error("another copy of the app lets an agent in")]
    AnotherApp,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

impl SocketError {
    /// `CommandError::ControlUnavailable { detail: self.to_string() }`.
    pub(crate) fn command_error(&self) -> CommandError {
        CommandError::ControlUnavailable { detail: self.to_string() }
    }
}

/// `NotOurs` when `uid`, the owner of what is at `path`, is not `ours`: the one check of an owner, the folder's and
/// that of a socket found at the path.
pub(crate) fn owner_check(path: &Path, uid: u32, ours: u32) -> Result<(), SocketError> {
    if uid == ours { Ok(()) } else { Err(SocketError::NotOurs { path: path.to_owned() }) }
}

/// Looks at what is at `path` without following it: nothing → `Ok`; a socket of this user that refuses a connection
/// (`ECONNREFUSED`) is stale and removed; one that accepts → `AnotherApp`; a socket of another user → `NotOurs`;
/// anything else → `NotASocket`, never removed; any other error of the look or the connection → `Io`. A live listener
/// whose queue of connections is full refuses too; our own takes each connection at once, so a refusal is taken for
/// a listener that is gone.
pub(crate) fn prepare(path: &Path) -> Result<(), SocketError> {
    if look(path)?.is_none() {
        return Ok(());
    }
    match UnixStream::connect(path) {
        Ok(_) => Err(SocketError::AnotherApp),
        Err(error) if error.kind() == ErrorKind::ConnectionRefused => remove(path),
        Err(error) => Err(SocketError::Io(error)),
    }
}

/// `UnixListener::bind(path)`, then the socket set to `0600`. A socket that cannot be made so is closed and removed.
pub(crate) fn bind(path: &Path) -> Result<UnixListener, SocketError> {
    let listener = UnixListener::bind(path)?;
    if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
        drop(listener);
        let _ = remove(path);
        return Err(SocketError::Io(error));
    }
    Ok(listener)
}

/// Removes what is at `path` only when it is a socket of this user, looked at without following it; anything else
/// stays (`NotASocket`, `NotOurs`).
pub(crate) fn remove(path: &Path) -> Result<(), SocketError> {
    remove_if(path, None)
}

/// The socket at `path` as `bind` left it: its device and inode, so that a socket put there later is told from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bound {
    device: u64,
    inode: u64,
}

impl Bound {
    fn of(metadata: &Metadata) -> Bound {
        Bound { device: metadata.dev(), inode: metadata.ino() }
    }
}

/// The socket just bound at `path`, a socket of this user; nothing there → `Io` (`NotFound`).
pub(crate) fn bound(path: &Path) -> Result<Bound, SocketError> {
    match look(path)? {
        Some(metadata) => Ok(Bound::of(&metadata)),
        None => Err(SocketError::Io(ErrorKind::NotFound.into())),
    }
}

/// Whether `path` still holds the socket `bound`, looked at without following it.
pub(crate) fn holds(path: &Path, bound: Bound) -> bool {
    matches!(look(path), Ok(Some(metadata)) if Bound::of(&metadata) == bound)
}

/// `remove`, only while `path` still holds the socket `bound`: a socket put there since, even of this user, stays.
pub(crate) fn remove_bound(path: &Path, bound: Bound) -> Result<(), SocketError> {
    remove_if(path, Some(bound))
}

/// The one removal. Between the look and the removal only this user can change the entry (the folder is ours and
/// `0700`), and a link put there meanwhile is removed itself, never what it points to.
fn remove_if(path: &Path, bound: Option<Bound>) -> Result<(), SocketError> {
    let Some(metadata) = look(path)? else { return Ok(()) };
    if bound.is_some_and(|bound| Bound::of(&metadata) != bound) {
        return Ok(());
    }
    #[expect(clippy::disallowed_methods, reason = "the one removal of our own socket (deletion-safety.md)")]
    let removed = fs::remove_file(path);
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(SocketError::Io(error)),
        _ => Ok(()),
    }
}

/// What is at `path`, not followed: `None` for nothing, a socket of this user, else `NotASocket` or `NotOurs`.
fn look(path: &Path) -> Result<Option<Metadata>, SocketError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(SocketError::Io(error)),
    };
    if !metadata.file_type().is_socket() {
        return Err(SocketError::NotASocket { path: path.to_owned() });
    }
    owner_check(path, metadata.uid(), effective_uid())?;
    Ok(Some(metadata))
}
