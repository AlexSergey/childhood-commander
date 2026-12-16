//! The socket's place, checked before anything is bound there.

use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use commander_control::place::{DEVELOPMENT_SOCKET, RELEASE_SOCKET, SOCKET_PATH_LIMIT, vouched_by_parent};
use commander_macos::effective_uid;

use crate::control::socket::{SocketError, owner_check};
use crate::mode::Build;

/// The only mode the socket's folder may have.
const PRIVATE: u32 = 0o700;

/// The socket's place, checked: a folder of this user of mode `0700` that is not a link, in a parent that
/// `vouched_by_parent` (the bridge's rule), and a path that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SocketPlace {
    folder: PathBuf,
    socket: PathBuf,
}

impl SocketPlace {
    /// `folder` (`<temp>/childhood-commander` in the app) and the build's socket (`RELEASE_SOCKET` or
    /// `DEVELOPMENT_SOCKET`). In this order: the path over `SOCKET_PATH_LIMIT` bytes → `TooLong`, nothing made; the
    /// folder's parent, looked at following it, writable by the group or others → `SharedParent`, nothing made; a
    /// missing folder made with mode `0700` (`DirBuilder::mode`, not recursive: its parent must exist); then, looked
    /// at without following it, a link → `Link`, not a folder → `NotAFolder`, an owner but `effective_uid()` →
    /// `NotOurs`, a mode but `0o700` (of `0o777`) → `NotPrivate`, an owner but the parent's → `SharedParent`. So the
    /// app listens only where the bridge connects.
    pub(crate) fn of(folder: &Path, build: Build) -> Result<SocketPlace, SocketError> {
        let name = match build {
            Build::Debug => DEVELOPMENT_SOCKET,
            Build::Release => RELEASE_SOCKET,
        };
        let socket = folder.join(name);
        let bytes = socket.as_os_str().len();
        if bytes > SOCKET_PATH_LIMIT {
            return Err(SocketError::TooLong { bytes });
        }
        let shared = || SocketError::SharedParent { path: folder.parent().unwrap_or(folder).to_owned() };
        let parent = fs::metadata(folder.parent().ok_or_else(shared)?)?;
        let vouched = |uid: u32| vouched_by_parent(uid, parent.uid(), parent.mode());
        if !vouched(parent.uid()) {
            return Err(shared());
        }
        match DirBuilder::new().mode(PRIVATE).create(folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(SocketError::Io(error)),
            _ => {}
        }
        let metadata = fs::symlink_metadata(folder)?;
        if metadata.file_type().is_symlink() {
            return Err(SocketError::Link { path: folder.to_owned() });
        }
        if !metadata.is_dir() {
            return Err(SocketError::NotAFolder { path: folder.to_owned() });
        }
        owner_check(folder, metadata.uid(), effective_uid())?;
        let mode = metadata.mode() & 0o777;
        if mode != PRIVATE {
            return Err(SocketError::NotPrivate { path: folder.to_owned(), mode });
        }
        if !vouched(metadata.uid()) {
            return Err(shared());
        }
        Ok(SocketPlace { folder: folder.to_owned(), socket })
    }

    /// The socket's folder.
    #[cfg(test)]
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The socket's path in the folder.
    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }
}
