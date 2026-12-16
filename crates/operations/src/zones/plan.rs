//! The plan of a copy or a move between two zones, and its question. The plan writes nothing: each item is looked at and
//! walked through its zone's files, and each target checked against the destination's limits (`select.rs`); the question
//! says what was found, and a destination typed in it is planned again before anything is written (`confirm.rs`).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, DestinationProblem, EntryKind, LineKind, Location, OPERATION_REFUSED_DOUBLED_FOLDER,
    OPERATION_REFUSED_INTO_ITSELF, OPERATION_REFUSED_READ_ONLY, OPERATION_REFUSED_READ_ONLY_ZONE,
    OPERATION_REFUSED_SAME_FOLDER, Phase, Placing, REPORT_FAILED_SPECIAL, REPORT_REFUSED_LINK,
    REPORT_REFUSED_MOUNT_POINT, REPORT_SKIPPED_CHANGED, RefusedView, Text, TextArg, Transfer, ZoneError, ZoneFacts,
    ZoneItem, core_text, no_room, space_note,
};

use super::route::Route;
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use crate::executor::walk::in_walk_order;
use crate::room::least_bytes;
use crate::sidecar::{Beside, paired, sidecar_items};
use crate::zone_reach::ZoneReachError;
use crate::{ReachError, Role};

mod confirm;
mod elsewhere;
mod select;

pub(crate) use confirm::{Confirmed, confirm, first_one_file, keeps_note, one_file_lines, one_file_notes};
use elsewhere::moved_path;
pub(super) use elsewhere::{beside_itself, copied_as, into_new};
use select::{Candidate, Refused, with_existing, within_limits, without_clashes, without_sidecars_of_others};

/// What a copy or a move will do, found before anything is written.
pub(crate) struct ZonePlan {
    /// The folder the items land in, as its zone told it.
    pub(crate) folder: ZoneItem,
    /// What the destination takes.
    pub(crate) facts: ZoneFacts,
    /// In the walk's order: each kept item; folders before their content.
    pub(crate) acts: Vec<PlannedItem>,
    /// Every item left out, in the walk's order; the question's `refused` and the report's `Refused` lines both.
    pub(crate) refused: Vec<RefusedView>,
    /// The paths of those.
    pub(crate) left_out: Vec<PathBuf>,
    /// The report's `Skipped` words of each item that is not the one the panel showed; the question says nothing of it.
    pub(crate) skipped: Vec<Text>,
    /// How the items get there.
    pub(crate) way: Route,
}

/// One item the plan keeps.
pub(crate) struct PlannedItem {
    /// The item as the plan saw it.
    pub(crate) source: ZoneItem,
    /// Where it lands: the destination joined with its path below its source's folder.
    pub(crate) target: PathBuf,
    /// One of the operation's own items, not an entry below one.
    pub(crate) top: bool,
    /// What was at the target, for the question alone. `None` is no free name: what could not be looked at is `None`
    /// too, and the act looks again.
    pub(crate) exists: Option<ZoneItem>,
}

/// The act's target is there and is not a folder it merges with: a question is asked about it.
fn is_conflict(act: &PlannedItem) -> bool {
    act.exists.as_ref().is_some_and(|there| !merges(&act.source, there))
}

impl ZonePlan {
    /// The top items kept.
    fn items(&self) -> u64 {
        self.acts.iter().filter(|act| act.top).count() as u64
    }

    /// The kept files' bytes.
    fn bytes(&self) -> u64 {
        self.acts.iter().map(|act| act.source.size.get()).fold(0, u64::saturating_add)
    }

    /// What the question says of the size: nothing when a folder is kept without its walk.
    fn size(&self) -> Option<ByteSize> {
        let is_unwalked = |act: &PlannedItem| self.way == Route::Move && act.source.kind == EntryKind::Folder;
        (!self.acts.iter().any(is_unwalked)).then(|| ByteSize::new(self.bytes()))
    }

    /// The bytes the destination must take: none of what the zone moves itself.
    fn needed(&self) -> ByteSize {
        ByteSize::new(if self.way == Route::Move { 0 } else { self.bytes() })
    }

    /// The bytes the destination must take at the least: every conflict answered Skip (`room::least_bytes`).
    fn least_needed(&self) -> ByteSize {
        if self.way == Route::Move {
            return ByteSize::new(0);
        }
        let acts = self.acts.iter().map(|act| (act.source.path.as_path(), act.source.size.get(), is_conflict(act)));
        ByteSize::new(least_bytes(acts))
    }

    /// The note on the room, when it is short. Every item's: an old one is still there while its new one is written.
    pub(super) fn room_note(&self) -> Option<Text> {
        let needed = self.needed();
        self.facts.free.filter(|free| *free < needed).map(|free| space_note(needed, free))
    }

    /// The targets already there, but a folder merged with an incoming folder.
    fn conflicts(&self) -> u64 {
        self.acts.iter().filter(|act| is_conflict(act)).count() as u64
    }

    /// The folder was made, or the item has its new name: everything planned at `was` goes to `now`.
    pub(super) fn land_at(&mut self, was: &Path, now: &Path) {
        for act in &mut self.acts {
            act.target = moved_path(&act.target, was, now);
        }
    }

    /// The report's line of each item that is left out.
    pub(super) fn say_left_out(&self, run: &mut ZoneRun<'_>) {
        for text in &self.skipped {
            run.line(LineKind::Skipped, text.clone());
        }
        for view in &self.refused {
            run.line(view.left_out.line_kind(), view.reason.clone());
        }
    }

    /// What the progress counts up to.
    pub(super) fn tell_totals(&self, run: &mut ZoneRun<'_>) {
        run.items_total = Some(self.items());
        run.bytes_total = self.size();
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.acts.iter().filter(|act| act.top).map(|act| name_of(&act.source.path)).collect()
    }
}

/// Why there is no plan.
pub(crate) enum PlanRefusal {
    /// The destination is not there, or is no folder.
    NoFolder {
        /// The destination.
        path: PathBuf,
        /// Which of the two.
        problem: DestinationProblem,
    },
    /// The run ends so.
    Ended(ItemEnd),
}

impl From<ItemEnd> for PlanRefusal {
    fn from(end: ItemEnd) -> Self {
        Self::Ended(end)
    }
}

impl PlanRefusal {
    /// The run's end for the destination the operation was given.
    pub(super) fn into_end(self) -> ItemEnd {
        match self {
            Self::Ended(end) => end,
            Self::NoFolder { path, problem: DestinationProblem::Missing } => {
                ItemEnd::Refused(ReachError::Missing { path }.text())
            }
            Self::NoFolder { path, .. } => {
                ItemEnd::Refused(ReachError::Unreadable { path, kind: ErrorKind::NotADirectory }.text())
            }
        }
    }
}

/// Whether a transfer takes its sources away.
pub(super) fn removes(transfer: Transfer) -> bool {
    matches!(transfer, Transfer::Move | Transfer::DropMove)
}

/// Plans `items` of `from` into `folder` of `to`; a move wants both sides to take a change, and passes over what is in
/// `folder` already. What the zone moves itself, `way`, is one item, also a folder, and is not walked.
fn plan(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    folder: &Path,
    (transfer, way): (Transfer, Route),
) -> Result<ZonePlan, PlanRefusal> {
    run.tell(Phase::Planning, None);
    let probe = items.iter().find_map(|item| item.path.file_name()).unwrap_or_default();
    let (folder, facts) = destination(run, probe, to, folder)?;
    let places = Places::of(run, &folder, from.same_zone(to).then_some(to))?;
    let (tops, skipped) = judged(run, items, from, places, (transfer, way))?;
    laid_out(run, (tops, skipped), (from, to), Landing { folder, facts, is_there: true }, way)
}

/// The items that go, as the zone has them, and the words of each that is not the one the panel showed.
fn judged(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    from: &Side,
    mut places: Places<'_>,
    (transfer, way): (Transfer, Route),
) -> Result<(Vec<ZoneItem>, Vec<Text>), PlanRefusal> {
    // Every item is judged before the first is walked: a walk of a phone may take long.
    let (mut tops, mut skipped) = (Vec::with_capacity(items.len()), Vec::new());
    // A `._x` with marks goes with its `x`, which is an item too.
    let left_out = sidecar_items(&items.iter().map(|item| item.path.as_path()).collect::<Vec<_>>(), |folder| {
        from.sidecars(folder)
    });
    let items = items.iter().filter(|item| !left_out.contains_key(&item.path)).cloned().collect();
    for item in &paired(items, |item: &Location| item.path.as_path(), |_| Beside::Before) {
        run.tell(Phase::Planning, item.path.file_name());
        let top = if removes(transfer) || way == Route::Within {
            match as_shown(run, from, &item.path)? {
                Ok(top) => top,
                Err(text) => {
                    skipped.push(text);
                    continue;
                }
            }
        } else {
            source(run, from, &item.path)?
        };
        if places.judge(run, from, &top, removes(transfer))? == Judged::Goes {
            tops.push(top);
        }
    }
    if let Some(top) = tops.first().filter(|_| removes(transfer)) {
        writable(from, &top.path)?;
    }
    Ok((tops, skipped))
}

/// Where the items land.
struct Landing {
    folder: ZoneItem,
    facts: ZoneFacts,
    /// The folder is there: what is in it may have the name of an item.
    is_there: bool,
}

/// The plan of what goes: each item walked, its target checked.
fn laid_out(
    run: &mut ZoneRun<'_>,
    (tops, skipped): (Vec<ZoneItem>, Vec<Text>),
    (from, to): (&Side, &Side),
    Landing { folder, facts, is_there }: Landing,
    way: Route,
) -> Result<ZonePlan, PlanRefusal> {
    let mut candidates = Vec::new();
    let mut refused = Vec::new();
    let mut order = 0;
    for top in tops {
        let base = top.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let found = if way == Route::Move { vec![top] } else { walk(run, from, top)? };
        // A folder refused here: nothing below it goes, though the walk may have read it a moment before.
        let mut left: Vec<PathBuf> = Vec::new();
        for (index, found) in found.into_iter().enumerate() {
            order += 1;
            if left.iter().any(|folder| found.path.starts_with(folder)) {
                continue;
            }
            if let Some(reason) = never_copied(&found, from, to) {
                left.push(found.path.clone());
                refused.push(Refused::new(order, found.path, reason));
                continue;
            }
            if !is_there
                && way == Route::Move
                && !found.own_name
                && let Some(reason) = never_named(run, from, &facts, &found)?
            {
                // No folder is made for it.
                refused.push(Refused::new(order, found.path, reason));
                continue;
            }
            let relative = found.path.strip_prefix(&base).map_err(|_| malformed(&found.path, from))?;
            let target = folder.path.join(relative);
            candidates.push(Candidate { source: found, target, top: index == 0, order, exists: None });
        }
    }
    let mut candidates = within_limits(candidates, &facts.limits, &mut refused);
    if is_there {
        candidates = with_existing(run, to, candidates, &folder.path, &mut refused)?;
    }
    let candidates = without_clashes(candidates, &facts.limits, &mut refused);
    let candidates = without_sidecars_of_others(candidates, to.sidecars(&folder.path), &mut refused);
    refused.sort_by_key(|refused| refused.order);
    let (left_out, refused) = refused.into_iter().map(|refused| (refused.path, refused.view)).unzip();
    let planned = ZonePlan {
        folder,
        facts,
        acts: candidates.into_iter().map(Candidate::planned).collect(),
        refused,
        left_out,
        skipped,
        way,
    };
    // Onto another disk what cannot fit even with every conflict skipped is refused before anything is made or
    // written, as the disk's own executor does; what fits so is asked with the note. A zone off the disk may make room
    // as it goes (a phone that deletes an old item first), and within one disk the disk's executor copies: there the
    // question has the note, and each item its own look.
    let onto_a_disk = to.disk.is_some() && !from.same_zone(to);
    match no_room(planned.least_needed(), planned.facts.free).filter(|_| onto_a_disk) {
        Some(reason) => Err(PlanRefusal::Ended(ItemEnd::Refused(reason))),
        None => Ok(planned),
    }
}

/// The destination, a folder that is there and may be written in, and what its zone takes. It is admitted by a path in
/// it, `probe`: `home` itself is never admitted.
pub(super) fn destination(
    run: &ZoneRun<'_>,
    probe: &OsStr,
    to: &Side,
    folder: &Path,
) -> Result<(ZoneItem, ZoneFacts), PlanRefusal> {
    let facts = to.files().facts();
    if let Some(end) = facts.as_ref().err().and_then(ItemEnd::of_run) {
        return Err(end.into());
    }
    if facts.as_ref().is_ok_and(|facts| facts.read_only) {
        return Err(read_only(to).into());
    }
    run.reach.admit_new(&to.zone, &folder.join(probe)).map_err(|error| match error {
        ZoneReachError::Disk(ReachError::Missing { path }) => missing_folder(path),
        ZoneReachError::Disk(ReachError::Unreadable { path, kind: ErrorKind::NotADirectory }) => no_folder(path),
        error => run.refused(folder, &error).into(),
    })?;
    let there = to.files().look(folder, run.cancel).map_err(|error| unread(folder, &error))?;
    let there = there.ok_or_else(|| missing_folder(folder.to_path_buf()))?;
    if there.kind != EntryKind::Folder {
        return Err(no_folder(folder.to_path_buf()));
    }
    stands_apart(run, to, &there)?;
    // Only now: the volume of a folder that is not there has no facts, and the checks above say it better.
    let facts = facts.map_err(|error| unread(folder, &error))?;
    Ok((there, facts))
}

/// Refuses a write into `folder` when another entry beside it, or beside a folder above it, may be the same folder:
/// what only that one lists has a name that looks free here, and a phone replaces it in silence. Asked of every folder
/// that an operation writes a name into.
pub(super) fn stands_apart(run: &ZoneRun<'_>, side: &Side, folder: &ZoneItem) -> Result<(), PlanRefusal> {
    if side.disk.is_some() {
        return Ok(());
    }
    has_no_double(side, folder)?;
    for above in folder.path.ancestors().skip(1) {
        has_no_double(side, &there(run, side, above)?)?;
    }
    Ok(())
}

/// The check of `stands_apart` for one folder, just looked at.
pub(super) fn has_no_double(side: &Side, folder: &ZoneItem) -> Result<(), ItemEnd> {
    let Some(other) = folder.one_file_with.iter().chain(&folder.twins).next() else { return Ok(()) };
    let text = |text: &str| TextArg::Text(text.to_owned());
    let reason = said(OPERATION_REFUSED_DOUBLED_FOLDER, &folder.path)
        .with("other", text(&other.to_string_lossy()))
        .with("zone", text(side.name()));
    Err(ItemEnd::Refused(reason))
}

/// The folder `path` once more, after an answer: a question may wait for hours, and a double that came meanwhile refuses
/// the write as one that was there before. Asked right before the first act of every run that writes a name into it, and
/// before a name question is asked again.
pub(super) fn folder_again(run: &ZoneRun<'_>, side: &Side, path: &Path) -> Result<ZoneItem, ItemEnd> {
    let folder = there(run, side, path).map_err(PlanRefusal::into_end)?;
    stands_apart(run, side, &folder).map_err(PlanRefusal::into_end)?;
    Ok(folder)
}

/// Why `item`, which its zone calls otherwise than it is listed, cannot get its listed name, without which it never
/// moves: nothing can be renamed there, or its folder may not be written in.
fn never_named(
    run: &ZoneRun<'_>,
    side: &Side,
    facts: &ZoneFacts,
    item: &ZoneItem,
) -> Result<Option<Text>, PlanRefusal> {
    if facts.placing == Placing::Direct {
        return Ok(Some(ZoneError::Unsupported.text(&name_of(&item.path), side.name())));
    }
    match its_folder_stands_apart(run, side, item) {
        Ok(()) => Ok(None),
        Err(ItemEnd::Fail(reason)) => Ok(Some(reason)),
        Err(end) => Err(end.into()),
    }
}

/// `item` gets a name in its own folder, so that has to be one that may be written in; else the item fails.
pub(super) fn its_folder_stands_apart(run: &ZoneRun<'_>, side: &Side, item: &ZoneItem) -> Result<(), ItemEnd> {
    let folder = item.path.parent().unwrap_or(&item.path);
    folder_again(run, side, folder).map(drop).map_err(|end| match end {
        ItemEnd::Refused(text) => ItemEnd::Fail(text),
        end => end,
    })
}

/// The end of a run that would change `side`, which takes no change.
fn read_only(side: &Side) -> ItemEnd {
    ItemEnd::Refused(if side.disk.is_some() {
        core_text(OPERATION_REFUSED_READ_ONLY)
    } else {
        core_text(OPERATION_REFUSED_READ_ONLY_ZONE).with("zone", TextArg::Text(side.name().to_owned()))
    })
}

/// Refuses a run that changes the item `path` of a side that takes no change.
pub(super) fn writable(side: &Side, path: &Path) -> Result<(), PlanRefusal> {
    let facts = side.files().facts().map_err(|error| unread(path, &error))?;
    if facts.read_only { Err(read_only(side).into()) } else { Ok(()) }
}

fn missing_folder(path: PathBuf) -> PlanRefusal {
    PlanRefusal::NoFolder { path, problem: DestinationProblem::Missing }
}

fn no_folder(path: PathBuf) -> PlanRefusal {
    PlanRefusal::NoFolder { path, problem: DestinationProblem::NotAFolder }
}

/// The item at `path`, read: on the disk once its reach admits it, off it when the path is plain, whatever the rule of
/// the zones says of a change.
pub(super) fn source(run: &ZoneRun<'_>, from: &Side, path: &Path) -> Result<ZoneItem, PlanRefusal> {
    let admitted = match from.disk {
        Some(_) => run.reach.disk().admit(path, Role::Existing).map(drop).map_err(ZoneReachError::from),
        None => run.reach.check(&from.zone.place, path, Role::Existing),
    };
    admitted.map_err(|error| run.refused(path, &error))?;
    there(run, from, path)
}

/// The item that the panel showed at `path`, as `source` reads it; the report's words when the zone finds another one
/// there: it finds a name in any case and form, so that is not the item the user sees. Asked of whatever is renamed,
/// moved or deleted. The disk gives back the path it was asked by, so there this tells nothing.
pub(super) fn as_shown(run: &ZoneRun<'_>, side: &Side, path: &Path) -> Result<Result<ZoneItem, Text>, PlanRefusal> {
    let item = source(run, side, path)?;
    Ok(if item.path == path { Ok(item) } else { Err(said(REPORT_SKIPPED_CHANGED, path)) })
}

/// The item at `path`, which has to be there.
pub(super) fn there(run: &ZoneRun<'_>, side: &Side, path: &Path) -> Result<ZoneItem, PlanRefusal> {
    let found = side.files().look(path, run.cancel).map_err(|error| unread(path, &error))?;
    found.ok_or_else(|| unread(path, &ZoneError::NotFound))
}

/// The places a source may not be: the destination and the folders above it. One place is told by the zone's
/// `same_place`, as two paths, and two ids, may be one folder.
struct Places<'a> {
    /// Both sides' zone; `None` when they are two, as no item of one is a place of the other.
    zone: Option<&'a Side>,
    /// The destination first, then each folder above it up to the root.
    way: Vec<ZoneItem>,
    /// The sources' folders met so far, and whether each is the destination.
    folders: HashMap<PathBuf, bool>,
    /// The items go into a folder that is still to be made in the destination: none is in it already.
    is_above: bool,
}

/// What a run does with one of its items.
#[derive(Debug, PartialEq, Eq)]
enum Judged {
    Goes,
    /// It is in the destination already, and a move of it does nothing.
    IsThere,
}

impl<'a> Places<'a> {
    fn of(run: &ZoneRun<'_>, destination: &ZoneItem, zone: Option<&'a Side>) -> Result<Places<'a>, PlanRefusal> {
        let mut way = vec![destination.clone()];
        if let Some(side) = zone {
            for above in destination.path.ancestors().skip(1) {
                way.push(there(run, side, above)?);
            }
        }
        Ok(Places { zone, way, folders: HashMap::new(), is_above: false })
    }

    /// Refuses a source that is the destination or holds it, then one that is in the destination already, unless it
    /// `moves` and the two folders are one by their path: two paths may be one folder, and one file two items in it.
    fn judge(&mut self, run: &ZoneRun<'_>, from: &Side, source: &ZoneItem, moves: bool) -> Result<Judged, PlanRefusal> {
        let (Some(side), Some(folder)) = (self.zone, source.path.parent()) else { return Ok(Judged::Goes) };
        let files = side.files();
        if self.way.iter().any(|above| files.same_place(above, source)) {
            return Err(ItemEnd::Refused(said(OPERATION_REFUSED_INTO_ITSELF, &source.path)).into());
        }
        if self.is_above {
            return Ok(Judged::Goes);
        }
        if !self.folders.contains_key(folder) {
            let here = there(run, from, folder)?;
            let same = self.way.first().is_some_and(|destination| files.same_place(destination, &here));
            self.folders.insert(folder.to_path_buf(), same);
        }
        if self.folders.get(folder) != Some(&true) {
            return Ok(Judged::Goes);
        }
        if moves && self.way.first().is_some_and(|destination| destination.path == folder) {
            return Ok(Judged::IsThere);
        }
        Err(ItemEnd::Refused(core_text(OPERATION_REFUSED_SAME_FOLDER)).into())
    }
}

/// `top` and, for a folder, everything below it depth first: a folder before its content, names in byte order. A folder
/// met again below itself ends the plan: a zone that says so would never end. So does an entry that does not lie in its
/// folder: it would land in another one. A folder of the disk at which another volume is mounted is listed and never
/// read.
pub(super) fn walk(run: &mut ZoneRun<'_>, from: &Side, top: ZoneItem) -> Result<Vec<ZoneItem>, PlanRefusal> {
    let mut found = Vec::new();
    // The folders from the top down to the entry at hand.
    let mut way: Vec<ZoneItem> = Vec::new();
    let mut stack = vec![(0, top)];
    while let Some((depth, item)) = stack.pop() {
        run.stop_if_cancelled()?;
        run.tell(Phase::Planning, item.path.file_name());
        way.truncate(depth);
        if item.kind == EntryKind::Folder && !from.is_mounted_at(&item) {
            if way.iter().any(|above| from.files().same_place(above, &item)) {
                return Err(malformed(&item.path, from));
            }
            let inside = from.files().children(&item, run.cancel).map_err(|error| unread(&item.path, &error))?;
            if let Some(elsewhere) = inside.iter().find(|child| child.path.parent() != Some(&item.path)) {
                return Err(malformed(&elsewhere.path, from));
            }
            let inside = in_order(from, &item.path, inside);
            stack.extend(inside.into_iter().rev().map(|child| (depth + 1, child)));
            way.push(item.clone());
        }
        found.push(item);
    }
    Ok(found)
}

/// The items of `folder` in byte order of their names; on a volume with `._` files, as the disk's walk orders them
/// (`in_walk_order`): a `._x` that goes with its `x` is left out.
fn in_order(side: &Side, folder: &Path, mut inside: Vec<ZoneItem>) -> Vec<ZoneItem> {
    if !side.sidecars(folder) {
        inside.sort_by(|one, other| one.path.file_name().cmp(&other.path.file_name()));
        return inside;
    }
    let names = inside.iter().filter_map(|item| item.path.file_name().map(OsStr::to_os_string)).collect();
    let mut by_name: HashMap<OsString, ZoneItem> =
        inside.into_iter().filter_map(|item| Some((item.path.file_name()?.to_os_string(), item))).collect();
    in_walk_order(folder, names, true, Beside::Before).into_iter().filter_map(|name| by_name.remove(&name)).collect()
}

/// Why an item is in no copy, whatever the destination's limits: a link, which is never followed instead, what is
/// no file at all, and another volume.
fn never_copied(item: &ZoneItem, from: &Side, to: &Side) -> Option<Text> {
    if item.kind == EntryKind::Link {
        return Some(said(REPORT_REFUSED_LINK, &item.path).with("zone", TextArg::Text(to.name().to_owned())));
    }
    if from.is_mounted_at(item) {
        return Some(said(REPORT_REFUSED_MOUNT_POINT, &item.path));
    }
    from.is_special(item).then(|| said(REPORT_FAILED_SPECIAL, &item.path))
}

/// An incoming folder meeting an existing folder: merged, not a conflict.
fn merges(source: &ZoneItem, there: &ZoneItem) -> bool {
    source.kind == EntryKind::Folder && there.kind == EntryKind::Folder
}

/// The plan's end when `path` could not be read.
pub(super) fn unread(path: &Path, error: &ZoneError) -> PlanRefusal {
    let path = path.to_path_buf();
    let end = ItemEnd::of_run(error).unwrap_or_else(|| {
        let refusal = match error {
            ZoneError::NotFound => ReachError::Missing { path },
            _ => ReachError::Unreadable { path, kind: ErrorKind::Other },
        };
        ItemEnd::Refused(refusal.text())
    });
    end.into()
}

/// The plan's end when the zone says what can not be.
fn malformed(path: &Path, from: &Side) -> PlanRefusal {
    let error = ZoneError::Failed { kind: "malformed".to_owned() };
    ItemEnd::Refused(error.text(&name_of(path), from.name())).into()
}
