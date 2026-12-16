//! The Mac's disk as one more zone of files, on the rules the disk's executor is built on: the walk's look, the single
//! deletion point, the protection and the lock of an item.
//!
//! Every act looks whether its item is still itself, then asks the reach, then acts: the reach's walk (no link on the
//! way) is the last look at the path.

mod bytes;

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use commander_core::{
    ByteSize, CancelToken, CopyError, DestinationLimits, EntryKind, ItemId, Leftover, NOT_AS_SENT, NewFile, Placing,
    RunTrace, Timestamp, Why, WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem, fold_name,
};
use rustix::fs::{Mode, OFlags, mkdirat, open, openat};
use rustix::io::Errno;

use crate::deletion::{self, Removal, RemoveError, RenameError, Renames, rename_case, rename_new};
use crate::disk_copier::regular_file;
use crate::executor::became::{Became, became, swap_became};
use crate::executor::temp_name::{free_old_name, is_a_name_of_ours};
use crate::executor::walk::{FoundKind, Identity, Itself, crosses, is_mounted, listed_as, look};
use crate::executor::{Unlocked, case_of, lock_again, protection_of, unlocked};
use crate::io_kind::io_kind;
use crate::same_disk::SameDisk;
use crate::sidecar::{Clash, SidecarVolumes, clash_where, is_at, own_file_beside};
use crate::system::{MacSystem, System, Traced, Within, settled};
use crate::{Admitted, DiskPorts, Reach, Role};

use super::check::is_renamed_item;
use bytes::{DiskReader, send};

/// A removal refused because the item is locked: `ZoneError::Failed { kind }`, said as `core.report.failed.locked`.
pub(crate) const LOCKED: &str = "locked";
/// A swap that failed and whose old item lost its lock for it: `ZoneError::Failed { kind }`, never tried again in silence.
pub(crate) const LEFT_UNLOCKED: &str = "left-unlocked";

/// How often an item is looked at that another one replaces between two looks.
const LOOKS: usize = 3;

/// The Mac's disk keeps the date of every file written on it.
const KEEPS_DATES: Option<bool> = Some(true);

/// The Mac's disk as a zone's files, for one folder of it: each path admitted by the disk's reach right before its act.
pub(crate) struct DiskFiles {
    reach: Reach,
    ports: Arc<DiskPorts>,
    folder: PathBuf,
    system: Arc<dyn System>,
    renames: Renames,
    /// Whether the volumes met have `._` files, asked once per device, for every folder of this disk.
    sidecars: Arc<SidecarVolumes>,
    /// The limits of the volume of `folder`, once read.
    limits: OnceLock<DestinationLimits>,
    /// The disk of `folder` when this disk was made for it, its device and its epoch: no name is made on another one.
    /// `None`: it could not be read, and nothing is made.
    device: Option<SameDisk>,
    /// The run's debug journal: off outside a run.
    trace: RunTrace,
}

impl DiskFiles {
    /// `folder` tells which volume `facts` answers for: a run's destination, or its sources' folder.
    pub(crate) fn new(reach: Reach, ports: Arc<DiskPorts>, folder: PathBuf) -> DiskFiles {
        let sidecars = Arc::new(SidecarVolumes::default());
        let (system, renames, limits) = (Arc::new(MacSystem), Renames::System, OnceLock::new());
        let device = SameDisk::of(ports.volumes.as_ref(), &folder);
        DiskFiles { reach, ports, folder, system, renames, sidecars, limits, device, trace: RunTrace::off() }
    }

    /// The same disk over a system that a test may see or make fail.
    pub(crate) fn over(self, system: Arc<dyn System>) -> DiskFiles {
        DiskFiles { system, ..self }
    }

    /// The same disk, writing its steps to the run's journal.
    pub(crate) fn tracing(self, trace: RunTrace) -> DiskFiles {
        DiskFiles { trace, ..self }
    }

    /// The same disk, renaming as `renames` says.
    pub(crate) fn renaming(self, renames: Renames) -> DiskFiles {
        DiskFiles { renames, ..self }
    }

    /// The same disk for another folder of it.
    pub(crate) fn at(&self, folder: &Path) -> DiskFiles {
        DiskFiles {
            reach: self.reach.clone(),
            ports: Arc::clone(&self.ports),
            folder: folder.to_path_buf(),
            system: Arc::clone(&self.system),
            renames: self.renames.clone(),
            sidecars: Arc::clone(&self.sidecars),
            limits: OnceLock::new(),
            device: SameDisk::of(self.ports.volumes.as_ref(), folder),
            trace: self.trace.clone(),
        }
    }

    /// The system under the disk, each call of it written to the run's journal.
    fn traced(&self) -> Traced<'_> {
        Traced::new(self.system.as_ref(), self.trace.clone(), Within::Folder(&self.folder))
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
        settled(&self.traced(), &File::from(folder_itself(folder)?)).map_err(|error| refused(&error))
    }

    /// Whether the volume of `folder` keeps marks in `._` files, asked once per device; one that cannot be read is
    /// taken as one that does.
    pub(crate) fn sidecars_in(&self, folder: &Path) -> bool {
        self.sidecars.of(self.ports.volumes.as_ref(), folder)
    }

    /// On a volume with `._` files, no file `._x` of the user's lies beside `path` (`x`), which the system would remove
    /// with it: else nothing is done to `x`.
    fn alone(&self, path: &Path) -> Result<(), ZoneError> {
        let beside = path.parent().filter(|folder| self.sidecars_in(folder)).and_then(|_| own_file_beside(path));
        match beside {
            Some(sidecar) => Err(ZoneError::BesideSidecar { sidecar: sidecar.to_string_lossy().into_owned() }),
            None => Ok(()),
        }
    }

    /// Whether another volume is mounted at the folder `path`, as the disk's walk tells it; what cannot be looked at is
    /// one.
    pub(crate) fn is_mounted_at(&self, path: &Path) -> bool {
        look(path).map_or(true, |found| is_mounted(self.ports.volumes.as_ref(), &found))
    }

    /// Whether `path` is a FIFO, a socket or a device: never opened, refused by the plan.
    #[expect(clippy::unused_self, reason = "a question to this side, as its other calls")]
    pub(crate) fn is_special(&self, path: &Path) -> bool {
        look(path).is_ok_and(|found| found.kind == FoundKind::Special)
    }

    /// The folder `folder` is on the disk this disk was made for, its device and its epoch, looked at right before a
    /// name is made in it; else `Gone`: the disk went, or another one is at its path, the same device number too. The
    /// look and the act are two calls by a path.
    fn still_on_the_disk(&self, folder: &Path) -> Result<(), ZoneError> {
        match self.device {
            Some(made_for) if made_for.holds(self.ports.volumes.as_ref(), folder) => Ok(()),
            _ => Err(ZoneError::Gone),
        }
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
        let opened = folder_itself(folder)?;
        self.nothing_beside(&opened, folder, name)?;
        self.still_on_the_disk(folder)?;
        let file = openat(&opened, name, flags, Mode::from_raw_mode(0o666));
        file.map(File::from).map_err(not_made)
    }

    /// On a volume with `._` files, the free name `name` in the opened `folder` is no `._x` whose `x` is there
    /// (`sidecar::clash`). A name of ours is not looked for; one that is taken is `Exists` of the act, as elsewhere.
    fn nothing_beside(&self, opened: &OwnedFd, folder: &Path, name: &OsStr) -> Result<(), ZoneError> {
        let sidecars = self.sidecars_in(folder);
        if !sidecars || is_a_name_of_ours(name) || is_at(opened.as_fd(), name).map_err(not_made)? {
            return Ok(());
        }
        match clash_where(sidecars, opened.as_fd(), name).map_err(not_made)? {
            Some(clash) => Err(clashed(&clash)),
            None => Ok(()),
        }
    }
}

impl ZoneFiles for DiskFiles {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        let volume = self.ports.volumes.facts(&self.folder).map_err(|_| failed("volume"))?;
        let _ = self.limits.set(volume.limits.clone());
        Ok(ZoneFacts {
            device: None,
            read_only: volume.read_only,
            free: volume.free,
            limits: volume.limits,
            placing: Placing::Swap,
            moves: false,
            copies_within: false,
            keeps_dates: KEEPS_DATES,
        })
    }

    fn keeps_dates(&self) -> Result<Option<bool>, ZoneError> {
        Ok(KEEPS_DATES)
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
        let mut names = listed(folder)?;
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
        let done =
            send(&self.traced(), &file, new, bytes, cancel, written).and_then(|()| written_item(path, &file, new));
        done.map_err(|error| WriteFailure { error, left: left_at(path, &file) })
    }

    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        let admitted = self.admit(path, Role::New)?;
        let (folder, name) = place_of(&admitted)?;
        let opened = folder_itself(folder)?;
        self.nothing_beside(&opened, folder, name)?;
        self.still_on_the_disk(folder)?;
        mkdirat(&opened, name, Mode::from_raw_mode(0o777)).map_err(not_made)?;
        made_folder(path)
    }

    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
        let sibling = item.path.with_file_name(name);
        // `c/d`, `..` or `/c` would be another folder's.
        if sibling.parent() != item.path.parent() || sibling.file_name() != Some(name) {
            return Err(failed("name"));
        }
        same(item)?;
        let before = Itself::at(&item.path).map_err(|error| refused(&error))?;
        let (from, to) = (self.admit(&item.path, Role::Existing)?, self.admit(&sibling, Role::New)?);
        let folder = sibling.parent().ok_or_else(|| failed("name"))?;
        let sidecars = self.sidecars_in(folder);
        self.still_on_the_disk(folder)?;
        let renamed = match rename_new(&self.renames, &self.trace, &from, &to, sidecars) {
            Err(RenameError::Exists) if is_other_case(item, &sibling) => {
                rename_case(&self.renames, &self.trace, &from, &to, sidecars, || self.free_aside(&item.path))
            }
            renamed => renamed,
        };
        renamed.map_err(|error| match error {
            RenameError::Exists => ZoneError::Exists,
            // Looked at before anything was done.
            RenameError::Sidecar(clash) => clashed(&clash),
            // Never met: only `zones/replace.rs` renames on the disk here, to numbered names, never to another case.
            error @ RenameError::CaseNotTaken { .. } => not_renamed(error),
            // It may have been done all the same.
            error => match became(&self.trace, &item.path, &sibling, &before) {
                Became::Done | Became::Unknown => ZoneError::OnlySaid,
                Became::NotDone | Became::Another => not_renamed(error),
            },
        })?;
        renamed_item(self, item, &sibling)
    }

    fn move_to(&self, _item: &ZoneItem, _folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        // Two sides on the disk are the disk's executor's work.
        Err(ZoneError::Unsupported)
    }

    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError> {
        same(item)?;
        self.alone(&item.path)?;
        let admitted = self.admit(&item.path, Role::Existing)?;
        let removal = match item.kind {
            EntryKind::Folder | EntryKind::Parent => Removal::EmptyFolder,
            EntryKind::Link => Removal::Link,
            EntryKind::File => Removal::File,
        };
        deletion::remove(&self.trace, &admitted, removal).map_err(|error| match error {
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
        let newest = Itself::at(&new.path).map_err(|error| refused(&error))?;
        same(old)?;
        self.alone(&old.path)?;
        let answered = Itself::at(&old.path).map_err(|error| refused(&error))?;
        let (from, to) = (self.admit(&new.path, Role::Existing)?, self.admit(&old.path, Role::Existing)?);
        self.still_on_the_disk(old.path.parent().ok_or(ZoneError::Changed)?)?;
        let unlock = old.protected == Some(Why::Locked);
        let unlocked = unlocked(&self.traced(), to.path(), &answered, unlock).map_err(|error| refused(&error))?;
        let (was, flags) = match unlocked {
            Unlocked::Ready(was, flags) => (was, flags),
            // Written to right after its lock was off, it has it again: what is there now is asked about.
            Unlocked::Another | Unlocked::Away => return Err(ZoneError::Changed),
            // Another item took the name: it never gets this one's lock.
            Unlocked::LockLost => return Err(failed(LEFT_UNLOCKED)),
        };
        let sidecars = old.path.parent().is_some_and(|folder| self.sidecars_in(folder));
        match deletion::swap(&self.renames, &self.trace, &from, &to, &was, sidecars, || self.free_aside(to.path())) {
            Ok(_) => Ok(()),
            Err(error) => Err(self.not_swapped(error, (from.path(), &newest), (to.path(), &was, flags))),
        }
    }
}

impl DiskFiles {
    /// The hidden path for the old file `old` where this disk has no swap; nothing is there. A zone knows no run, so its
    /// number is 0.
    fn free_aside(&self, old: &Path) -> Option<Admitted> {
        self.admit(&free_old_name(old, 0, self.limits()?)?, Role::New).ok()
    }

    /// The limits of the volume of `folder`: read once, by `facts` or here; a volume that cannot be read is asked
    /// again next time.
    fn limits(&self) -> Option<&DestinationLimits> {
        if let Some(limits) = self.limits.get() {
            return Some(limits);
        }
        let limits = self.ports.volumes.facts(&self.folder).ok()?.limits;
        Some(self.limits.get_or_init(|| limits))
    }

    /// What the swap of `new`, at `from`, with the old file `was` of `to` answers for `error`; `flags`: those the old
    /// one had before its lock was taken off. It gets them again wherever it lies.
    fn not_swapped(
        &self,
        error: RenameError,
        (from, new): (&Path, &Itself),
        (to, was, flags): (&Path, &Itself, Option<u32>),
    ) -> ZoneError {
        let lock = |at: &Path| flags.is_none_or(|flags| lock_again(&self.traced(), at, was, flags));
        match error {
            RenameError::LeftAside { path, or_at, placed, empty, error } => {
                // A rename nobody could look after may have moved it to `or_at`: it is named where it is seen now.
                let is_old = |at: &Path| {
                    Itself::at(at).is_ok_and(|now| now.is_renamed_from(was) || now.identity() == was.identity())
                };
                let at = match or_at {
                    Some(other) if !is_old(&path) && is_old(&other) => other,
                    _ => path,
                };
                // Back at its name, nothing of it is aside; a lock it lost there is said.
                if at == to {
                    return if lock(&at) { refused(&error) } else { failed(LEFT_UNLOCKED) };
                }
                lock(&at);
                not_renamed(RenameError::LeftAside { path: at, or_at: None, placed, empty, error })
            }
            error => match swap_became(&self.trace, (from, new), (to, was)) {
                // Done, or perhaps: the old one is where the new one was.
                became @ (Became::Done | Became::Unknown) => {
                    lock(from);
                    ZoneError::LeftAside { path: from.to_path_buf(), placed: became == Became::Done, empty: None }
                }
                Became::NotDone | Became::Another if lock(to) => not_renamed(error),
                Became::NotDone | Became::Another => failed(LEFT_UNLOCKED),
            },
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

/// The names in `folder`, read through the descriptor of the folder that is checked to be it (`listed_as`): one that
/// another took the place of since it was looked at, as a volume mounted then, is `Changed`, and nothing of it is read.
fn listed(folder: &ZoneItem) -> Result<Vec<OsString>, ZoneError> {
    let (device, inode) = inode_of(folder).ok_or(ZoneError::Changed)?;
    let names = listed_as(&folder.path, Identity::folder(device, inode)).map_err(|error| refused(&error))?;
    names.ok_or(ZoneError::Changed)
}

/// Whether `item` of the disk lies on another device than `above`, that of the folder of its operation's own item, or
/// that cannot be told (`crosses`): no removal crosses into it.
pub(crate) fn crosses_from(item: &ZoneItem, above: Option<u64>) -> bool {
    inode_of(item).is_none_or(|(device, _)| crosses(device, above))
}

/// The folder just made. It was: what shows otherwise is never told as a folder that was not made.
fn made_folder(path: &Path) -> Result<ZoneItem, ZoneError> {
    item_at(path).ok().filter(|made| made.kind == EntryKind::Folder).ok_or(ZoneError::OnlySaid)
}

/// `item`, just renamed to `path`. It was done: what shows otherwise is never told as an item left as it was.
fn renamed_item(files: &DiskFiles, item: &ZoneItem, path: &Path) -> Result<ZoneItem, ZoneError> {
    item_at(path)
        .ok()
        .filter(|now| is_renamed_item(files, item, now, files.is_special(path)))
        .ok_or(ZoneError::OnlySaid)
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

/// The zone's words for a name `._x` whose `x` is there: nothing was made.
fn clashed(clash: &Clash) -> ZoneError {
    match clash {
        Clash::Of { of } => ZoneError::SidecarOf { of: of.to_string_lossy().into_owned() },
    }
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

/// The name of `path`, for a text.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn not_renamed(error: RenameError) -> ZoneError {
    match error {
        RenameError::Exists => ZoneError::Exists,
        RenameError::Sidecar(clash) => clashed(&clash),
        RenameError::Io(error) => refused(&error),
        RenameError::LeftEmpty { path, .. } => ZoneError::LeftEmpty { name: name_of(&path) },
        RenameError::LeftAside { path, placed, empty, .. } => {
            ZoneError::LeftAside { path, placed, empty: empty.as_deref().map(name_of) }
        }
        // Never met here (see `rename`): where the item was kept is not said by a zone's error.
        RenameError::CaseNotTaken { .. } => failed("case-not-taken"),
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
        CopyError::Gone => ZoneError::Gone,
        CopyError::Failed { kind } => ZoneError::Failed { kind },
    })
}

#[cfg(test)]
mod tests;
