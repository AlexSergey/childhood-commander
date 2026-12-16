//! One file where a zone cannot rename: written at once under its real name, then checked. A Replace there needs the
//! old file deleted first, which the user was asked on its own (`conflict.rs`). It goes only after the source gave its
//! first bytes and the room for the new one is known; from then on the source is the only copy, and every end says what
//! became of the item.

use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CancelToken, Leftover, LineKind, REPORT_DELETED_FIRST, REPORT_DELETED_FIRST_UNKNOWN,
    REPORT_FAILED_CANCELLED, REPORT_FAILED_CHANGED, REPORT_FAILED_NOT_RENAMED, REPORT_FAILED_STILL_LISTED, TextArg,
    WriteFailure, ZoneError, ZoneItem,
};

use super::bytes::{Bytes, opened, unopened};
use super::check::answered_about;
use super::conflict::stands_alone;
use super::copy::{Acting, Incoming, Stop, TAKEN_ATTEMPTS, ended_by, look, unanswered, without_a_question};
use super::leftover::{Cleaned, cleaned_up, may_be_left};
use super::place::{Named, Place, Placed, Way, check, finish, midway, place_for, send, source_now, still_taken};
use super::proof::stands;
use super::replace::{Acted, acted};
use super::run::{DeletedFirst, ItemEnd, ZoneRun, said};
use super::side::Side;
use crate::deletion::remove_in_zone;
use crate::steps::chose;

/// The acts of one file, its source just looked at. Once the old file was deleted for it the run knows
/// (`ZoneRun::deleted_first`).
pub(super) fn copy_directly(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
) -> Result<Placed, Stop> {
    let mut replaced = None;
    for _ in 0..TAKEN_ATTEMPTS {
        if let Tried::Done(placed) = one_try(run, acting, item, &mut replaced)? {
            return Ok(*placed);
        }
    }
    let (target, answered) = match &replaced {
        Some((target, answered)) => (target.as_path(), Some(answered)),
        None => (item.target.as_path(), None),
    };
    Err(ItemEnd::Fail(still_taken(acting.to, item.source, target, answered)).into())
}

/// What became of one try.
pub(super) enum Tried {
    /// The file is whole under its name.
    Done(Box<Placed>),
    /// Another item has the name by now, or the old one changed: nothing was written, and it is asked about again.
    Taken,
}

/// One try; `replaced`: the target and the item the user answered Replace about, set at each answer and none after any
/// other one.
fn one_try(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    replaced: &mut Option<(PathBuf, ZoneItem)>,
) -> Result<Tried, Stop> {
    let (source, to) = (item.source, acting.to);
    if let Some(DeletedFirst { path, id, .. }) = run.deleted_first.clone()
        && look(run, to, &path)?.is_some_and(|there| there.id == id)
    {
        // An earlier try deleted it, by the zone's answer alone.
        run.deleted_first = None;
        return Err(still_listed(run, to, &source.path, &path).into());
    }
    let Place { target, way } = place_for(run, acting, item)?;
    *replaced = if let Way::Replace { answered } = &way { Some((target.clone(), answered.clone())) } else { None };
    let mut earlier = None;
    let (bytes, old) = match way {
        Way::Free => (opened(acting, source, run.cancel)?, None),
        Way::Replace { answered } => {
            let bytes = read_before_the_delete(run, acting, run.cancel, source, &answered)?;
            match delete_the_old(run, to, &source.path, &answered)? {
                Deleted::Done => {
                    let (path, id) = (answered.path.clone(), answered.id.clone());
                    earlier = run.deleted_first.replace(DeletedFirst { path, id, is_new_unknown: false });
                    (bytes, Some(answered))
                }
                Deleted::Gone => (bytes, None),
                Deleted::Another => return Ok(Tried::Taken),
            }
        }
        // Never offered here.
        Way::MakeRoom { .. } => return Err(ItemEnd::Fail(said(REPORT_FAILED_NOT_RENAMED, &source.path)).into()),
    };
    match (look(run, to, &target)?, old) {
        (None, _) => {}
        // Its delete is only said: what is listed may be its file.
        (Some(there), Some(old)) if there.id == old.id => {
            run.deleted_first = earlier;
            return Err(still_listed(run, to, &source.path, &target).into());
        }
        (Some(_), _) => return Ok(Tried::Taken),
    }
    write_directly(run, acting, source, &target, bytes, |run, acting, written| check(run, acting, source, written))
}

/// `bytes`, of the file `source`, under the free name `target` at once. It is done when `whole` says so of
/// what was written and it was read back; else what is there is removed, or said.
pub(super) fn write_directly(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    target: &Path,
    mut bytes: Bytes<'_>,
    whole: impl FnOnce(&mut ZoneRun<'_>, &Acting<'_>, &ZoneItem) -> Result<(), Stop>,
) -> Result<Tried, Stop> {
    let to = acting.to;
    run.trace.step(|| chose("direct", "zone-cannot-rename", vec![target.to_path_buf()]));
    let (stop, left) = match send(run, acting, source, target, &mut bytes)? {
        Ok(written) => {
            let proof = bytes.proof();
            // On some phones an open reader holds the turn that the next question needs.
            drop(bytes);
            match whole(run, acting, &written).map(|()| stands(&run.trace, to, &written, &proof)) {
                Ok(Ok(())) => {
                    let named = Named::New(Box::new(written.clone()));
                    let end = finish(run, acting, source, &written, target, named);
                    return Ok(Tried::Done(Box::new(Placed { source: source.clone(), item: written, proof, end })));
                }
                Ok(Err(error)) => return Err(not_read_back(run, to, source, target, &error).into()),
                Err(stop) => (stop, Leftover::Item(Box::new(written))),
            }
        }
        Err(WriteFailure { error: ZoneError::Exists, left: Leftover::Nothing }) => return Ok(Tried::Taken),
        Err(WriteFailure { error, left }) => {
            let side = if bytes.has_failed() { acting.from } else { to };
            drop(bytes);
            (midway(side, error, source), left)
        }
    };
    let Cleaned { stays, end } = cleaned_up(run, to, source, &left, target);
    // Lost after the send began, with something there: it may have every byte.
    let is_lost = |error| matches!(ItemEnd::of_run(error), Some(ItemEnd::Lost(_)));
    let is_lost = end.is_some() || matches!(&stop, Stop::Zone { error, .. } if is_lost(error));
    if let Some(old) = &mut run.deleted_first {
        old.is_new_unknown = stays && is_lost;
    }
    let stop = if stays { never_again(source, stop) } else { stop };
    Err(ended_by(run, source, stop, end))
}

/// The file that was sent whole does not give under its name what its source gave: it is named, and neither removed, as
/// it is not surely ours, nor counted, and no Retry is asked, which would meet it.
fn not_read_back(run: &mut ZoneRun<'_>, to: &Side, source: &ZoneItem, target: &Path, error: &ZoneError) -> ItemEnd {
    run.shut(to, target);
    let end = if ItemEnd::of_run(error).is_some() {
        if let Some(old) = &mut run.deleted_first {
            old.is_new_unknown = true;
        }
        unanswered(run, to, &source.path, error)
    } else {
        ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &source.path))
    };
    may_be_left(run, to, source, target);
    end
}

/// `stop` of an item of which something may lie at its name: another try would meet it. One that ends the run stays.
pub(super) fn never_again(source: &ZoneItem, stop: Stop) -> Stop {
    match stop {
        Stop::Zone { ref error, .. } if ItemEnd::of_run(error).is_none() => without_a_question(source, stop).into(),
        stop => stop,
    }
}

/// All that has to hold before the old file `old` goes: the source is still the item that was planned and gives its
/// first bytes, and the new file fits where the old one was. A reader goes on from those bytes.
fn read_before_the_delete<'r>(
    run: &ZoneRun<'_>,
    acting: &Acting<'r>,
    cancel: &'r CancelToken,
    source: &ZoneItem,
    old: &ZoneItem,
) -> Result<Bytes<'r>, Stop> {
    let (from, to) = (acting.from, acting.to);
    // The questions may have waited for long.
    source_now(run, from, source, false)?;
    let mut bytes = opened(acting, source, cancel)?;
    if let Bytes::Read(reader) = &mut bytes {
        reader.read_ahead(source).map_err(|error| unopened(from, source, error))?;
    }
    fits(to, source, old)?;
    run.stop_if_cancelled()?;
    Ok(bytes)
}

/// The zone takes a file of the size of `source` once `old` is gone. Where it does not say how much is free, only one
/// that is no larger is sure to fit.
fn fits(to: &Side, source: &ZoneItem, old: &ZoneItem) -> Result<(), Stop> {
    let failed = |error| without_a_question(source, Stop::of(to, error));
    let facts = to.files().facts().map_err(|error| Stop::of(to, error))?;
    if facts.limits.check_size(source.size).is_err() {
        return Err(failed(ZoneError::TooLarge).into());
    }
    let room = facts.free.unwrap_or(ByteSize::new(0)).get().saturating_add(old.size.get());
    if room >= source.size.get() {
        return Ok(());
    }
    let error = match facts.free {
        Some(_) => ZoneError::NoSpace,
        None => ZoneError::Failed { kind: "free-space-unknown".to_owned() },
    };
    Err(failed(error).into())
}

/// What became of the old file.
pub(super) enum Deleted {
    /// By the zone's answer; the list tells whether it was only said.
    Done,
    /// It was gone already.
    Gone,
    /// Another item is there, or it changed: nothing was deleted.
    Another,
}

/// The old file goes: only the very one the user answered about, as it was then and alone. No cancel is looked at.
pub(super) fn delete_the_old(
    run: &mut ZoneRun<'_>,
    to: &Side,
    source: &Path,
    answered: &ZoneItem,
) -> Result<Deleted, Stop> {
    let target = &answered.path;
    let there = to.files().look(target, &CancelToken::new()).map_err(|error| Stop::of(to, error))?;
    let Some(now) = there else { return Ok(Deleted::Gone) };
    if !answered_about(answered, &now) {
        return Ok(Deleted::Another);
    }
    if let Err(company) = stands_alone(&now) {
        return Err(ItemEnd::Skip(company.text(&now, to.name())).into());
    }
    let admitted = run.reach.admit_item(&to.zone, &now).map_err(|error| run.refused(target, &error))?;
    run.acted = true;
    run.trace.step(|| chose("delete-first", "zone-cannot-replace", vec![target.clone()]));
    match acted(remove_in_zone(&run.trace, &admitted)) {
        Acted::Done(()) => Ok(Deleted::Done),
        // Nobody knows what the disk did: nothing is written where it may lie.
        Acted::OnlySaid => Err(still_listed(run, to, source, target).into()),
        Acted::Refused(ZoneError::NotFound) => Ok(Deleted::Gone),
        Acted::Refused(ZoneError::Changed) => Ok(Deleted::Another),
        Acted::Refused(error) => Err(Stop::of(to, error)),
        Acted::Unknown(error) => Err(unanswered(run, to, target, &error).into()),
    }
}

/// The delete of the old file was called done and the zone shows it still: nothing is written, and as nobody knows what
/// is gone, no further one is deleted without its own question, and no later item takes that name.
pub(super) fn still_listed(run: &mut ZoneRun<'_>, to: &Side, source: &Path, target: &Path) -> ItemEnd {
    run.shut(to, target);
    run.policies.delete_first_each_time();
    let zone = TextArg::Text(to.name().to_owned());
    ItemEnd::Fail(said(REPORT_FAILED_STILL_LISTED, source).with("zone", zone))
}

/// The item ended with `end` after its old file was deleted and without its new one, so the source is the only copy.
/// The old one has its line whatever the end, which is never called skipped, as that says that nothing was touched; and
/// no further one is deleted without its own question.
pub(super) fn without_the_old_one(
    run: &mut ZoneRun<'_>,
    source: &Path,
    DeletedFirst { path, is_new_unknown, .. }: &DeletedFirst,
    end: ItemEnd,
) -> ItemEnd {
    run.policies.delete_first_each_time();
    let key = if *is_new_unknown { REPORT_DELETED_FIRST_UNKNOWN } else { REPORT_DELETED_FIRST };
    run.line(LineKind::Failed, said(key, path));
    match end {
        ItemEnd::Cancelled => run.line(LineKind::Failed, said(REPORT_FAILED_CANCELLED, source)),
        ItemEnd::Skip(text) => return ItemEnd::Fail(text),
        ItemEnd::Fail(_) | ItemEnd::Refused(_) | ItemEnd::Lost(_) | ItemEnd::Taken(_) => {}
    }
    end
}
