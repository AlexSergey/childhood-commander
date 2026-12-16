//! The file this run wrote under a hidden name, told by the handle it keeps on it: a name proves nothing, as another
//! program may put a file there at any time, and nor does an inode read earlier, as a freed one may be given to the
//! next file. Only that very file is removed or gets its real name.

use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::Path;

use commander_core::{LineKind, REPORT_KEPT_ANOTHER, REPORT_KEPT_TEMPORARY, TextArg};

use super::conflict::{lock_again, open_as_itself};
use super::walk::Itself;
use super::{Run, said};
use crate::Admitted;
use crate::deletion;

/// A file or a link this run wrote, held open.
pub(super) struct Ours {
    file: File,
    /// What it was once it was whole.
    whole: Option<Itself>,
}

impl Ours {
    /// What this run just made at `path`.
    pub(super) fn made_at(path: &Path) -> io::Result<Ours> {
        Ok(Ours::of(File::from(open_as_itself(path)?)))
    }

    /// The file that this run made and has open.
    pub(super) fn of(file: File) -> Ours {
        Ours { file, whole: None }
    }

    pub(super) fn file(&self) -> &File {
        &self.file
    }

    /// Every byte of it is written: one of another size from here on was written to by somebody else.
    pub(super) fn is_whole_now(&mut self) -> io::Result<()> {
        self.whole = Some(Itself::of(&self.file.metadata()?));
        Ok(())
    }

    /// `now`, just looked at, is this very file. Its date is not compared: a sync may have rounded it.
    pub(super) fn is(&self, now: &Itself) -> bool {
        self.is_one_with(now) && self.whole.is_none_or(|whole| whole.is_one_with(now))
    }

    /// `now` is another file for sure; a handle that cannot be asked, as that of a share that went, tells nothing.
    fn is_other_than(&self, now: &Itself) -> bool {
        self.file.metadata().is_ok_and(|held| Itself::of(&held).identity() != now.identity())
    }

    /// `now` is this very file, whatever somebody wrote to it.
    fn is_one_with(&self, now: &Itself) -> bool {
        self.file.metadata().is_ok_and(|held| Itself::of(&held).identity() == now.identity())
    }
}

/// The temporary file of `name` removed through the deletion point, when what is at `temp`, looked at right before, is
/// `ours`, as it was written. Whatever else is there stays, and a line names its hidden path: another program's file is
/// never called a copy of ours, as its owner would delete it. Only a name at which nothing is needs no line; a look
/// that failed tells nothing. `ours` is closed before it goes: a share may refuse to remove an open file.
pub(super) fn discard(run: &mut Run<'_>, name: &Path, temp: &Admitted, ours: Option<Ours>) {
    let is_gone = |look: &io::Result<Itself>| look.as_ref().is_err_and(|error| error.kind() == ErrorKind::NotFound);
    let now = Itself::at(temp.path());
    if is_gone(&now) {
        return;
    }
    let key = match (&now, ours) {
        (Ok(now), Some(ours)) if ours.is(now) => {
            drop(ours);
            if deletion::remove(temp, now.kind().removal()).is_ok() || is_gone(&Itself::at(temp.path())) {
                return;
            }
            REPORT_KEPT_TEMPORARY
        }
        (Ok(now), Some(ours)) if ours.is_other_than(now) => REPORT_KEPT_ANOTHER,
        _ => REPORT_KEPT_TEMPORARY,
    };
    let at = TextArg::Path(temp.path().to_string_lossy().into_owned());
    run.has_changed = true;
    run.line(LineKind::Failed, said(key, name).with("kept", at));
}

/// The lock that `was` had before its Replace set back on it alone, at `path` if it is there. One that cannot be locked
/// again is whole all the same.
pub(super) fn relock(run: &Run<'_>, path: &Path, was: &Itself, flags: Option<u32>) {
    if let Some(flags) = flags {
        lock_again(run.system, path, was, flags);
    }
}
