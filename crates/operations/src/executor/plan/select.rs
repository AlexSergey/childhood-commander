//! What the plan keeps of the walked entries: the destination's limits, what is already there and the case clashes
//! among the incoming names. Each pass keeps the walk's order; a refused entry is left out with everything below it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CaseRule, DestinationLimits, LeftOut, LimitProblem, REPORT_REFUSED_MOUNT_POINT, RefusedView, Volumes,
};

use super::super::walk::{Found, FoundKind, is_mounted, look};
use super::super::{name_of, said};
use super::merges;
use crate::sidecar::{Clash, sidecars_of_others};

/// An entry kept so far, with its place in the walk's order.
pub(super) struct Candidate {
    pub(super) found: Found,
    pub(super) target: PathBuf,
    pub(super) top: bool,
    pub(super) order: usize,
    pub(super) exists: Option<Found>,
}

/// The candidates whose name and size the destination takes; a refused one is listed and left out with everything
/// below it.
pub(super) fn within_limits(
    candidates: Vec<Candidate>,
    limits: &DestinationLimits,
    refused: &mut Vec<(usize, RefusedView)>,
) -> Vec<Candidate> {
    let mut dropped = HashSet::new();
    let mut kept = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if below(&candidate.found.path, &dropped) {
            continue;
        }
        let name = name_of(&candidate.found.path);
        let problem = limits.check_name(&name).err().or_else(|| match candidate.found.kind {
            FoundKind::File => limits.check_size(ByteSize::new(candidate.found.size)).err(),
            _ => None,
        });
        match problem {
            Some(problem) => {
                refused.push((
                    candidate.order,
                    RefusedView { reason: problem.text(&name), name, left_out: LeftOut::Refused },
                ));
                dropped.insert(candidate.found.path);
            }
            None => kept.push(candidate),
        }
    }
    kept
}

/// What is at each target now; only in the destination and in the folders merged into, so no lookup passes through
/// an existing item that is not a folder. On a case-insensitive volume the lookup finds an item named in another case:
/// the same item for the file system, so a conflict (or a merge of two folders), never a clash. A folder there at which
/// another volume is mounted (`volumes`) takes nothing: the candidate is listed and left out with everything below it.
pub(super) fn with_existing(
    candidates: Vec<Candidate>,
    destination: &Path,
    volumes: &dyn Volumes,
    refused: &mut Vec<(usize, RefusedView)>,
) -> Vec<Candidate> {
    let mut folders: HashSet<PathBuf> = HashSet::from([destination.to_path_buf()]);
    let mut dropped = HashSet::new();
    let mut kept = Vec::with_capacity(candidates.len());
    for mut candidate in candidates {
        if below(&candidate.found.path, &dropped) {
            continue;
        }
        if candidate.target.parent().is_some_and(|folder| folders.contains(folder)) {
            candidate.exists = look(&candidate.target).ok();
        }
        if let Some(there) = candidate.exists.as_ref().filter(|there| is_mounted(volumes, there)) {
            let reason = said(REPORT_REFUSED_MOUNT_POINT, &there.path);
            refused.push((
                candidate.order,
                RefusedView { name: name_of(&there.path), reason, left_out: LeftOut::Refused },
            ));
            dropped.insert(candidate.found.path);
            continue;
        }
        if candidate.exists.as_ref().is_some_and(|there| merges(&candidate.found, there)) {
            folders.insert(candidate.target.clone());
        }
        kept.push(candidate);
    }
    kept
}

/// The candidates whose name clashes with no other incoming name in their target folder, on a case-insensitive
/// volume; a refused one is listed and left out with everything below it.
pub(super) fn without_clashes(
    candidates: Vec<Candidate>,
    limits: &DestinationLimits,
    refused: &mut Vec<(usize, RefusedView)>,
) -> Vec<Candidate> {
    if limits.case == CaseRule::Sensitive {
        return candidates;
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of: HashMap<&Path, usize> = HashMap::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let Some(folder) = candidate.target.parent() else { continue };
        let group = *group_of.entry(folder).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(index);
    }
    let mut keep = vec![true; candidates.len()];
    let mut dropped = HashSet::new();
    for members in &groups {
        let mut incoming = Vec::new();
        for &index in members {
            if below(&candidates[index].found.path, &dropped) {
                keep[index] = false;
            } else {
                incoming.push(index);
            }
        }
        let names: Vec<String> = incoming.iter().map(|&index| name_of(&candidates[index].found.path)).collect();
        let given: Vec<&str> = names.iter().map(String::as_str).collect();
        for (name, with) in limits.case_clashes(&given) {
            // `case_clashes` hands back the slices it was given, so the position by address names the very entry.
            let Some(position) = given.iter().position(|one| std::ptr::eq(*one, name)) else { continue };
            let index = incoming[position];
            let reason = LimitProblem::CaseClash { with: with.to_owned() }.text(name);
            refused.push((
                candidates[index].order,
                RefusedView { name: name.to_owned(), reason, left_out: LeftOut::Refused },
            ));
            keep[index] = false;
            dropped.insert(candidates[index].found.path.clone());
        }
    }
    candidates.into_iter().zip(keep).filter_map(|(candidate, keep)| keep.then_some(candidate)).collect()
}

/// On a destination with `._` files (`sidecars`): the candidates without each `._x` whose `x` lands in the same folder
/// or is there, as it would turn into the marks of `x`, but those whose source is in `along`, which their `x` takes with
/// it; one left out is listed, with everything below it.
pub(super) fn without_sidecars_of_others(
    candidates: Vec<Candidate>,
    (sidecars, along): (bool, &HashSet<PathBuf>),
    refused: &mut Vec<(usize, RefusedView)>,
) -> Vec<Candidate> {
    if !sidecars {
        return candidates;
    }
    let met = sidecars_of_others(&candidates.iter().map(|candidate| candidate.target.as_path()).collect::<Vec<_>>());
    let mut dropped = HashSet::new();
    let mut kept = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if below(&candidate.found.path, &dropped) {
            continue;
        }
        match met.get(&candidate.target).filter(|_| !along.contains(&candidate.found.path)) {
            Some(of) => {
                let name = name_of(&candidate.found.path);
                refused.push((
                    candidate.order,
                    RefusedView { reason: Clash::Of { of: of.clone() }.text(&name), name, left_out: LeftOut::Skipped },
                ));
                dropped.insert(candidate.found.path);
            }
            None => kept.push(candidate),
        }
    }
    kept
}

/// `path` is below an entry already left out.
fn below(path: &Path, dropped: &HashSet<PathBuf>) -> bool {
    path.ancestors().skip(1).any(|folder| dropped.contains(folder))
}
