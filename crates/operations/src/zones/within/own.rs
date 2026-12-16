//! The item that a move takes along: it is read while nothing was touched for it, and gets a name in its own folder
//! where the move needs one. Whatever stops it there, it is in that folder still, and the report says under which name.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use commander_core::{CancelToken, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, ZoneError, ZoneItem};

use super::super::copy::{Acting, Stop, ended_by, unanswered, without_a_question};
use super::super::leftover::may_be_at;
use super::super::place::midway;
use super::super::plan::its_folder_stands_apart;
use super::super::proof::{Proof, proof_of};
use super::super::replace::{Renamed, rename_proved};
use super::super::run::{ItemEnd, ZoneRun, name_of, said};
use super::super::side::Side;

/// The item that moves, as it is now.
pub(super) struct Own {
    pub(super) item: ZoneItem,
    /// What it gave before anything was touched; `None` until it was read, and nothing moves before.
    pub(super) proof: Option<Proof>,
    /// The name it had before it got a number, to be kept beside another.
    pub(super) numbered_from: Option<PathBuf>,
    /// Something was changed for it: no cancel is looked at any more.
    pub(super) touched: bool,
    /// As it was found, with the other entries that may be its file: no later answer says them.
    pub(super) shown: ZoneItem,
    /// The item the user answered Replace about last; none after any other answer.
    pub(super) replaced: Option<ZoneItem>,
}

impl Own {
    pub(super) fn new(item: ZoneItem) -> Own {
        Own { shown: item.clone(), item, proof: None, numbered_from: None, touched: false, replaced: None }
    }
}

/// All that has to hold of the source after the last answer, if there was one, and before anything else is touched: it
/// gives its first bytes, so that an entry without its file never costs the one that has one, and it has the name it is
/// listed under.
pub(super) fn make_sure(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    own: &mut Own,
    cancel: &CancelToken,
) -> Result<(), Stop> {
    let side = acting.to;
    own.proof = Some(proof_of(side, &own.item, cancel).map_err(|error| midway(side, error, &own.item))?);
    take_its_own_name(run, acting, own)
}

/// A source that the zone calls otherwise than it is listed gets its listed name, as the zone would move it under the
/// other one. A zone that cannot rename does not move it.
fn take_its_own_name(run: &mut ZoneRun<'_>, acting: &Acting<'_>, own: &mut Own) -> Result<(), Stop> {
    if own.item.own_name {
        return Ok(());
    }
    let side = acting.to;
    if acting.is_direct() {
        return Err(cannot(side, &own.item));
    }
    its_folder_stands_apart(run, side, &own.item)?;
    let path = own.item.path.clone();
    let renamed = rename_proved(run, side, &own.item, &path, own.proof.as_ref())?;
    if !matches!(renamed, Renamed::Done(_) | Renamed::NotDone(_)) {
        // Its file may lie at the name it has on the zone, which is that of each of these.
        for twin in &own.item.twins {
            run.shut(side, &path.with_file_name(twin));
        }
    }
    let Some(twin) = own.item.twins.first().map(|twin| path.with_file_name(twin)) else {
        // The name it has there is not known, so there is no other place to say.
        return match renamed {
            Renamed::Unproved | Renamed::Elsewhere => {
                Err(ItemEnd::Fail(ZoneError::Unconfirmed.text(&name_of(&path), side.name())).into())
            }
            Renamed::Unknown(error) => Err(unanswered(run, side, &path, &error).into()),
            renamed => after_a_rename(run, side, own, renamed, &path).and_then(not_taken(&path)),
        };
    };
    after_a_rename(run, side, own, renamed, &twin).and_then(not_taken(&path))
}

/// A name that is taken fails the item at `path`.
fn not_taken(path: &Path) -> impl FnOnce(bool) -> Result<(), Stop> {
    move |is_free| {
        if is_free { Ok(()) } else { Err(ItemEnd::Fail(said(REPORT_FAILED_EXISTS, path)).into()) }
    }
}

/// The source, kept beside another, gets the number `name` in its own folder; `false` when that is taken by now.
pub(super) fn take_a_number(
    run: &mut ZoneRun<'_>,
    acting: &Acting<'_>,
    own: &mut Own,
    name: &OsStr,
) -> Result<bool, Stop> {
    let side = acting.to;
    if acting.is_direct() {
        return Err(cannot(side, &own.item));
    }
    its_folder_stands_apart(run, side, &own.item)?;
    let was = own.item.path.clone();
    let numbered = was.with_file_name(name);
    let renamed = rename_proved(run, side, &own.item, &numbered, own.proof.as_ref())?;
    let is_numbered = after_a_rename(run, side, own, renamed, &numbered)?;
    if is_numbered {
        own.numbered_from = Some(was);
    }
    Ok(is_numbered)
}

/// The end of an item that has to be renamed where nothing can be: no question, as another try changes nothing.
fn cannot(side: &Side, item: &ZoneItem) -> Stop {
    ItemEnd::Fail(ZoneError::Unsupported.text(&name_of(&item.path), side.name())).into()
}

/// What became of the source once it was to get a name in its own folder; where it is not proved it is at its path or
/// at `other`. `false`: the name was taken.
fn after_a_rename(
    run: &mut ZoneRun<'_>,
    side: &Side,
    own: &mut Own,
    renamed: Renamed,
    other: &Path,
) -> Result<bool, Stop> {
    let path = own.item.path.clone();
    let changed = || ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &path)).into();
    match renamed {
        Renamed::Done(item) => {
            own.item = item;
            own.touched = true;
            Ok(true)
        }
        Renamed::NotDone(ZoneError::Exists) => Ok(false),
        Renamed::NotDone(error) => Err(midway(side, error, &own.item)),
        Renamed::GivenBack => Err(changed()),
        Renamed::Unproved | Renamed::Elsewhere => {
            may_be_at(run, side, &path, (&path, other));
            Err(changed())
        }
        Renamed::Unknown(error) => {
            may_be_at(run, side, &path, (&path, other));
            Err(ItemEnd::lost(&error).into())
        }
    }
}

/// A source that got a number and did not move gets its own name again, then `stop` is its end. One that keeps the
/// number is named so, and no Retry is asked.
pub(super) fn take_its_name_back(run: &mut ZoneRun<'_>, side: &Side, own: &mut Own, stop: Stop) -> Result<Stop, Stop> {
    let Some(was) = own.numbered_from.take() else { return Ok(stop) };
    let numbered = own.item.path.clone();
    let end = match rename_proved(run, side, &own.item, &was, own.proof.as_ref())? {
        Renamed::Done(item) => {
            own.item = item;
            return Ok(stop);
        }
        Renamed::NotDone(error) => ItemEnd::of_run(&error),
        Renamed::GivenBack => None,
        Renamed::Unproved | Renamed::Elsewhere => {
            may_be_at(run, side, &numbered, (&numbered, &was));
            None
        }
        Renamed::Unknown(error) => {
            may_be_at(run, side, &numbered, (&numbered, &was));
            Some(ItemEnd::lost(&error))
        }
    };
    let stop = without_a_question(&own.item, stop).into();
    Err(ended_by(run, &own.item, stop, end))
}
