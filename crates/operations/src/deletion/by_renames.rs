//! A Replace on a disk without a swap (FAT, exFAT and HFS+, and any disk that refuses one with `ENOTSUP`): the old item
//! goes aside under a hidden name, the new one takes the name, the old one takes the path the new one came from, which
//! is what a swap leaves. Each of the three is `rename_new`, which never replaces, so between any two of them both
//! items are whole; where it stops, the answer names where the old one is. Nothing here removes anything.
//!
//! A rename that failed may have been done, so both its places are looked at before anything follows, in the folders
//! opened once: a disk that goes meanwhile is never looked for in a folder of the Mac's own.

use std::os::fd::{AsFd, BorrowedFd};
use std::path::PathBuf;

use commander_core::{RunTrace, TraceAct, TraceResult, TraceStep};
use rustix::io::Errno;

use super::by_name::{At, io_error, place_of};
use super::{Looks, RenameError, Renames, Swapped, folder_itself, rename_looking};
use crate::Admitted;
use crate::executor::became::{Became, what_became};
use crate::executor::walk::Itself;
use crate::steps::paths;

/// A path of the Replace, and its name in its opened folder.
#[derive(Clone, Copy)]
struct Place<'a> {
    path: &'a Admitted,
    at: At<'a>,
}

/// What became of one of the renames.
enum Went {
    Done,
    /// Not done, for this error.
    Stayed(RenameError),
    /// Another item is at the new place, and nothing at the old one.
    Another(RenameError),
    /// Nobody can tell: no act follows.
    Unknown(RenameError),
}

struct Replace<'a> {
    renames: &'a Renames,
    trace: &'a RunTrace,
    /// The volume has `._` files: a name is looked at before it is taken.
    sidecars: bool,
    new: Place<'a>,
    old: Place<'a>,
    aside: Place<'a>,
}

/// `swap` where the disk has none; `opened` is the folder of `old`, on a volume with `._` files when `sidecars`.
pub(super) fn replace(
    renames: &Renames,
    trace: &RunTrace,
    (new, old): (&Admitted, &Admitted),
    (opened, sidecars): (BorrowedFd<'_>, bool),
    answered: &Itself,
    aside: impl FnOnce() -> Option<Admitted>,
) -> Result<Swapped, RenameError> {
    let (Some((new_folder, new_name)), Some((old_folder, old_name))) = (place_of(new), place_of(old)) else {
        return Err(io_error(Errno::INVAL));
    };
    let new_folder = folder_itself(new_folder).map_err(io_error)?;
    let Some(aside) = aside() else { return Err(io_error(Errno::EXIST)) };
    let Some((_, aside_name)) = place_of(&aside).filter(|(folder, _)| *folder == old_folder) else {
        return Err(io_error(Errno::INVAL));
    };
    let replace = Replace {
        renames,
        trace,
        sidecars,
        new: Place { path: new, at: (new_folder.as_fd(), new_name) },
        old: Place { path: old, at: (opened, old_name) },
        aside: Place { path: &aside, at: (opened, aside_name) },
    };
    replace.run(answered)
}

impl Replace<'_> {
    fn run(&self, answered: &Itself) -> Result<Swapped, RenameError> {
        let new = self.look(self.new).map_err(io_error)?.ok_or_else(|| io_error(Errno::NOENT))?;
        let same = self.look(self.old).map_err(io_error)? == Some(*answered);
        let looked = TraceResult::Same { same };
        self.trace.step(|| TraceStep::new(TraceAct::Look("answered"), paths(&[self.old.path]), looked));
        if !same {
            return Err(RenameError::Exists);
        }
        match self.rename(self.old, self.aside, answered, Looks::of(self.sidecars)) {
            // Whatever it was that went, the look below tells.
            Went::Done | Went::Another(RenameError::Io(_)) => {}
            // The hidden name was taken: nobody is asked about that one.
            Went::Stayed(RenameError::Exists) => return Err(io_error(Errno::EXIST)),
            Went::Stayed(error) | Went::Another(error) => return Err(error),
            // It may still be at its name.
            Went::Unknown(error) => return Err(self.unknown(false, error, self.old)),
        }
        let went = match self.look(self.aside) {
            Ok(Some(went)) if went.is_renamed_from(answered) => went,
            Ok(Some(another)) => return Err(self.give_back(&another, RenameError::Exists)),
            // Somebody took it away: nothing of it hides.
            Ok(None) => return Err(RenameError::Exists),
            Err(errno) => return Err(self.unknown(false, io_error(errno), self.old)),
        };
        match self.rename(self.new, self.old, &new, Looks::of(self.sidecars)) {
            Went::Done => {}
            Went::Stayed(error) | Went::Another(error) => return Err(self.give_back(&went, error)),
            // The old one was seen aside: only the new one's place is unknown.
            Went::Unknown(error) => return Err(self.unknowing(false, error)),
        }
        match self.rename(self.aside, self.new, &went, Looks::of(self.sidecars)) {
            Went::Done => Ok(Swapped::ByRenames),
            Went::Stayed(error) | Went::Another(error) => Err(self.left_aside(true, error, None)),
            // It may be where the new one was.
            Went::Unknown(error) => Err(self.unknown(true, error, self.new)),
        }
    }

    fn look(&self, place: Place<'_>) -> Result<Option<Itself>, Errno> {
        Ok(self.renames.look(place.at)?.as_ref().map(Itself::of_stat))
    }

    /// `item` goes from one place to the other, which is free, `looks` saying what is looked for there first.
    fn rename(&self, from: Place<'_>, to: Place<'_>, item: &Itself, looks: Looks) -> Went {
        let error = match rename_looking(self.renames, self.trace, (from.path, to.path), looks) {
            Ok(()) => return Went::Done,
            Err(RenameError::Exists) => return Went::Stayed(RenameError::Exists),
            // Nothing was renamed: the look came before any act.
            Err(error @ RenameError::Sidecar(_)) => return Went::Stayed(error),
            Err(error) => error,
        };
        match what_became(self.trace, &self.look(from), &self.look(to), item) {
            Became::Done => Went::Done,
            Became::NotDone => Went::Stayed(error),
            Became::Another => Went::Another(error),
            Became::Unknown => Went::Unknown(error),
        }
    }

    /// `item`, which is aside, gets its name back, if nothing took it; the answer of the Replace that stopped for
    /// `error`. It held that very name a moment ago, so nothing among the `._` files is looked for: neither its `x` nor
    /// a `._x` that lies alone, which the system deals with as in Finder.
    fn give_back(&self, item: &Itself, error: RenameError) -> RenameError {
        let looks = if self.sidecars { Looks::Back } else { Looks::Nothing };
        match self.rename(self.aside, self.old, item, looks) {
            Went::Done => error,
            Went::Stayed(back) | Went::Another(back) => self.left_aside(false, error, empty_of(&back)),
            Went::Unknown(_) => self.unknown(false, error, self.old),
        }
    }

    /// Nobody can look any more, after a rename that may have moved the old item from its hidden place to `or_at`: the
    /// answer names both.
    fn unknown(&self, placed: bool, error: RenameError, or_at: Place<'_>) -> RenameError {
        match self.unknowing(placed, error) {
            RenameError::LeftAside { path, placed, error, .. } => RenameError::LeftAside {
                path,
                or_at: Some(or_at.path.path().to_path_buf()),
                placed,
                empty: None,
                error,
            },
            error => error,
        }
    }

    /// Nobody can look any more. What lies where an empty file of ours was may be the whole new item by now, so it is
    /// not called one.
    fn unknowing(&self, placed: bool, error: RenameError) -> RenameError {
        match self.left_aside(placed, error, None) {
            RenameError::LeftAside { path, placed, error, .. } => {
                RenameError::LeftAside { path, or_at: None, placed, empty: None, error }
            }
            error => error,
        }
    }

    /// The old item is aside, for `error`, an empty file of ours beside it at `empty`, or where `error` says.
    fn left_aside(&self, placed: bool, error: RenameError, empty: Option<PathBuf>) -> RenameError {
        let path = self.aside.path.path().to_path_buf();
        let empty = empty_of(&error).or(empty);
        let error = match error {
            RenameError::Exists | RenameError::Sidecar(_) => Errno::EXIST.into(),
            RenameError::Io(error) | RenameError::LeftEmpty { error, .. } | RenameError::LeftAside { error, .. } => {
                error
            }
            // Only a change of case answers it, never a rename here.
            RenameError::CaseNotTaken { .. } => Errno::IO.into(),
        };
        RenameError::LeftAside { path, or_at: None, placed, empty, error }
    }
}

/// Where a rename left an empty file of ours.
fn empty_of(error: &RenameError) -> Option<PathBuf> {
    if let RenameError::LeftEmpty { path, .. } = error { Some(path.clone()) } else { None }
}
