//! A name that is taken: what is asked about the item there, in the disk's words, and what the answer means. Nothing is
//! changed here; Resume is never offered, as no zone off the disk appends.

use std::collections::hash_map::Entry;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use commander_core::{
    CancelToken, ConflictAnswer, ConflictDecision, ConflictPair, DeleteFirstDecision, EntryKind, ItemFacts,
    NameProblem, NameSet, Prefix, ProtectedDecision, REPORT_FAILED_EXISTS, REPORT_FAILED_NO_FREE_NAME,
    REPORT_FAILED_NOT_RENAMED, REPORT_FAILED_SPECIAL, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_KIND_DIFFERS,
    REPORT_SKIPPED_NOT_ITS_NAME, REPORT_SKIPPED_NOT_ITS_NAME_FOLDER, REPORT_SKIPPED_NOT_OWNER, REPORT_SKIPPED_ONE_FILE,
    REPORT_SKIPPED_ONE_FOLDER, REPORT_SKIPPED_TWIN, Text, TextArg, Why, ZoneError, ZoneItem, free_name,
};

use super::copy::{Acting, Incoming, KnownNames, Stop};
use super::plan::has_no_double;
use super::route::Route;
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;

/// What to do with an item that has the name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Leave the incoming item out, with the report's words.
    Skip(Text),
    /// Fail the incoming item, with the report's words.
    Fail(Text),
    /// Two folders: the content of one goes into the other.
    Merge,
    /// The incoming file takes the place of the one the user answered about, and of no other; on a zone that cannot
    /// rename the user said too that the old one may go first.
    Replace {
        /// The item as the question showed it.
        answered: ZoneItem,
    },
    /// The incoming item gets this free name.
    KeepBoth(OsString),
    /// The existing item gets this free name.
    RenameExisting(OsString),
}

/// What to do with `existing`, which is at `target` now: asked, or decided by an answer given "for all". A protected
/// item has its own question first, another user's none; an item this run placed, or moved aside, is never touched
/// again, nor is one that does not stand alone, whatever was answered: nothing is merged into such a folder either.
/// Where the old file has to go first, a Replace is asked once more. A name that the user typed is no conflict: it is
/// asked again.
pub(crate) fn resolve(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    target: &Path,
    existing: &ZoneItem,
    cancel: &CancelToken,
) -> Result<Resolution, Stop> {
    // Where nothing can be renamed the existing item cannot make room.
    let without: &[ConflictAnswer] = if acting.is_direct() { &[ConflictAnswer::RenameExisting] } else { &[] };
    let resolution = resolve_without(run, acting, item, target, existing, without, cancel)?;
    if matches!(resolution, Resolution::KeepBoth(_)) {
        run.report.kept_beside(&item.source.path);
    }
    Ok(resolution)
}

/// As `resolve`, the answers of `without` not offered.
pub(super) fn resolve_without(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    target: &Path,
    existing: &ZoneItem,
    without: &[ConflictAnswer],
    cancel: &CancelToken,
) -> Result<Resolution, Stop> {
    let source = &item.source.path;
    if acting.typed.as_deref() == Some(target) {
        return Err(ItemEnd::Taken(NameProblem::Taken.text(&name_of(target))).into());
    }
    if acting.placed_here(existing) {
        return Ok(Resolution::Fail(said(REPORT_FAILED_EXISTS, source)));
    }
    if item.source.kind == EntryKind::Folder && existing.kind == EntryKind::Folder {
        // The disk may have it as one folder with another entry: a file that only that one lists would be replaced in
        // silence, and a name shut below the one is open below the other.
        return Ok(match stands_alone(existing) {
            Ok(()) => Resolution::Merge,
            Err(company) => Resolution::Skip(company.text(existing, acting.to.name())),
        });
    }
    if acting.to.is_special(existing) {
        return Ok(Resolution::Skip(said(REPORT_FAILED_SPECIAL, &existing.path)));
    }
    if let Some(why) = existing.protected {
        let decision = run.policies.protected(&existing.path, why, item.more, run.questions);
        if decision.map_err(|_| ItemEnd::Cancelled)? == ProtectedDecision::Skip {
            let key = if why == Why::NotOwner { REPORT_SKIPPED_NOT_OWNER } else { REPORT_SKIPPED_ANSWERED };
            return Ok(Resolution::Skip(said(key, source)));
        }
    }
    let pair = ConflictPair { existing: facts(existing), incoming: facts(item.source), prefix: Prefix::NotChecked };
    let decision = run.policies.conflict_without(&pair, without, item.more, run.questions);
    let mut decision = decision.map_err(|_| ItemEnd::Cancelled)?;
    let are_files = (existing.kind, item.source.kind) == (EntryKind::File, EntryKind::File);
    let touches = match decision {
        ConflictDecision::Replace => are_files,
        ConflictDecision::RenameExisting => true,
        ConflictDecision::Skip(_) | ConflictDecision::Resume | ConflictDecision::KeepBoth => false,
    };
    if decision == ConflictDecision::RenameExisting && is_inside(acting, source, existing) {
        // Of two kinds then: the incoming file would go along with the folder that was to make room for it.
        return Ok(Resolution::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, source)));
    }
    if touches && let Err(company) = stands_alone(existing) {
        return Ok(Resolution::Skip(company.text(existing, acting.to.name())));
    }
    if decision == ConflictDecision::Replace && are_files && acting.is_direct() {
        // Its own question, also after a Replace for all: the old file goes before the new one is there.
        let first = run.policies.delete_first(&pair, acting.to.name(), item.more, run.questions);
        decision = match first.map_err(|_| ItemEnd::Cancelled)? {
            DeleteFirstDecision::DeleteOld => ConflictDecision::Replace,
            DeleteFirstDecision::KeepBoth => ConflictDecision::KeepBoth,
            DeleteFirstDecision::Skip => ConflictDecision::Skip(None),
        };
    }
    let no_free_name = || Resolution::Fail(said(REPORT_FAILED_NO_FREE_NAME, source));
    let resolution = match decision {
        ConflictDecision::Skip(Some(reason)) => Resolution::Skip(reason.text(&name_of(source))),
        // A Resume is never offered, so it never comes back.
        ConflictDecision::Skip(None) | ConflictDecision::Resume => {
            Resolution::Skip(said(REPORT_SKIPPED_ANSWERED, source))
        }
        ConflictDecision::Replace if are_files => Resolution::Replace { answered: existing.clone() },
        ConflictDecision::Replace => Resolution::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, source)),
        ConflictDecision::KeepBoth => {
            let also = item.source.path.parent().filter(|_| acting.way == Route::Move);
            let name = numbered(run, acting, (target, also), &name_of(target), item.source.kind, cancel);
            name.map_err(|error| Stop::of(acting.to, error))?.map_or_else(no_free_name, Resolution::KeepBoth)
        }
        ConflictDecision::RenameExisting if target.file_name().is_some_and(|name| name.to_str().is_none()) => {
            Resolution::Fail(said(REPORT_FAILED_NOT_RENAMED, source))
        }
        ConflictDecision::RenameExisting => {
            // Its own name, which is not that of the incoming one in every case.
            let name = free_beside(run, acting, &existing.path, existing.kind, cancel);
            let name = name.map_err(|error| Stop::of(acting.to, error))?;
            name.map_or_else(no_free_name, Resolution::RenameExisting)
        }
    };
    Ok(resolution)
}

/// Whether `source` is below `existing`, by the zone's own rule of names.
fn is_inside(acting: &Acting<'_>, source: &Path, existing: &ZoneItem) -> bool {
    let key = |path: &Path| acting.to.files().path_key(path);
    acting.from.same_zone(acting.to) && source.ancestors().skip(1).any(|above| key(above) == key(&existing.path))
}

/// Why an item does not stand alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Company<'a> {
    /// The entry listed so is perhaps the same file: a delete or a rename of one would take both.
    OneFile(&'a OsStr),
    /// Another item listed so has exactly its name: it would stay, and be in the way of the new one.
    Twin(&'a OsStr),
    /// None, but the zone does not call it by the name it is listed under (`own_name`): were a rename of it not done on
    /// the disk, its file would lie at a name that nothing here knows.
    NotItsName,
}

/// Whether nothing of `item` would be lost, or stay in the way, when it goes: asked of every item that would be
/// replaced or renamed for another, and again right before that act; and of every folder that would be merged into.
pub(crate) fn stands_alone(item: &ZoneItem) -> Result<(), Company<'_>> {
    match (item.one_file_with.first(), item.twins.first()) {
        (Some(other), _) => Err(Company::OneFile(other)),
        (None, Some(other)) => Err(Company::Twin(other)),
        (None, None) if !item.own_name => Err(Company::NotItsName),
        (None, None) => Ok(()),
    }
}

impl Company<'_> {
    /// The report's words: `item` of the zone named `zone` was left as it is.
    pub(crate) fn text(self, item: &ZoneItem, zone: &str) -> Text {
        let (key, other) = match self {
            Company::OneFile(other) | Company::Twin(other) if item.kind == EntryKind::Folder => {
                (REPORT_SKIPPED_ONE_FOLDER, Some(other))
            }
            Company::OneFile(other) => (REPORT_SKIPPED_ONE_FILE, Some(other)),
            Company::Twin(other) => (REPORT_SKIPPED_TWIN, Some(other)),
            Company::NotItsName if item.kind == EntryKind::Folder => (REPORT_SKIPPED_NOT_ITS_NAME_FOLDER, None),
            Company::NotItsName => (REPORT_SKIPPED_NOT_ITS_NAME, None),
        };
        let text = said(key, &item.path).with("zone", TextArg::Text(zone.to_owned()));
        match other {
            Some(other) => text.with("other", TextArg::Text(other.to_string_lossy().into_owned())),
            None => text,
        }
    }
}

/// A free name beside `target` for the user's own item of that name: the exact name numbered; `None` for one that is
/// not UTF-8, or when no number is left.
pub(crate) fn free_beside(
    run: &ZoneRun<'_>,
    acting: &mut Acting<'_>,
    target: &Path,
    kind: EntryKind,
    cancel: &CancelToken,
) -> Result<Option<OsString>, ZoneError> {
    let Some(name) = target.file_name().and_then(|name| name.to_str()) else { return Ok(None) };
    numbered(run, acting, (target, None), name, kind, cancel)
}

/// `name` numbered until it is free beside `target`. The names of a folder are read once a run, as a folder may hold
/// many thousands; the first time that a later item meets one the set does not know, another program may have added
/// many, and they are read again, once. A name that the look finds is taken, also when the folder has it in another
/// Unicode form and no reading shows it: the next number is tried, each once, so the numbers are the limit. So is one
/// that is shut, and one that is not free in the folder `also`. A name longer than the zone takes is none. What comes
/// after the look meets the exclusive rename.
fn numbered(
    run: &ZoneRun<'_>,
    acting: &mut Acting<'_>,
    (target, also): (&Path, Option<&Path>),
    name: &str,
    kind: EntryKind,
    cancel: &CancelToken,
) -> Result<Option<OsString>, ZoneError> {
    let to = acting.to;
    let folder = target.parent().ok_or(ZoneError::NotFound)?;
    let mut just_read = false;
    loop {
        let known = match acting.names.entry(folder.to_path_buf()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(unknown) => {
                just_read = true;
                unknown.insert(KnownNames { taken: NameSet::new(names_in(to, folder, cancel)?), read_again: false })
            }
        };
        let Some(free) = free_name(name, kind, &known.taken) else { return Ok(None) };
        if acting.facts.limits.check_name(&free).is_err() {
            return Ok(None);
        }
        let path = folder.join(&free);
        // The names are read again only for one that is there.
        if run.is_shut(to, &path) {
            known.taken.insert(&free);
            continue;
        }
        if to.files().look(&path, cancel)?.is_none() {
            if let Some(beside) = also.map(|also| also.join(&free))
                && (run.is_shut(to, &beside) || to.files().look(&beside, cancel)?.is_some())
            {
                known.taken.insert(&free);
                continue;
            }
            return Ok(Some(free.into()));
        }
        if !just_read && !known.read_again {
            // What was learned by a look stays.
            for name in names_in(to, folder, cancel)? {
                known.taken.insert(&name);
            }
            known.read_again = true;
        }
        known.taken.insert(&free);
    }
}

/// The names in `folder` now. One that has a double by now has names that are not listed here: it is not the one that
/// was planned.
fn names_in(side: &Side, folder: &Path, cancel: &CancelToken) -> Result<Vec<String>, ZoneError> {
    let folder = side.files().look(folder, cancel)?.ok_or(ZoneError::NotFound)?;
    has_no_double(side, &folder).map_err(|_| ZoneError::Changed)?;
    let children = side.files().children(&folder, cancel)?;
    Ok(children.iter().map(|child| name_of(&child.path)).collect())
}

/// What the question says of one item.
fn facts(item: &ZoneItem) -> ItemFacts {
    ItemFacts {
        name: name_of(&item.path),
        kind: item.kind,
        size: (item.kind == EntryKind::File).then_some(item.size),
        modified: item.modified,
    }
}
