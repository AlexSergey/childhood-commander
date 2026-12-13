//! The plans of what lands where nothing is yet: in a folder that this run makes, or under another name.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use commander_core::{Location, Phase, Transfer, ZoneFacts, ZoneItem};

use super::super::route::Route;
use super::super::run::{ItemEnd, ZoneRun};
use super::super::side::Side;
use super::{Landing, Places, PlanRefusal, PlannedItem, ZonePlan, destination, judged, laid_out, walk};

/// Plans a move of `items` into a folder that is still to be made in `parent`, under `name` for now: so what cannot be
/// moved is known before there is a folder for it. `ZonePlan::land_at` says where it is.
pub(in crate::zones) fn into_new(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    (parent, name): (&Path, &OsStr),
    way: Route,
) -> Result<ZonePlan, PlanRefusal> {
    run.tell(Phase::Planning, None);
    let (parent, facts) = destination(run, name, to, parent)?;
    let places = Places { is_above: true, ..Places::of(run, &parent, from.same_zone(to).then_some(to))? };
    let found = judged(run, items, from, places, (Transfer::Move, way))?;
    let folder = ZoneItem { path: parent.path.join(name), ..parent };
    laid_out(run, found, (from, to), Landing { folder, facts, is_there: false }, way)
}

/// Plans a copy of `item`, as it is now, in its own folder `folder` of `side`, under its own name for now.
pub(in crate::zones) fn beside_itself(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &ZoneItem,
    (folder, facts): (&ZoneItem, &ZoneFacts),
    way: Route,
) -> Result<ZonePlan, PlanRefusal> {
    let landing = Landing { folder: folder.clone(), facts: facts.clone(), is_there: false };
    laid_out(run, (vec![item.clone()], Vec::new()), (side, side), landing, way)
}

/// `source` of `side` and all that is in it, to be copied to the free path `target`. An item that cannot be walked
/// fails alone.
pub(in crate::zones) fn copied_as(
    run: &mut ZoneRun<'_>,
    side: &Side,
    source: &ZoneItem,
    target: &Path,
) -> Result<Vec<PlannedItem>, ItemEnd> {
    let found = walk(run, side, source.clone()).map_err(|refusal| match refusal.into_end() {
        ItemEnd::Refused(text) => ItemEnd::Fail(text),
        end => end,
    })?;
    let at = |item: &ZoneItem| moved_path(&item.path, &source.path, target);
    // None is an item of the operation, as that is counted where this is asked for.
    Ok(found
        .into_iter()
        .map(|item| PlannedItem { target: at(&item), source: item, top: false, exists: None })
        .collect())
}

/// `path` once what is at `from` is at `to`.
pub(super) fn moved_path(path: &Path, from: &Path, to: &Path) -> PathBuf {
    match path.strip_prefix(from) {
        Ok(below) if below.as_os_str().is_empty() => to.to_path_buf(),
        Ok(below) => to.join(below),
        Err(_) => path.to_path_buf(),
    }
}
