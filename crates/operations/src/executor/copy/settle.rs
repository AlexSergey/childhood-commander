//! What goes once the copy that stands for it is on the disk for good: the old file of a Replace, hidden until then, and
//! the source of a move to another volume. Each such copy is handed to the disk before it takes its name (`place`,
//! `file.rs`); here the folders of a group of them are, then one full sync empties the disk's own cache, then what waits
//! goes, in the order it was copied. A full sync takes longer than the copy of a small file, so they share it.

use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use commander_core::{
    CoreKey, LineKind, OperationError, REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_SOURCE_NOT_REMOVED,
    REPORT_WHY_NOT_SETTLED, Text, TextArg, core_text,
};
use rustix::fs::{Mode, OFlags, open};

use super::super::transfer::{Stamp, remove_moved, remove_moved_folder};
use super::super::walk::Found;
use super::super::{Run, said};
use super::{Acting, ItemFailure, count_item, keep_old, put_away_old};
use crate::Role;
use crate::deletion::Removal;
use crate::system::settled;

/// The most that waits for one full sync.
const GROUP: usize = 128;
/// The most bytes of old files and of sources that wait: the disk has no room of theirs until they go.
const GROUP_BYTES: u64 = 64 << 20;

/// What is done once the copies before it are on the disk for good.
#[derive(Debug)]
enum Due {
    /// The old item of a Replace goes, hidden at `hidden` since the copy of `source` took its name `target`.
    Old { hidden: PathBuf, target: PathBuf, removal: Removal, source: PathBuf },
    /// The source of a move goes, if it is as it was when its copy began.
    Source { found: Found, before: Option<Stamp> },
    /// The source of a folder goes, everything in it moved.
    Folder { source: PathBuf },
    /// A top item counts as done, if all of it is.
    Top { source: PathBuf },
}

/// What waits for the disk.
#[derive(Debug, Default)]
pub(super) struct Dues {
    queue: Vec<Due>,
    /// The folders that hold the copies it waits for.
    folders: BTreeSet<PathBuf>,
    bytes: u64,
    /// The sources that went, by device and inode.
    gone: HashSet<(u64, u64)>,
}

impl Dues {
    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// No more should wait.
    pub(super) fn is_full(&self) -> bool {
        self.queue.len() >= GROUP || self.bytes >= GROUP_BYTES
    }

    /// Whether the old item of a Replace hides in `folder`.
    pub(super) fn hides_in(&self, folder: &Path) -> bool {
        self.queue.iter().any(|due| matches!(due, Due::Old { hidden, .. } if hidden.parent() == Some(folder)))
    }

    /// `old`, swapped out of `target` to `hidden` by the copy of `source`.
    pub(super) fn old(&mut self, old: &Found, hidden: &Path, target: &Path, source: &Path) {
        self.wait(target, old.size);
        let (hidden, target, source) = (hidden.to_path_buf(), target.to_path_buf(), source.to_path_buf());
        self.queue.push(Due::Old { hidden, target, removal: old.kind.removal(), source });
    }

    /// The file or the link `found`, `before` when its copy beside `target` began.
    pub(super) fn source(&mut self, found: &Found, before: Option<Stamp>, target: &Path) {
        self.wait(target, found.size);
        self.queue.push(Due::Source { found: found.clone(), before });
    }

    /// The folder `source`, all of it copied to `target`.
    pub(super) fn folder(&mut self, source: &Path, target: &Path) {
        self.wait(target, 0);
        self.queue.push(Due::Folder { source: source.to_path_buf() });
    }

    /// The top item `source`, all of it copied.
    pub(super) fn top(&mut self, source: PathBuf) {
        self.queue.push(Due::Top { source });
    }

    fn wait(&mut self, target: &Path, bytes: u64) {
        self.bytes = self.bytes.saturating_add(bytes);
        if let Some(folder) = target.parent().filter(|folder| !self.folders.contains(*folder)) {
            self.folders.insert(folder.to_path_buf());
        }
    }
}

/// All that waits is done: the copies are put on the disk for good, then what they stand for goes. When that fails,
/// nothing goes: an old item gets a visible name, a source stays, and each has its line. No cancel is looked at: what was
/// copied is finished. A refusal of the reach is handed back once everything has its line.
pub(super) fn settle(run: &mut Run<'_>, acting: &mut Acting<'_>) -> Result<(), OperationError> {
    if acting.dues.is_empty() {
        return Ok(());
    }
    let queue = std::mem::take(&mut acting.dues.queue);
    let folders = std::mem::take(&mut acting.dues.folders);
    acting.dues.bytes = 0;
    let (is_settled, mut refusal) = match on_disk_for_good(run, &acting.plan.destination, &folders) {
        Ok(synced) => (synced.is_ok(), None),
        Err(error) => (false, Some(error)),
    };
    let mut stayed: Vec<PathBuf> = Vec::new();
    for due in queue {
        let whole = |source: &Path| !stayed.iter().any(|kept| kept.starts_with(source));
        let kept = match due {
            Due::Old { hidden, target, removal, source } => {
                let put = if is_settled {
                    put_away_old(run, &mut acting.placed, &hidden, &target, removal)
                } else {
                    keep_old(run, &mut acting.placed, &hidden, &target)
                };
                let is_refused = put.is_err();
                refusal = refusal.or(put.err());
                (is_refused || !is_settled).then_some(source)
            }
            Due::Source { found, before } => {
                let removed = if is_settled {
                    remove_moved(run, &found, before, &mut acting.dues.gone)
                } else {
                    Err(ItemFailure::Fail(not_settled(REPORT_KEPT_SOURCE_NOT_REMOVED, &found.path)))
                };
                let is_kept = removed.is_err();
                match removed {
                    Ok(()) | Err(ItemFailure::Cancelled | ItemFailure::Taken) => {}
                    Err(ItemFailure::Skip(text)) => run.line(LineKind::Skipped, text),
                    Err(ItemFailure::Fail(text)) => run.line(LineKind::Failed, text),
                    Err(ItemFailure::Refused(reason)) => {
                        refusal = refusal.or(Some(OperationError::Refused { reason }));
                    }
                }
                is_kept.then_some(found.path)
            }
            // What is kept in it has its line.
            Due::Folder { source } if !whole(&source) => None,
            Due::Folder { source } if !is_settled => {
                run.line(LineKind::Failed, not_settled(REPORT_KEPT_FOLDER_NOT_REMOVED, &source));
                Some(source)
            }
            Due::Folder { source } => (!remove_moved_folder(run, &source)).then_some(source),
            Due::Top { source } => {
                if whole(&source) {
                    count_item(run, source);
                }
                None
            }
        };
        if let Some(source) = kept {
            acting.not_whole_above(&source);
            stayed.push(source);
        }
    }
    refusal.map_or(Ok(()), Err)
}

/// The entries of `folders`, and of those above them up to `destination`, are on the disk for good, with every file that
/// was handed to the disk before: a folder that the run made is a name in the one above it. The inner error is the
/// disk's, the outer one the reach's.
pub(in crate::executor) fn on_disk_for_good(
    run: &Run<'_>,
    destination: &Path,
    folders: &BTreeSet<PathBuf>,
) -> Result<io::Result<()>, OperationError> {
    let mut all: BTreeSet<&Path> = BTreeSet::from([destination]);
    for folder in folders {
        all.extend(folder.ancestors().take_while(|at| at.starts_with(destination)));
    }
    // A folder comes after all that is in it, so `destination` is the last: its full sync covers the others.
    for folder in all.into_iter().rev() {
        // Admitted by a name in it, which is never made: `home` itself never is.
        run.admit(&folder.join("settled"), Role::New)?;
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let synced = open(folder, flags, Mode::empty()).map_err(io::Error::from).map(File::from).and_then(|opened| {
            if folder == destination { settled(run.system, &opened) } else { run.system.plain_sync(&opened) }
        });
        if synced.is_err() {
            return Ok(synced);
        }
    }
    Ok(Ok(()))
}

/// `source` was kept: its copy may not be on the disk for good.
fn not_settled(key: CoreKey, source: &Path) -> Text {
    said(key, source).with("why", TextArg::List(vec![core_text(REPORT_WHY_NOT_SETTLED)]))
}

#[cfg(test)]
mod tests;
