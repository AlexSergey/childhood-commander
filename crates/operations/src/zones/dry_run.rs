//! The dry run of an operation that touches a zone off the disk: each act checked, none made. Such a zone is asked
//! nothing, not even its files; the Mac's paths are checked on the disk, as the disk's own dry run checks them.

use std::path::Path;

use commander_core::{LineKind, Operation, OperationKind, OperationReport, ReportLine, ZonePlace};

use crate::zone_reach::ZoneReachError;
use crate::{ActRecord, Check, DryRun, DryRunRecord, Role, WouldBe, ZoneReach, would_be_acts};

/// Checks every act of `operation`, whose items are in `from` and land in `to`, and logs them as one record.
pub(crate) fn run(
    dry_run: &DryRun,
    reach: &ZoneReach,
    operation: &Operation,
    (from, to): (Option<ZonePlace>, Option<ZonePlace>),
) -> OperationReport {
    let seq = dry_run.next_seq();
    let mut lines = Vec::new();
    let mut acts = Vec::new();
    for act in would_be_acts(operation) {
        let (check, reason) = match checked(reach, &act, from.as_ref(), to.as_ref()) {
            Ok(()) => (Check::Ok, None),
            Err(error) => {
                lines.push(ReportLine { kind: LineKind::Refused, text: error.text() });
                (Check::Refused, Some(error.code().to_owned()))
            }
        };
        acts.push(ActRecord {
            act: act.act,
            from: written(act.from.as_deref(), from.as_ref()),
            to: written(act.to.as_deref(), to.as_ref()),
            check,
            reason,
        });
    }
    dry_run.record(&DryRunRecord { seq, operation: operation.kind(), acts });
    OperationReport { lines, dry_run: true, ..OperationReport::default() }
}

/// The item an act takes, then the path it makes; the first refusal is returned. What goes into a folder the run is
/// still to make is checked by that folder. An item without a name of its own is refused as an item already.
fn checked(
    reach: &ZoneReach,
    act: &WouldBe,
    from: Option<&ZonePlace>,
    to: Option<&ZonePlace>,
) -> Result<(), ZoneReachError> {
    if let Some((path, place)) = act.from.as_deref().zip(from) {
        reach.check(place, path, Role::Existing)?;
    }
    let into_a_new_one = act.act == OperationKind::MoveToNewFolder && act.from.is_some();
    let made = act.to.as_deref().and_then(|to| if into_a_new_one { to.parent() } else { Some(to) });
    made.zip(to).map_or(Ok(()), |(path, place)| reach.check(place, path, Role::New))
}

/// A path as the log has it: of a zone off the disk after the zone's name.
fn written(path: Option<&Path>, place: Option<&ZonePlace>) -> Option<String> {
    let (path, place) = (path?.to_string_lossy(), place?);
    Some(if place.kind.is_on_disk() { path.into_owned() } else { format!("{}:{path}", place.name) })
}
