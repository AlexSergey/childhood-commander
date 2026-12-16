//! The old item of a Replace, hidden at the temporary name from the swap on: it goes once the new one is on the disk
//! for good, and only while it is still the one that was put aside; else it gets a visible name and a line. It is never
//! left hidden in silence.

use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{
    CopyError, DestinationLimits, LineKind, REPORT_KEPT_REPLACED, REPORT_KEPT_REPLACED_UNKNOWN,
    REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED, REPORT_LEFT_ASIDE, REPORT_LEFT_EITHER, TextArg,
};

use super::super::became::{Became, became, swap_became};
use super::super::conflict::free_exact;
use super::super::make::taken_names;
use super::super::ours::relock;
use super::super::temp_name::free_old_name;
use super::super::transfer::{Stamp, stamp};
use super::super::walk::{FoundKind, Itself, look};
use super::super::{Run, said};
use super::{Placed, remember};
use crate::deletion::{self, RenameError, rename_new};
use crate::disk_copier::io_error;
use crate::sidecar::Clash;
use crate::{Admitted, Role};

/// The old item of a Replace.
#[derive(Debug)]
pub(in crate::executor) struct OldItem {
    hidden: PathBuf,
    /// The name it had, the new item's now.
    target: PathBuf,
    /// What it was right before the swap.
    was: Itself,
    /// What it was right after the swap; none when another item was there by then, or it could not be read.
    stamp: Option<Stamp>,
    /// The flags it had, when its lock was cleared for the swap.
    locked: Option<u32>,
}

impl OldItem {
    /// What the swap just put at `hidden`, `was` at `target` right before. Another item there has no stamp: it is never
    /// removed, and gets a visible name.
    pub(in crate::executor) fn swapped(hidden: &Path, target: &Path, was: &Itself, locked: Option<u32>) -> OldItem {
        // One look tells whether it is the one, and is its stamp.
        let now = fs::symlink_metadata(hidden).ok().filter(|now| Itself::of(now).is_renamed_from(was));
        let stamp = now.map(|now| Stamp::of(&now));
        OldItem { hidden: hidden.to_path_buf(), target: target.to_path_buf(), was: *was, stamp, locked }
    }

    pub(super) fn is_in(&self, folder: &Path) -> bool {
        self.hidden.parent() == Some(folder)
    }

    /// Still the item that was put aside, not written since. Its status change is not compared: a program that only
    /// looks at files may touch it.
    fn is_untouched(&self) -> bool {
        self.stamp.zip(stamp(&self.hidden)).is_some_and(|(then, now)| now.is_as(then, true))
    }
}

/// `old` removed through the deletion point when its new item stands (`is_replaced`: it is on the disk for good, in its
/// place) and it is untouched; one that is gone already needs nothing, while its folder is still on the run's disk.
/// Else, and when the removal fails, it is kept: one on a disk that went is said where it hides.
pub(in crate::executor) fn put_away(run: &mut Run<'_>, placed: &mut Placed, old: &OldItem, is_replaced: bool) {
    if is_replaced {
        let is_gone = look(&old.hidden).is_err_and(|error| error.kind() == ErrorKind::NotFound);
        if is_gone && old.hidden.parent().is_some_and(|folder| run.still_on_the_disk(folder).is_ok()) {
            return;
        }
        if old.is_untouched()
            && let Ok(admitted) = run.admit(&old.hidden, Role::Existing)
            && deletion::remove(&run.trace, &admitted, old.was.kind().removal()).is_ok()
        {
            return;
        }
    }
    keep(run, placed, old);
}

/// `old` stays: it gets a visible name (`show`), and a line says where it is; when it gets none, the line names its
/// hidden path.
fn keep(run: &mut Run<'_>, placed: &mut Placed, old: &OldItem) {
    // The item the user answered about, whatever was done to it since: the lock is its own.
    let is_old = |now: &Metadata| {
        old.stamp.is_some_and(|then| Stamp::of(now).is_one_with(then))
            || Itself::of(now).identity() == old.was.identity()
    };
    match show(run, placed, (&old.hidden, &old.target), is_old, old.locked) {
        Shown::At(at) => kept_at(run, &old.target, &at),
        Shown::Either(visible) => left_either(run, placed, &old.target, (&old.hidden, &visible)),
    }
}

/// The old item `was` of a Replace of `target` that stopped lies at `aside`, or at `or_at` when nobody could look after
/// a rename that may have moved it there: both are looked at now. It gets a visible free name when it can, its lock
/// back, and the line that says where it is; both places are named when neither look tells. Remembered in `placed`.
/// One back at `target` is in its place: it has its lock again, and the failure is said by its caller.
pub(in crate::executor) fn left_aside(
    run: &mut Run<'_>,
    placed: &mut Placed,
    (target, aside, or_at): (&Path, &Path, Option<&Path>),
    was: &Itself,
    locked: Option<u32>,
) {
    let is_old = |now: &Metadata| {
        let now = Itself::of(now);
        now.is_renamed_from(was) || now.identity() == was.identity()
    };
    let at = match or_at.map(|other| (other, holds(aside, is_old), holds(other, is_old))) {
        None | Some((_, Some(true), Some(false))) => aside,
        Some((other, Some(false), Some(true))) => other,
        Some((_, Some(false), Some(false))) => return lost(run, target, locked),
        Some((other, ..)) => {
            for at in [aside, other] {
                relock(run, at, was, locked);
            }
            return left_either(run, placed, target, (aside, other));
        }
    };
    if at == target {
        return relock(run, target, was, locked);
    }
    match show(run, placed, (at, target), is_old, locked) {
        Shown::At(at) => aside_at(run, target, &at),
        Shown::Either(visible) => left_either(run, placed, target, (at, &visible)),
    }
}

/// Whether what is at `path` `is_old`: nothing there is not; `None` when it cannot be looked at.
fn holds(path: &Path, is_old: impl Fn(&Metadata) -> bool) -> Option<bool> {
    match fs::symlink_metadata(path) {
        Ok(now) => Some(is_old(&now)),
        Err(error) if error.kind() == ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

/// The old item of a Replace of `target` was not removed, and it is no longer anywhere it was put: its line, which says
/// that the lock taken off it for the Replace (`locked`) could not be set back, as nobody knows where it is.
pub(in crate::executor) fn lost(run: &mut Run<'_>, target: &Path, locked: Option<u32>) {
    let key = if locked.is_some() { REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED } else { REPORT_KEPT_REPLACED_UNKNOWN };
    run.has_changed = true;
    run.line(LineKind::Failed, said(key, target));
}

/// Where an old item is after the try to show it.
enum Shown {
    At(PathBuf),
    /// Nobody can tell: at its hidden path, or at this visible one.
    Either(PathBuf),
}

/// What our renames put at `hidden` is given back a visible free name beside `target` (its exact name numbered, never a
/// lossy text) by the exclusive rename, with the lock it had when it `is_old`, and is remembered in `placed` as it is
/// after that: the flags of an empty file give it another inode on FAT. One try; where it is then.
fn show(
    run: &mut Run<'_>,
    placed: &mut Placed,
    (hidden, target): (&Path, &Path),
    is_old: impl Fn(&Metadata) -> bool,
    locked: Option<u32>,
) -> Shown {
    let Ok(now) = fs::symlink_metadata(hidden) else { return Shown::At(hidden.to_path_buf()) };
    let before = Itself::of(&now);
    let shown = renamed_beside(run, placed, (hidden, &before), target);
    let maybe_at = match &shown {
        Shown::At(at) => [Some(at.as_path()), None],
        Shown::Either(visible) => [Some(hidden), Some(visible.as_path())],
    };
    for at in maybe_at.into_iter().flatten() {
        if is_old(&now) {
            relock(run, at, &before, locked);
        }
        remember(placed, at);
    }
    shown
}

/// `before`, at `hidden`, renamed to a visible free name beside `target`, also when the disk answers an error and it was
/// done all the same.
fn renamed_beside(run: &mut Run<'_>, placed: &mut Placed, (hidden, before): (&Path, &Itself), target: &Path) -> Shown {
    let stays = || Shown::At(hidden.to_path_buf());
    let Ok(from) = run.admit(hidden, Role::Existing) else { return stays() };
    let Some(to) = visible_name(target).and_then(|name| run.admit(&name, Role::New).ok()) else { return stays() };
    let visible = to.path().to_path_buf();
    let error = match rename_new(run.renames, &run.trace, &from, &to, run.sidecars_of(to.path())) {
        Ok(()) => return Shown::At(visible),
        Err(RenameError::Exists | RenameError::Sidecar(_)) => return stays(),
        Err(error) => error,
    };
    match became(&run.trace, hidden, &visible, before) {
        Became::Done => return Shown::At(visible),
        Became::Unknown => return Shown::Either(visible),
        Became::NotDone | Became::Another => {}
    }
    if let RenameError::LeftEmpty { path, .. } = error {
        remember(placed, &path);
        run.left_empty(&path);
    }
    stays()
}

/// A free name in `target`'s folder for the old item of that name: its exact name numbered; none for a name that is not
/// UTF-8 or when the folder cannot be read.
fn visible_name(target: &Path) -> Option<PathBuf> {
    let (folder, name) = (target.parent()?, target.file_name()?.to_str()?);
    let free = free_exact(name, FoundKind::File, &taken_names(folder).ok()?)?;
    Some(folder.join(free))
}

/// The hidden path for the old item of a Replace of `target`, where the disk has no swap; nothing is there.
pub(in crate::executor) fn free_aside(run: &Run<'_>, target: &Path, limits: &DestinationLimits) -> Option<Admitted> {
    run.admit(&free_old_name(target, run.number, limits)?, Role::New).ok()
}

/// What a swap that failed means for the Replace of one item. All that stayed aside is said, remembered, and has its
/// lock again.
pub(in crate::executor) enum Stopped {
    /// Another item is at the name: it is asked about.
    Taken,
    /// Nothing was changed; another try may help.
    Unchanged(CopyError),
    /// The new one is where it was. No other try follows.
    Failed(CopyError),
    /// It was done, whatever the disk says: both items stay. The old one is not said yet.
    Done(CopyError),
    /// Nobody knows: the old one may be where the new one was, so what is there is neither touched nor called a part
    /// of the new one. Both places are said.
    Unknown(CopyError),
    /// The new one has the name, and the old one is aside: what is where the new one was is not touched.
    Placed,
    /// Nothing was changed: a `._` file is in the way of the name. The item is left out, nothing asked.
    Sidecar(Clash),
}

/// The swap of `new`, at `from`, with the old item `was` of `target` failed with `error`. `locked`: the flags it had.
pub(in crate::executor) fn stopped(
    run: &mut Run<'_>,
    placed: &mut Placed,
    error: RenameError,
    (from, new): (&Path, &Itself),
    (target, was, locked): (&Path, &Itself, Option<u32>),
) -> Stopped {
    match error {
        RenameError::Exists => {
            relock(run, target, was, locked);
            Stopped::Taken
        }
        RenameError::Sidecar(clash) => {
            relock(run, target, was, locked);
            Stopped::Sidecar(clash)
        }
        // Only a change of case answers it, never a swap: nothing was changed.
        error @ RenameError::CaseNotTaken { .. } => {
            relock(run, target, was, locked);
            Stopped::Unchanged(run.not_renamed(error))
        }
        RenameError::LeftEmpty { path, error } => {
            relock(run, target, was, locked);
            remember(placed, &path);
            run.left_empty(&path);
            Stopped::Failed(io_error(&error))
        }
        RenameError::LeftAside { path, or_at, placed: is_placed, empty, error } => {
            run.has_changed = true;
            if let Some(empty) = empty {
                remember(placed, &empty);
                run.left_empty(&empty);
            }
            left_aside(run, placed, (target, &path, or_at.as_deref()), was, locked);
            if is_placed { Stopped::Placed } else { Stopped::Failed(io_error(&error)) }
        }
        RenameError::Io(error) => match swap_became(&run.trace, (from, new), (target, was)) {
            Became::NotDone | Became::Another => {
                relock(run, target, was, locked);
                Stopped::Unchanged(io_error(&error))
            }
            Became::Done => {
                run.has_changed = true;
                Stopped::Done(io_error(&error))
            }
            Became::Unknown => {
                for at in [target, from] {
                    relock(run, at, was, locked);
                }
                left_either(run, placed, target, (target, from));
                Stopped::Unknown(io_error(&error))
            }
        },
    }
}

/// The line of the old item of a Replace of `target` that stopped, at `at`.
fn aside_at(run: &mut Run<'_>, target: &Path, at: &Path) {
    let text = said(REPORT_LEFT_ASIDE, target).with("old", TextArg::Path(at.to_string_lossy().into_owned()));
    run.line(LineKind::Failed, text);
}

/// The item that was at `target` is at one of `places`, and nobody can tell at which: the line names both, as either may
/// be the user's only copy of something. What is seen there is remembered in `placed`.
pub(super) fn left_either(run: &mut Run<'_>, placed: &mut Placed, target: &Path, (one, other): (&Path, &Path)) {
    run.has_changed = true;
    for at in [one, other] {
        remember(placed, at);
    }
    let at = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
    run.line(LineKind::Failed, said(REPORT_LEFT_EITHER, target).with("one", at(one)).with("other", at(other)));
}

/// The line of an old item a Replace could not remove, kept at `at`.
pub(in crate::executor) fn kept_at(run: &mut Run<'_>, target: &Path, at: &Path) {
    let text = said(REPORT_KEPT_REPLACED, target).with("kept", TextArg::Path(at.to_string_lossy().into_owned()));
    run.line(LineKind::Failed, text);
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use commander_core::ReportLine;

    use super::*;
    use crate::executor::test_run::with_run;
    use crate::test_sandbox::{TestSandbox, test_sandbox};

    /// `home/dst/<name>` (the new item) and, at its temporary name, a folder holding a file: an old item that
    /// `remove(.., File)` cannot remove.
    fn swapped(name: &str) -> (TestSandbox, PathBuf, PathBuf) {
        let sandbox = test_sandbox();
        let target = sandbox.path("home/dst").join(name);
        let hidden = sandbox.path("home/dst").join(format!(".{name}.ccpart-1-1"));
        fs::create_dir_all(&hidden).unwrap();
        fs::write(hidden.join("inside"), "old").unwrap();
        fs::write(&target, "new").unwrap();
        (sandbox, target, hidden)
    }

    fn kept(target: &Path, at: &Path) -> ReportLine {
        let text = said(REPORT_KEPT_REPLACED, target).with("kept", TextArg::Path(at.to_string_lossy().into_owned()));
        ReportLine { kind: LineKind::Failed, text }
    }

    fn old(hidden: &Path, target: &Path) -> OldItem {
        OldItem {
            hidden: hidden.to_path_buf(),
            target: target.to_path_buf(),
            was: Itself::at(target).unwrap(),
            stamp: stamp(hidden),
            locked: None,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_old_item_that_cannot_be_removed_is_given_back_a_visible_name() {
            let (sandbox, target, hidden) = swapped("a.txt");

            let mut placed = Placed::new();
            let lines = with_run(&sandbox, Vec::new(), |run| {
                put_away(run, &mut placed, &old(&hidden, &target), true);
                run.report.lines.clone()
            });

            let visible = sandbox.path("home/dst/a (2).txt");
            let shown = look(&visible).unwrap();
            assert_eq!(placed, Placed::from([(shown.device, shown.inode)]));
            assert_eq!(lines, [kept(&target, &visible)]);
            assert_eq!(fs::read_to_string(visible.join("inside")).unwrap(), "old");
            assert!(fs::symlink_metadata(&hidden).is_err());
        }

        #[test]
        fn an_old_item_that_could_not_be_looked_at_after_the_swap_is_never_removed() {
            let sandbox = test_sandbox();
            let (target, hidden) = (sandbox.path("home/docs/b.txt"), sandbox.path("home/docs/.b.txt.ccpart-1-1"));
            fs::write(&hidden, "old").unwrap();
            let was = Itself::at(&hidden).unwrap();
            let mode = |mode| fs::set_permissions(sandbox.path("home/docs"), Permissions::from_mode(mode)).unwrap();
            mode(0o000);
            let old = OldItem::swapped(&hidden, &target, &was, None);
            mode(0o755);

            let lines = with_run(&sandbox, Vec::new(), |run| {
                put_away(run, &mut Placed::new(), &old, true);
                run.report.lines.clone()
            });

            let visible = sandbox.path("home/docs/b (2).txt");
            assert_eq!(lines, [kept(&target, &visible)]);
            assert_eq!(fs::read_to_string(&visible).unwrap(), "old");
        }

        #[test]
        fn an_old_item_nobody_can_look_for_is_named_at_both_places() {
            let sandbox = test_sandbox();
            let folder = sandbox.path("home/docs");
            let (target, aside, part) =
                (folder.join("b.txt"), folder.join(".b.txt.ccold-1-1"), folder.join(".b.txt.ccpart-1-1"));
            fs::write(&part, "old").unwrap();
            let was = Itself::at(&part).unwrap();
            let mode = |mode| fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
            mode(0o000);

            let lines = with_run(&sandbox, Vec::new(), |run| {
                left_aside(run, &mut Placed::new(), (&target, &aside, Some(&part)), &was, None);
                run.report.lines.clone()
            });

            mode(0o755);
            let at = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
            let text = said(REPORT_LEFT_EITHER, &target).with("one", at(&aside)).with("other", at(&part));
            assert_eq!(lines, [ReportLine { kind: LineKind::Failed, text }]);
            assert_eq!(fs::read_to_string(&part).unwrap(), "old");
        }

        #[test]
        fn an_old_item_neither_place_holds_says_whether_its_lock_is_lost() {
            let sandbox = test_sandbox();
            let folder = sandbox.path("home/docs");
            let (target, aside, part) =
                (folder.join("b.txt"), folder.join(".b.txt.ccold-1-1"), folder.join(".b.txt.ccpart-1-1"));
            let was = Itself::at(&target).unwrap();
            for (locked, key) in [
                (Some(commander_macos::UF_IMMUTABLE), REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED),
                (None, REPORT_KEPT_REPLACED_UNKNOWN),
            ] {
                let lines = with_run(&sandbox, Vec::new(), |run| {
                    left_aside(run, &mut Placed::new(), (&target, &aside, Some(&part)), &was, locked);
                    run.report.lines.clone()
                });

                assert_eq!(lines, [ReportLine { kind: LineKind::Failed, text: said(key, &target) }], "{locked:?}");
            }
        }

        #[test]
        fn an_old_item_found_at_its_name_is_left_there_without_a_line() {
            let sandbox = test_sandbox();
            let (target, aside) = (sandbox.path("home/docs/b.txt"), sandbox.path("home/docs/.b.txt.ccold-1-1"));
            let was = Itself::at(&target).unwrap();

            let lines = with_run(&sandbox, Vec::new(), |run| {
                left_aside(run, &mut Placed::new(), (&target, &aside, Some(&target)), &was, None);
                run.report.lines.clone()
            });

            assert_eq!(lines, []);
            assert!(target.exists());
            assert!(fs::symlink_metadata(&aside).is_err());
        }

        #[test]
        fn an_old_item_without_a_free_name_is_reported_where_it_hides() {
            let (sandbox, target, hidden) = swapped("a (9999).txt");

            let lines = with_run(&sandbox, Vec::new(), |run| {
                put_away(run, &mut Placed::new(), &old(&hidden, &target), true);
                run.report.lines.clone()
            });

            assert_eq!(lines, [kept(&target, &hidden)]);
            assert!(hidden.join("inside").exists());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_old_item_is_removed() {
            let sandbox = test_sandbox();
            let target = sandbox.path("home/a.txt");
            let hidden = sandbox.path("home/.a.txt.ccpart-1-1");
            fs::write(&hidden, "old").unwrap();

            let lines = with_run(&sandbox, Vec::new(), |run| {
                put_away(run, &mut Placed::new(), &old(&hidden, &target), true);
                run.report.lines.clone()
            });

            assert_eq!(lines, []);
            assert!(fs::symlink_metadata(&hidden).is_err());
        }
    }
}
