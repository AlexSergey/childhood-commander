//! One file, act by act: written under a hidden name, checked, then given its name by the exclusive rename, or by the
//! swap of a Replace, whose old file goes last; where a zone has no swap, by two renames (`replace.rs`). Whatever stops
//! it, no half file has a real name, the old file is whole under its own until the new one is, and what stays hidden is
//! said. A zone that cannot rename has its own way (`direct.rs`). Where an answer proves nothing, a file that was
//! renamed is done once it was read under its name.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CancelToken, CoreKey, EntryKind, Kept, Leftover, LineKind, Metadata, NewFile, Phase,
    REPORT_FAILED_BEING_WRITTEN, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_NO_FREE_NAME,
    REPORT_FAILED_VERIFY, REPORT_KEPT_REPLACED, REPORT_KEPT_TEMPORARY, REPORT_LEFT_ASIDE, REPORT_LEFT_EITHER,
    REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_KIND_DIFFERS, Text, TextArg, TraceAct, TraceStep, WriteFailure, ZoneError,
    ZoneItem,
};

use super::bytes::{Bytes, opened};
use super::check::{answered_about, is_renamed_item, same_content, same_facts, same_item, still, untouched};
use super::conflict::{Resolution, free_beside, resolve};
use super::copy::{
    Acting, Incoming, Moved, Room, Stop, TAKEN_ATTEMPTS, after_an_act, ended_by, look, make_room, unanswered,
    until_done,
};
use super::direct::{copy_directly, without_the_old_one};
use super::leftover::{clean_up, may_be_at};
use super::old_file::{Old, remove_old};
use super::proof::{Proof, stands};
use super::replace::{Acted, Replaced, Unread, acted, read_there, rename_once, replace_file};
use super::route::Route;
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use crate::deletion::{remove_in_zone, swap_in_zone};
use crate::executor::temp_name::temp_name;
use crate::steps::{chose, of_write};

/// How many hidden names are tried: a zone that calls every name taken never holds the run.
pub(super) const HIDDEN_NAMES: u32 = 1000;

/// Where a written file goes.
pub(super) struct Place {
    pub(super) target: PathBuf,
    pub(super) way: Way,
}

/// How it takes its name.
pub(super) enum Way {
    /// The name is free, as far as is known.
    Free,
    /// From the file the user answered about, at once.
    Replace { answered: ZoneItem },
    /// After the item the user answered about got the name `free`.
    MakeRoom { answered: ZoneItem, free: OsString },
}

impl Way {
    /// The item the user answered about.
    fn answered(&self) -> Option<&ZoneItem> {
        match self {
            Way::Free => None,
            Way::Replace { answered } | Way::MakeRoom { answered, .. } => Some(answered),
        }
    }
}

/// A file that has its name.
pub(super) struct Placed {
    /// The item it was made of: the one that was planned, or the one a Retry took.
    pub(super) source: ZoneItem,
    /// The file in its place, as it was checked.
    pub(super) item: ZoneItem,
    /// What its source gave for it.
    pub(super) proof: Proof,
    /// `Some` ends the run after it.
    pub(super) end: Option<ItemEnd>,
}

/// A file at its hidden name, every byte of it sent.
pub(super) struct Written {
    pub(super) item: ZoneItem,
    /// What its source gave for it.
    pub(super) proof: Proof,
}

/// Why a written file did not take its name.
pub(super) enum Unplaced {
    /// It is at its hidden name still, and nobody needs it there.
    Ours(Stop),
    /// Nobody knows what is at the hidden name; what can be said of it is said.
    Unknown(ItemEnd),
}

impl From<Stop> for Unplaced {
    fn from(stop: Stop) -> Self {
        Unplaced::Ours(stop)
    }
}

impl From<ItemEnd> for Unplaced {
    fn from(end: ItemEnd) -> Self {
        Unplaced::Ours(end.into())
    }
}

/// Copies one file.
pub(super) fn copy_file(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
) -> Result<Placed, ItemEnd> {
    let mut retry = false;
    let done = until_done(run, item, |run, aside| {
        let source = source_now(run, acting.from, item.source, std::mem::replace(&mut retry, true))?;
        // Every later check of this attempt is of this item.
        let item = Incoming { source: &source, target: item.target.clone(), more: item.more };
        if acting.is_direct() { copy_directly(run, acting, &item) } else { attempt(run, acting, &item, aside) }
    });
    match run.deleted_first.take() {
        Some(old) => done.map_err(|end| without_the_old_one(run, &item.source.path, &old, end)),
        None => done,
    }
}

/// The source, looked at before anything is made: the item that was planned, when nothing touched it. When the user
/// answered Retry, one with another id is taken too, as on the disk a file whose permission was mended has one: at the
/// same place, with the same kind, size and date, it is the file the user means. Without a date nothing tells that.
pub(super) fn source_now(run: &ZoneRun<'_>, from: &Side, planned: &ZoneItem, retry: bool) -> Result<ZoneItem, Stop> {
    run.stop_if_cancelled()?;
    match look(run, from, &planned.path)? {
        // Not the item found: a phone finds a name in any case, and one renamed since is another name's.
        Some(now) if untouched(planned, &now) => Ok(planned.clone()),
        Some(now) if retry && now.modified.is_some() && same_item(from, planned, &now) => Ok(now),
        _ => Err(ItemEnd::Skip(said(REPORT_SKIPPED_CHANGED, &planned.path)).into()),
    }
}

/// Where the file lands, as far as is known now: nothing is changed by it, the user may be asked.
pub(super) fn place_for(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, item: &Incoming<'_>) -> Result<Place, Stop> {
    if run.is_shut(acting.to, &item.target) {
        return Err(ItemEnd::Fail(said(REPORT_FAILED_EXISTS, &item.source.path)).into());
    }
    match look(run, acting.to, &item.target)? {
        None => Ok(Place { target: item.target.clone(), way: Way::Free }),
        Some(there) => {
            let resolution = resolve(run, acting, item, &item.target, &there, run.cancel)?;
            Ok(place_of(resolution, &there, &item.target, item.source)?)
        }
    }
}

/// The acts of one file, its source just looked at. Until the hidden file is made nothing is changed.
fn attempt(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    aside: &mut Vec<Moved>,
) -> Result<Placed, Stop> {
    let source = item.source;
    let place = place_for(run, acting, item)?;
    let bytes = opened(acting, source, run.cancel)?;
    let written = write_hidden(run, acting, source, bytes, &place.target)?;
    let checked = check(run, acting, source, &written.item);
    name_or_clean(run, acting, item, written, place, checked, aside)
}

/// The file `written` gets its name once `checked` says that it is whole; what did not get it is removed, or said.
pub(super) fn name_or_clean(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    written: Written,
    place: Place,
    checked: Result<(), Stop>,
    aside: &mut Vec<Moved>,
) -> Result<Placed, Stop> {
    let (source, to) = (item.source, acting.to);
    let placed = match checked {
        Ok(()) => give_name(run, acting, item, &written, place, aside),
        Err(stop) => Err(Unplaced::Ours(stop)),
    };
    placed.map_err(|unplaced| match unplaced {
        Unplaced::Ours(stop) => {
            let end = if acting.renames() {
                let path = written.item.path.clone();
                clean_up(run, to, source, &Leftover::Item(Box::new(written.item)), &path)
            } else {
                discard(run, to, source, &written.item)
            };
            ended_by(run, source, stop, end)
        }
        Unplaced::Unknown(end) => end.into(),
    })
}

/// What the answer about `there`, which is at `target`, means for a file.
pub(super) fn place_of(
    resolution: Resolution,
    there: &ZoneItem,
    target: &Path,
    source: &ZoneItem,
) -> Result<Place, ItemEnd> {
    let at_target = |way| Place { target: target.to_path_buf(), way };
    match resolution {
        Resolution::Skip(text) => Err(ItemEnd::Skip(text)),
        Resolution::Fail(text) => Err(ItemEnd::Fail(text)),
        // Two folders only.
        Resolution::Merge => Err(ItemEnd::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &source.path))),
        Resolution::Replace { answered } => Ok(at_target(Way::Replace { answered })),
        Resolution::KeepBoth(name) => Ok(Place { target: target.with_file_name(name), way: Way::Free }),
        Resolution::RenameExisting(free) => Ok(at_target(Way::MakeRoom { answered: there.clone(), free })),
    }
}

/// An error once something was made: an item that is no longer itself is the copy's failure, and no other try follows.
pub(super) fn midway(side: &Side, error: ZoneError, source: &ZoneItem) -> Stop {
    after_an_act(source, Stop::of(side, error))
}

/// `bytes`, of the file `source`, as the new file `path`; how many went is told as they go.
pub(super) fn send(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    source: &ZoneItem,
    path: &Path,
    bytes: &mut Bytes<'_>,
) -> Result<Result<ZoneItem, WriteFailure>, ItemEnd> {
    if run.is_shut(acting.to, path) {
        return Ok(Err(WriteFailure { error: ZoneError::Exists, left: Leftover::Nothing }));
    }
    let new = NewFile { size: source.size, modified: source.modified };
    let admitted = run.reach.admit_new(&acting.to.zone, path).map_err(|error| run.refused(path, &error))?;
    run.acted = true;
    let cancel = run.cancel;
    let mut told = |bytes: u64| {
        run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_add(bytes));
        run.tell(Phase::Acting, source.path.file_name());
    };
    let (files, path) = (admitted.files(), admitted.path());
    let (sent, act, from) = match bytes {
        Bytes::Read(reader) => (files.write_new(path, &new, reader.as_mut(), cancel, &mut told), "zone-write", None),
        Bytes::Within(_) => {
            (files.copy_within(source, path, cancel, &mut told), "zone-copy-within", Some(&source.path))
        }
    };
    run.trace.step(|| {
        let paths = from.into_iter().cloned().chain([path.to_path_buf()]).collect();
        TraceStep::new(TraceAct::Call(act), paths, of_write(&sent))
    });
    Ok(sent)
}

/// `bytes` under a hidden name beside `target`, one that nothing had. What a failed write left is
/// removed, or said.
pub(super) fn write_hidden(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    source: &ZoneItem,
    mut bytes: Bytes<'_>,
    target: &Path,
) -> Result<Written, Stop> {
    let to = acting.to;
    let name = target.file_name().unwrap_or_default();
    for n in 1..=HIDDEN_NAMES {
        run.stop_if_cancelled()?;
        let path = target.with_file_name(temp_name(name, run.number, n, &acting.facts.limits));
        run.trace.step(|| chose("hidden-name", "zone-renames", vec![path.clone(), target.to_path_buf()]));
        let WriteFailure { error, left } = match send(run, acting, source, &path, &mut bytes)? {
            Ok(item) => return Ok(Written { item, proof: bytes.proof() }),
            // Someone else's: never written to, never removed.
            Err(WriteFailure { error: ZoneError::Exists, left: Leftover::Nothing }) => continue,
            Err(failure) => failure,
        };
        let stop = midway(if bytes.has_failed() { acting.from } else { to }, error, source);
        // On some phones an open reader holds the turn that the clean-up needs.
        drop(bytes);
        let end = match left {
            left if acting.renames() => clean_up(run, to, source, &left, &path),
            Leftover::Nothing => None,
            Leftover::Item(half) => discard(run, to, source, &half),
            Leftover::Unknown => {
                kept_at(run, REPORT_KEPT_TEMPORARY, &source.path, &path);
                None
            }
        };
        return Err(ended_by(run, source, stop, end));
    }
    Err(Stop::of(to, ZoneError::Exists))
}

/// The written file is whole and the source is as it was all along. The last moment a cancel is looked at.
pub(super) fn check(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    source: &ZoneItem,
    written: &ZoneItem,
) -> Result<(), Stop> {
    let (from, to) = (acting.from, acting.to);
    let failed = |key| Stop::End(ItemEnd::Fail(said(key, &source.path)));
    if written.size != source.size {
        return Err(failed(REPORT_FAILED_CHANGED));
    }
    if acting.verify {
        run.tell(Phase::Verifying, source.path.file_name());
        let same = same_content((from, source), (to, written), run.cancel);
        if !same.map_err(|(error, side)| midway(side, error, source))? {
            return Err(failed(REPORT_FAILED_VERIFY));
        }
    }
    let now = from.files().look(&source.path, run.cancel).map_err(|error| Stop::of(from, error))?;
    if !now.is_some_and(|now| untouched(source, &now)) {
        return Err(failed(REPORT_FAILED_CHANGED));
    }
    Ok(run.stop_if_cancelled()?)
}

/// The checked file takes its name; whatever is pressed, it is finished. A name that is taken is asked about, the
/// written file kept meanwhile, `TAKEN_ATTEMPTS` times at most.
fn give_name(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    written: &Written,
    place: Place,
    aside: &mut Vec<Moved>,
) -> Result<Placed, Unplaced> {
    let (source, to, go_on) = (item.source, acting.to, CancelToken::new());
    let Place { mut target, mut way } = place;
    let mut taken = 0;
    loop {
        if let Way::MakeRoom { answered, free } = &way
            && make_room(run, acting, source, answered, &target, free, aside)? == Room::Made
        {
            way = Way::Free;
        }
        let named = match &way {
            Way::Free => take_free_name(run, acting, source, written, &target)?,
            Way::Replace { answered } if acting.renames() => {
                match replace_file(run, acting, source, written, (&target, answered))? {
                    Replaced::Done { placed, old } => Named::PutAside(placed, old),
                    Replaced::Taken => Named::Taken,
                    Replaced::Free => {
                        way = Way::Free;
                        continue;
                    }
                }
            }
            Way::Replace { answered } => swap_names(run, acting, source, &written.item, (&target, answered))?,
            Way::MakeRoom { .. } => Named::Taken,
        };
        if let Some(item) = named.placed().cloned() {
            let end = finish(run, acting, source, &written.item, &target, named);
            return Ok(Placed { source: source.clone(), item, proof: written.proof.clone(), end });
        }
        taken += 1;
        if taken == TAKEN_ATTEMPTS {
            let answered = if let Way::Replace { answered } = &way { Some(answered) } else { None };
            return Err(ItemEnd::Fail(still_taken(to, source, &target, answered)).into());
        }
        let there = to.files().look(&target, &go_on).map_err(|error| Stop::of(to, error))?;
        match (there, &way) {
            (None, _) => way = Way::Free,
            // Still the item answered about: only the free name for it was taken, or something touched the new file.
            (Some(there), Way::MakeRoom { answered, .. }) if answered_about(answered, &there) => {
                let free =
                    free_beside(run, acting, &there.path, there.kind, &go_on).map_err(|error| Stop::of(to, error))?;
                let no_free_name = || ItemEnd::Fail(said(REPORT_FAILED_NO_FREE_NAME, &source.path));
                let free = free.ok_or_else(no_free_name)?;
                way = Way::MakeRoom { answered: there, free };
            }
            (Some(there), way) if way.answered().is_some_and(|answered| answered_about(answered, &there)) => {}
            (Some(there), _) => {
                let resolution = resolve(run, acting, item, &target, &there, &go_on)?;
                Place { target, way } = place_of(resolution, &there, &target, source)?;
            }
        }
    }
}

/// Why `source` did not take the name `target` once every question was used up: an item appeared there, or the one the
/// user answered Replace about last (`answered`) changed after each answer.
pub(super) fn still_taken(to: &Side, source: &ZoneItem, target: &Path, answered: Option<&ZoneItem>) -> Text {
    let is_written_to = |answered: &ZoneItem| {
        let there = to.files().look(target, &CancelToken::new()).ok().flatten();
        there.is_some_and(|there| to.files().same_place(answered, &there) && !answered_about(answered, &there))
    };
    match answered {
        Some(answered) if is_written_to(answered) => said(REPORT_FAILED_BEING_WRITTEN, target),
        _ => said(REPORT_FAILED_EXISTS, &source.path),
    }
}

/// What became of one try to take a name; the file as it is at that name.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Named {
    /// The file has the name, which was free.
    New(Box<ZoneItem>),
    /// The file has the name, and the old one is where the new one was. `old`: the one the user answered about, as it
    /// was looked at right after the swap. `None` when another one, or nothing, is there: nothing is removed then.
    Swapped { new: Box<ZoneItem>, old: Option<Box<ZoneItem>> },
    /// The file has the name and was read there; the old one waits at a hidden name of its own.
    PutAside(Box<ZoneItem>, Box<Old>),
    /// The file has the name, and the old one was left aside, which is said. What is where the new one was is not
    /// looked at.
    LeftAside(Box<ZoneItem>),
    /// Nothing was changed: another item is there, or one of the two was touched.
    Taken,
}

impl Named {
    fn placed(&self) -> Option<&ZoneItem> {
        match self {
            Named::New(placed)
            | Named::Swapped { new: placed, .. }
            | Named::PutAside(placed, _)
            | Named::LeftAside(placed) => Some(placed),
            Named::Taken => None,
        }
    }
}

/// The exclusive rename. Where its answer proves nothing, the file has the name once it gave there what its source
/// gave; one that does not is neither counted nor touched again, and no Retry is asked: it would find the name free in
/// the list, and land on the file that lies there.
fn take_free_name(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    written: &Written,
    target: &Path,
) -> Result<Named, Unplaced> {
    let (to, go_on) = (acting.to, CancelToken::new());
    let ours = still(to, &written.item, &go_on).map_err(|error| midway(to, error, source))?;
    if acting.renames() && to.files().look(target, &go_on).map_err(|error| Stop::of(to, error))?.is_some() {
        return Ok(Named::Taken);
    }
    let placed = match rename_once(run, to, &ours, target)? {
        Acted::Done(placed) => placed,
        Acted::Refused(ZoneError::Exists | ZoneError::Changed | ZoneError::NotFound) => return Ok(Named::Taken),
        Acted::Refused(error) => {
            acting.remember_left(&error, target);
            return Err(Stop::of(to, error).into());
        }
        // At its hidden name still, by its bytes, it is removed there; else it may lie at the other one.
        Acted::OnlySaid if acting.renames() => match stands(&run.trace, to, &ours, &written.proof) {
            Ok(()) => return Err(Stop::of(to, ZoneError::OnlySaid).into()),
            Err(error) => return Err(not_counted(run, to, source, (&ours.path, target), &error)),
        },
        // The disk's: it may have the name, or be at its hidden one.
        Acted::OnlySaid => {
            acting.remember_there([&ours.path, target]);
            may_be_at(run, to, &source.path, (&ours.path, target));
            let unknown = ZoneError::Unconfirmed.text(&name_of(&source.path), to.name());
            return Err(Unplaced::Unknown(ItemEnd::Fail(unknown)));
        }
        Acted::Unknown(error) => return Err(not_counted(run, to, source, (&ours.path, target), &error)),
    };
    if !acting.renames() {
        return Ok(Named::New(Box::new(placed)));
    }
    match read_there(run, acting, source, written, (&ours.path, &placed)) {
        Ok(()) => Ok(Named::New(Box::new(placed))),
        Err(Unread { error, is_ours: true }) => Err(not_counted(run, to, source, (&ours.path, target), &error)),
        Err(Unread { error, is_ours: false }) => Err(Unplaced::Unknown(changed_or_lost(source, &error))),
    }
}

/// A file that was not read under its name after its rename, or whose rename nobody answered: it is at one of `places`,
/// is neither counted nor touched again, and is said.
fn not_counted(
    run: &mut ZoneRun<'_>,
    to: &Side,
    source: &ZoneItem,
    places: (&Path, &Path),
    error: &ZoneError,
) -> Unplaced {
    may_be_at(run, to, &source.path, places);
    Unplaced::Unknown(changed_or_lost(source, error))
}

/// The end of the copy of `source` after `error`.
fn changed_or_lost(source: &ZoneItem, error: &ZoneError) -> ItemEnd {
    ItemEnd::of_run(error).unwrap_or_else(|| ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &source.path)))
}

/// The swap with the file the user answered about; with no other one, and with none that changed since.
fn swap_names(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    written: &ZoneItem,
    (target, answered): (&Path, &ZoneItem),
) -> Result<Named, Unplaced> {
    let to = acting.to;
    let go_on = CancelToken::new();
    let ours = still(to, written, &go_on).map_err(|error| midway(to, error, source))?;
    let there = to.files().look(target, &go_on).map_err(|error| Stop::of(to, error))?;
    let Some(old) = there.filter(|there| answered_about(answered, there)) else { return Ok(Named::Taken) };
    let new = run.reach.admit_item(&to.zone, &ours).map_err(|error| run.refused(&ours.path, &error))?;
    let replaced = run.reach.admit_item(&to.zone, &old).map_err(|error| run.refused(target, &error))?;
    let there = |path: &Path, was: &ZoneItem| {
        let now = to.files().look(path, &go_on).ok().flatten();
        now.filter(|now| is_renamed_item(to.files(), was, now, to.is_special(now))).map(Box::new)
    };
    // Another one there is none of ours: no later look equals the written one at that path.
    let placed =
        || there(target, &ours).unwrap_or_else(|| Box::new(ZoneItem { path: target.to_path_buf(), ..ours.clone() }));
    match acted(swap_in_zone(&run.trace, &new, &replaced)) {
        Acted::Done(()) => Ok(Named::Swapped { new: placed(), old: there(&ours.path, &old) }),
        Acted::Refused(ZoneError::LeftAside { path, placed: is_placed, empty }) => {
            if let Some(name) = empty {
                let left = ZoneError::LeftEmpty { name };
                acting.remember_left(&left, if is_placed { &ours.path } else { target });
                run.line(LineKind::Failed, left.text(&name_of(target), to.name()));
            }
            // Where the new one was may be either of them: nobody touches it. Else the old one is aside for sure.
            let is_either = !is_placed && path == ours.path;
            let text = if is_either {
                left_either(acting, target, (target, &path))
            } else {
                shown(run, acting, &path, target)
            };
            if is_placed {
                run.line(LineKind::Failed, text);
                return Ok(Named::LeftAside(placed()));
            }
            let end = ItemEnd::Fail(text);
            Err(if is_either { Unplaced::Unknown(end) } else { end.into() })
        }
        Acted::Refused(ZoneError::Changed | ZoneError::NotFound | ZoneError::Exists) => Ok(Named::Taken),
        Acted::Unknown(error) => {
            let end = unanswered(run, to, &source.path, &error);
            // The user's old file may be there: called an unfinished copy only when it is one for sure.
            match to.files().look(&ours.path, &go_on) {
                Ok(None) => {}
                Ok(Some(now)) if same_item(to, written, &now) && !same_facts(answered, &now) => {
                    kept_at(run, REPORT_KEPT_TEMPORARY, &source.path, &ours.path);
                }
                _ => may_be_at(run, to, target, (target, &ours.path)),
            }
            Err(Unplaced::Unknown(end))
        }
        Acted::Refused(error) => Err(Stop::of(to, error).into()),
        Acted::OnlySaid => Err(Stop::of(to, ZoneError::OnlySaid).into()),
    }
}

/// The old file of `target` is at one of `places`, and nobody can tell at which; its line. What is seen there is
/// remembered.
fn left_either(acting: &mut Acting<'_>, target: &Path, (one, other): (&Path, &Path)) -> Text {
    acting.remember_there([one, other]);
    let at = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
    said(REPORT_LEFT_EITHER, target).with("one", at(one)).with("other", at(other))
}

/// The old file that a stopped Replace left at `aside` gets a visible free name beside `target`, by one try; the line
/// that says where it is then. A locked one keeps its lock, and so its hidden name.
fn shown(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, aside: &Path, target: &Path) -> Text {
    let (to, go_on) = (acting.to, CancelToken::new());
    let at =
        |path: &Path| said(REPORT_LEFT_ASIDE, target).with("old", TextArg::Path(path.to_string_lossy().into_owned()));
    let Ok(Some(old)) = to.files().look(aside, &go_on) else { return at(aside) };
    let Ok(Some(free)) = free_beside(run, acting, target, EntryKind::File, &go_on) else { return at(aside) };
    let visible = target.with_file_name(free);
    match rename_once(run, to, &old, &visible) {
        // The report says where it is: no later item of the run may replace it there.
        Ok(Acted::Done(shown)) => {
            acting.remember(shown);
            at(&visible)
        }
        Ok(Acted::OnlySaid | Acted::Unknown(_)) => left_either(acting, target, (aside, &visible)),
        Ok(Acted::Refused(error @ ZoneError::LeftEmpty { .. })) => {
            acting.remember_left(&error, &visible);
            run.line(LineKind::Failed, error.text(&name_of(target), to.name()));
            at(aside)
        }
        Ok(Acted::Refused(_)) | Err(_) => at(aside),
    }
}

/// The file has its name: it is remembered, so that no later item of the run takes it, the old one is put away, and a
/// date that was lost is said.
pub(super) fn finish(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    written: &ZoneItem,
    target: &Path,
    named: Named,
) -> Option<ItemEnd> {
    let to = acting.to;
    let now = to.files().look(target, &CancelToken::new()).ok().flatten();
    // What is there by now may be another program's: ours is known by its place.
    let itself = named.placed().unwrap_or(written);
    let placed = now.filter(|now| to.files().same_place(itself, now));
    acting.remember(placed.unwrap_or_else(|| ZoneItem { path: target.to_path_buf(), ..itself.clone() }));
    let end = match named {
        Named::Swapped { new, old } => put_away(run, acting, &written.path, old.as_deref(), &new),
        Named::PutAside(_, old) => remove_old(run, acting, &old),
        Named::New(_) | Named::LeftAside(_) | Named::Taken => None,
    };
    // A copy within the device has none of it. A zone that does not tell is met by the next act.
    let is_lost = || acting.way == Route::Within || to.files().keeps_dates().is_ok_and(|keeps| keeps == Some(false));
    if source.modified.is_some() && is_lost() {
        let lost = Kept::lost(vec![Metadata::Modified]);
        if let Some(text) = lost.text(&name_of(&source.path)) {
            run.line(LineKind::KeptPartly, text);
        }
    }
    end
}

/// The old file of a Replace, at the hidden name `hidden` since the swap: removed when the swap is on the Mac's disk
/// for good, the new file `new` still in its place, and it is `was`, the one the user answered about as it was right
/// after the swap (none: another one was there); else, or when it stays, it gets a visible name beside `new` and is
/// said, with its hidden path when it gets none or is out of sight. `Some` ends the run; the new file has its name all
/// the same.
fn put_away(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    hidden: &Path,
    was: Option<&ZoneItem>,
    new: &ZoneItem,
) -> Option<ItemEnd> {
    let to = acting.to;
    let target = new.path.as_path();
    // The new file was put on the disk before the swap; a phone has no such act.
    let folder = target.parent().unwrap_or(target);
    let is_settled = to.disk.as_ref().is_none_or(|disk| disk.settle(folder).is_ok());
    let is_replaced = is_settled && still(to, new, &CancelToken::new()).is_ok();
    let old = match to.files().look(hidden, &CancelToken::new()) {
        Ok(None) if is_replaced => return None,
        // Its folder was renamed, or its disk went away.
        Ok(None) => {
            kept_at(run, REPORT_KEPT_REPLACED, target, hidden);
            return None;
        }
        Ok(Some(old)) => old,
        Err(error) => {
            kept_at(run, REPORT_KEPT_REPLACED, target, hidden);
            return ItemEnd::of_run(&error);
        }
    };
    let admitted = match run.reach.admit_item(&to.zone, &old) {
        Ok(admitted) => admitted,
        Err(error) => {
            kept_at(run, REPORT_KEPT_REPLACED, target, hidden);
            return Some(run.refused(hidden, &error));
        }
    };
    if is_replaced && was.is_some_and(|was| same_item(to, was, &old)) {
        match acted(remove_in_zone(&run.trace, &admitted)) {
            Acted::Done(()) | Acted::Refused(ZoneError::NotFound) => return None,
            Acted::Unknown(error) => {
                let end = unanswered(run, to, target, &error);
                kept_at(run, REPORT_KEPT_REPLACED, target, hidden);
                return Some(end);
            }
            // It stays: its line says so.
            Acted::Refused(_) | Acted::OnlySaid => {}
        }
    }
    make_visible(run, acting, hidden, target)
}

/// What is at `hidden` gets a free name beside `target`, where the user sees it, and where it is then is said. `Some`
/// ends the run: nobody answered the rename.
fn make_visible(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, hidden: &Path, target: &Path) -> Option<ItemEnd> {
    let to = acting.to;
    let go_on = CancelToken::new();
    for _ in 0..TAKEN_ATTEMPTS {
        // Looked at anew: an attempt to remove it, or a program, may have touched it.
        let Ok(Some(old)) = to.files().look(hidden, &go_on) else { break };
        let Ok(Some(free)) = free_beside(run, acting, target, EntryKind::File, &go_on) else { break };
        let visible = target.with_file_name(free);
        match rename_once(run, to, &old, &visible) {
            Ok(Acted::Done(shown)) => {
                // The report says where it is: no later item of the run may replace it there.
                acting.remember(shown);
                kept_at(run, REPORT_KEPT_REPLACED, target, &visible);
                return None;
            }
            Ok(Acted::Refused(ZoneError::Exists | ZoneError::Changed)) => {}
            Ok(Acted::OnlySaid) => {
                acting.remember_there([hidden, &visible]);
                may_be_at(run, to, target, (hidden, &visible));
                return None;
            }
            Ok(Acted::Unknown(error)) => {
                may_be_at(run, to, target, (hidden, &visible));
                return Some(ItemEnd::lost(&error));
            }
            Ok(Acted::Refused(error @ ZoneError::LeftEmpty { .. })) => {
                acting.remember_left(&error, &visible);
                run.line(LineKind::Failed, error.text(&name_of(target), to.name()));
                break;
            }
            Ok(Acted::Refused(_)) | Err(_) => break,
        }
    }
    kept_at(run, REPORT_KEPT_REPLACED, target, hidden);
    None
}

/// A hidden file of this run that nobody needs any more, removed whatever was pressed. One that stays is said with its
/// path; another file that is there by now is none of this run's, and is neither removed nor said. `Some` ends the run:
/// the zone is lost, or it did not say whether the file was removed.
fn discard(run: &mut ZoneRun<'_>, to: &Side, source: &ZoneItem, left: &ZoneItem) -> Option<ItemEnd> {
    let removed = match to.files().look(&left.path, &CancelToken::new()) {
        Ok(None) => return None,
        Ok(Some(now)) if !to.files().same_place(left, &now) => return None,
        // Somebody wrote to it.
        Ok(Some(now)) if !same_facts(left, &now) => Err(ZoneError::Changed),
        Ok(Some(now)) => match run.reach.admit_item(&to.zone, &now) {
            Ok(admitted) => remove_in_zone(&run.trace, &admitted),
            Err(_) => Err(ZoneError::PermissionDenied),
        },
        // Only the look was not answered: it stays, for sure.
        Err(error) => {
            kept_at(run, REPORT_KEPT_TEMPORARY, &source.path, &left.path);
            return ItemEnd::of_run(&error);
        }
    };
    match acted(removed) {
        Acted::Done(()) | Acted::Refused(ZoneError::NotFound) => None,
        Acted::Unknown(error) => Some(unanswered(run, to, &left.path, &error)),
        Acted::Refused(_) | Acted::OnlySaid => {
            kept_at(run, REPORT_KEPT_TEMPORARY, &source.path, &left.path);
            None
        }
    }
}

/// The line `key` for the item `path`, with where something of it is now.
pub(super) fn kept_at(run: &mut ZoneRun<'_>, key: CoreKey, path: &Path, at: &Path) {
    let kept = TextArg::Path(at.to_string_lossy().into_owned());
    run.line(LineKind::Failed, said(key, path).with("kept", kept));
}

#[cfg(test)]
mod tests;
