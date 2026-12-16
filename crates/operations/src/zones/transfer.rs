//! A copy or a move of items into a folder: the way they go is chosen, the question asked, then each item copied, or
//! moved by the zone itself (`within.rs`); and what a move that is a copy does once the copy is placed. A source is
//! the last to go, and only after its copy is on the disk for good and gave, in its place, what the source gave. Until
//! its removal was answered both are there, and the item is not counted.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, CopyOptions, EntryKind, LineKind, Location, OPERATION_REFUSED_NO_COPY_WITHIN, OperationError,
    OperationReport, REPORT_FAILED_LOCKED, REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_ONE_FOLDER,
    REPORT_KEPT_SOURCE_CHANGED, REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_REFUSED_MOUNT_POINT, REPORT_WHY_FAILED,
    REPORT_WHY_GONE, REPORT_WHY_NOT_SETTLED, REPORT_WHY_PERMISSION_DENIED, REPORT_WHY_SILENT, REPORT_WHY_UNSUPPORTED,
    Text, TextArg, TraceAct, TraceResult, TraceStep, Transfer, ZoneError, ZoneItem, core_text,
};

use super::check::untouched;
use super::copy::{self, Stop, after_an_act, unanswered, without_a_question};
use super::disk_files::{LOCKED, crosses_from};
use super::place::Placed;
use super::plan::{self, Confirmed, PlanRefusal, one_file_lines, unread};
use super::proof::stands;
use super::replace::{Acted, acted};
use super::route::{Route, route};
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use super::within;
use crate::deletion::remove_in_zone;
use crate::executor::walk::device_above;

/// Plans the `transfer` of `items` into `folder`, asks its question and acts it. A move changes both sides, so both are
/// asked whether they may be changed before anything else.
pub(super) fn run(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    folder: &Path,
    (options, transfer): (&CopyOptions, Transfer),
) -> Result<OperationReport, OperationError> {
    let moving = plan::removes(transfer);
    let way = way_of(run, items, (from, to), folder, moving)?;
    let confirmed = plan::confirm(run, items, (from, to), folder, (options, transfer, way));
    let confirmed = confirmed.map_err(|end| run.ended(end))?;
    if confirmed.plan.acts.is_empty() {
        return Ok(run.report.clone());
    }
    let done = if way == Route::Move {
        within::act(run, from, &confirmed)
    } else {
        copy::act(run, from, &confirmed, moving.then(|| Moving::of(from, &confirmed)))
    };
    done.map_err(|end| run.ended(end))?;
    Ok(run.report.clone())
}

/// Moves what was planned into a folder that this run just made. No question named its items one by one, so each is
/// read before its move, whatever the route.
pub(super) fn into_new(run: &mut ZoneRun<'_>, from: &Side, confirmed: &Confirmed) -> Result<(), ItemEnd> {
    if confirmed.plan.way == Route::Move {
        within::act(run, from, confirmed)
    } else {
        let mut moving = Moving::of(from, confirmed);
        // The new folder is a name in its own.
        moving.settled_below = moving.settled_below.parent().unwrap_or(moving.settled_below);
        copy::act(run, from, confirmed, Some(moving))
    }
}

/// How `items` get into `folder`, before anything is asked. Refused: a side that may not be changed, and a device that
/// can do neither. A copy under a new name asks it too.
pub(super) fn way_of(
    run: &ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    folder: &Path,
    moving: bool,
) -> Result<Route, OperationError> {
    for side in [Some(to), moving.then_some(from)].into_iter().flatten() {
        run.reach.may_change(&side.zone).map_err(|error| OperationError::Refused { reason: error.text() })?;
    }
    let first = items.first().map_or(folder, |item| &item.path);
    let way = chosen((from, first), (to, folder), moving).map_err(|refusal| run.ended(refusal.into_end()))?;
    let way = way.ok_or_else(|| {
        let zone = TextArg::Text(to.name().to_owned());
        OperationError::Refused { reason: core_text(OPERATION_REFUSED_NO_COPY_WITHIN).with("zone", zone) }
    })?;
    run.trace.step(|| {
        let (way, why) = match way {
            Route::Stream => ("stream", "other-device"),
            Route::Move => ("move", "zone-moves-itself"),
            Route::Within => ("within", "zone-copies-within"),
        };
        TraceStep::new(TraceAct::Way("route"), Vec::new(), TraceResult::Chose { way, why })
    });
    Ok(way)
}

/// The route of the run. The disk is a device of its own, and is not asked: a folder that is not there has no facts.
/// Each side comes with the path that is named when it does not tell what it is.
fn chosen(
    (from, item): (&Side, &Path),
    (to, folder): (&Side, &Path),
    moving: bool,
) -> Result<Option<Route>, PlanRefusal> {
    if from.disk.is_some() || to.disk.is_some() {
        return Ok(Some(Route::Stream));
    }
    let facts = |side: &Side, path| side.files().facts().map_err(|error| unread(path, &error));
    Ok(route(&facts(from, item)?, &facts(to, folder)?, from.same_zone(to), moving))
}

/// What the removals of one move by copies share.
pub(super) struct Moving<'a> {
    from: &'a Side,
    to: &'a Side,
    /// The folder the items land in; its own folder when this run made it. The entries of it and of all below it that
    /// the items came into are on the disk for good before a source goes.
    settled_below: &'a Path,
    /// Everything that goes, also what is inside its folders.
    kept: Vec<&'a ZoneItem>,
    /// The folders of which the plan left something out.
    short: HashSet<&'a Path>,
    /// The folders below the destination whose own entries are on the disk for good.
    settled: HashSet<PathBuf>,
    /// From the Mac's disk: the device of the folder of the operation's own item at hand (`top_met`), `None` when it
    /// could not be looked at. No source on another one is removed.
    above: Option<u64>,
}

impl<'a> Moving<'a> {
    fn of(from: &'a Side, Confirmed { plan, to, .. }: &'a Confirmed) -> Moving<'a> {
        let kept = plan.acts.iter().map(|act| &act.source).collect();
        let short = plan.left_out.iter().filter_map(|path| path.parent()).collect();
        Moving { short, ..Moving::new((from, to), &plan.folder.path, kept) }
    }

    pub(super) fn new((from, to): (&'a Side, &'a Side), destination: &'a Path, kept: Vec<&'a ZoneItem>) -> Moving<'a> {
        let (short, settled) = (HashSet::new(), HashSet::new());
        Moving { from, to, settled_below: destination, kept, short, settled, above: None }
    }

    /// The operation's own item `top` is at hand: what is below it goes only from the device of its folder.
    pub(super) fn top_met(&mut self, top: &Path) {
        if self.from.disk.is_some() {
            self.above = device_above(top);
        }
    }

    /// Whether the plan left out something of `folder`, which has its line: so the folder stays.
    pub(super) fn left_out_of(&self, folder: &ZoneItem) -> bool {
        self.short.contains(folder.path.as_path())
    }

    /// The name of the sources' zone.
    pub(super) fn zone(&self) -> &str {
        self.from.name()
    }

    /// The source of a file whose copy is placed goes. An error keeps it, and after one no other try follows. No cancel
    /// is looked at from here on: the item is finished, or its source stays.
    pub(super) fn remove_source(&mut self, run: &mut ZoneRun<'_>, placed: &Placed) -> Result<(), ItemEnd> {
        let Placed { source, item, proof, .. } = placed;
        let folder = item.path.parent().unwrap_or(&item.path);
        let settled = self.settle(folder).and_then(|()| self.settle_folders(folder));
        settled.map_err(|error| not_settled(run, source, self.to, error))?;
        stands(&run.trace, self.to, item, proof).map_err(|error| stays(run, source, self.to, error))?;
        let now = self.from.files().look(&source.path, &CancelToken::new());
        let now = match now {
            // One that got another case of its name since is at another path, with the same id.
            Ok(now) => now.filter(|now| now.path == source.path && untouched(source, now)),
            Err(ZoneError::Changed | ZoneError::NotFound) => None,
            Err(error) => return Err(kept(run, source, self.from, &error)),
        };
        let now = now.ok_or_else(|| source_changed(source))?;
        self.on_its_disk(&now)?;
        remove_moved(run, (self.from, &self.kept), &now).map(drop)
    }

    /// The folder `source`, everything in it moved to `target`, goes as `remove_emptied` says.
    pub(super) fn remove_folder(
        &mut self,
        run: &mut ZoneRun<'_>,
        source: &ZoneItem,
        target: &Path,
    ) -> Result<bool, ItemEnd> {
        self.settle_folders(target).map_err(|error| not_settled(run, source, self.to, error))?;
        self.on_its_disk(source)?;
        remove_emptied(run, (self.from, &self.kept), source)
    }

    /// `item`, of the Mac's disk, lies on the device of the folder of its operation's own item: else it stays, with its
    /// line, and so do the folders it is in.
    fn on_its_disk(&self, item: &ZoneItem) -> Result<(), ItemEnd> {
        if self.from.disk.is_some() && crosses_from(item, self.above) {
            return Err(ItemEnd::Skip(said(REPORT_REFUSED_MOUNT_POINT, &item.path)));
        }
        Ok(())
    }

    /// The names in `folder` are on the Mac's disk for good. A phone has no such act.
    fn settle(&self, folder: &Path) -> Result<(), ZoneError> {
        self.to.disk.as_ref().map_or(Ok(()), |disk| disk.settle(folder))
    }

    /// So are `folder` and those above it up to the destination: one that this run made is a name in the folder above,
    /// and all that is in it would go with that name. Each once.
    fn settle_folders(&mut self, folder: &Path) -> Result<(), ZoneError> {
        let below = folder.ancestors().take_while(|at| at.starts_with(self.settled_below) && *at != self.settled_below);
        for made in below {
            if let Some(above) = made.parent()
                && !self.settled.contains(made)
            {
                self.settle(above)?;
                self.settled.insert(made.to_path_buf());
            }
        }
        Ok(())
    }
}

/// The folder `source`, everything in it moved, goes when it is empty; `false`, without a line, when something is in
/// it. One that another entry of its folder may be too stays, with its line: the device deletes a folder with all that
/// is in it, also what is listed in that entry alone.
pub(super) fn remove_emptied(
    run: &mut ZoneRun<'_>,
    (from, beside): (&Side, &[&ZoneItem]),
    source: &ZoneItem,
) -> Result<bool, ItemEnd> {
    if from.disk.is_none() {
        let now = from.files().look(&source.path, &CancelToken::new());
        let now = now.map_err(|error| kept(run, source, from, &error))?;
        if let Some(other) = now.iter().flat_map(|now| now.one_file_with.iter().chain(&now.twins)).next() {
            let text = said(REPORT_KEPT_ONE_FOLDER, &source.path)
                .with("other", TextArg::Text(other.to_string_lossy().into_owned()))
                .with("zone", TextArg::Text(from.name().to_owned()));
            return Err(ItemEnd::Skip(text));
        }
    }
    remove_moved(run, (from, beside), source)
}

/// `item`, a file or a folder that is empty, is removed. It went only when the zone said so and does not list it any
/// more: a phone may call the delete of an entry without its file done. `false` is a folder with something in it. Every
/// other entry that may be its file and is not in `beside`, what is moved too, is said.
fn remove_moved(
    run: &mut ZoneRun<'_>,
    (from, beside): (&Side, &[&ZoneItem]),
    item: &ZoneItem,
) -> Result<bool, ItemEnd> {
    let path = &item.path;
    let unknown = || ItemEnd::Fail(ZoneError::Unconfirmed.text(&name_of(path), from.name()));
    let admitted = run.reach.admit_item(&from.zone, item).map_err(|error| run.refused(path, &error))?;
    run.acted = true;
    match acted(remove_in_zone(&run.trace, &admitted)) {
        Acted::Done(()) => {}
        Acted::Refused(ZoneError::NotEmpty) if item.kind == EntryKind::Folder => return Ok(false),
        Acted::Refused(error) => return Err(kept(run, item, from, &error)),
        Acted::OnlySaid => {
            say_the_others(run, (from, beside), item);
            return Err(unknown());
        }
        Acted::Unknown(error) => {
            let end = unanswered(run, from, path, &error);
            say_the_others(run, (from, beside), item);
            return Err(end);
        }
    }
    say_the_others(run, (from, beside), item);
    // A look that fails changes nothing of the answer.
    if from.disk.is_none()
        && from.files().look(path, &CancelToken::new()).is_ok_and(|now| now.is_some_and(|now| now.id == item.id))
    {
        return Err(unknown());
    }
    Ok(true)
}

/// The file of `item` went, or nobody knows: each other entry that may be the same file, and was not moved too, is
/// said.
pub(super) fn say_the_others(run: &mut ZoneRun<'_>, (from, kept): (&Side, &[&ZoneItem]), item: &ZoneItem) {
    for text in one_file_lines(item, kept, from.name()) {
        run.line(LineKind::Note, text);
    }
}

/// `error` of `side` before anything of `source` was removed: it stays. A zone that is lost ends the run, with the
/// item's line.
fn stays(run: &mut ZoneRun<'_>, source: &ZoneItem, side: &Side, error: ZoneError) -> ItemEnd {
    let lost = ItemEnd::of_run(&error).is_some().then(|| error.text(&name_of(&source.path), side.name()));
    if let Some(text) = lost {
        run.line(LineKind::Failed, text);
    }
    without_a_question(source, after_an_act(source, Stop::of(side, error)))
}

fn source_changed(source: &ZoneItem) -> ItemEnd {
    ItemEnd::Fail(said(REPORT_KEPT_SOURCE_CHANGED, &source.path))
}

/// `source` was not removed for `error` of its zone `side`: it is there, and so is its copy. A zone that is lost ends
/// the run, with the item's line.
fn kept(run: &mut ZoneRun<'_>, source: &ZoneItem, side: &Side, error: &ZoneError) -> ItemEnd {
    let zone = || TextArg::Text(side.name().to_owned());
    let why = match error {
        ZoneError::Changed | ZoneError::NotFound => return source_changed(source),
        ZoneError::Failed { kind } if kind == LOCKED => {
            return ItemEnd::Fail(said(REPORT_FAILED_LOCKED, &source.path));
        }
        ZoneError::PermissionDenied => core_text(REPORT_WHY_PERMISSION_DENIED),
        ZoneError::Unsupported => core_text(REPORT_WHY_UNSUPPORTED).with("zone", zone()),
        ZoneError::Silent => core_text(REPORT_WHY_SILENT).with("zone", zone()),
        ZoneError::Gone | ZoneError::Busy | ZoneError::Locked => core_text(REPORT_WHY_GONE),
        ZoneError::Failed { kind } => core_text(REPORT_WHY_FAILED).with("kind", TextArg::Text(kind.clone())),
        error => core_text(REPORT_WHY_FAILED).with("kind", TextArg::Text(error.to_string())),
    };
    let text = kept_for(source, why);
    let Some(end) = ItemEnd::of_run(error) else { return ItemEnd::Fail(text) };
    run.line(LineKind::Failed, text);
    end
}

/// The names of the copy of `source` are not on the disk of `side` for good, for `error`: it stays.
fn not_settled(run: &mut ZoneRun<'_>, source: &ZoneItem, side: &Side, error: ZoneError) -> ItemEnd {
    match error {
        // The folder of the copy is not there any more, so neither is the copy.
        ZoneError::Changed | ZoneError::NotFound => stays(run, source, side, error),
        _ => ItemEnd::Fail(kept_for(source, core_text(REPORT_WHY_NOT_SETTLED))),
    }
}

/// The report's words of `source`, kept for `why`. A folder was not copied itself: what was in it moved.
fn kept_for(source: &ZoneItem, why: Text) -> Text {
    let key =
        if source.kind == EntryKind::Folder { REPORT_KEPT_FOLDER_NOT_REMOVED } else { REPORT_KEPT_SOURCE_NOT_REMOVED };
    said(key, &source.path).with("why", TextArg::List(vec![why]))
}

#[cfg(test)]
mod tests;
