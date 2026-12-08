//! The plan of a copy or a move, and its question. The plan writes nothing: each source is admitted and read with
//! `symlink_metadata` (a link is an item, never followed), walked where the act will copy, masked, and each target
//! checked against the destination's limits (`select.rs`); the question says what was found, and an edited destination
//! or mask is planned again before anything is written (`confirm.rs`).

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CopyOptions, DestinationProblem, Location, NamePattern, OPERATION_REFUSED_INTO_ITSELF,
    OPERATION_REFUSED_READ_ONLY, OPERATION_REFUSED_SAME_FOLDER, OperationError, Phase, REPORT_FAILED_SPECIAL,
    RefusedView, Text, TextArg, Transfer, VolumeFacts, core_text,
};

use super::walk::{Found, FoundKind, WalkError, look, walk};
use super::{Run, name_of, said};
use crate::reach::io_refusal;
use crate::{ReachError, Role};

mod confirm;
mod select;

pub(crate) use confirm::confirm;
use select::{
    Candidate, holding, kept_by_mask, with_existing, within_limits, without_clashes, without_emptied_folders,
};

/// What a copy or a move will do, found before anything is written.
pub(crate) struct TransferPlan {
    /// The folder the items land in.
    pub destination: PathBuf,
    /// The destination's volume.
    pub facts: VolumeFacts,
    /// In the walk's order: each kept item; folders before their content.
    pub acts: Vec<PlannedAct>,
    /// Every item left out, in the walk's order: a name the destination refuses (`LimitProblem::text(name)`) or a
    /// special file (`core.report.failed.special`); the question's `refused` and the report's `Refused` lines both.
    pub refused: Vec<RefusedView>,
    /// Every source is on the destination's volume.
    pub same_volume: bool,
    /// A folder was kept without its walk (a move within one volume), so its bytes are unknown.
    pub unwalked: bool,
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
        self.acts.iter().filter(|act| act.exists.as_ref().is_some_and(|there| !merges(&act.source, there))).count()
            as u64
    }

    /// The bytes the destination must take: none within one volume that clones, nor for a move on one volume.
    pub(crate) fn needed(&self, transfer: Transfer) -> u64 {
        if self.same_volume && (self.facts.clones || is_move(transfer)) { 0 } else { self.bytes() }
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
    options: &CopyOptions,
    transfer: Transfer,
    named: Option<&OsStr>,
) -> Result<TransferPlan, PlanRefusal> {
    run.tell(Phase::Planning, None);
    let facts = destination_facts(run, items, destination)?;
    let moving = is_move(transfer);
    let sources = judged(run, items, destination, &facts, moving || named.is_some())?;
    let pattern = mask(options);
    let mut candidates = Vec::new();
    let mut refused = Vec::new();
    let mut order = 0;
    let mut unwalked = false;
    for source in sources.iter().filter(|source| !(moving && source.in_destination)) {
        run.tell(Phase::Planning, source.path.file_name());
        // A move within one volume renames a top item whole, unwalked; under a mask it is walked like a copy and each
        // kept entry moved on its own.
        let found = if moving && source.same_volume && pattern.is_none() {
            let top =
                look(&source.path).map_err(|error| PlanRefusal::Missing(io_refusal(source.path.clone(), &error)))?;
            unwalked |= top.kind == FoundKind::Folder;
            vec![top]
        } else {
            walk(&source.path, run.cancel).map_err(walk_refusal)?
        };
        let kept = pattern.map_or_else(|| vec![true; found.len()], |pattern| kept_by_mask(&found, pattern));
        let Some(base) = source.path.parent() else { continue };
        for (index, (found, kept)) in found.into_iter().zip(kept).enumerate() {
            order += 1;
            if !kept {
                continue;
            }
            if found.kind == FoundKind::Special {
                refused.push((
                    order,
                    RefusedView { name: name_of(&found.path), reason: said(REPORT_FAILED_SPECIAL, &found.path) },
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
    let held = holding(&candidates);
    let mut candidates = within_limits(candidates, &facts.limits, &mut refused);
    with_existing(&mut candidates, destination);
    let mut candidates = without_clashes(candidates, &facts.limits, &mut refused);
    if pattern.is_some() {
        candidates = without_emptied_folders(candidates, &held);
    }
    refused.sort_by_key(|(order, _)| *order);
    Ok(TransferPlan {
        destination: destination.to_path_buf(),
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
        facts,
    })
}

/// The destination's volume, once its folder is admitted: `home` itself is never admitted, but a path inside it is, and
/// the walk to that path refuses a link on the way and anything that is not a folder.
fn destination_facts(run: &Run<'_>, items: &[Location], destination: &Path) -> Result<VolumeFacts, PlanRefusal> {
    let not_plain = || PlanRefusal::Missing(ReachError::NotPlain { path: destination.to_path_buf() });
    let probe = items.iter().find_map(|item| item.path.file_name()).ok_or_else(not_plain)?;
    run.reach.admit(&destination.join(probe), Role::New).map_err(PlanRefusal::Missing)?;
    let facts = run.ports.volumes.facts(destination).map_err(|_| unreadable(destination))?;
    if facts.read_only { Err(PlanRefusal::ReadOnly) } else { Ok(facts) }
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
            let device = run.ports.volumes.facts(folder).map_err(|_| unreadable(folder))?.device;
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

/// The mask that leaves something out; `None` keeps all.
pub(crate) fn mask(options: &CopyOptions) -> Option<&NamePattern> {
    options.only.as_ref().filter(|pattern| !pattern.is_everything())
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
