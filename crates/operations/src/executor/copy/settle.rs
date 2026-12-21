//! What goes once the copy that stands for it is on the disk for good: the old file of a Replace, hidden until then,
//! and the source of a move to another volume. Each such copy is handed to the disk before it takes its name (`place`,
//! `file.rs`); here the folders of a group of them are, then one full sync empties the disk's own cache. Then what
//! waits goes, in the order it was copied, each only while its copy is still in its place, and a source only on the
//! device of its top item's folder. A full sync takes longer than the copy of a small file, so they share it.

use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use commander_core::{
    CoreKey, LineKind, REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_REFUSED_MOUNT_POINT,
    REPORT_WHY_NOT_SETTLED, REPORT_WHY_PERMISSION_DENIED, Text, TextArg, core_text,
};
use rustix::fs::{Mode, OFlags, open};

use super::super::plan::PlannedAct;
use super::super::transfer::{Stamp, remove_moved, remove_moved_folder};
use super::super::walk::{Found, crosses, device_above, look};
use super::super::{Run, said};
use super::{Acting, ItemFailure, OldItem, count_item, put_away};
use crate::Role;
use crate::same_disk::SameDisk;
use crate::system::settled;

/// The most acts of the run that one full sync waits for, also those of which nothing goes.
const GROUP: usize = 128;
/// The most bytes copied meanwhile, with those of the old files: these take room until they go, and hide.
const GROUP_BYTES: u64 = 64 << 20;

/// The folder of a top item as its copy began: no source on another device goes, and one that is not there any more
/// counts as gone only while that folder is still on the same disk.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::executor) struct Above {
    /// Its device, read by its path.
    pub(in crate::executor) device: Option<u64>,
    /// Its disk, by the volumes: the device and the epoch of the volume on it.
    pub(in crate::executor) disk: Option<SameDisk>,
}

impl Above {
    /// The folder of `item` now.
    pub(in crate::executor) fn of(run: &Run<'_>, item: &Path) -> Above {
        let disk = item.parent().and_then(|folder| SameDisk::of(run.ports.volumes.as_ref(), folder));
        Above { device: device_above(item), disk }
    }
}

/// What is done once the copies before it are on the disk for good.
#[derive(Debug)]
enum Due {
    /// The old item of a Replace goes, `copy` in its place since, as it was looked at right after it got its name;
    /// `source` is what was copied.
    Old { old: OldItem, copy: Found, source: PathBuf },
    /// The source of a move goes, if it is as it was when its copy began and on `above`, the device of its top item's
    /// folder.
    Source { found: Found, before: Option<Stamp>, copy: Found, above: Above },
    /// The source of a folder goes, everything in it moved into `copy`, if it is on `above`, as `Source`.
    Folder { source: PathBuf, copy: Option<Found>, above: Above },
    /// A top item counts as done, if all of it is.
    Top { source: PathBuf },
}

/// What waits for the disk.
#[derive(Debug, Default)]
pub(super) struct Dues {
    queue: Vec<Due>,
    /// The folders that hold the copies it waits for.
    folders: BTreeSet<PathBuf>,
    /// The acts since the first that waits, and their bytes.
    acts: usize,
    bytes: u64,
    /// The sources that went, by device and inode.
    gone: HashSet<(u64, u64)>,
    /// The sources kept so far in the run, with every folder above each: a folder in it holds one, so it is not
    /// removed, and its line is that one's.
    stayed: HashSet<PathBuf>,
}

impl Dues {
    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// No more should wait.
    pub(super) fn is_full(&self) -> bool {
        self.acts >= GROUP || self.bytes >= GROUP_BYTES
    }

    /// An act of `bytes` is over: while anything waits, it counts.
    pub(super) fn pass(&mut self, bytes: u64) {
        if !self.is_empty() {
            self.acts += 1;
            self.bytes = self.bytes.saturating_add(bytes);
        }
    }

    /// What waits has to be done before `act`: it is so large that the group would wait too long for it, or its source
    /// or its target is a source that waits.
    pub(super) fn must_go_before(&self, act: &PlannedAct) -> bool {
        let waits = |path: &Path| {
            self.queue.iter().any(|due| match due {
                Due::Source { found, .. } => found.path == path,
                Due::Folder { source, .. } => source == path,
                Due::Old { .. } | Due::Top { .. } => false,
            })
        };
        !self.is_empty()
            && (self.bytes.saturating_add(act.source.size) > GROUP_BYTES
                || waits(&act.source.path)
                || waits(&act.target))
    }

    /// Whether the old item of a Replace hides in `folder`.
    pub(super) fn hides_in(&self, folder: &Path) -> bool {
        self.queue.iter().any(|due| matches!(due, Due::Old { old, .. } if old.is_in(folder)))
    }

    /// Whether any old item hides: it takes room on the destination.
    pub(super) fn hides_any(&self) -> bool {
        self.queue.iter().any(|due| matches!(due, Due::Old { .. }))
    }

    /// `old`, of `bytes`, whose place `copy`, the copy of `source`, took.
    pub(super) fn old(&mut self, old: OldItem, bytes: u64, copy: &Found, source: &Path) {
        self.bytes = self.bytes.saturating_add(bytes);
        self.wait_for(copy.path.parent());
        self.queue.push(Due::Old { old, copy: copy.clone(), source: source.to_path_buf() });
    }

    /// `copy`, the last one that was placed, as it was looked at again once its flags were set; `before`: as it was until
    /// then. Only the old item that waits for that very one is told.
    pub(super) fn looked_again(&mut self, before: &Found, copy: &Found) {
        if let Some(Due::Old { copy: waits, .. }) = self.queue.last_mut()
            && waits == before
        {
            *waits = copy.clone();
        }
    }

    /// The file or the link `found`, `before` when its `copy` began, of a top item whose folder is on `above`.
    pub(super) fn source(&mut self, found: &Found, before: Option<Stamp>, copy: Found, above: Above) {
        self.wait_for(copy.path.parent());
        self.queue.push(Due::Source { found: found.clone(), before, copy, above });
    }

    /// The folder `source`, all of it copied to `target`, which was `copy` when it was opened, of a top item whose
    /// folder is on `above`. `target` is synced itself: its dates and rights were just set.
    pub(super) fn folder(&mut self, source: &Path, target: &Path, copy: Option<Found>, above: Above) {
        self.wait_for(Some(target));
        self.queue.push(Due::Folder { source: source.to_path_buf(), copy, above });
    }

    /// The top item `source`, all of it copied.
    pub(super) fn top(&mut self, source: PathBuf) {
        self.queue.push(Due::Top { source });
    }

    fn wait_for(&mut self, folder: Option<&Path>) {
        if let Some(folder) = folder.filter(|folder| !self.folders.contains(*folder)) {
            self.folders.insert(folder.to_path_buf());
        }
    }

    /// What waits, with the folders to sync for it; nothing waits then.
    fn take(&mut self) -> (Vec<Due>, BTreeSet<PathBuf>) {
        (self.acts, self.bytes) = (0, 0);
        (std::mem::take(&mut self.queue), std::mem::take(&mut self.folders))
    }

    /// `source` stays: it and every folder above it hold what stays. One met already has its folders above it too.
    fn stays(&mut self, source: &Path) {
        for holding in source.ancestors() {
            if !self.stayed.insert(holding.to_path_buf()) {
                break;
            }
        }
    }
}

/// All that waits is done: the copies are put on the disk for good, then what they stand for goes, if its copy is in
/// its place still. Of a copy that is not, or whose folder could not be synced, nothing goes: the old item gets a
/// visible name, the source stays, and each has its line. No cancel is looked at: what was copied is finished. A
/// refusal of the reach keeps its item alone; the next act meets it.
pub(super) fn settle(run: &mut Run<'_>, acting: &mut Acting<'_>) {
    if acting.dues.is_empty() {
        return;
    }
    let (queue, folders) = acting.dues.take();
    let destination = acting.plan.destination.as_path();
    // A folder that the run made is a name in the one above it.
    let top = destination.parent().filter(|_| acting.plan.is_destination_new).unwrap_or(destination);
    let failed = not_on_disk(run, top, &folders);
    let stands = |copy: &Found| {
        !failed.iter().any(|folder| copy.path.starts_with(folder))
            && look(&copy.path).is_ok_and(|now| now.is_still(copy))
    };
    // A folder may have been finished before a source in it was kept, by an earlier settle.
    for due in queue {
        let stayed = &acting.dues.stayed;
        let is_whole = |source: &Path| !stayed.contains(source);
        let kept = match due {
            Due::Old { old, copy, source } => {
                let is_replaced = stands(&copy);
                put_away(run, &mut acting.placed, &old, is_replaced);
                (!is_replaced).then_some(source)
            }
            Due::Source { found, above, .. } if crosses(found.device, above.device) => Some(across(run, found.path)),
            Due::Source { found, before, copy, above } => {
                let removed = if stands(&copy) {
                    remove_moved(run, &found, before, &mut acting.dues.gone, above.disk)
                } else {
                    Err(ItemFailure::Fail(kept_for(
                        REPORT_KEPT_SOURCE_NOT_REMOVED,
                        &found.path,
                        REPORT_WHY_NOT_SETTLED,
                    )))
                };
                (!went(run, removed, REPORT_KEPT_SOURCE_NOT_REMOVED, &found.path)).then_some(found.path)
            }
            // What is kept in it has its line.
            Due::Folder { source, .. } if !is_whole(&source) => None,
            Due::Folder { source, above, .. } if look(&source).is_ok_and(|now| crosses(now.device, above.device)) => {
                Some(across(run, source))
            }
            Due::Folder { source, copy, above } => {
                let removed = if copy.as_ref().is_some_and(stands) {
                    remove_moved_folder(run, &source, above.disk)
                } else {
                    Err(ItemFailure::Fail(kept_for(REPORT_KEPT_FOLDER_NOT_REMOVED, &source, REPORT_WHY_NOT_SETTLED)))
                };
                if went(run, removed, REPORT_KEPT_FOLDER_NOT_REMOVED, &source) {
                    run.report.moved_folder(&source);
                    None
                } else {
                    Some(source)
                }
            }
            Due::Top { source } => {
                if is_whole(&source) {
                    count_item(run, source);
                }
                None
            }
        };
        if let Some(source) = kept {
            acting.not_whole_above(&source);
            acting.dues.stays(&source);
        }
    }
}

/// `source`, on another disk than its top item's folder, stays with its line: no removal crosses into it.
fn across(run: &mut Run<'_>, source: PathBuf) -> PathBuf {
    run.line(LineKind::Refused, said(REPORT_REFUSED_MOUNT_POINT, &source));
    source
}

/// Whether `source` went; one that did not has its line. `key` says that it was kept.
fn went(run: &mut Run<'_>, removed: Result<(), ItemFailure>, key: CoreKey, source: &Path) -> bool {
    match removed {
        Ok(()) => return true,
        Err(ItemFailure::Skip(text)) => run.line(LineKind::Skipped, text),
        Err(ItemFailure::Fail(text)) => run.line(LineKind::Failed, text),
        Err(ItemFailure::Refused(_)) => {
            run.line(LineKind::Failed, kept_for(key, source, REPORT_WHY_PERMISSION_DENIED));
        }
        Err(ItemFailure::Cancelled | ItemFailure::Taken | ItemFailure::Gone) => {}
    }
    false
}

/// Puts the entries of `folders`, and of those above them up to `top`, on the disk for good, with every file that was
/// handed to the disk before. The folders where that failed: nothing in them, or below them, may be taken for safe.
pub(in crate::executor) fn not_on_disk(run: &Run<'_>, top: &Path, folders: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let mut all: BTreeSet<&Path> = BTreeSet::from([top]);
    for folder in folders {
        all.extend(folder.ancestors().take_while(|at| at.starts_with(top)));
    }
    // A folder comes after all that is in it, so the last one of a disk is above all others of it: its full sync
    // empties the disk's cache for them too.
    let all: Vec<(&Path, Option<u64>)> =
        all.into_iter().rev().map(|folder| (folder, look(folder).ok().map(|found| found.device))).collect();
    let is_synced = |index: usize, (folder, disk): (&Path, Option<u64>)| -> io::Result<()> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let opened = File::from(open(folder, flags, Mode::empty())?);
        let is_last = all[index + 1..].iter().all(|(_, other)| *other != disk);
        if is_last { settled(run.system, &opened) } else { run.system.plain_sync(&opened) }
    };
    let failed = all.iter().enumerate().filter(|(index, (folder, disk))| {
        // Admitted by a name in it, which is never made: `home` itself never is.
        run.admit(&folder.join("settled"), Role::New).is_err() || is_synced(*index, (folder, *disk)).is_err()
    });
    failed.map(|(_, (folder, _))| folder.to_path_buf()).collect()
}

/// `source` was kept, for `why`.
fn kept_for(key: CoreKey, source: &Path, why: CoreKey) -> Text {
    said(key, source).with("why", TextArg::List(vec![core_text(why)]))
}

#[cfg(test)]
mod tests;
