//! The old item of a Replace, hidden at the temporary name from the swap on: it goes once the new one is on the disk
//! for good, and only while it is still the one that was put aside; else it gets a visible name and a line. It is never
//! left hidden in silence.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{LineKind, REPORT_KEPT_REPLACED, TextArg};

use super::super::conflict::{free_exact, restore_flags};
use super::super::make::taken_names;
use super::super::transfer::{Stamp, stamp};
use super::super::walk::{FoundKind, look};
use super::super::{Run, said};
use super::{Placed, remember};
use crate::Role;
use crate::deletion::{self, Removal, rename_new};

/// The old item of a Replace.
#[derive(Debug)]
pub(in crate::executor) struct OldItem {
    hidden: PathBuf,
    /// The name it had, the new item's now.
    target: PathBuf,
    removal: Removal,
    /// What it was right after the swap.
    stamp: Option<Stamp>,
    /// The flags it had, when its lock was cleared for the swap.
    locked: Option<u32>,
}

impl OldItem {
    /// What the swap just put at `hidden`, `target` before.
    pub(in crate::executor) fn swapped(hidden: &Path, target: &Path, removal: Removal, locked: Option<u32>) -> OldItem {
        let (hidden, target, stamp) = (hidden.to_path_buf(), target.to_path_buf(), stamp(hidden));
        OldItem { hidden, target, removal, stamp, locked }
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
/// place) and it is untouched; one that is gone already needs nothing. Else, and when the removal fails, it is kept.
pub(in crate::executor) fn put_away(run: &mut Run<'_>, placed: &mut Placed, old: &OldItem, is_replaced: bool) {
    if is_replaced {
        if look(&old.hidden).is_err_and(|error| error.kind() == ErrorKind::NotFound) {
            return;
        }
        if old.is_untouched()
            && let Ok(admitted) = run.admit(&old.hidden, Role::Existing)
            && deletion::remove(&admitted, old.removal).is_ok()
        {
            return;
        }
    }
    keep(run, placed, old);
}

/// `old` stays: it is given back a visible free name of its own (its exact name numbered, never a lossy text) by the
/// exclusive rename, remembered in `placed`, with the lock it had, and a line says where it is; when that fails, the
/// line names its hidden path.
fn keep(run: &mut Run<'_>, placed: &mut Placed, old: &OldItem) {
    let hidden = run.admit(&old.hidden, Role::Existing).ok();
    let visible = hidden.and_then(|hidden| {
        let to = run.admit(&visible_name(&old.target)?, Role::New).ok()?;
        rename_new(&hidden, &to).ok().map(|()| to.path().to_path_buf())
    });
    let at = visible.as_deref().unwrap_or(&old.hidden);
    remember(placed, at);
    if let Some(flags) = old.locked
        && old.stamp.zip(stamp(at)).is_some_and(|(then, now)| now.is_one_with(then))
    {
        let _ = restore_flags(at, flags);
    }
    kept_at(run, &old.target, at);
}

/// A free name in `target`'s folder for the old item of that name: its exact name numbered; none for a name that is not
/// UTF-8 or when the folder cannot be read.
fn visible_name(target: &Path) -> Option<PathBuf> {
    let (folder, name) = (target.parent()?, target.file_name()?.to_str()?);
    let free = free_exact(name, FoundKind::File, &taken_names(folder).ok()?)?;
    Some(folder.join(free))
}

/// The line of an old item a Replace could not remove, kept at `at`.
pub(in crate::executor) fn kept_at(run: &mut Run<'_>, target: &Path, at: &Path) {
    let text = said(REPORT_KEPT_REPLACED, target).with("kept", TextArg::Path(at.to_string_lossy().into_owned()));
    run.line(LineKind::Failed, text);
}

#[cfg(test)]
mod tests {
    use std::fs;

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
        OldItem::swapped(hidden, target, Removal::File, None)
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
