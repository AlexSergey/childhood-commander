//! The Mac's disk as one more zone of files, on the rules the disk's executor is built on: the walk's look, the single
//! deletion point, the protection and the lock of an item.
//!
//! Every act looks whether its item is still itself, then asks the reach, then acts: the reach's walk (no link on the
//! way) is the last look at the path.

mod bytes;

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    ByteSize, CancelToken, CopyError, EntryKind, ItemId, Leftover, NOT_AS_SENT, NewFile, Placing, Timestamp, Why,
    WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem, fold_name,
};
use rustix::fs::{Mode, OFlags, mkdirat, open, openat};
use rustix::io::Errno;

use crate::deletion::{self, Removal, RemoveError, RenameError, rename_case, rename_new};
use crate::disk_copier::regular_file;
use crate::executor::walk::{FoundKind, look};
use crate::executor::{case_of, protection_of};
use crate::io_kind::io_kind;
use crate::system::{MacSystem, System, settled};
use crate::{Admitted, DiskPorts, Reach, Role};

use bytes::{DiskReader, send};

/// A removal refused because the item is locked: `ZoneError::Failed { kind }`, said as `core.report.failed.locked`.
pub(crate) const LOCKED: &str = "locked";
/// A swap that failed and whose old item lost its lock for it: `ZoneError::Failed { kind }`, never tried again in silence.
pub(crate) const LEFT_UNLOCKED: &str = "left-unlocked";

/// How often an item is looked at that another one replaces between two looks.
const LOOKS: usize = 3;

/// The Mac's disk as a zone's files, for one folder of it: each path admitted by the disk's reach right before its act.
pub(crate) struct DiskFiles {
    reach: Reach,
    ports: Arc<DiskPorts>,
    folder: PathBuf,
    system: Arc<dyn System>,
}

impl DiskFiles {
    /// `folder` tells which volume `facts` answers for: a run's destination, or its sources' folder.
    pub(crate) fn new(reach: Reach, ports: Arc<DiskPorts>, folder: PathBuf) -> DiskFiles {
        DiskFiles { reach, ports, folder, system: Arc::new(MacSystem) }
    }

    /// The same disk over a system that a test may see or make fail.
    pub(crate) fn over(self, system: Arc<dyn System>) -> DiskFiles {
        DiskFiles { system, ..self }
    }

    /// The same disk for another folder of it.
    pub(crate) fn at(&self, folder: &Path) -> DiskFiles {
        DiskFiles {
            reach: self.reach.clone(),
            ports: Arc::clone(&self.ports),
            folder: folder.to_path_buf(),
            system: Arc::clone(&self.system),
        }
    }

    /// The file written back from the disk past the system's cache, for the verify.
    pub(crate) fn open_written(&self, item: &ZoneItem) -> Result<Box<dyn Read + Send>, ZoneError> {
        same(item)?;
        let admitted = self.admit(&item.path, Role::Existing)?;
        self.ports.copier.open_uncached(admitted.path()).map_err(|error| not_opened(item, error))
    }

    /// The folder's own entries on the disk for good: before a move removes its source. Admitted by a name in it, which
    /// is never made, as a plan admits its destination: the folder may be the sandbox's `home`, never admitted itself.
    pub(crate) fn settle(&self, folder: &Path) -> Result<(), ZoneError> {
        self.admit(&folder.join("settled"), Role::New)?;
        settled(self.system.as_ref(), &File::from(folder_itself(folder)?)).map_err(|error| refused(&error))
    }

    /// Whether `path` is a FIFO, a socket or a device: never opened, refused by the plan.
    #[expect(clippy::unused_self, reason = "a question to this side, as its other calls")]
    pub(crate) fn is_special(&self, path: &Path) -> bool {
        look(path).is_ok_and(|found| found.kind == FoundKind::Special)
    }

    /// `path` admitted for one act. The executor has admitted it a moment before and refused with the reach's words;
    /// this is the second lock on the door.
    fn admit(&self, path: &Path, role: Role) -> Result<Admitted, ZoneError> {
        self.reach.admit(path, role).map_err(|_| ZoneError::PermissionDenied)
    }

    /// The new, empty file `path`.
    fn create(&self, path: &Path) -> Result<File, ZoneError> {
        let admitted = self.admit(path, Role::New)?;
        let (folder, name) = place_of(&admitted)?;
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let file = openat(&folder_itself(folder)?, name, flags, Mode::from_raw_mode(0o666));
        file.map(File::from).map_err(not_made)
    }
}

impl ZoneFiles for DiskFiles {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        let volume = self.ports.volumes.facts(&self.folder).map_err(|_| failed("volume"))?;
        Ok(ZoneFacts {
            device: None,
            read_only: volume.read_only,
            free: volume.free,
            limits: volume.limits,
            placing: Placing::Swap,
            moves: false,
            copies_within: false,
            keeps_dates: Some(true),
        })
    }

    /// The item has the path as asked, the name in the case it was asked in, where `children` gives the one listed: one
    /// item is told by `same_place`, never by its path or by `==`.
    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
        not_cancelled(cancel)?;
        there(path)
    }

    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
        not_cancelled(cancel)?;
        same(folder)?;
        if folder.kind != EntryKind::Folder {
            return Err(ZoneError::Changed);
        }
        let entries = fs::read_dir(&folder.path).map_err(|error| refused(&error))?;
        let names: io::Result<Vec<_>> = entries.map(|entry| Ok(entry?.file_name())).collect();
        let mut names = names.map_err(|error| refused(&error))?;
        names.sort();
        items_of(&folder.path, names, cancel)
    }

    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        if item.kind != EntryKind::File {
            return Err(ZoneError::Changed);
        }
        let admitted = self.admit(&item.path, Role::Existing)?;
        let file = File::from(regular_file(admitted.path()).map_err(|error| not_opened(item, error))?);
        let opened = file.metadata().map_err(|error| refused(&error))?;
        if id_of(EntryKind::File, &opened) != item.id || opened.len() != item.size.get() {
            return Err(ZoneError::Changed);
        }
        Ok(Box::new(DiskReader::new(file, item.size, cancel)))
    }

    fn write_new(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let file = self.create(path).map_err(|error| WriteFailure { error, left: Leftover::Nothing })?;
        let done = send(self.system.as_ref(), &file, new, bytes, cancel, written)
            .and_then(|()| written_item(path, &file, new));
        done.map_err(|error| WriteFailure { error, left: left_at(path, &file) })
    }

    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        let admitted = self.admit(path, Role::New)?;
        let (folder, name) = place_of(&admitted)?;
        mkdirat(&folder_itself(folder)?, name, Mode::from_raw_mode(0o777)).map_err(not_made)?;
        made_folder(path)
    }

    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
        let sibling = item.path.with_file_name(name);
        // `c/d`, `..` or `/c` would be another folder's.
        if sibling.parent() != item.path.parent() || sibling.file_name() != Some(name) {
            return Err(failed("name"));
        }
        same(item)?;
        let (from, to) = (self.admit(&item.path, Role::Existing)?, self.admit(&sibling, Role::New)?);
        let renamed = match rename_new(&from, &to) {
            Err(RenameError::Exists) if is_other_case(item, &sibling) => rename_case(&from, &to),
            renamed => renamed,
        };
        renamed.map_err(not_renamed)?;
        renamed_item(item, &sibling)
    }

    fn move_to(&self, _item: &ZoneItem, _folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        // Two sides on the disk are the disk's executor's work.
        Err(ZoneError::Unsupported)
    }

    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError> {
        same(item)?;
        let admitted = self.admit(&item.path, Role::Existing)?;
        let removal = match item.kind {
            EntryKind::Folder | EntryKind::Parent => Removal::EmptyFolder,
            EntryKind::Link => Removal::Link,
            EntryKind::File => Removal::File,
        };
        deletion::remove(&admitted, removal).map_err(|error| match error {
            RemoveError::NotEmpty => ZoneError::NotEmpty,
            RemoveError::Locked => failed(LOCKED),
            RemoveError::Io(error) => refused(&error),
        })
    }

    /// By device and inode: every act changes the last status change, which is in the id, and so does any program that
    /// touches the file.
    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool {
        let inode = inode_of(a);
        inode.is_some() && inode == inode_of(b)
    }

    /// The case is ignored, as on most disks: too many matches only refuse.
    fn path_key(&self, path: &Path) -> String {
        fold_name(&path.to_string_lossy())
    }

    fn swap(&self, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError> {
        let is_file = |item: &ZoneItem| item.kind == EntryKind::File && !self.is_special(&item.path);
        if !is_file(new) || !is_file(old) {
            return Err(ZoneError::Changed);
        }
        same(new)?;
        same(old)?;
        let (from, to) = (self.admit(&new.path, Role::Existing)?, self.admit(&old.path, Role::Existing)?);
        let unlock = old.protected == Some(Why::Locked);
        let flags = unlock.then(|| self.system.clear_lock(to.path())).transpose().map_err(|error| refused(&error))?;
        let Err(error) = deletion::swap(&from, &to) else { return Ok(()) };
        let Some(flags) = flags else { return Err(not_renamed(error)) };
        // Another item may have taken the name: it never gets this one's lock.
        let still_there = item_at(to.path()).is_ok_and(|now| self.same_place(&now, old));
        if still_there && self.system.restore_flags(to.path(), flags).is_ok() {
            Err(not_renamed(error))
        } else {
            Err(failed(LEFT_UNLOCKED))
        }
    }
}

/// What is at `path`, if anything is.
fn there(path: &Path) -> Result<Option<ZoneItem>, ZoneError> {
    match item_at(path) {
        Ok(item) => Ok(Some(item)),
        Err(ZoneError::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The items of these names in `folder`, the token asked before each. One that went away since its name was read is no
/// child any more.
fn items_of(
    folder: &Path,
    names: impl IntoIterator<Item = OsString>,
    cancel: &CancelToken,
) -> Result<Vec<ZoneItem>, ZoneError> {
    let item = |name: OsString| not_cancelled(cancel).and_then(|()| there(&folder.join(name))).transpose();
    names.into_iter().filter_map(item).collect()
}

/// The folder just made. It was: what shows otherwise is never told as a folder that was not made.
fn made_folder(path: &Path) -> Result<ZoneItem, ZoneError> {
    item_at(path).ok().filter(|made| made.kind == EntryKind::Folder).ok_or(ZoneError::OnlySaid)
}

/// `item`, just renamed to `path`. It was done: what shows otherwise is never told as an item left as it was.
fn renamed_item(item: &ZoneItem, path: &Path) -> Result<ZoneItem, ZoneError> {
    item_at(path).ok().filter(|now| inode_of(now) == inode_of(item)).ok_or(ZoneError::OnlySaid)
}

/// What is at `path` now, never through a link.
fn item_at(path: &Path) -> Result<ZoneItem, ZoneError> {
    let gone = |error: io::Error| match error.kind() {
        // A folder of its way is a file now.
        io::ErrorKind::NotADirectory => ZoneError::NotFound,
        _ => refused(&error),
    };
    let twice = || -> io::Result<_> { Ok((look(path)?, fs::symlink_metadata(path)?)) };
    let mut looks = (0..LOOKS).map(|_| twice().map_err(gone));
    // Two looks at one item, or an error of either.
    let one = looks.find(|looks| {
        looks.as_ref().map_or(true, |(found, now)| (now.dev(), now.ino()) == (found.device, found.inode))
    });
    let (found, metadata) = one.unwrap_or(Err(ZoneError::Changed))?;
    let kind = found.kind.entry_kind();
    Ok(ZoneItem {
        path: found.path,
        kind,
        size: ByteSize::new(found.size),
        modified: u64::try_from(metadata.mtime()).ok().map(Timestamp::from_secs),
        id: id_of(kind, &metadata),
        protected: protection_of(path),
        one_file_with: Vec::new(),
        twins: Vec::new(),
        own_name: true,
    })
}

/// The device and the inode, and for a file or a link its last status change to the nanosecond: a date holds whole
/// seconds, so a file rewritten within one would pass for the one that was copied. A folder has none in its id: every
/// removal inside it changes it.
fn id_of(kind: EntryKind, metadata: &Metadata) -> ItemId {
    let inode = format!("{}:{}", metadata.dev(), metadata.ino());
    ItemId::new(match kind {
        EntryKind::Folder | EntryKind::Parent => inode,
        EntryKind::File | EntryKind::Link => format!("{inode}:{}.{:09}", metadata.ctime(), metadata.ctime_nsec()),
    })
}

/// The device and the inode in the id, the same whatever was done to the item; `None` for an item of another zone.
fn inode_of(item: &ZoneItem) -> Option<(u64, u64)> {
    let mut parts = item.id.as_str().split(':').map(|part| part.parse().ok());
    Some((parts.next()??, parts.next()??))
}

/// `path` names `item` itself, in another case of its name.
fn is_other_case(item: &ZoneItem, path: &Path) -> bool {
    look(&item.path).is_ok_and(|now| inode_of(item) == Some((now.device, now.inode)) && case_of(&now, path))
}

/// `item` is still itself: nothing there is `NotFound`, another kind, id, size or date is `Changed`. A folder's date
/// is not compared, for the reason it is not in its id.
fn same(item: &ZoneItem) -> Result<(), ZoneError> {
    let now = item_at(&item.path)?;
    let dated = item.kind == EntryKind::Folder || now.modified == item.modified;
    if (now.kind, &now.id, now.size) == (item.kind, &item.id, item.size) && dated {
        Ok(())
    } else {
        Err(ZoneError::Changed)
    }
}

/// The file just written, as it is after the sync: at its path still, and of the size it was to have.
fn written_item(path: &Path, file: &File, new: &NewFile) -> Result<ZoneItem, ZoneError> {
    let written = file.metadata().map_err(|error| refused(&error))?;
    let item = item_at(path).ok().filter(|item| inode_of(item) == Some((written.dev(), written.ino())));
    item.filter(|item| written.len() == new.size.get() && item.size == new.size).ok_or_else(|| failed(NOT_AS_SENT))
}

/// What a failed write left: its own file, when it is at `path` still, never another one that took the name. `Nothing`
/// only when the file is gone for sure; else it lies somewhere, and nobody knows where.
fn left_at(path: &Path, file: &File) -> Leftover {
    match (item_at(path), file.metadata()) {
        (Ok(item), Ok(own)) if inode_of(&item) == Some((own.dev(), own.ino())) => Leftover::Item(Box::new(item)),
        (_, Ok(own)) if own.nlink() == 0 => Leftover::Nothing,
        _ => Leftover::Unknown,
    }
}

/// The folder and the name of a new path.
fn place_of(admitted: &Admitted) -> Result<(&Path, &OsStr), ZoneError> {
    let path = admitted.path();
    path.parent().zip(path.file_name()).ok_or_else(|| failed("not-plain"))
}

/// The folder at `path` opened as itself, never through a link.
fn folder_itself(path: &Path) -> Result<OwnedFd, ZoneError> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    open(path, flags, Mode::empty()).map_err(|errno| refused(&errno.into()))
}

fn not_cancelled(cancel: &CancelToken) -> Result<(), ZoneError> {
    if cancel.is_cancelled() { Err(ZoneError::Cancelled) } else { Ok(()) }
}

fn failed(kind: &str) -> ZoneError {
    ZoneError::Failed { kind: kind.to_owned() }
}

/// What the system refused.
fn refused(error: &io::Error) -> ZoneError {
    match Errno::from_io_error(error) {
        Some(Errno::NOSPC | Errno::DQUOT) => ZoneError::NoSpace,
        Some(Errno::FBIG) => ZoneError::TooLarge,
        Some(Errno::ACCESS | Errno::PERM) => ZoneError::PermissionDenied,
        Some(Errno::NOENT) => ZoneError::NotFound,
        _ => ZoneError::Failed { kind: io_kind(error) },
    }
}

/// Why a new name was not made.
fn not_made(errno: Errno) -> ZoneError {
    if errno == Errno::EXIST { ZoneError::Exists } else { refused(&errno.into()) }
}

fn not_renamed(error: RenameError) -> ZoneError {
    match error {
        RenameError::Exists => ZoneError::Exists,
        RenameError::Io(error) => refused(&error),
    }
}

/// Why `item` was not opened: it is another one now (a link, a FIFO), else what the copier said.
fn not_opened(item: &ZoneItem, error: CopyError) -> ZoneError {
    same(item).err().unwrap_or(match error {
        CopyError::Cancelled => ZoneError::Cancelled,
        CopyError::NoSpace => ZoneError::NoSpace,
        CopyError::Exists => ZoneError::Exists,
        CopyError::PermissionDenied => ZoneError::PermissionDenied,
        CopyError::CloneUnsupported => ZoneError::Unsupported,
        CopyError::Failed { kind } => ZoneError::Failed { kind },
    })
}

#[cfg(test)]
mod tests;
