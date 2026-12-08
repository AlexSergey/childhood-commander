//! What the plan keeps of the walked entries: the mask, then the destination's limits, what is already there and the
//! case clashes among the incoming names. Each pass keeps the walk's order; a refused entry is left out with everything
//! below it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use commander_core::{ByteSize, CaseRule, DestinationLimits, EntryKind, LimitProblem, NamePattern, RefusedView};

use super::super::name_of;
use super::super::walk::{Found, FoundKind, look};
use super::merges;

/// An entry kept so far, with its place in the walk's order.
pub(super) struct Candidate {
    pub(super) found: Found,
    pub(super) target: PathBuf,
    pub(super) top: bool,
    pub(super) order: usize,
    pub(super) exists: Option<Found>,
}

/// Which walked entries a mask keeps. An entry an exclusion names is left out, a folder with everything below it.
/// Then: a file (a link or a special too) whose name matches; a folder a folders-only mask matches, with everything
/// below it the exclusions leave; and a folder holding a kept entry. Empty folders are not kept.
pub(super) fn kept_by_mask(entries: &[Found], pattern: &NamePattern) -> Vec<bool> {
    let mut excluded: Vec<&Path> = Vec::new();
    let mut whole: Vec<&Path> = Vec::new();
    let mut holding: HashSet<&Path> = HashSet::new();
    let mut kept = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = name_of(&entry.path);
        let kind = if entry.kind == FoundKind::Folder { EntryKind::Folder } else { EntryKind::File };
        let keep = if excluded.iter().any(|folder| entry.path.starts_with(folder)) {
            false
        } else if pattern.excludes(&name, kind) {
            if kind == EntryKind::Folder {
                excluded.push(&entry.path);
            }
            false
        } else if whole.iter().any(|folder| entry.path.starts_with(folder)) {
            true
        } else if kind == EntryKind::Folder {
            let folders_only = pattern.matches(&name, EntryKind::Folder) && !pattern.matches(&name, EntryKind::File);
            if folders_only {
                whole.push(&entry.path);
            }
            folders_only
        } else {
            pattern.matches(&name, EntryKind::File)
        };
        if keep {
            for folder in entry.path.ancestors().skip(1) {
                if !holding.insert(folder) {
                    break;
                }
            }
        }
        kept.push(keep);
    }
    entries.iter().zip(kept).map(|(entry, keep)| keep || holding.contains(entry.path.as_path())).collect()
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
                refused.push((candidate.order, RefusedView { reason: problem.text(&name), name }));
                dropped.insert(candidate.found.path);
            }
            None => kept.push(candidate),
        }
    }
    kept
}

/// What is at each target now; only in the destination and in the folders merged into, so no lookup passes through
/// an existing item that is not a folder. On a case-insensitive volume the lookup finds an item named in another case:
/// the same item for the file system, so a conflict (or a merge of two folders), never a clash.
pub(super) fn with_existing(candidates: &mut [Candidate], destination: &Path) {
    let mut folders: HashSet<PathBuf> = HashSet::from([destination.to_path_buf()]);
    for candidate in candidates {
        if !candidate.target.parent().is_some_and(|folder| folders.contains(folder)) {
            continue;
        }
        candidate.exists = look(&candidate.target).ok();
        if candidate.exists.as_ref().is_some_and(|there| merges(&candidate.found, there)) {
            folders.insert(candidate.target.clone());
        }
    }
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
            refused.push((candidates[index].order, RefusedView { name: name.to_owned(), reason }));
            keep[index] = false;
            dropped.insert(candidates[index].found.path.clone());
        }
    }
    candidates.into_iter().zip(keep).filter_map(|(candidate, keep)| keep.then_some(candidate)).collect()
}

/// The folders holding a candidate, every ancestor of each.
pub(super) fn holding(candidates: &[Candidate]) -> HashSet<PathBuf> {
    let mut holding = HashSet::new();
    for candidate in candidates {
        hold(&mut holding, &candidate.found.path);
    }
    holding
}

/// Under a mask, the folders the limits or the clashes emptied: a folder that held a kept entry (`held`) and holds none
/// now is left out, so a folder that would end up empty is not made. Walked backwards: a folder's content comes first.
pub(super) fn without_emptied_folders(candidates: Vec<Candidate>, held: &HashSet<PathBuf>) -> Vec<Candidate> {
    let mut holding = HashSet::new();
    let mut keep = vec![false; candidates.len()];
    for (index, candidate) in candidates.iter().enumerate().rev() {
        let path = &candidate.found.path;
        let kept = candidate.found.kind != FoundKind::Folder || holding.contains(path) || !held.contains(path);
        if kept {
            hold(&mut holding, path);
        }
        keep[index] = kept;
    }
    candidates.into_iter().zip(keep).filter_map(|(candidate, keep)| keep.then_some(candidate)).collect()
}

/// Every folder above `path` holds something.
fn hold(holding: &mut HashSet<PathBuf>, path: &Path) {
    for folder in path.ancestors().skip(1) {
        if !holding.insert(folder.to_path_buf()) {
            break;
        }
    }
}

/// `path` is below an entry already left out.
fn below(path: &Path, dropped: &HashSet<PathBuf>) -> bool {
    path.ancestors().skip(1).any(|folder| dropped.contains(folder))
}
