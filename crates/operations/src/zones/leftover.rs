//! Step L where an answer proves nothing: what a file that did not get its name left on the zone goes, or is named.
//! Only what the write itself handed back is ever removed, and it is tried once.

use std::path::Path;

use commander_core::{
    CancelToken, Leftover, LineKind, NOT_AS_SENT, PUT_ELSEWHERE, REPORT_LEFT_UNFINISHED, REPORT_ONE_OF_TWO, TextArg,
    ZoneError, ZoneItem,
};

use super::replace::{Acted, acted};
use super::run::{ItemEnd, ZoneRun, said};
use super::side::Side;
use crate::deletion::remove_in_zone;

/// What came of a clean-up.
pub(super) struct Cleaned {
    /// Something may lie there still, and it was said.
    pub(super) stays: bool,
    /// `Some` ends the run: the zone is lost.
    pub(super) end: Option<ItemEnd>,
}

/// What a folder may have left that the zone did not make, or not as it was asked: no error hands it back, so it is
/// named and never removed.
pub(super) fn left_of_a_folder(error: &ZoneError) -> Leftover {
    match error {
        ZoneError::OnlySaid => Leftover::Unknown,
        // The zone hands no folder back, but it was announced.
        ZoneError::Failed { kind } if [PUT_ELSEWHERE, NOT_AS_SENT].contains(&kind.as_str()) => Leftover::Unknown,
        _ => Leftover::Nothing,
    }
}

/// As `cleaned_up`, where what stays is in nobody's way.
pub(super) fn clean_up(
    run: &mut ZoneRun<'_>,
    side: &Side,
    source: &ZoneItem,
    left: &Leftover,
    at: &Path,
) -> Option<ItemEnd> {
    cleaned_up(run, side, source, left, at).end
}

/// Removes what is `left` of the copy of `source`, which was written at `at`, whatever was pressed, or says where it
/// may be: nothing takes that name any more.
pub(super) fn cleaned_up(run: &mut ZoneRun<'_>, side: &Side, source: &ZoneItem, left: &Leftover, at: &Path) -> Cleaned {
    const GONE: Cleaned = Cleaned { stays: false, end: None };
    let item = match left {
        Leftover::Nothing => return GONE,
        // A name is no proof: never looked for.
        Leftover::Unknown => {
            run.shut(side, at);
            may_be_left(run, side, source, at);
            return Cleaned { stays: true, end: None };
        }
        Leftover::Item(item) => item,
    };
    // That it is still itself, and ours alone, the zone checks inside the act.
    let removed =
        run.reach.admit_item(&side.zone, item).ok().map(|admitted| acted(remove_in_zone(&run.trace, &admitted)));
    let end = match removed {
        // A removal that is called done proves nothing either.
        Some(Acted::Done(())) => match side.files().look(&item.path, &CancelToken::new()) {
            // By its id: another program's file at that path by now is no part of ours.
            Ok(now) if now.as_ref().is_none_or(|now| now.id != item.id) => return GONE,
            Ok(_) => None,
            Err(error) => ItemEnd::of_run(&error),
        },
        Some(Acted::Refused(ZoneError::NotFound)) => return GONE,
        Some(Acted::Unknown(error)) => ItemEnd::of_run(&error),
        Some(Acted::Refused(_) | Acted::OnlySaid) | None => None,
    };
    run.shut(side, &item.path);
    may_be_left(run, side, source, &item.path);
    Cleaned { stays: true, end }
}

/// The line of the item `path`, whose rename was not answered or not proved: it is at one of `places`, and nobody knows
/// at which.
pub(super) fn may_be_at(run: &mut ZoneRun<'_>, side: &Side, path: &Path, (one, other): (&Path, &Path)) {
    let at = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
    let text = said(REPORT_ONE_OF_TWO, path)
        .with("zone", TextArg::Text(side.name().to_owned()))
        .with("one", at(one))
        .with("other", at(other));
    run.line(LineKind::Failed, text);
}

/// The line that names where a part of the copy of `source` may be.
pub(super) fn may_be_left(run: &mut ZoneRun<'_>, side: &Side, source: &ZoneItem, at: &Path) {
    let text = said(REPORT_LEFT_UNFINISHED, &source.path)
        .with("zone", TextArg::Text(side.name().to_owned()))
        .with("left", TextArg::Path(at.to_string_lossy().into_owned()));
    run.line(LineKind::Failed, text);
}
