//! The plan of a copy or a move, and its question. The plan writes nothing: each source is admitted and read with
//! `symlink_metadata` (a link is an item, never followed), walked where the act will copy, and each target checked
//! against the destination's limits (`select.rs`); the question says what was found, and an edited destination is
//! planned again before anything is written (`confirm.rs`).

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, DestinationProblem, LeftOut, Location, OPERATION_REFUSED_INTO_ITSELF, OPERATION_REFUSED_READ_ONLY,
    OPERATION_REFUSED_SAME_FOLDER, OperationError, Phase, RefusedView, Text, TextArg, TraceAct, TraceResult, TraceStep,
    Transfer, VolumeFacts, core_text, no_room,
};

use super::walk::{Found, FoundKind, WalkError, is_mounted, look, walk};
use super::{Run, name_of, said};
use crate::reach::io_refusal;
use crate::room::least_bytes;
use crate::same_disk::SameDisk;
use crate::sidecar::{Beside, paired, sidecar_items, with_their_owners};
use crate::{ReachError, Role};

mod confirm;
mod select;

pub(crate) use confirm::{confirm, without_dots};
use select::{Candidate, with_existing, within_limits, without_clashes, without_sidecars_of_others};

/// What a copy or a move will do, found before anything is written.
pub(crate) struct TransferPlan {
    /// The folder the items land in.
    pub destination: PathBuf,
    /// The run made that folder itself.
    pub is_destination_new: bool,
    /// The destination's volume.
    pub facts: VolumeFacts,
    /// The destination's disk, taken with its facts: what the run writes on once it is confirmed.
    pub disk: SameDisk,
    /// In the walk's order: each kept item; folders before their content.
    pub acts: Vec<PlannedAct>,
    /// Every item left out, in the walk's order: a name the destination refuses (`LimitProblem::text(name)`), a
    /// special file (`core.report.failed.special`) or another volume (`core.report.refused.mount-point`), at the source
    /// or at the destination; the question's `refused` and the report's `Refused` lines both.
    pub refused: Vec<RefusedView>,
    /// Every source is on the destination's volume.
    pub same_volume: bool,
    /// A folder was kept without its walk (a move within one volume), so its bytes are unknown.
    pub unwalked: bool,
    /// The walked source folders that hold an entry left out (`refused`): a move keeps them for it.
    pub holding: HashSet<PathBuf>,
}

/// One item the plan keeps.
#[derive(Clone)]
pub(crate) struct PlannedAct {
    /// The item as the plan read it.
    pub source: Found,
    /// Where it lands: the destination joined with its path below its source's folder.
    pub target: PathBuf,
    /// One of the operation's own items, not an entry below one.
    pub top: bool,
    /// What is at the target now, read without following a link.
    pub exists: Option<Found>,
}

/// Why a plan refuses the run before any question.
#[derive(Debug)]
pub(crate) enum PlanRefusal {
    /// The destination's volume is read only.
    ReadOnly,
    /// The destination is a source or inside one.
    IntoItself {
        /// The source's name.
        name: String,
    },
    /// A copy into its sources' own folder under their own names.
    SameFolder,
    /// The reach refused a path, or a path could not be read.
    Missing(ReachError),
    /// The token was set while walking.
    Cancelled,
    /// The destination's volume has less room than the plan needs (`commander_core::no_room`): its words.
    NoRoom(Text),
}

impl TransferPlan {
    /// The top items kept.
    pub(crate) fn items(&self) -> u64 {
        self.acts.iter().filter(|act| act.top).count() as u64
    }

    /// The kept files' bytes.
    pub(crate) fn bytes(&self) -> u64 {
        self.acts.iter().map(|act| act.source.size).fold(0, u64::saturating_add)
    }

    /// The targets already there, but a folder merged with an incoming folder.
    pub(crate) fn conflicts(&self) -> u64 {
        self.acts.iter().filter(|act| is_conflict(act)).count() as u64
    }

    /// The bytes the destination must take: none within one volume that clones, nor for a move on one volume. A
    /// Replace counts its new item whole: it is written before the old one goes.
    pub(crate) fn needed(&self, transfer: Transfer) -> u64 {
        if self.takes_no_room(transfer) { 0 } else { self.bytes() }
    }

    /// The bytes the destination must take at the least: every conflict answered Skip (`room::least_bytes`).
    fn least_needed(&self, transfer: Transfer) -> u64 {
        if self.takes_no_room(transfer) {
            return 0;
        }
        least_bytes(self.acts.iter().map(|act| (act.source.path.as_path(), act.source.size, is_conflict(act))))
    }

    fn takes_no_room(&self, transfer: Transfer) -> bool {
        self.same_volume && (self.facts.clones || is_move(transfer))
    }

    /// The size the question shows: unknown when a folder was kept without its walk.
    pub(crate) fn size(&self) -> Option<ByteSize> {
        (!self.unwalked).then(|| ByteSize::new(self.bytes()))
    }

    fn names(&self) -> Vec<String> {
        self.acts.iter().filter(|act| act.top).map(|act| name_of(&act.source.path)).collect()
    }
}

impl PlanRefusal {
    /// The run's refusal; `Cancelled` with the report so far for a cancelled walk.
    pub(crate) fn into_error(self, run: &Run<'_>) -> OperationError {
        match self.reason() {
            Some(reason) => OperationError::Refused { reason },
            None => run.cancelled(),
        }
    }

    fn reason(&self) -> Option<Text> {
        Some(match self {
            Self::ReadOnly => core_text(OPERATION_REFUSED_READ_ONLY),
            Self::IntoItself { name } => {
                core_text(OPERATION_REFUSED_INTO_ITSELF).with("name", TextArg::Text(name.clone()))
            }
            Self::SameFolder => core_text(OPERATION_REFUSED_SAME_FOLDER),
            Self::Missing(error) => error.text(),
            Self::NoRoom(reason) => reason.clone(),
            Self::Cancelled => return None,
        })
    }

    /// The words under the destination field for a typed destination the plan refused.
    fn under_the_field(&self) -> Option<Text> {
        match self {
            Self::Missing(ReachError::Missing { .. }) => Some(DestinationProblem::Missing.text()),
            Self::Missing(ReachError::Unreadable { kind: ErrorKind::NotADirectory, .. }) => {
                Some(DestinationProblem::NotAFolder.text())
            }
            other => other.reason(),
        }
    }
}

/// The act's target is there and is not a folder it merges with: a question is asked about it.
fn is_conflict(act: &PlannedAct) -> bool {
    act.exists.as_ref().is_some_and(|there| !merges(&act.source, there))
}

/// A source as the plan judged it against the destination.
struct Source {
    path: PathBuf,
    in_destination: bool,
    same_volume: bool,
}

/// Plans `items` into `destination`: no write, every read through `symlink_metadata`. `named` gives the one item a new
/// name (a copy under a new name, in its own folder).
pub(crate) fn plan(
    run: &mut Run<'_>,
    items: &[Location],
    destination: &Path,
    transfer: Transfer,
    named: Option<&OsStr>,
) -> Result<TransferPlan, PlanRefusal> {
    run.tell(Phase::Planning, None);
    let (facts, disk) = destination_facts(run, items, destination)?;
    let moving = is_move(transfer);
    if moving && run.on_a_read_only_volume(items) {
        return Err(PlanRefusal::ReadOnly);
    }
    let left_out = sidecar_items(&items.iter().map(|item| item.path.as_path()).collect::<Vec<_>>(), |folder| {
        run.sidecars_in(folder)
    });
    let items: Vec<Location> = items.iter().filter(|item| !left_out.contains_key(&item.path)).cloned().collect();
    let sources = judged(run, &items, destination, &facts, moving || named.is_some())?;
    // Renamed within its volume, `x` takes a `._x` of its own along: that one comes after it, and is not left out for
    // it. Anywhere else a `._x` comes first, so that the system never removes it with `x`.
    let is_carried = |source: &Source| moving && source.same_volume && facts.sidecars;
    let beside = |source: &Source| if is_carried(source) { Beside::After } else { Beside::Before };
    let sources = paired(sources, |source| source.path.as_path(), beside);
    let carried = sources.iter().filter(|source| is_carried(source)).map(|source| source.path.as_path());
    let along = with_their_owners(&carried.collect::<Vec<_>>());
    let mut candidates = Vec::new();
    let mut refused = Vec::new();
    let mut order = 0;
    let mut unwalked = false;
    let mut walked = HashSet::new();
    for source in sources.iter().filter(|source| !(moving && source.in_destination)) {
        run.tell(Phase::Planning, source.path.file_name());
        let volumes = run.ports.volumes.as_ref();
        // A move within one volume renames a top item whole, unwalked.
        let found = if moving && source.same_volume {
            let mut top =
                look(&source.path).map_err(|error| PlanRefusal::Missing(io_refusal(source.path.clone(), &error)))?;
            if is_mounted(volumes, &top) {
                top.kind = FoundKind::Mounted;
            }
            unwalked |= top.kind == FoundKind::Folder;
            vec![top]
        } else {
            // The destination's facts are those of a source on its volume: no other volume is asked.
            let sidecars = if source.same_volume { facts.sidecars } else { run.sidecars_of(&source.path) };
            walk(&source.path, volumes, sidecars, run.cancel).map_err(walk_refusal)?
        };
        let Some(base) = source.path.parent() else { continue };
        for (index, found) in found.into_iter().enumerate() {
            order += 1;
            walked.insert(found.path.clone());
            if let Some(key) = found.kind.left_alone() {
                refused.push((
                    order,
                    RefusedView {
                        name: name_of(&found.path),
                        reason: said(key, &found.path),
                        left_out: LeftOut::Refused,
                    },
                ));
                continue;
            }
            let Ok(relative) = found.path.strip_prefix(base) else { continue };
            let target = match named {
                Some(name) => renamed(destination, name, &source.path, &found.path),
                None => destination.join(relative),
            };
            candidates.push(Candidate { found, target, top: index == 0, order, exists: None });
        }
    }
    let candidates = within_limits(candidates, &facts.limits, &mut refused);
    let candidates = with_existing(candidates, destination, run.ports.volumes.as_ref(), &mut refused);
    let candidates = without_clashes(candidates, &facts.limits, &mut refused);
    let candidates = without_sidecars_of_others(candidates, (facts.sidecars, &along), &mut refused);
    refused.sort_by_key(|(order, _)| *order);
    let kept: HashSet<&Path> = candidates.iter().map(|candidate| candidate.found.path.as_path()).collect();
    let left_out = walked.iter().filter(|path| !kept.contains(path.as_path()));
    let holding = left_out.flat_map(|path| path.ancestors().skip(1).take_while(|folder| walked.contains(*folder)));
    let holding = holding.map(Path::to_path_buf).collect();
    let planned = TransferPlan {
        destination: destination.to_path_buf(),
        is_destination_new: false,
        acts: candidates
            .into_iter()
            .map(|candidate| PlannedAct {
                source: candidate.found,
                target: candidate.target,
                top: candidate.top,
                exists: candidate.exists,
            })
            .collect(),
        refused: refused.into_iter().map(|(_, view)| view).collect(),
        same_volume: sources.iter().all(|source| source.same_volume),
        unwalked,
        holding,
        disk,
        facts,
    };
    // Before anything is written, only when even the smallest run cannot fit; else the question has a note.
    let room = no_room(ByteSize::new(planned.least_needed(transfer)), planned.facts.free);
    let way = if room.is_some() { "too-little" } else { "fits" };
    let result = TraceResult::Chose { way, why: "free-space" };
    run.trace.step(|| TraceStep::new(TraceAct::Look("room"), vec![planned.destination.clone()], result));
    match room {
        Some(reason) => Err(PlanRefusal::NoRoom(reason)),
        None => Ok(planned),
    }
}

/// The destination's volume, once its folder is admitted: `home` itself is never admitted, but a path inside it is, and
/// the walk to that path refuses a link on the way and anything that is not a folder.
fn destination_facts(
    run: &Run<'_>,
    items: &[Location],
    destination: &Path,
) -> Result<(VolumeFacts, SameDisk), PlanRefusal> {
    let not_plain = || PlanRefusal::Missing(ReachError::NotPlain { path: destination.to_path_buf() });
    let probe = items.iter().find_map(|item| item.path.file_name()).ok_or_else(not_plain)?;
    run.reach.admit(&destination.join(probe), Role::New).map_err(PlanRefusal::Missing)?;
    let (facts, disk) = run.facts_and_disk(destination).map_err(|_| unreadable(destination))?;
    if facts.read_only { Err(PlanRefusal::ReadOnly) } else { Ok((facts, disk)) }
}

/// Each source admitted and judged against the destination, canonical both: a destination that is a source or inside
/// one is `IntoItself`; a copy into its sources' folder under their own names (`in_place` unset) is `SameFolder`.
fn judged(
    run: &Run<'_>,
    items: &[Location],
    destination: &Path,
    facts: &VolumeFacts,
    in_place: bool,
) -> Result<Vec<Source>, PlanRefusal> {
    let canonical_destination = canonical(destination)?;
    items
        .iter()
        .map(|item| {
            run.reach.admit(&item.path, Role::Existing).map_err(PlanRefusal::Missing)?;
            let (Some(folder), Some(name)) = (item.path.parent(), item.path.file_name()) else {
                return Err(PlanRefusal::Missing(ReachError::NotPlain { path: item.path.clone() }));
            };
            // The item's folder made canonical, not the item: a link is judged as itself. The item's name is exact as
            // the panel listed it (`check_listed`), so no other spelling of a source slips past.
            let canonical_folder = canonical(folder)?;
            if canonical_destination.starts_with(canonical_folder.join(name)) {
                return Err(PlanRefusal::IntoItself { name: name.to_string_lossy().into_owned() });
            }
            let in_destination = canonical_folder == canonical_destination;
            if in_destination && !in_place {
                return Err(PlanRefusal::SameFolder);
            }
            let device = run.ports.volumes.device(folder).map_err(|_| unreadable(folder))?;
            Ok(Source { path: item.path.clone(), in_destination, same_volume: device == facts.device })
        })
        .collect()
}

/// Where `path`, at or below the top item `top`, lands when the top item is named `name` in `destination`.
fn renamed(destination: &Path, name: &OsStr, top: &Path, path: &Path) -> PathBuf {
    let named = destination.join(name);
    match path.strip_prefix(top) {
        Ok(below) if !below.as_os_str().is_empty() => named.join(below),
        _ => named,
    }
}

/// An incoming folder meeting an existing folder: merged, not a conflict.
fn merges(source: &Found, there: &Found) -> bool {
    source.kind == FoundKind::Folder && there.kind == FoundKind::Folder
}

/// A move, by keys or by dropping.
pub(super) fn is_move(transfer: Transfer) -> bool {
    matches!(transfer, Transfer::Move | Transfer::DropMove)
}

fn canonical(path: &Path) -> Result<PathBuf, PlanRefusal> {
    fs::canonicalize(path).map_err(|error| PlanRefusal::Missing(io_refusal(path.to_path_buf(), &error)))
}

fn unreadable(path: &Path) -> PlanRefusal {
    PlanRefusal::Missing(ReachError::Unreadable { path: path.to_path_buf(), kind: ErrorKind::Other })
}

fn walk_refusal(error: WalkError) -> PlanRefusal {
    match error {
        WalkError::Cancelled => PlanRefusal::Cancelled,
        WalkError::Io { path, error } => PlanRefusal::Missing(io_refusal(path, &error)),
    }
}

#[cfg(test)]
mod tests;
