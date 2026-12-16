//! The copy into a folder: planned and confirmed, then acted item by item in the plan's order. A file or a link is
//! written under a temporary name and renamed into place exclusively (`file.rs`); a folder is made `0700` while it is
//! filled, its own metadata set after its content; an existing folder is merged. A move across volumes acts the same
//! and removes each source once its copy is checked and on the disk for good (`settle.rs`).

mod file;
mod old;
mod settle;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use commander_core::{
    CopyError, CopyOptions, ErrorDecision, Kept, LineKind, Location, Metadata, OperationError, OperationReport, Phase,
    REPORT_FAILED_EXISTS, REPORT_KEPT_RENAMED, REPORT_REFUSED_MOUNT_POINT, REPORT_SKIPPED_CHANGED,
    REPORT_SKIPPED_KIND_DIFFERS, RunTrace, Text, TextArg, TraceAct, TraceStep, Transfer, VolumeKeeps,
};

pub(super) use old::{OldItem, Stopped, free_aside, kept_at, lost, put_away, stopped};
use rustix::fs::{Mode, OFlags, mkdirat, open};
use rustix::io::Errno;

use super::became::{Became, became};
use super::conflict::{Resolution, decide, decide_moving, protection_of};
use super::plan::{self, PlannedAct, TransferPlan};
use super::transfer::{ended, stamp};
use super::walk::Found;
use super::walk::{FoundKind, Identity, Itself, is_mounted, look, unchanged};
use super::{Run, folder_of, name_of, said, why_not_renamed};
use crate::deletion::{RenameError, rename_new};
use crate::disk_copier::errno_error;
use crate::sidecar::{Clash, clash_where, is_at};
use crate::steps::{of_errno, paths};
use crate::{Admitted, Role};

use file::copy_file;
use old::left_either;
pub(super) use settle::not_on_disk;
use settle::{Above, Dues, settle};

/// What a copy keeps with `copy_metadata`: everything but the flags, set after the rename into place.
const KEEP: [Metadata; 8] = [
    Metadata::Modified,
    Metadata::Created,
    Metadata::Permissions,
    Metadata::Owner,
    Metadata::Acl,
    Metadata::ExtendedAttributes,
    Metadata::Tags,
    Metadata::Quarantine,
];

/// How many times a name found taken by the exclusive create or rename is looked at again before the item fails: an
/// item that keeps coming and going never holds the run.
pub(super) const TAKEN_ATTEMPTS: u32 = 3;

/// Plans `items` into `to`, asks the transfer question, then acts the copy.
pub(crate) fn run(
    run: &mut Run<'_>,
    items: &[Location],
    to: &Location,
    options: &CopyOptions,
) -> Result<OperationReport, OperationError> {
    if items.is_empty() {
        return Ok(run.report.clone());
    }
    let confirmed = plan::confirm(run, items, to, options, Transfer::Copy)?;
    if confirmed.plan.acts.is_empty() {
        return Ok(run.report.clone());
    }
    act(run, &confirmed.plan, &confirmed.options, Acts::Copy)?;
    Ok(run.report.clone())
}

/// What acting a plan does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Acts {
    /// A copy into a folder.
    Copy,
    /// A move across volumes: each source removed once its copy is checked; a conflict never offers Resume, so each
    /// copy is written whole and checked.
    Move,
    /// A copy under a new name: the top item's name was answered in the name question, so a name taken after the plan
    /// is asked there again, never as a conflict.
    CopyAs,
}

impl Acts {
    /// A move: a conflict never offers Resume, and each source folder is removed once emptied.
    fn moves(self) -> bool {
        self == Acts::Move
    }
}

/// How acting a plan ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Acted {
    /// Every act was tried; the report says how each went.
    Done,
    /// The same, and nothing was placed.
    Nothing,
    /// A copy under a new name met its name taken after the plan; nothing of it was written.
    Taken,
}

/// Why one item was not copied or moved.
#[derive(Debug)]
pub(super) enum ItemFailure {
    /// Left out, with the report's `Skipped` words.
    Skip(Text),
    /// Failed, with the report's `Failed` words.
    Fail(Text),
    /// The token was set, or a question was cancelled: the run ends `Cancelled`.
    Cancelled,
    /// The reach refused an act's path: the run ends `Refused` with these words.
    Refused(Text),
    /// The new name of a copy under a new name was taken after the plan: asked again under the name field.
    Taken,
    /// The disk that is written to went: the run ends `Failed` with `core.operation.zone-gone` and its report.
    Gone,
}

impl ItemFailure {
    /// The item `path` left out, nothing asked, as its name is that of the marks of another item: it is skipped.
    pub(super) fn of_clash(clash: &Clash, path: &Path) -> ItemFailure {
        ItemFailure::Skip(clash.text(&name_of(path)))
    }
}

impl From<OperationError> for ItemFailure {
    /// The run's own ends inside an item: the reach's refusal, else a cancel (a question unanswered, the token set).
    /// A disk that went is told where it is found (`ItemFailure::Gone`), never by the words of an error.
    fn from(error: OperationError) -> Self {
        match error {
            OperationError::Refused { reason } => ItemFailure::Refused(reason),
            _ => ItemFailure::Cancelled,
        }
    }
}

/// The items a run placed, made or gave another name, by device and inode: one that a later item of the run meets fails
/// that item, whatever was answered for all, and is never replaced nor merged into.
pub(super) type Placed = HashSet<(u64, u64)>;

/// What the acts of one copy share.
struct Acting<'p> {
    /// The confirmed plan.
    plan: &'p TransferPlan,
    /// Read every written file back and compare.
    verify: bool,
    /// Every source and the destination are on one APFS volume: a file is cloned.
    same_apfs: bool,
    placed: Placed,
    /// What acting the plan does beyond the copy.
    acts: Acts,
    /// The folders whose content is being copied, the innermost last.
    open: Vec<OpenFolder>,
    /// The top item being copied, and whether all of it was so far.
    top: Option<(bool, PathBuf)>,
    /// The top item's folder: no source on another device goes.
    above: Above,
    /// What waits for the copies to be on the disk for good.
    dues: Dues,
}

impl Acting<'_> {
    /// An item failed: every open folder (each holds it) and its top item are not whole.
    fn not_whole(&mut self) {
        self.open.iter_mut().for_each(|folder| folder.whole = false);
        if let Some((whole, _)) = &mut self.top {
            *whole = false;
        }
    }

    /// `source` was kept: the open folders that hold it and its top item are not whole.
    fn not_whole_above(&mut self, source: &Path) {
        self.open
            .iter_mut()
            .filter(|folder| source.starts_with(&folder.source))
            .for_each(|folder| folder.whole = false);
        if let Some((whole, top)) = &mut self.top
            && source.starts_with(top)
        {
            *whole = false;
        }
    }
}

/// A folder made or merged, whose content is being copied.
#[derive(Debug)]
struct OpenFolder {
    source: PathBuf,
    target: PathBuf,
    /// What `target` was when the first item came into it.
    itself: Option<Found>,
    /// Made by this copy: its metadata is set once its content is done; a merged folder is the user's and stays as is.
    made: bool,
    /// Its target is not the planned one (Keep both): nothing planned inside it exists.
    moved: bool,
    /// Everything inside was copied (and, for a move, no source of it had to stay) so far.
    whole: bool,
}

/// Acts a confirmed plan in its order: each act's target taken from the folder it lands in, a folder's metadata set
/// once its content is done, a top item counted when all its content was copied. For a move across volumes each file's
/// or link's source is removed once its copy is checked and on the disk for good (`settle`), if it did not change since
/// its copy began, and a folder's source post-order only when everything inside was moved; a skipped, failed or
/// cancelled item keeps its source.
pub(crate) fn act(
    run: &mut Run<'_>,
    plan: &TransferPlan,
    options: &CopyOptions,
    acts: Acts,
) -> Result<Acted, OperationError> {
    let mut acting = Acting {
        plan,
        verify: options.verify,
        same_apfs: plan.same_volume && plan.facts.clones,
        placed: Placed::new(),
        acts,
        open: Vec::new(),
        top: None,
        above: Above::default(),
        dues: Dues::default(),
    };
    let acted = act_each(run, &mut acting);
    if acted.is_err() {
        acting.not_whole();
    }
    // However it ended, what was copied is finished.
    finish_all(run, &mut acting);
    match acted {
        Ok(()) => {
            run.tell(Phase::Acting, None);
            Ok(if acting.placed.is_empty() { Acted::Nothing } else { Acted::Done })
        }
        Err(ItemFailure::Taken) => Ok(Acted::Taken),
        Err(failure) => Err(ended(run, &acting.placed, &plan.destination, failure)),
    }
}

/// Every act of the plan; a skip and a failure of an item are written as its line, anything else ends the run.
fn act_each(run: &mut Run<'_>, acting: &mut Acting<'_>) -> Result<(), ItemFailure> {
    let plan = acting.plan;
    let mut left_out: Vec<PathBuf> = Vec::new();
    for (index, planned) in plan.acts.iter().enumerate() {
        run.trace.next_item();
        while let Some(folder) = acting.open.pop_if(|folder| !planned.source.path.starts_with(&folder.source)) {
            finish_folder(run, acting, &folder);
        }
        if planned.top {
            let last = acting.top.replace((true, planned.source.path.clone()));
            count_top(run, acting, last);
            acting.above = Above::of(run, &planned.source.path);
        }
        if left_out.iter().any(|folder| planned.source.path.starts_with(folder)) {
            continue;
        }
        let act = landing(planned, acting.open.last());
        if acting.dues.must_go_before(&act) {
            settle(run, acting);
        }
        run.tell(Phase::Acting, act.source.path.file_name());
        let more = index + 1 < plan.acts.len();
        let outcome = match act.source.kind {
            FoundKind::Folder => make_folder(run, acting, &act, more).map(|folder| acting.open.push(folder)),
            FoundKind::File | FoundKind::Link => copy_moving(run, acting, &act, more),
            // The plan refused every special file and other volume; one put there since is left alone.
            FoundKind::Special | FoundKind::Mounted => {
                Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)))
            }
        };
        if let Err(failure) = outcome {
            acting.not_whole();
            if act.source.kind == FoundKind::Folder {
                left_out.push(act.source.path.clone());
            }
            match failure {
                ItemFailure::Skip(text) => run.line(LineKind::Skipped, text),
                ItemFailure::Fail(text) => run.line(LineKind::Failed, text),
                end => return Err(end),
            }
        }
        acting.dues.pass(act.source.size);
        if acting.dues.is_full() {
            settle(run, acting);
        }
    }
    Ok(())
}

/// A file or a link copied; for a move, its source waits for the copy to be on the disk for good.
fn copy_moving(run: &mut Run<'_>, acting: &mut Acting<'_>, act: &PlannedAct, more: bool) -> Result<(), ItemFailure> {
    match acting.acts {
        Acts::Copy | Acts::CopyAs => copy_file(run, acting, act, more).map(drop),
        Acts::Move => {
            let before = stamp(&act.source.path);
            let copy = copy_file(run, acting, act, more)?;
            acting.dues.source(&act.source, before, copy, acting.above);
            Ok(())
        }
    }
}

/// The resolution of a conflict: what this run placed or renamed fails the item without a question (a clash the plan
/// missed, two spellings of one name, or an existing item under its new name); a folder at which another volume is
/// mounted leaves the item out; a move never offers Resume (its copy is written whole and checked). What waits for the
/// disk is settled before a question: none is open while an old file hides.
fn resolve(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    existing: &Found,
    more: bool,
) -> Result<Resolution, OperationError> {
    if acting.placed.contains(&(existing.device, existing.inode)) {
        return Ok(Resolution::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)));
    }
    if is_mounted(run.ports.volumes.as_ref(), existing) {
        return Ok(Resolution::Skip(said(REPORT_REFUSED_MOUNT_POINT, &existing.path)));
    }
    let is_merge = act.source.kind == FoundKind::Folder && existing.kind == FoundKind::Folder;
    if !is_merge && (!run.policies.is_conflict_answered() || protection_of(&existing.path).is_some()) {
        settle(run, acting);
    }
    if acting.acts.moves() { decide_moving(run, act, existing, more) } else { decide(run, act, existing, more) }
}

/// The top item of a copy under a new name met its name taken.
fn named_taken(acting: &Acting<'_>, act: &PlannedAct) -> bool {
    acting.acts == Acts::CopyAs && act.top
}

/// The act as it lands: inside an open folder, its target is that folder's target joined with its name, and nothing
/// planned there exists when the folder is not the planned one.
fn landing(planned: &PlannedAct, folder: Option<&OpenFolder>) -> PlannedAct {
    let inside = folder.filter(|folder| planned.source.path.parent() == Some(folder.source.as_path()));
    let (target, exists) = match (inside, planned.source.path.file_name()) {
        (Some(folder), Some(name)) => {
            let exists = if folder.moved { None } else { planned.exists.clone() };
            (folder.target.join(name), exists)
        }
        _ => (planned.target.clone(), planned.exists.clone()),
    };
    PlannedAct { target, exists, ..planned.clone() }
}

/// A top item whose content was all copied counts as done, after what waits before it.
fn count_top(run: &mut Run<'_>, acting: &mut Acting<'_>, top: Option<(bool, PathBuf)>) {
    match top {
        Some((true, source)) if acting.dues.is_empty() => count_item(run, source),
        Some((true, source)) => acting.dues.top(source),
        _ => {}
    }
}

/// The top item `source` is done, and is named in the report.
fn count_item(run: &mut Run<'_>, source: PathBuf) {
    run.report.items_done += 1;
    run.report.done.push(source);
}

/// A new folder made `0700` under its real name (an empty folder is no half item); a name taken, planned or meanwhile,
/// is merged with a folder and asked about otherwise.
fn make_folder(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    more: bool,
) -> Result<OpenFolder, ItemFailure> {
    run.stop_if_cancelled()?;
    if !unchanged(&act.source) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
    }
    let mut target = act.target.clone();
    let mut existing = if act.exists.is_some() { look(&target).ok() } else { None };
    let opened = |target: PathBuf, made| OpenFolder {
        source: act.source.path.clone(),
        moved: target != act.target,
        itself: look(&target).ok(),
        target,
        made,
        whole: true,
    };
    let mut taken = 0;
    loop {
        if let Some(there) = existing.take() {
            match resolve(run, acting, act, &there, more)? {
                Resolution::Merge => return Ok(opened(target, false)),
                Resolution::Skip(text) => return Err(ItemFailure::Skip(text)),
                Resolution::Fail(text) => return Err(ItemFailure::Fail(text)),
                Resolution::KeepBoth(name) => target = sibling(&target, &name),
                Resolution::RenameExisting { name, answered } => {
                    rename_existing(run, &mut acting.placed, (&target, answered), &sibling(&target, &name))?;
                }
                // Never offered for a folder against another kind.
                Resolution::Replace { .. } | Resolution::Resume(_) => {
                    return Err(ItemFailure::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &act.source.path)));
                }
            }
        }
        let admitted = run.admit(&target, Role::New)?;
        run.still_on_the_disk(folder_of(&target)).map_err(|_| ItemFailure::Gone)?;
        match make_new_folder(&run.trace, &admitted, acting.plan.facts.sidecars) {
            Ok(Some(clash)) => return Err(ItemFailure::of_clash(&clash, &target)),
            Ok(None) => {
                remember(&mut acting.placed, &target);
                return Ok(opened(target, true));
            }
            Err(Errno::EXIST) if named_taken(acting, act) => return Err(ItemFailure::Taken),
            Err(Errno::EXIST) => {
                taken += 1;
                if taken >= TAKEN_ATTEMPTS {
                    return Err(ItemFailure::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)));
                }
                existing = look(&target).ok();
            }
            Err(errno) => again_or(run, acting, act, &errno_error(errno), more)?,
        }
    }
}

/// The admitted path's folder opened without following a link, then, on a volume with `._` files (`sidecars`), what the
/// name meets there, then `mkdirat` with `0o700`, written to the run's journal. A clash: nothing was made.
fn make_new_folder(trace: &RunTrace, target: &Admitted, sidecars: bool) -> Result<Option<Clash>, Errno> {
    let (Some(folder), Some(name)) = (target.path().parent(), target.path().file_name()) else {
        return Err(Errno::INVAL);
    };
    let folder = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?;
    // Something at the name is `EEXIST` of `mkdirat`, as without `._` files.
    if let Some(clash) = clash_where(sidecars, folder.as_fd(), name)?
        && !is_at(folder.as_fd(), name)?
    {
        return Ok(Some(clash));
    }
    let made = mkdirat(&folder, name, Mode::from_raw_mode(0o700));
    trace.step(|| TraceStep::new(TraceAct::Call("make-folder"), paths(&[target]), of_errno(&made)));
    made.map(|()| None)
}

/// A made folder's metadata, flags and read-back, after its content, while it is the folder made; a merged folder is
/// left as it is, and so is another one at its path, as on a disk that came in place of the one that went: its line
/// says that none of the metadata was set. For a move, the source then goes in its turn when everything inside was
/// moved.
fn finish_folder(run: &mut Run<'_>, acting: &mut Acting<'_>, folder: &OpenFolder) {
    if folder.made && !is_the_made(folder) {
        left_without_metadata(run, &folder.source);
    } else if folder.made {
        // Its permissions may be such that nothing in it can be removed any more.
        if acting.dues.hides_in(&folder.target) {
            settle(run, acting);
        }
        let copier = run.ports.copier.as_ref();
        // A failure to set them is seen by the read-back and reported as a loss.
        let _ = copier.copy_metadata(&folder.source, &folder.target, &KEEP);
        let _ = copier.copy_flags(&folder.source, &folder.target);
        report_kept(run, acting.plan.facts.keeps, &folder.source, &folder.target);
    }
    if acting.acts.moves() && folder.whole {
        if acting.plan.holding.contains(&folder.source) {
            // The plan left something in it out, with its line: it stays for that.
            acting.not_whole_above(&folder.source);
        } else {
            acting.dues.folder(&folder.source, &folder.target, folder.itself.clone(), acting.above);
        }
    }
}

/// The line of the item `source` whose copy got none of its metadata, its flags included.
fn left_without_metadata(run: &mut Run<'_>, source: &Path) {
    let lost = [&KEEP[..], &[Metadata::Flags]].concat();
    if let Some(text) = Kept::lost(lost).text(&name_of(source)) {
        run.line(LineKind::KeptPartly, text);
    }
}

/// The folder at `folder.target` is the one that was there when it was made, by its device and inode.
fn is_the_made(folder: &OpenFolder) -> bool {
    let made = folder.itself.as_ref().map(|made| (made.device, made.inode));
    made.is_some() && look(&folder.target).ok().map(|now| (now.device, now.inode)) == made
}

/// Every open folder finished, the innermost first, the last top item counted, and all that waits done.
fn finish_all(run: &mut Run<'_>, acting: &mut Acting<'_>) {
    while let Some(folder) = acting.open.pop() {
        finish_folder(run, acting, &folder);
    }
    let top = acting.top.take();
    count_top(run, acting, top);
    settle(run, acting);
}

/// The source's and the copy's metadata read back and compared on a volume that keeps `keeps`; a loss is a
/// `KeptPartly` line. What the disk keeps of no file is a line of the run, each kind the first time it is lost. The
/// owner counts only when the source's owner is the effective user: the app never elevates.
fn report_kept(run: &mut Run<'_>, keeps: VolumeKeeps, source: &Path, copy: &Path) {
    let copier = run.ports.copier.as_ref();
    let (Ok(original), Ok(read_back)) = (copier.read_metadata(source), copier.read_metadata(copy)) else { return };
    let owner_settable = original.owner.0 == commander_macos::effective_uid();
    let kept = Kept::of(&original, &read_back, owner_settable, &keeps);
    if let Some(text) = kept.disk_text(&mut run.said_by_the_disk) {
        run.line(LineKind::KeptPartly, text);
    }
    if let Some(text) = kept.text(&name_of(source)) {
        run.line(LineKind::KeptPartly, text);
    }
}

/// The item the user answered about (`answered`), at `existing`, given the free name `to`, exclusively, and remembered
/// in `placed`. Another one that is there by then, or one that cannot be looked at, is not renamed: the incoming item's
/// exclusive rename meets it, and it is asked about itself. After an error of the disk nothing takes the name, but the
/// rename may have been done all the same: then the item is remembered too, and its line says where it is.
pub(super) fn rename_existing(
    run: &mut Run<'_>,
    placed: &mut Placed,
    (existing, answered): (&Path, Identity),
    to: &Path,
) -> Result<(), ItemFailure> {
    let Some(before) = Itself::at(existing).ok().filter(|now| now.identity() == answered) else { return Ok(()) };
    let from = run.admit(existing, Role::Existing)?;
    let to = run.admit(to, Role::New)?;
    run.still_on_the_disk(folder_of(to.path())).map_err(|_| ItemFailure::Gone)?;
    let Err(error) = rename_new(run.renames, &run.trace, &from, &to, run.sidecars_of(to.path())) else {
        run.has_changed = true;
        remember(placed, to.path());
        return Ok(());
    };
    if let RenameError::Sidecar(clash) = &error {
        return Err(ItemFailure::of_clash(clash, to.path()));
    }
    let is_refused = matches!(error, RenameError::Exists);
    let why = match if is_refused { Became::NotDone } else { became(&run.trace, existing, to.path(), &before) } {
        Became::Done => {
            run.has_changed = true;
            remember(placed, to.path());
            let at = TextArg::Path(to.path().to_string_lossy().into_owned());
            run.line(LineKind::Failed, said(REPORT_KEPT_RENAMED, existing).with("kept", at));
            why_not_renamed(&error)
        }
        Became::Unknown => {
            left_either(run, placed, existing, (existing, to.path()));
            why_not_renamed(&error)
        }
        Became::NotDone | Became::Another => {
            if let RenameError::LeftEmpty { path, .. } = &error {
                remember(placed, path);
            }
            run.not_renamed(error)
        }
    };
    Err(ItemFailure::Fail(why.text(&name_of(existing))))
}

/// What is at `path` now is the run's: no later item of it replaces it.
pub(super) fn remember(placed: &mut Placed, path: &Path) {
    if let Ok(now) = look(path) {
        placed.insert((now.device, now.inode));
    }
}

/// A failed act's error: a cancel ends the run; a full disk fails the item; anything else asks the error policy, whose
/// Retry (`Ok`) starts the item again.
pub(super) fn retry_or(run: &mut Run<'_>, act: &PlannedAct, error: &CopyError, more: bool) -> Result<(), ItemFailure> {
    let text = error.text(&name_of(&act.source.path));
    match error {
        CopyError::Cancelled => Err(ItemFailure::Cancelled),
        CopyError::NoSpace => Err(ItemFailure::Fail(text)),
        _ => match run.policies.error(&act.source.path, text.clone(), more, run.questions) {
            Ok(ErrorDecision::Retry) => Ok(run.stop_if_cancelled()?),
            Ok(ErrorDecision::Skip) => Err(ItemFailure::Skip(text)),
            Err(_) => Err(ItemFailure::Cancelled),
        },
    }
}

/// `retry_or`, once nothing waits for the disk any more. A full disk that got room by that starts the item again.
fn again_or(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    error: &CopyError,
    more: bool,
) -> Result<(), ItemFailure> {
    let made_room = acting.dues.hides_any();
    settle(run, acting);
    if made_room && *error == CopyError::NoSpace { Ok(()) } else { retry_or(run, act, error, more) }
}

/// `name` in the folder of `path`.
pub(super) fn sibling(path: &Path, name: &OsStr) -> PathBuf {
    path.parent().map_or_else(|| PathBuf::from(name), |folder| folder.join(name))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use commander_core::{OPERATION_ZONE_GONE, core_text};
    use commander_testing::apfs_volume;

    use super::*;
    use crate::executor::test_run::with_run;
    use crate::test_sandbox::test_sandbox;

    mod negative {
        use super::*;

        #[test]
        fn a_failure_worded_as_a_disk_that_went_is_no_disk_that_went() {
            let report = Box::new(OperationReport::default());
            let worded = OperationError::Failed { reason: core_text(OPERATION_ZONE_GONE), report };

            let failure = ItemFailure::from(worded);

            assert!(!matches!(failure, ItemFailure::Gone), "{failure:?}");
        }

        #[test]
        fn a_folder_this_run_made_is_never_merged_into() {
            let sandbox = test_sandbox();
            fs::create_dir_all(sandbox.path("home/t")).unwrap();
            fs::create_dir_all(sandbox.path("home/dst/t")).unwrap();
            let made = look(&sandbox.path("home/dst/t")).unwrap();
            let plan = TransferPlan {
                destination: sandbox.path("home/dst"),
                is_destination_new: false,
                facts: apfs_volume(1),
                disk: crate::same_disk::SameDisk::on(&commander_testing::FakeVolumes::new(), 1),
                acts: Vec::new(),
                refused: Vec::new(),
                same_volume: true,
                unwalked: false,
                holding: HashSet::new(),
            };
            let mut acting = Acting {
                plan: &plan,
                verify: false,
                same_apfs: true,
                placed: HashSet::from([(made.device, made.inode)]),
                acts: Acts::Copy,
                open: Vec::new(),
                top: None,
                above: Above::default(),
                dues: Dues::default(),
            };
            // Planned free (another spelling the plan did not catch): `mkdirat` meets the folder made before.
            let act = PlannedAct {
                source: look(&sandbox.path("home/t")).unwrap(),
                target: sandbox.path("home/dst/t"),
                top: true,
                exists: None,
            };

            let made = with_run(&sandbox, Vec::new(), |run| make_folder(run, &mut acting, &act, false));

            let Err(ItemFailure::Fail(text)) = made else { unreachable!("{made:?}") };
            assert_eq!(text, said(REPORT_FAILED_EXISTS, &sandbox.path("home/t")));
        }
    }
}
