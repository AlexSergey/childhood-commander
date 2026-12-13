//! A saved list on a zone off the disk: one file of `place.rs`, whose source is a text in memory. There is no source to
//! look at again, and no copy of it but this one, so what was written is read back whole before it takes its name. Where
//! nothing can be renamed it never replaces a file: the old one would have to go first.

use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, ConflictAnswer, EntryKind, LineKind, Location, OPERATION_REFUSED_NOT_A_FILE, OperationError,
    OperationReport, Phase, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_LIST_NOT_SURE, Text, TextArg,
    ZoneItem, core_text,
};

use super::bytes::Bytes;
use super::check::hashed;
use super::conflict::resolve_without;
use super::copy::{Acting, Incoming, Moved, Stop, TAKEN_ATTEMPTS, look, until_done};
use super::direct::{Tried, never_again, write_directly};
use super::place::{Place, Placed, Way, midway, name_or_clean, place_of, write_hidden};
use super::plan::{PlanRefusal, destination, folder_again};
use super::run::{ItemEnd, ZoneRun, said};
use super::side::Side;

/// The answers that would take the old file away before the new one is written.
const NEVER_DIRECTLY: [ConflictAnswer; 4] = [
    ConflictAnswer::Replace,
    ConflictAnswer::ReplaceIfOlder,
    ConflictAnswer::ReplaceIfSizeDiffers,
    ConflictAnswer::RenameExisting,
];

/// Writes `lines`, each followed by `\n`, as the file `name` in `parent`, an existing file asked about first; lands on
/// the written name.
pub(crate) fn run(
    run: &mut ZoneRun<'_>,
    side: &Side,
    parent: &Location,
    name: &str,
    lines: &[String],
) -> Result<OperationReport, OperationError> {
    run.reach.may_change(&side.zone).map_err(|error| OperationError::Refused { reason: error.text() })?;
    let text = lines.iter().flat_map(|line| [line.as_str(), "\n"]).collect::<String>();
    let end = match saved(run, side, &parent.path, name, text.as_bytes()) {
        Ok((landed, end)) => {
            run.report.items_done = 1;
            run.report.land_on = landed.file_name().map(ToOwned::to_owned);
            end
        }
        Err(ItemEnd::Skip(text)) => {
            run.line(LineKind::Skipped, text);
            None
        }
        Err(end) => Some(end),
    };
    let end = end.map(|end| in_the_words_of_a_list(run, side, name, end));
    end.map_or_else(|| Ok(run.report.clone()), |end| Err(run.ended(end)))
}

/// The file of the text, and where it is; with an end, the run ends after it.
fn saved(
    run: &mut ZoneRun<'_>,
    side: &Side,
    parent: &Path,
    name: &str,
    text: &[u8],
) -> Result<(PathBuf, Option<ItemEnd>), ItemEnd> {
    run.tell(Phase::Planning, None);
    let (folder, facts) = destination(run, name.as_ref(), side, parent).map_err(PlanRefusal::into_end)?;
    facts.limits.check_name(name).map_err(|problem| ItemEnd::Refused(problem.text(name)))?;
    // The text as an item, for the questions and the lines.
    let list = ZoneItem {
        path: folder.path.join(name),
        kind: EntryKind::File,
        size: ByteSize::new(u64::try_from(text.len()).unwrap_or(u64::MAX)),
        modified: None,
        ..folder
    };
    let mut acting = Acting::new(side, side, &facts, false);
    let item = Incoming { source: &list, target: list.path.clone(), more: false };
    let placed = until_done(run, &item, |run, aside| {
        let done = if acting.is_direct() {
            written_directly(run, &mut acting, &item, text)
        } else {
            written(run, &mut acting, &item, text, aside)
        };
        // As the disk's: a list has no question whether to try again.
        done.map_err(|stop| never_again(&list, stop))
    })?;
    Ok((placed.item.path, placed.end))
}

/// Under a hidden name first, then by the renames or the swap of every file.
fn written(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    text: &[u8],
    aside: &mut Vec<Moved>,
) -> Result<Placed, Stop> {
    let place = place_for(run, acting, item, &[])?;
    let written = write_hidden(run, acting, item.source, bytes(text), &place.target)?;
    let checked = read_back(run, acting, &written.item, text);
    name_or_clean(run, acting, item, written, place, checked, aside)
}

/// Under the real name at once, which has to be free.
fn written_directly(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    text: &[u8],
) -> Result<Placed, Stop> {
    for _ in 0..TAKEN_ATTEMPTS {
        let Place { target, way: Way::Free } = place_for(run, acting, item, &NEVER_DIRECTLY)? else { break };
        let whole =
            |run: &mut ZoneRun<'_>, acting: &Acting<'_>, written: &ZoneItem| read_back(run, acting, written, text);
        if let Tried::Done(placed) = write_directly(run, acting, item.source, &target, bytes(text), whole)? {
            return Ok(*placed);
        }
    }
    Err(ItemEnd::Fail(said(REPORT_FAILED_EXISTS, &item.source.path)).into())
}

/// Where the list goes. A file at its name is asked about, the answers of `without` not offered; anything else there
/// refuses the run.
fn place_for(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    without: &[ConflictAnswer],
) -> Result<Place, Stop> {
    let target = &item.target;
    let place = match look(run, acting.to, target)? {
        None => Place { target: target.clone(), way: Way::Free },
        Some(there) if there.kind != EntryKind::File || acting.to.is_special(&there) => {
            return Err(ItemEnd::Refused(said(OPERATION_REFUSED_NOT_A_FILE, target)).into());
        }
        Some(there) => {
            run.tell(Phase::Confirming, None);
            let resolution = resolve_without(run, acting, item, target, &there, without, run.cancel)?;
            folder_again(run, acting.to, target.parent().unwrap_or(target))?;
            place_of(resolution, &there, target, item.source)?
        }
    };
    run.stop_if_cancelled()?;
    run.tell(Phase::Acting, place.target.file_name());
    Ok(place)
}

fn bytes(text: &[u8]) -> Bytes<'_> {
    Bytes::of(Box::new(text))
}

/// `written` holds the text, to its last byte. The last moment a cancel is looked at.
fn read_back(run: &ZoneRun<'_>, acting: &Acting<'_>, written: &ZoneItem, text: &[u8]) -> Result<(), Stop> {
    let to = acting.to;
    let read = to.files().open(written, run.cancel).and_then(|reader| hashed(reader, run.cancel));
    if read.map_err(|error| midway(to, error, written))? != blake3::hash(text) {
        return Err(ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &written.path)).into());
    }
    Ok(run.stop_if_cancelled()?)
}

/// `end`, and the lines so far, for the list `name`: that it "changed while it was copied" is said of a copy, and a list
/// has no source.
fn in_the_words_of_a_list(run: &mut ZoneRun<'_>, side: &Side, name: &str, end: ItemEnd) -> ItemEnd {
    let zone = side.name();
    let of_a_list = |text: Text| {
        if text.key().as_str() != REPORT_FAILED_CHANGED.as_str() {
            return text;
        }
        let text = |value: &str| TextArg::Text(value.to_owned());
        core_text(REPORT_FAILED_LIST_NOT_SURE).with("name", text(name)).with("zone", text(zone))
    };
    for line in &mut run.report.lines {
        line.text = of_a_list(line.text.clone());
    }
    match end {
        ItemEnd::Fail(text) => ItemEnd::Fail(of_a_list(text)),
        end => end,
    }
}
