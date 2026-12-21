//! The moves that never leave a zone: the zone moves the item itself, a folder whole, two folders of one name item by
//! item. No byte is copied, so the item that moves is the only one there is: it is read before anything is touched for
//! it, also when its new name is free, and once more in its new place before anything else goes. Where an answer proves
//! nothing, the report says both places the item may be at.

mod own;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, EntryKind, Phase, REPORT_FAILED_CHANGED, REPORT_SKIPPED_CHANGED, ZoneError, ZoneItem,
};

use super::check::{still, untouched};
use super::conflict::{Resolution, resolve};
use super::copy::{
    Acting, Incoming, Moved, Room, Stop, TAKEN_ATTEMPTS, act_all, look, noted, until_done, without_a_question,
};
use super::direct::{Deleted, delete_the_old, still_listed, without_the_old_one};
use super::leftover::may_be_at;
use super::old_file::{Old, Shown, give_back, remove_old, show};
use super::place::{midway, still_taken};
use super::plan::{Confirmed, copied_as};
use super::proof::{inside, stands};
use super::replace::{
    Acted, Hiding, Unread, acted, hide_the_old, make_room_proved, not_replaced, not_there, shut_both,
};
use super::route::Route;
use super::run::{DeletedFirst, ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use super::transfer::{Moving, remove_emptied, say_the_others};
use crate::deletion::move_in_zone;
use own::{Own, make_sure, take_a_number, take_its_name_back};

/// What became of an item that ended without an error.
#[derive(Debug, PartialEq, Eq)]
enum Done {
    /// It was read in its new place; of a merged folder everything in it was, and the folder went.
    Moved,
    /// Something of it stays, a merged folder or what was to be copied beside another: that has its line.
    Stays,
    /// Moved, and the run ends after it.
    ThenEnds(ItemEnd),
}

/// One item on its way.
struct Coming<'p> {
    /// The item as the plan, or the listing of its folder, saw it.
    planned: &'p ZoneItem,
    /// The folder it goes to.
    into: &'p ZoneItem,
    /// What moves with it out of its folder.
    beside: &'p [&'p ZoneItem],
    /// Items come after it: an answer may be given for all.
    more: bool,
}

/// Moves what was confirmed, in the plan's order. An item that does not move has its line; an error that ends the run
/// comes with everything before it in the report.
pub(super) fn act(run: &mut ZoneRun<'_>, from: &Side, confirmed: &Confirmed) -> Result<(), ItemEnd> {
    let Confirmed { plan, to, options } = confirmed;
    let mut acting = Acting::new(from, to, &plan.facts, options.verify);
    acting.way = plan.way;
    let beside: Vec<&ZoneItem> = plan.acts.iter().map(|act| &act.source).collect();
    for (index, planned) in beside.iter().enumerate() {
        let more = index + 1 < beside.len();
        let coming = Coming { planned, into: &plan.folder, beside: &beside, more };
        let done = match move_item(run, &mut acting, &coming, &mut Vec::new()) {
            Ok(done) => done,
            Err(end) => {
                noted(run, end)?;
                continue;
            }
        };
        if done != Done::Stays {
            run.report.finished(planned.path.clone());
        }
        if let Done::ThenEnds(end) = done {
            return Err(end);
        }
    }
    run.tell(Phase::Acting, None);
    Ok(())
}

/// One item moved, its errors asked about. `way` holds the folders that are being merged, from the outermost down.
fn move_item(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    coming: &Coming<'_>,
    way: &mut Vec<ZoneItem>,
) -> Result<Done, ItemEnd> {
    let source = coming.planned;
    let name = source.path.file_name().unwrap_or_default();
    run.next_item();
    run.tell(Phase::Acting, Some(name));
    let item = Incoming { source, target: coming.into.path.join(name), more: coming.more };
    let done = until_done(run, &item, |run, aside| attempt(run, acting, (coming, &item.target), way, aside));
    match run.deleted_first.take() {
        Some(old) => done.map_err(|end| without_the_old_one(run, &source.path, &old, end)),
        None => done,
    }
}

/// Where the item goes next.
enum Step {
    /// To this path; a Replace has its old file hidden.
    Go(PathBuf, Option<Box<Old>>),
    /// Something else has the name by now: it is looked at again.
    Again,
    /// Two folders were merged, or the item was copied beside the other one and removed.
    Over(Done),
}

fn attempt(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    (coming, target): (&Coming<'_>, &Path),
    way: &mut Vec<ZoneItem>,
    aside: &mut Vec<Moved>,
) -> Result<Done, Stop> {
    run.stop_if_cancelled()?;
    let side = acting.to;
    let item = as_planned(run, side, coming.planned)?;
    let mut own = Own::new(item);
    for _ in 0..TAKEN_ATTEMPTS {
        // Nothing is asked about what is listed there.
        if run.is_shut(side, target) {
            break;
        }
        let there = if own.touched {
            side.files().look(target, &CancelToken::new()).map_err(|error| Stop::of(side, error))?
        } else {
            look(run, side, target)?
        };
        let step = match there {
            None => {
                if own.proof.is_none() {
                    make_sure(run, acting, &mut own, run.cancel)?;
                }
                Step::Go(target.to_path_buf(), None)
            }
            Some(there) => resolved(run, acting, coming, &mut own, (target, &there), way, aside)?,
        };
        match step {
            Step::Go(to, old) => {
                if let Some(done) = go(run, acting, coming, &mut own, (&to, old.as_deref()))? {
                    return Ok(done);
                }
            }
            Step::Again => {}
            Step::Over(done) => return Ok(done),
        }
    }
    Err(ItemEnd::Fail(still_taken(side, coming.planned, target, own.replaced.as_ref())).into())
}

/// The item at its path, with the names beside it as they are now, when nothing touched it since the plan.
fn as_planned(run: &ZoneRun<'_>, side: &Side, planned: &ZoneItem) -> Result<ZoneItem, Stop> {
    let now = look(run, side, &planned.path)?;
    let now = now.filter(|now| now.path == planned.path && untouched(planned, now));
    now.ok_or_else(|| ItemEnd::Skip(said(REPORT_SKIPPED_CHANGED, &planned.path)).into())
}

/// What the answer about `there`, which is at `target`, makes of the two.
fn resolved(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    coming: &Coming<'_>,
    own: &mut Own,
    (target, there): (&Path, &ZoneItem),
    way: &mut Vec<ZoneItem>,
    aside: &mut Vec<Moved>,
) -> Result<Step, Stop> {
    let side = acting.to;
    if run.deleted_first.as_ref().is_some_and(|old| old.id == there.id) {
        // It was deleted by the zone's answer alone.
        run.deleted_first = None;
        return Err(still_listed(run, side, &own.item.path, target).into());
    }
    let go_on = CancelToken::new();
    let cancel = if own.touched { &go_on } else { run.cancel };
    let item = Incoming { source: &own.item, target: target.to_path_buf(), more: coming.more };
    let to_target = |old| Step::Go(target.to_path_buf(), old);
    let resolution = resolve(run, acting, &item, target, there, cancel)?;
    own.replaced = if let Resolution::Replace { answered } = &resolution { Some(answered.clone()) } else { None };
    Ok(match resolution {
        Resolution::Skip(text) => return Err(ItemEnd::Skip(text).into()),
        Resolution::Fail(text) => return Err(ItemEnd::Fail(text).into()),
        Resolution::Merge => Step::Over(merged(run, acting, (coming, &own.item), there, way)?),
        Resolution::KeepBoth(name) if acting.is_direct() && acting.facts.copies_within => {
            Step::Over(copied_beside(run, acting, (coming, &own.item), &name)?)
        }
        Resolution::KeepBoth(name) => {
            make_sure(run, acting, own, cancel)?;
            let is_numbered = take_a_number(run, acting, own, &name)?;
            if is_numbered { Step::Go(coming.into.path.join(name), None) } else { Step::Again }
        }
        Resolution::RenameExisting(free) => {
            make_sure(run, acting, own, cancel)?;
            let free = there.path.with_file_name(free);
            if make_room_proved(run, acting, &own.item, there, &free, aside)? == Room::Taken {
                return Ok(Step::Again);
            }
            own.touched = true;
            to_target(None)
        }
        Resolution::Replace { answered } if acting.is_direct() => {
            make_sure(run, acting, own, cancel)?;
            if delete_first(run, side, own, &answered)? { to_target(None) } else { Step::Again }
        }
        Resolution::Replace { answered } => {
            make_sure(run, acting, own, cancel)?;
            match hide_the_old(run, acting, &own.item, &answered)? {
                Hiding::Done(old) => {
                    own.touched = true;
                    to_target(Some(old))
                }
                Hiding::Another => Step::Again,
                Hiding::Gone => to_target(None),
                Hiding::Unknown(end) => return Err(end.into()),
            }
        }
    })
}

/// Where the zone cannot rename, the source cannot get the number `name` in its own folder first: it is copied within
/// the zone under that name, and goes once the copy was read there, a folder item by item.
fn copied_beside(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    (coming, source): (&Coming<'_>, &ZoneItem),
    name: &OsStr,
) -> Result<Done, Stop> {
    let side = acting.to;
    let acts = copied_as(run, side, source, &coming.into.path.join(name))?;
    let kept = acts.iter().map(|act| &act.source).chain(coming.beside.iter().copied()).collect();
    let moving = Moving::new((side, side), &coming.into.path, kept);
    let way = std::mem::replace(&mut acting.way, Route::Within);
    let is_whole = act_all(run, acting, &acts, Some(moving), coming.more);
    acting.way = way;
    Ok(if is_whole? { Done::Moved } else { Done::Stays })
}

/// Where the zone cannot rename the old item `answered` goes before the source takes its name; `false` when another one
/// is there by now. From its delete on the run knows (`ZoneRun::deleted_first`).
fn delete_first(run: &mut ZoneRun<'_>, side: &Side, own: &mut Own, answered: &ZoneItem) -> Result<bool, Stop> {
    run.stop_if_cancelled()?;
    let (path, id) = (&answered.path, &answered.id);
    match delete_the_old(run, side, &own.item.path, answered)? {
        Deleted::Done => {}
        Deleted::Gone => return Ok(true),
        Deleted::Another => return Ok(false),
    }
    own.touched = true;
    let deleted = DeletedFirst { path: path.clone(), id: id.clone(), is_new_unknown: false };
    let earlier = run.deleted_first.replace(deleted);
    match side.files().look(path, &CancelToken::new()).map_err(|error| Stop::of(side, error))? {
        None => Ok(true),
        // Its delete is only said: what is listed may be its file.
        Some(there) if there.id == *id => {
            run.deleted_first = earlier;
            Err(still_listed(run, side, &own.item.path, path).into())
        }
        Some(_) => Ok(false),
    }
}

/// What became of one request to move.
enum Went {
    /// It was read in its new place.
    There(Box<ZoneItem>),
    /// Another item has the name: nothing was moved.
    Taken,
    /// Nothing was moved.
    Not(Stop),
    /// Called done, and it was read where it was.
    Stays,
    /// It is where it was or in its new place: not read there, or nobody answered.
    Unproved(ZoneError),
}

/// The source goes to `to`, in the folder `into`, and is read there. A Replace has put an old file aside by then, so
/// the source is looked at once more: a zone that is lost there has moved nothing for sure.
fn moved(run: &mut ZoneRun<'_>, side: &Side, own: &Own, (into, to): (&ZoneItem, &Path), is_replacing: bool) -> Went {
    let item = &own.item;
    // Nothing moves that was not read before: after the move nobody could tell what it was.
    let Some(proof) = &own.proof else { return Went::Not(midway(side, ZoneError::Changed, item)) };
    if is_replacing && let Err(error) = still(side, item, &CancelToken::new()) {
        return Went::Not(midway(side, error, item));
    }
    if run.is_shut(side, to) {
        return Went::Taken;
    }
    let admitted = match run.reach.admit_item(&side.zone, item) {
        Ok(admitted) => admitted,
        Err(error) => return Went::Not(run.refused(&item.path, &error).into()),
    };
    let name = match run.reach.admit_new(&side.zone, to) {
        Ok(name) => name,
        Err(error) => return Went::Not(run.refused(to, &error).into()),
    };
    run.acted = true;
    let went = match acted(move_in_zone(&run.trace, &admitted, into, &name)) {
        Acted::Done(there) => {
            // Another size is another file, whatever its first bytes.
            let is_whole = item.kind == EntryKind::Folder || there.size == item.size;
            match if is_whole { stands(&run.trace, side, &there, proof) } else { Err(ZoneError::Changed) } {
                Ok(()) => Went::There(Box::new(there)),
                Err(error) => Went::Unproved(error),
            }
        }
        Acted::Refused(ZoneError::Exists) => Went::Taken,
        Acted::Refused(error) => Went::Not(midway(side, error, item)),
        Acted::OnlySaid => stands(&run.trace, side, item, proof).map_or_else(Went::Unproved, |()| Went::Stays),
        Acted::Unknown(error) => Went::Unproved(error),
    };
    if matches!(went, Went::Stays | Went::Unproved(_)) {
        shut_both(run, side, &item.path, to);
    }
    went
}

/// Moves the source to `to`; `old` is the file of a Replace at its hidden name, which goes last, or gets a name again
/// when the source did not take its place. `None` when the name is taken: it is looked at again.
fn go(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    coming: &Coming<'_>,
    own: &mut Own,
    (to, old): (&Path, Option<&Old>),
) -> Result<Option<Done>, Stop> {
    let side = acting.to;
    let (stop, shown) = match moved(run, side, own, (coming.into, to), old.is_some()) {
        Went::There(item) => {
            acting.remember(*item);
            say_the_others(run, (side, coming.beside), &own.shown);
            let end = old.and_then(|old| remove_old(run, acting, old));
            return Ok(Some(end.map_or(Done::Moved, Done::ThenEnds)));
        }
        Went::Unproved(error) => {
            say_the_others(run, (side, coming.beside), &own.shown);
            return Err(not_proved(run, acting, &own.item, (to, old), error).into());
        }
        Went::Taken if old.is_none() => {
            take_its_name_back(run, side, own, Stop::of(side, ZoneError::Exists))?;
            return Ok(None);
        }
        Went::Taken => (Stop::of(side, ZoneError::Exists), old.map(|old| (old, give_back(run, acting, old)))),
        Went::Not(stop) => (stop, old.map(|old| (old, give_back(run, acting, old)))),
        // Something may lie at the name all the same, so the old one gets another.
        Went::Stays => (Stop::of(side, ZoneError::OnlySaid), old.map(|old| (old, show(run, acting, old)))),
    };
    let stop = take_its_name_back(run, side, own, stop)?;
    Err(match shown {
        Some((old, shown)) => not_in_its_place(run, side, &own.item, (old, shown), stop),
        None => stop,
    })
}

/// The end of a source that is where it was or at `to`. Nothing of the user's goes for it, nor is it asked about again:
/// a Retry would meet what the list says.
fn not_proved(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &ZoneItem,
    (to, old): (&Path, Option<&Old>),
    error: ZoneError,
) -> ItemEnd {
    if let Some(deleted) = &mut run.deleted_first {
        deleted.is_new_unknown = true;
    }
    if let Some(old) = old {
        return not_there(run, acting, item, old, (&item.path, to), Unread { error, is_ours: true });
    }
    may_be_at(run, acting.to, &item.path, (&item.path, to));
    ItemEnd::of_run(&error).unwrap_or_else(|| ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &item.path)))
}

/// `stop` of a source that is where it was, for sure, once the old file that had made room is where `shown` says.
fn not_in_its_place(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &ZoneItem,
    (old, shown): (&Old, Shown),
    stop: Stop,
) -> Stop {
    let both = (old.hidden(), item.path.as_path());
    match shown {
        Shown::Back | Shown::Visible => stop,
        Shown::Either => without_a_question(item, stop).into(),
        Shown::Hidden => {
            not_replaced(run, side, old.own(), both);
            without_a_question(item, stop).into()
        }
        Shown::Lost { end, is_said } => {
            if !is_said {
                not_replaced(run, side, old.own(), both);
            }
            end.into()
        }
    }
}

/// Each item in `source` goes into `there`, the same way; then `source` goes, when everything in it was read in its new
/// place. One that moved in the list alone lies in `source` still, which then lists nothing, and would go with it.
fn merged(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    (coming, source): (&Coming<'_>, &ZoneItem),
    there: &ZoneItem,
    way: &mut Vec<ZoneItem>,
) -> Result<Done, Stop> {
    let side = acting.to;
    let mut children = inside(side, source, way, run.cancel).map_err(|error| Stop::of(side, error))?;
    // The last name came first.
    children.reverse();
    let beside: Vec<&ZoneItem> = children.iter().collect();
    let mut is_whole = true;
    way.push(source.clone());
    for planned in &children {
        match move_item(run, acting, &Coming { planned, into: there, beside: &beside, more: true }, way) {
            Ok(Done::Moved) if planned.kind == EntryKind::Folder => run.report.moved_folder(&planned.path),
            Ok(Done::Moved) => {}
            Ok(Done::Stays) => is_whole = false,
            Ok(Done::ThenEnds(end)) => return Err(end.into()),
            Err(end) => {
                is_whole = false;
                noted(run, end)?;
            }
        }
    }
    way.pop();
    run.next_item();
    if !is_whole {
        return Ok(Done::Stays);
    }
    if remove_emptied(run, (side, coming.beside), source)? {
        Ok(Done::Moved)
    } else {
        Err(ItemEnd::Skip(ZoneError::NotEmpty.text(&name_of(&source.path), side.name())).into())
    }
}
