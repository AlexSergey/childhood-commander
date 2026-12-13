//! What the plan keeps of the walked items, as the disk's plan does for its entries (`executor/plan/select.rs`): the
//! destination's limits, what is already there and the case clashes among the incoming names. Each pass keeps the walk's
//! order; a refused item is left out with everything below it.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use commander_core::{CaseRule, DestinationLimits, EntryKind, LimitProblem, RefusedView, Text, ZoneItem};

use super::super::run::{ItemEnd, ZoneRun, name_of};
use super::super::side::Side;
use super::{PlannedItem, merges};

/// An item kept so far, with its place in the walk's order.
pub(super) struct Candidate {
    pub(super) source: ZoneItem,
    pub(super) target: PathBuf,
    pub(super) top: bool,
    pub(super) order: usize,
    pub(super) exists: Option<ZoneItem>,
}

impl Candidate {
    pub(super) fn planned(self) -> PlannedItem {
        PlannedItem { source: self.source, target: self.target, top: self.top, exists: self.exists }
    }
}

/// An item left out.
pub(super) struct Refused {
    /// Its place in the walk's order.
    pub(super) order: usize,
    pub(super) path: PathBuf,
    pub(super) view: RefusedView,
}

impl Refused {
    pub(super) fn new(order: usize, path: PathBuf, reason: Text) -> Refused {
        Refused { order, view: RefusedView { name: name_of(&path), reason }, path }
    }
}

/// The items left out, by the paths of their sources.
#[derive(Default)]
struct Dropped(HashSet<PathBuf>);

impl Dropped {
    /// `path` is below an item already left out.
    fn holds(&self, path: &Path) -> bool {
        path.ancestors().skip(1).any(|folder| self.0.contains(folder))
    }
}

/// The candidates whose name and size the destination takes.
pub(super) fn within_limits(
    candidates: Vec<Candidate>,
    limits: &DestinationLimits,
    refused: &mut Vec<Refused>,
) -> Vec<Candidate> {
    let mut dropped = Dropped::default();
    let mut kept = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let source = &candidate.source;
        if dropped.holds(&source.path) {
            continue;
        }
        let name = name_of(&source.path);
        let sized = || if source.kind == EntryKind::File { limits.check_size(source.size) } else { Ok(()) };
        match limits.check_name(&name).and_then(|()| sized()) {
            Err(problem) => {
                refused.push(Refused::new(candidate.order, source.path.clone(), problem.text(&name)));
                dropped.0.insert(candidate.source.path);
            }
            Ok(()) => kept.push(candidate),
        }
    }
    kept
}

/// What is at each target now; only in the destination and in the folders merged into, so no look passes through an
/// item that is no folder. A name there in another case, where the zone takes the two for one, is found: a conflict or
/// a merge, never a clash. What cannot be looked at is not counted: it is looked at again right before its act.
pub(super) fn with_existing(
    run: &ZoneRun<'_>,
    to: &Side,
    candidates: &mut [Candidate],
    destination: &Path,
) -> Result<(), ItemEnd> {
    let mut folders = HashSet::from([destination.to_path_buf()]);
    for candidate in candidates {
        if !candidate.target.parent().is_some_and(|folder| folders.contains(folder)) {
            continue;
        }
        candidate.exists = match to.files().look(&candidate.target, run.cancel) {
            Ok(there) => there,
            Err(error) => match ItemEnd::of_run(&error) {
                Some(end) => return Err(end),
                None => None,
            },
        };
        if candidate.exists.as_ref().is_some_and(|there| merges(&candidate.source, there)) {
            folders.insert(candidate.target.clone());
        }
    }
    Ok(())
}

/// The candidates whose name clashes with no other incoming name in their target folder, where the destination ignores
/// case.
pub(super) fn without_clashes(
    candidates: Vec<Candidate>,
    limits: &DestinationLimits,
    refused: &mut Vec<Refused>,
) -> Vec<Candidate> {
    if limits.case == CaseRule::Sensitive {
        return candidates;
    }
    // A folder sorts before what is below it, so what is in a folder left out is known when its turn comes.
    let mut folders: BTreeMap<&Path, Vec<&Candidate>> = BTreeMap::new();
    for candidate in &candidates {
        if let Some(folder) = candidate.target.parent() {
            folders.entry(folder).or_default().push(candidate);
        }
    }
    let mut dropped = Dropped::default();
    for members in folders.into_values() {
        let incoming: Vec<_> = members.into_iter().filter(|member| !dropped.holds(&member.source.path)).collect();
        let names: Vec<String> = incoming.iter().map(|member| name_of(&member.source.path)).collect();
        let given: Vec<&str> = names.iter().map(String::as_str).collect();
        for (name, with) in limits.case_clashes(&given) {
            // `case_clashes` hands back the slices it was given, so the position by address names the very item.
            let Some(position) = given.iter().position(|one| std::ptr::eq(*one, name)) else { continue };
            let reason = LimitProblem::CaseClash { with: with.to_owned() }.text(name);
            let path = &incoming[position].source.path;
            refused.push(Refused::new(incoming[position].order, path.clone(), reason));
            dropped.0.insert(path.clone());
        }
    }
    let left =
        |candidate: &Candidate| !dropped.0.contains(&candidate.source.path) && !dropped.holds(&candidate.source.path);
    candidates.into_iter().filter(left).collect()
}
