//! The renames of a disk that is not the Mac's own, on a temporary folder: the system's calls, each done by the
//! functions of the deletion point, then what that other file system does besides. A test may act right before a call
//! or right after it, as another program would.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, FileTimes, Permissions};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::macos::fs::{FileTimesExt, MetadataExt as _};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::sync::Mutex;

use commander_macos::set_flags;
use rustix::fs::{AtFlags, Mode, OFlags, openat, statat};
use rustix::io::Errno;

use super::{Removal, RenameError, folder_itself, remove_at};
use crate::Admitted;

type Act = Box<dyn Fn() + Send + Sync>;

/// When a test acts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Before,
    After,
}

/// What the disk was asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    /// The exclusive rename.
    Exclusive,
    /// The swap.
    Swap,
    /// The rename of an item onto another case of its own name.
    Case,
    /// The empty file that takes a name.
    Empty,
    /// The plain rename onto a name.
    Onto,
}

/// What a disk answers done and does not keep.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unkept {
    Nothing,
    /// The rename onto another case of an item's own name keeps the old case, and the lock is not kept, as on NTFS
    /// through a driver that writes.
    CaseAndLock,
}

/// The rename onto a free name that fails.
struct Failing {
    /// Which one, from 1: each is one, by whichever way it goes.
    nth: usize,
    errno: Errno,
    /// It is done all the same.
    is_done: bool,
}

pub(crate) struct Plain {
    /// An empty file gets another inode at every rename, and when its flags are set, as on FAT and exFAT.
    another_inode: bool,
    /// The exclusive rename is refused with it, as on FAT and exFAT.
    no_exclusive: Option<Errno>,
    /// The swap is, as on HFS+ too.
    no_swap: Option<Errno>,
    /// What it answers done and does not keep.
    unkept: Unkept,
    /// What `fstatfs` says of every folder.
    file_system: &'static str,
    /// `fstatfs` fails with it.
    untold: Option<Errno>,
    /// From that call on nothing answers, whether it was done or not.
    gone: Option<(usize, bool)>,
    acts: Vec<(When, usize, Act)>,
    /// The call that answers an error though it was done.
    denied: Option<usize>,
    failing: Vec<Failing>,
    no_removal: bool,
    /// The removal of our empty file is done and answers an error.
    denied_removal: bool,
    calls: Mutex<Vec<Call>>,
    /// How many renames onto a free name were begun.
    begun: Mutex<usize>,
}

impl Plain {
    /// Passes each call on.
    pub(crate) fn as_the_mac() -> Plain {
        Plain {
            another_inode: false,
            no_exclusive: None,
            no_swap: None,
            unkept: Unkept::Nothing,
            file_system: "apfs",
            untold: None,
            gone: None,
            acts: Vec::new(),
            denied: None,
            failing: Vec::new(),
            no_removal: false,
            denied_removal: false,
            calls: Mutex::default(),
            begun: Mutex::default(),
        }
    }

    /// Passes each call on; an empty file that it moved is another, new one then, with the same dates and permissions.
    pub(crate) fn another_inode() -> Plain {
        Plain { another_inode: true, ..Plain::as_the_mac() }
    }

    /// As FAT: no exclusive rename, whose answer is `EEXIST` all the same when the name is taken, no swap, and another
    /// inode for an empty file.
    pub(crate) fn fat() -> Plain {
        Plain { another_inode: true, ..Plain::named("msdos") }
    }

    /// A disk of that file system, with neither of the two.
    pub(crate) fn named(file_system: &'static str) -> Plain {
        Plain { file_system, ..Plain::as_the_mac() }.refusing(Errno::NOTSUP)
    }

    /// As an NTFS disk through a driver that writes was measured: no exclusive rename, whose answer is `EEXIST` all the
    /// same when the name is taken, no swap, both `ENOTSUP`; every item keeps its inode; no `._` files; a change of
    /// case answered done and not taken; the lock set and not kept.
    pub(crate) fn ntfs() -> Plain {
        Plain { unkept: Unkept::CaseAndLock, ..Plain::named("ntfs") }
    }

    /// As HFS+: no swap.
    pub(crate) fn hfs() -> Plain {
        Plain { no_swap: Some(Errno::NOTSUP), file_system: "hfs", ..Plain::as_the_mac() }
    }

    /// The exclusive rename and the swap are refused with `errno`.
    pub(crate) fn refusing(self, errno: Errno) -> Plain {
        Plain { no_exclusive: Some(errno), no_swap: Some(errno), ..self }
    }

    /// The swap alone is refused with `errno`.
    pub(crate) fn refusing_swap(self, errno: Errno) -> Plain {
        Plain { no_swap: Some(errno), ..self }
    }

    /// Nobody can tell which file system it is.
    pub(crate) fn untold(self, errno: Errno) -> Plain {
        Plain { untold: Some(errno), ..self }
    }

    /// From the `nth` call on, from 1, every call answers `ENXIO` and does nothing, every look too.
    pub(crate) fn gone_from(self, nth: usize) -> Plain {
        Plain { gone: Some((nth, false)), ..self }
    }

    /// As `gone_from`, but the `nth` call is still done.
    pub(crate) fn gone_once_done(self, nth: usize) -> Plain {
        Plain { gone: Some((nth, true)), ..self }
    }

    /// Runs `act` right before the `nth` call, from 1.
    pub(crate) fn before(self, nth: usize, act: impl Fn() + Send + Sync + 'static) -> Plain {
        self.acting(When::Before, nth, act)
    }

    /// Runs `act` right after the `nth` call, from 1.
    pub(crate) fn after(self, nth: usize, act: impl Fn() + Send + Sync + 'static) -> Plain {
        self.acting(When::After, nth, act)
    }

    /// The `nth` call, from 1, a rename by paths or our empty file, is done and answers an error, as a disk that drops out
    /// may.
    pub(crate) fn denying(self, nth: usize) -> Plain {
        Plain { denied: Some(nth), ..self }
    }

    /// The `nth` rename onto a free name, from 1, fails.
    pub(crate) fn failing(mut self, nth: usize, errno: Errno) -> Plain {
        self.failing.push(Failing { nth, errno, is_done: false });
        self
    }

    /// The `nth` rename onto a free name, from 1, is done and answers an error.
    pub(crate) fn failing_once_done(mut self, nth: usize, errno: Errno) -> Plain {
        self.failing.push(Failing { nth, errno, is_done: true });
        self
    }

    /// No empty file of ours can be removed.
    pub(crate) fn no_removal(self) -> Plain {
        Plain { no_removal: true, ..self }
    }

    /// Our empty file is removed, and the answer is an error.
    pub(crate) fn removing_once_done(self) -> Plain {
        Plain { denied_removal: true, ..self }
    }

    fn acting(mut self, when: When, nth: usize, act: impl Fn() + Send + Sync + 'static) -> Plain {
        self.acts.push((when, nth, Box::new(act)));
        self
    }

    /// What was asked for so far, in order, refused or not: an act for a call that never came proves nothing.
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub(super) fn file_system(&self) -> Result<&'static str, Errno> {
        self.untold.map_or(Ok(self.file_system), Err)
    }

    /// A rename by paths.
    pub(super) fn done(
        &self,
        call: Call,
        (from, to): (&Admitted, &Admitted),
        rename: fn(&Admitted, &Admitted) -> Result<(), RenameError>,
    ) -> Result<(), RenameError> {
        self.asked(call, |nth| {
            if self.is_deaf(nth) {
                return Err(RenameError::Io(Errno::NXIO.into()));
            }
            let refusal = match call {
                Call::Exclusive => self.no_exclusive,
                Call::Swap => self.no_swap,
                _ => None,
            };
            if let Some(refusal) = refusal {
                let is_taken = call == Call::Exclusive && fs::symlink_metadata(to.path()).is_ok();
                return Err(if is_taken { RenameError::Exists } else { RenameError::Io(refusal.into()) });
            }
            let failing = if call == Call::Exclusive { self.begin() } else { None };
            if let Some(failing) = failing.filter(|failing| !failing.is_done) {
                return Err(RenameError::Io(failing.errno.into()));
            }
            let is_kept = call == Call::Case && self.unkept == Unkept::CaseAndLock;
            let done = if is_kept { Ok(()) } else { rename(from, to) };
            if done.is_ok() && self.another_inode {
                renewed_at(to);
                // After a swap the other one is here; after a change of case it is the same one.
                let inode = |item: &Admitted| fs::symlink_metadata(item.path()).ok().map(|now| now.ino());
                if inode(from) != inode(to) {
                    renewed_at(from);
                }
            }
            let denied = (self.denied == Some(nth)).then_some(Errno::IO);
            let denied = denied.or(failing.map(|failing| failing.errno)).or(self.is_last(nth).then_some(Errno::NXIO));
            denied.map_or(done, |errno| Err(RenameError::Io(errno.into())))
        })
    }

    /// The empty file that takes a name.
    pub(super) fn made(&self, make: impl FnOnce() -> Result<OwnedFd, Errno>) -> Result<OwnedFd, Errno> {
        self.asked(Call::Empty, |nth| {
            if self.is_deaf(nth) {
                return Err(Errno::NXIO);
            }
            let empty = make()?;
            if self.denied == Some(nth) {
                return Err(Errno::IO);
            }
            if self.is_last(nth) { Err(Errno::NXIO) } else { Ok(empty) }
        })
    }

    /// The plain rename onto the name `to`.
    pub(super) fn renamed(
        &self,
        to: (BorrowedFd<'_>, &OsStr),
        rename: impl FnOnce() -> Result<(), Errno>,
    ) -> Result<(), Errno> {
        self.asked(Call::Onto, |nth| {
            if self.is_deaf(nth) {
                return Err(Errno::NXIO);
            }
            let failing = self.begin();
            if let Some(failing) = failing.filter(|failing| !failing.is_done) {
                return Err(failing.errno);
            }
            rename()?;
            if self.another_inode {
                renewed(to);
            }
            let denied = failing.map(|failing| failing.errno).or(self.is_last(nth).then_some(Errno::NXIO));
            denied.map_or(Ok(()), Err)
        })
    }

    /// One more rename onto a free name; how it fails, if it does.
    fn begin(&self) -> Option<&Failing> {
        let mut begun = self.begun.lock().unwrap();
        *begun += 1;
        self.failing.iter().find(|failing| failing.nth == *begun)
    }

    /// The disk is gone by the `nth` call, which does nothing.
    fn is_deaf(&self, nth: usize) -> bool {
        self.gone.is_some_and(|(from, is_done)| nth > from || (nth == from && !is_done))
    }

    /// The disk goes with the `nth` call, which is done.
    fn is_last(&self, nth: usize) -> bool {
        self.gone == Some((nth, true))
    }

    fn is_gone(&self) -> bool {
        self.gone.is_some_and(|(from, _)| self.calls().len() >= from)
    }

    /// A look of the deletion point.
    pub(super) fn looked<T>(&self, look: impl FnOnce() -> Result<T, Errno>) -> Result<T, Errno> {
        if self.is_gone() { Err(Errno::NXIO) } else { look() }
    }

    /// The removal of our empty file.
    pub(super) fn removed(&self, remove: impl FnOnce() -> Result<(), Errno>) -> Result<(), Errno> {
        if self.is_gone() {
            return Err(Errno::NXIO);
        }
        if self.no_removal {
            return Err(Errno::IO);
        }
        let removed = remove();
        if self.denied_removal { Err(Errno::IO) } else { removed }
    }

    /// The flags of the file at `path` were set: an empty one has another inode by that too; the lock goes where the
    /// disk does not keep it.
    pub(crate) fn flags_set(&self, path: &Path) {
        if self.unkept == Unkept::CaseAndLock {
            let flags = fs::symlink_metadata(path).unwrap().st_flags();
            let file = File::open(path).unwrap();
            set_flags(file.as_fd(), flags & !commander_macos::UF_IMMUTABLE).unwrap();
        }
        if self.another_inode
            && let Ok(folder) = folder_itself(path.parent().unwrap())
        {
            renewed((folder.as_fd(), path.file_name().unwrap()));
        }
    }

    /// One call, with what the test does right before and after it.
    fn asked<T>(&self, call: Call, answer: impl FnOnce(usize) -> T) -> T {
        let nth = {
            let mut calls = self.calls.lock().unwrap();
            calls.push(call);
            calls.len()
        };
        self.act(When::Before, nth);
        let answered = answer(nth);
        self.act(When::After, nth);
        answered
    }

    fn act(&self, now: When, nth: usize) {
        self.acts.iter().filter(|(when, at, _)| (*when, *at) == (now, nth)).for_each(|(_, _, act)| act());
    }
}

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plain")
            .field("file_system", &self.file_system)
            .field("another_inode", &self.another_inode)
            .finish_non_exhaustive()
    }
}

/// `renewed` by a path, when its folder is there.
fn renewed_at(item: &Admitted) {
    let Ok(folder) = folder_itself(item.path().parent().unwrap()) else { return };
    renewed((folder.as_fd(), item.path().file_name().unwrap()));
}

/// An empty file at a name is another one from here on, alike in all but its inode.
fn renewed((folder, name): (BorrowedFd<'_>, &OsStr)) {
    let Ok(was) = statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) else { return };
    if was.st_size != 0 || was.st_mode & 0o170_000 != 0o100_000 {
        return;
    }
    let old = File::from(openat(folder, name, OFlags::RDONLY | OFlags::NOFOLLOW, Mode::empty()).unwrap());
    let was = old.metadata().unwrap();
    set_flags(old.as_fd(), 0).unwrap();
    remove_at(folder, name, Removal::File).unwrap();
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW;
    let new = File::from(openat(folder, name, flags, Mode::RUSR | Mode::WUSR).unwrap());
    let dates = FileTimes::new().set_modified(was.modified().unwrap()).set_created(was.created().unwrap());
    new.set_times(dates).unwrap();
    new.set_permissions(Permissions::from_mode(was.mode())).unwrap();
    set_flags(new.as_fd(), was.st_flags()).unwrap();
}
