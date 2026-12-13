//! What takes a name from an item of the user's on a zone whose answers prove nothing: what an answer means, an item
//! that has its new name only once it was read there, and the file that takes the place of another by two renames. The
//! old one goes last, after the new one was read under the name; whatever stops it before, the report names where both
//! are.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, LineKind, REPORT_FAILED_CHANGED, REPORT_LEFT_REPLACING, TextArg, ZoneError, ZoneItem,
};

use super::check::{answered_about, same_facts, still};
use super::conflict::stands_alone;
use super::copy::{Acting, Moved, Room, Stop, after_an_act, without_a_question};
use super::leftover::{may_be_at, may_be_left};
use super::old_file::{Old, Shown, give_back, show, stays_hidden};
use super::place::{HIDDEN_NAMES, Unplaced, Written, midway};
use super::proof::{Proof, proof_of, stands};
use super::run::{ItemEnd, ZoneRun, said};
use super::side::Side;
use crate::deletion::rename_in_zone;
use crate::executor::temp_name::temp_name;

/// What became of an act that renames, moves or removes, by its answer alone; the one place that tells them apart.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Acted<T> {
    Done(T),
    /// The zone, or a check right before, said no: it is not done.
    Refused(ZoneError),
    /// Answered as done, and the zone shows otherwise (`ZoneError::OnlySaid`): nobody knows what the disk did.
    OnlySaid,
    /// No answer: done or not. Never sent again, never said as not done. A zone that is `Busy` or `Locked` may have
    /// said so after the act.
    Unknown(ZoneError),
}

pub(crate) fn acted<T>(answer: Result<T, ZoneError>) -> Acted<T> {
    match answer {
        Ok(done) => Acted::Done(done),
        Err(ZoneError::OnlySaid) => Acted::OnlySaid,
        Err(
            error
            @ (ZoneError::Unconfirmed | ZoneError::Silent | ZoneError::Gone | ZoneError::Busy | ZoneError::Locked),
        ) => Acted::Unknown(error),
        Err(error) => Acted::Refused(error),
    }
}

/// `item`, looked at right before, takes the free name `to`: what the zone answered. A name that is shut is taken, and
/// nothing is sent. After an answer that does not tell what was done both names are shut. An error is the reach's, and
/// nothing was sent.
pub(super) fn rename_once(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &ZoneItem,
    to: &Path,
) -> Result<Acted<ZoneItem>, ItemEnd> {
    if run.is_shut(side, to) { Ok(Acted::Refused(ZoneError::Exists)) } else { rename_to_any(run, side, item, to) }
}

/// As `rename_once`, also onto the shut name the item itself just left.
fn rename_to_any(run: &mut ZoneRun<'_>, side: &Side, item: &ZoneItem, to: &Path) -> Result<Acted<ZoneItem>, ItemEnd> {
    let admitted = run.reach.admit_item(&side.zone, item).map_err(|error| run.refused(&item.path, &error))?;
    let name = run.reach.admit_new(&side.zone, to).map_err(|error| run.refused(to, &error))?;
    run.acted = true;
    let answer = acted(rename_in_zone(&admitted, &name));
    if matches!(answer, Acted::OnlySaid | Acted::Unknown(_)) {
        shut_both(run, side, &item.path, to);
    }
    Ok(answer)
}

/// The file of an act that was not proved may lie at either name, whatever the list says.
pub(super) fn shut_both(run: &mut ZoneRun<'_>, side: &Side, one: &Path, other: &Path) {
    run.shut(side, one);
    run.shut(side, other);
}

/// What became of a rename that had to be proved.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Renamed {
    /// It was read under its new name.
    Done(ZoneItem),
    /// Nothing was renamed, with the error: refused, or before anything was sent the item could not be read, was not
    /// itself any more, or its zone was lost.
    NotDone(ZoneError),
    /// Called done, or only said, and not proved; it was read under its old name again.
    GivenBack,
    /// Not proved and listed under `to` still, or only said and not to be read at its old name: the file may be at
    /// either, and nothing may take its old name.
    Unproved,
    /// Not proved, and it is not at `to` any more: nothing is there, or another item, which was left alone. It is not
    /// back at its old name either, so nobody knows where it is, and nothing may take that name.
    Elsewhere,
    /// The zone was lost in the rename or after it.
    Unknown(ZoneError),
}

/// `item` takes the free name `to` and gives there what `proof` holds; without one it is read before, and one that
/// cannot be read is not renamed. One that does not give it is given its old name back, once, and read there. Unless it
/// is proved at the new name, whatever was sent leaves both names shut for the run (`shut.rs`). An error is the
/// reach's, and nothing was renamed.
pub(crate) fn rename_proved(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &ZoneItem,
    to: &Path,
    proof: Option<&Proof>,
) -> Result<Renamed, ItemEnd> {
    // Looked at and read here, so that a zone lost before the rename is never taken for one lost in it.
    let go_on = CancelToken::new();
    let now = match still(side, item, &go_on) {
        Ok(now) => now,
        Err(error) => return Ok(Renamed::NotDone(error)),
    };
    let Some(proof) = proof else {
        return match proof_of(side, &now, &go_on) {
            Ok(proof) => rename_and_prove(run, side, &now, to, &proof),
            Err(error) => Ok(Renamed::NotDone(error)),
        };
    };
    rename_and_prove(run, side, &now, to, proof)
}

/// As `rename_proved`, for an item that was looked at right before.
pub(super) fn rename_and_prove(
    run: &mut ZoneRun<'_>,
    side: &Side,
    now: &ZoneItem,
    to: &Path,
    proof: &Proof,
) -> Result<Renamed, ItemEnd> {
    let renamed = match rename_once(run, side, now, to)? {
        Acted::Done(renamed) => renamed,
        Acted::Refused(error) => return Ok(Renamed::NotDone(error)),
        // The list says that nothing was renamed, the zone that it was: its bytes tell.
        Acted::OnlySaid => return Ok(read_at_the_old_name(side, now, proof)),
        Acted::Unknown(error) => return Ok(Renamed::Unknown(error)),
    };
    let Err(error) = stands(side, &renamed, proof) else { return Ok(Renamed::Done(renamed)) };
    shut_both(run, side, &now.path, to);
    Ok(if error == ZoneError::Changed { given_back(run, side, &renamed, now, proof) } else { Renamed::Unknown(error) })
}

/// What an item that is listed at its old name after a rename is.
fn read_at_the_old_name(side: &Side, item: &ZoneItem, proof: &Proof) -> Renamed {
    match stands(side, item, proof) {
        Ok(()) => Renamed::GivenBack,
        Err(ZoneError::Changed) => Renamed::Unproved,
        Err(lost) => Renamed::Unknown(lost),
    }
}

/// `renamed`, which was not proved, takes the old name of `was` again: one try, and it is read there. An item that was
/// listed under another name than its own is not sent back: it would get that one.
fn given_back(run: &mut ZoneRun<'_>, side: &Side, renamed: &ZoneItem, was: &ZoneItem, proof: &Proof) -> Renamed {
    let there = match side.files().look(&renamed.path, &CancelToken::new()) {
        Ok(there) => there,
        Err(error) => {
            return if ItemEnd::of_run(&error).is_some() { Renamed::Unknown(error) } else { Renamed::Unproved };
        }
    };
    // Two items at one path are at one place: only the id tells the item that was renamed from another program's.
    let Some(there) = there.filter(|there| there.id == renamed.id) else { return Renamed::Elsewhere };
    if !same_facts(renamed, &there) || !was.own_name {
        return Renamed::Unproved;
    }
    match rename_to_any(run, side, &there, &was.path) {
        Ok(Acted::Done(back)) => read_at_the_old_name(side, &back, proof),
        Ok(Acted::Unknown(error)) => Renamed::Unknown(error),
        Ok(Acted::Refused(_) | Acted::OnlySaid) | Err(_) => Renamed::Unproved,
    }
}

/// What became of the old item that was to make room.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Aside {
    /// It was read under its new name, with what it gave before.
    Done(ZoneItem, Proof),
    /// Nothing was renamed: another item has its name by now, the old one changed, or the new name was taken. The
    /// conflict is looked at again.
    Another,
    /// Nothing is at its name any more.
    Gone,
    /// As `Renamed::Unproved`.
    Unproved,
    /// As `Renamed::Elsewhere`.
    Elsewhere,
    /// As `Renamed::Unknown`: a zone lost before the rename is an error.
    Unknown(ZoneError),
}

/// The item `old`, as the user answered about it, makes room: it gives its first bytes, is that very item still and
/// stands alone, then it gets the free name `to` and is read there. Nothing takes its name before. No cancel is looked
/// at.
pub(crate) fn put_aside(run: &mut ZoneRun<'_>, side: &Side, old: &ZoneItem, to: &Path) -> Result<Aside, Stop> {
    let go_on = CancelToken::new();
    let proof = match proof_of(side, old, &go_on) {
        Ok(proof) => Ok(proof),
        // The look tells whether it is another one, or one without its file.
        Err(error @ (ZoneError::Changed | ZoneError::NotFound)) => Err(error),
        Err(error) => return Err(Stop::of(side, error)),
    };
    let there = side.files().look(&old.path, &go_on).map_err(|error| Stop::of(side, error))?;
    let Some(now) = there else { return Ok(Aside::Gone) };
    if !answered_about(old, &now) {
        return Ok(Aside::Another);
    }
    if let Err(company) = stands_alone(&now) {
        return Err(ItemEnd::Skip(company.text(&now, side.name())).into());
    }
    let proof = proof.map_err(|_| Stop::of(side, ZoneError::Changed))?;
    Ok(match rename_and_prove(run, side, &now, to, &proof)? {
        Renamed::Done(now) => Aside::Done(now, proof),
        Renamed::Unproved => Aside::Unproved,
        Renamed::Elsewhere => Aside::Elsewhere,
        Renamed::GivenBack => return Err(Stop::of(side, ZoneError::Changed)),
        Renamed::Unknown(error) => Aside::Unknown(error),
        Renamed::NotDone(ZoneError::Exists) => Aside::Another,
        Renamed::NotDone(ZoneError::NotFound) => Aside::Gone,
        Renamed::NotDone(error) => return Err(Stop::of(side, error)),
    })
}

/// The item the user answered about leaves its name for the free `path`, for a file or a folder that comes to it.
pub(super) fn make_room_proved(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    answered: &ZoneItem,
    path: &Path,
    moved: &mut Vec<Moved>,
) -> Result<Room, Stop> {
    let to = acting.to;
    let target = &answered.path;
    match put_aside(run, to, answered, path).map_err(|stop| after_an_act(source, stop))? {
        Aside::Done(now, _) => {
            moved.push(Moved { was: target.clone(), now: now.path.clone() });
            acting.remember(now);
            Ok(Room::Made)
        }
        Aside::Gone => Ok(Room::Made),
        Aside::Another => Ok(Room::Taken),
        Aside::Unproved | Aside::Elsewhere => {
            may_be_at(run, to, target, (target, path));
            Err(midway(to, ZoneError::Changed, source))
        }
        Aside::Unknown(error) => {
            may_be_at(run, to, target, (target, path));
            Err(ItemEnd::lost(&error).into())
        }
    }
}

/// What became of the old file of a Replace before anything takes its name.
pub(super) enum Hiding {
    /// It was read at its hidden name.
    Done(Box<Old>),
    /// As `Aside::Another`.
    Another,
    /// As `Aside::Gone`.
    Gone,
    /// The zone was lost in its rename: where it may be is said. The run's end.
    Unknown(ItemEnd),
}

/// The old file that the user answered about gets a hidden name, for the item `source` that comes to its place. No
/// cancel is looked at.
pub(super) fn hide_the_old(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    answered: &ZoneItem,
) -> Result<Hiding, Stop> {
    let (to, own) = (acting.to, &answered.path);
    let hidden = name_for_the_old(run, acting, own)?;
    Ok(match put_aside(run, to, answered, &hidden).map_err(|stop| after_an_act(source, stop))? {
        Aside::Done(item, proof) => Hiding::Done(Box::new(Old { item, proof, answered: answered.clone() })),
        Aside::Another => Hiding::Another,
        Aside::Gone => Hiding::Gone,
        Aside::Unproved | Aside::Elsewhere => {
            may_be_at(run, to, own, (own, &hidden));
            return Err(midway(to, ZoneError::Changed, source));
        }
        Aside::Unknown(error) => {
            may_be_at(run, to, own, (own, &hidden));
            Hiding::Unknown(ItemEnd::lost(&error))
        }
    })
}

/// What became of a Replace that ends no item.
pub(super) enum Replaced {
    /// The new file was read under the name; the old one is still to go.
    Done { placed: Box<ZoneItem>, old: Box<Old> },
    /// Nothing was renamed: as `Aside::Another`.
    Taken,
    /// Nothing is at the name any more.
    Free,
}

/// The checked file `written` takes the name of the file the user answered about, by two renames: the old one gets a
/// hidden name, then the new one the real one, and each is read where it is before the next act. No cancel is looked
/// at.
pub(super) fn replace_file(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    written: &Written,
    (target, answered): (&Path, &ZoneItem),
) -> Result<Replaced, Unplaced> {
    let (to, own) = (acting.to, &answered.path);
    let new = still(to, &written.item, &CancelToken::new()).map_err(|error| midway(to, error, source))?;
    let old = match hide_the_old(run, acting, source, answered)? {
        Hiding::Done(old) => *old,
        Hiding::Another => return Ok(Replaced::Taken),
        Hiding::Gone => return Ok(Replaced::Free),
        Hiding::Unknown(end) => {
            may_be_left(run, to, source, &new.path);
            return Err(Unplaced::Unknown(end));
        }
    };
    let (stop, shown) = match rename_once(run, to, &new, target) {
        Ok(Acted::Done(placed)) => {
            return match read_there(run, acting, source, written, (&new.path, &placed)) {
                Ok(()) => Ok(Replaced::Done { placed: Box::new(placed), old: Box::new(old) }),
                Err(unread) => {
                    Err(Unplaced::Unknown(not_there(run, acting, source, &old, (&new.path, target), unread)))
                }
            };
        }
        Ok(Acted::Unknown(error)) => {
            let unread = Unread { error, is_ours: true };
            return Err(Unplaced::Unknown(not_there(run, acting, source, &old, (&new.path, target), unread)));
        }
        // The new one may lie at the name, whatever the list says; its bytes tell whether it does.
        Ok(Acted::OnlySaid) => match stands(to, &new, &written.proof) {
            Ok(()) => (Stop::of(to, ZoneError::OnlySaid), show(run, acting, &old)),
            Err(error) => {
                let unread = Unread { error, is_ours: true };
                return Err(Unplaced::Unknown(not_there(run, acting, source, &old, (&new.path, target), unread)));
            }
        },
        Ok(Acted::Refused(error)) => (midway(to, error, source), give_back(run, acting, &old)),
        Err(end) => (end.into(), give_back(run, acting, &old)),
    };
    match shown {
        Shown::Back | Shown::Visible => Err(stop.into()),
        Shown::Either => Err(without_a_question(source, stop).into()),
        Shown::Hidden => {
            // Both are whole, so neither goes.
            not_replaced(run, to, own, (old.hidden(), &new.path));
            Err(Unplaced::Unknown(without_a_question(source, stop)))
        }
        Shown::Lost { end, is_said } => {
            if is_said {
                may_be_left(run, to, source, &new.path);
            } else {
                not_replaced(run, to, own, (old.hidden(), &new.path));
            }
            Err(Unplaced::Unknown(end))
        }
    }
}

/// Why a new file was not read under its name after its rename.
pub(super) struct Unread {
    pub(super) error: ZoneError,
    /// It may be there, or at its hidden name; else another program's file has the name, or nothing.
    pub(super) is_ours: bool,
}

/// `placed`, which was at `hidden`, gives at its name what its source gave, and is as large. Else both names are shut.
pub(super) fn read_there(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    source: &ZoneItem,
    written: &Written,
    (hidden, placed): (&Path, &ZoneItem),
) -> Result<(), Unread> {
    let to = acting.to;
    let whole = if placed.size == source.size { stands(to, placed, &written.proof) } else { Err(ZoneError::Changed) };
    let Err(error) = whole else { return Ok(()) };
    shut_both(run, to, hidden, &placed.path);
    let there = to.files().look(&placed.path, &CancelToken::new());
    // Told by the id: another program's file is never called ours.
    let is_ours = there.map_or(true, |there| there.is_some_and(|there| there.id == placed.id));
    Err(Unread { error, is_ours })
}

/// The new file of a Replace was not read under the name, so the old one is not removed: it gets a visible name, never
/// its own, where something may lie. With the zone lost nothing more is sent. The end of the item, or of the run.
pub(super) fn not_there(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    old: &Old,
    (hidden, target): (&Path, &Path),
    Unread { error, is_ours }: Unread,
) -> ItemEnd {
    let shown = match ItemEnd::of_run(&error) {
        Some(end) => Shown::Lost { end, is_said: false },
        None => show(run, acting, old),
    };
    let end = match shown {
        Shown::Back | Shown::Visible | Shown::Either => None,
        Shown::Hidden => {
            stays_hidden(run, acting, old);
            None
        }
        Shown::Lost { end, is_said } => {
            if !is_said {
                stays_hidden(run, acting, old);
            }
            Some(end)
        }
    };
    if is_ours {
        may_be_at(run, acting.to, &source.path, (hidden, target));
    }
    end.unwrap_or_else(|| ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &source.path)))
}

/// A hidden name beside `target` for its old file, free in the list and never tried by this run: what the list does not
/// show may lie there.
fn name_for_the_old(run: &ZoneRun<'_>, acting: &mut Acting<'_>, target: &Path) -> Result<PathBuf, Stop> {
    let to = acting.to;
    let name = target.file_name().unwrap_or_default();
    for _ in 0..HIDDEN_NAMES {
        acting.old_names += 1;
        let path =
            target.with_file_name(old_name(&temp_name(name, run.number, acting.old_names, &acting.facts.limits)));
        if to.files().look(&path, &CancelToken::new()).map_err(|error| Stop::of(to, error))?.is_none() {
            return Ok(path);
        }
    }
    Err(Stop::of(to, ZoneError::Exists))
}

/// `temporary`, a name of `temp_name`, as the name of an old file: `.<name>.ccold-<run>-<n>`, a byte shorter.
fn old_name(temporary: &OsStr) -> OsString {
    const NEW: &[u8] = b".ccpart-";
    let bytes = temporary.as_bytes();
    // The last one: the file's own name may hold it too.
    let Some(at) = bytes.windows(NEW.len()).rposition(|part| part == NEW) else { return temporary.to_owned() };
    OsString::from_vec([&bytes[..at], b".ccold-", &bytes[at + NEW.len()..]].concat())
}

/// The line of a replacement of `target` that did not come to its end: where the old file is and where the new one.
pub(super) fn not_replaced(run: &mut ZoneRun<'_>, side: &Side, target: &Path, (old, new): (&Path, &Path)) {
    shut_both(run, side, old, new);
    let path = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
    let text = said(REPORT_LEFT_REPLACING, target)
        .with("zone", TextArg::Text(side.name().to_owned()))
        .with("old", path(old))
        .with("new", path(new));
    run.line(LineKind::Failed, text);
}

#[cfg(test)]
mod tests;
