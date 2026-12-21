//! One run between two zones: what its steps share, why an item is not done, and how the run ends.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CancelToken, CoreKey, ItemId, LineKind, OPERATION_STOPPED, OPERATION_ZONE_GONE, OperationError,
    OperationProgress, OperationReport, Phase, ProgressSink, Question, Questions, Reply, ReportLine, RunPolicies,
    RunTrace, SourceError, Text, TextArg, ZoneError, core_text,
};

use super::shut::Shut;
use crate::ZoneReach;
use crate::zone_reach::ZoneReachError;

/// One run's context, as the disk's `Run`, over two sides.
pub(crate) struct ZoneRun<'a> {
    /// This run's number, taken at its start.
    pub(super) number: u64,
    pub(super) reach: &'a ZoneReach,
    pub(super) cancel: &'a CancelToken,
    pub(super) progress: &'a mut dyn ProgressSink,
    pub(super) questions: &'a dyn Questions,
    pub(super) report: OperationReport,
    pub(super) policies: RunPolicies,
    pub(super) items_total: Option<u64>,
    pub(super) bytes_total: Option<ByteSize>,
    /// The old file that was deleted for the item at hand, whose new one is not there yet.
    pub(super) deleted_first: Option<DeletedFirst>,
    /// An act was made: from here a refusal of the reach ends the run failed.
    pub(super) acted: bool,
    /// The names nothing may take any more.
    pub(super) shut: Shut,
    /// The item at hand has a `Failed` line.
    pub(super) has_failed: bool,
    /// The run's debug journal: off, it builds no step.
    pub(super) trace: RunTrace,
}

/// An old file that had to go before its new one was written: from its delete on the source is the only copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeletedFirst {
    /// Where it was.
    pub(super) path: PathBuf,
    pub(super) id: ItemId,
    /// Nobody said whether the new one is whole in its place.
    pub(super) is_new_unknown: bool,
}

/// Why one item was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ItemEnd {
    /// Left out, with the report's `Skipped` words.
    Skip(Text),
    /// Failed, with the report's `Failed` words.
    Fail(Text),
    /// The token was set, or a question was cancelled: the run ends `Cancelled`.
    Cancelled,
    /// The reach refused a path.
    Refused(Text),
    /// A zone stopped answering or is gone: the run ends `Failed` with these words.
    Lost(Text),
    /// The name that the user typed for a copy is another item's, with the words under its field: nothing has it, and
    /// it is asked again (`copy_as.rs`).
    Taken(Text),
}

impl ItemEnd {
    /// The end of the run after an act that `error` did not answer.
    pub(crate) fn lost(error: &ZoneError) -> ItemEnd {
        ItemEnd::of_run(error).unwrap_or_else(|| ItemEnd::Lost(core_text(OPERATION_ZONE_GONE)))
    }

    /// The item's end for `error`, with `text`, where no other try helps: a name of the marks of another item leaves it
    /// out, anything else fails it.
    pub(crate) fn left_for(error: &ZoneError, text: Text) -> ItemEnd {
        if ItemEnd::is_left_out(error) { ItemEnd::Skip(text) } else { ItemEnd::Fail(text) }
    }

    /// `error` leaves the item out rather than failing it: its name would be that of the marks of another item.
    pub(crate) fn is_left_out(error: &ZoneError) -> bool {
        matches!(error, ZoneError::SidecarOf { .. })
    }

    /// The end of the whole run that `error` means, whatever item it came for; `None` when it is about the item alone.
    pub(crate) fn of_run(error: &ZoneError) -> Option<ItemEnd> {
        let source = match error {
            ZoneError::Cancelled => return Some(ItemEnd::Cancelled),
            ZoneError::Gone => return Some(ItemEnd::Lost(core_text(OPERATION_ZONE_GONE))),
            ZoneError::Unconfirmed => SourceError::Silent,
            ZoneError::Silent | ZoneError::Busy | ZoneError::Locked => error.source(),
            ZoneError::NotFound
            | ZoneError::Changed
            | ZoneError::Exists
            | ZoneError::NotEmpty
            | ZoneError::NoSpace
            | ZoneError::TooLarge
            | ZoneError::PermissionDenied
            | ZoneError::Unsupported
            | ZoneError::OnlySaid
            | ZoneError::LeftEmpty { .. }
            | ZoneError::LeftAside { .. }
            | ZoneError::SidecarOf { .. }
            | ZoneError::BesideSidecar { .. }
            | ZoneError::Failed { .. } => return None,
        };
        Some(ItemEnd::Lost(Text::new(source.text())))
    }
}

impl ZoneRun<'_> {
    /// Tells the progress so far in `phase`, handling `current`; the engine fills the time left.
    pub(crate) fn tell(&mut self, phase: Phase, current: Option<&OsStr>) {
        self.progress.progress(OperationProgress {
            phase,
            items_done: self.report.items_done,
            items_total: self.items_total,
            bytes_done: self.report.bytes_done,
            bytes_total: self.bytes_total,
            current: current.map(|name| name.to_string_lossy().into_owned()),
            seconds_left: None,
            written_to: self.report.written_to.clone(),
        });
    }

    pub(crate) fn stop_if_cancelled(&self) -> Result<(), ItemEnd> {
        if self.cancel.is_cancelled() { Err(ItemEnd::Cancelled) } else { Ok(()) }
    }

    /// The user's reply; no answer cancels the run.
    pub(crate) fn ask(&self, question: Question) -> Result<Reply, ItemEnd> {
        self.questions.ask(question).map_err(|_| ItemEnd::Cancelled)
    }

    /// The lines from here on are about another item. A run of one item never says it.
    pub(crate) fn next_item(&mut self) {
        self.has_failed = false;
        self.trace.next_item();
    }

    /// Adds a line about the item at hand to the report.
    pub(crate) fn line(&mut self, kind: LineKind, text: Text) {
        if kind == LineKind::Failed {
            self.report.failed_again += u32::from(self.has_failed);
            self.has_failed = true;
        }
        self.report.lines.push(ReportLine { kind, text });
    }

    /// The reach refused `path`. Its own words say that nothing was done, so after the first act there are others.
    pub(crate) fn refused(&self, path: &Path, error: &ZoneReachError) -> ItemEnd {
        ItemEnd::Refused(if self.acted {
            core_text(OPERATION_STOPPED).with("path", TextArg::Path(path.to_string_lossy().into_owned()))
        } else {
            error.text()
        })
    }

    /// How the run ends for `end`, with the report so far: `Refused`, which carries none, only before the first act.
    pub(crate) fn ended(&self, end: ItemEnd) -> OperationError {
        let report = self.report.clone();
        match end {
            ItemEnd::Cancelled => OperationError::Cancelled { report: Box::new(report) },
            ItemEnd::Refused(reason) if !self.acted => OperationError::Refused { reason },
            ItemEnd::Refused(reason)
            | ItemEnd::Lost(reason)
            | ItemEnd::Skip(reason)
            | ItemEnd::Fail(reason)
            | ItemEnd::Taken(reason) => OperationError::Failed { reason, report: Box::new(report) },
        }
    }
}

/// The last component's name, `to_string_lossy`; the path itself when it has none.
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// `key` with the entry's name as `name`.
pub(crate) fn said(key: CoreKey, path: &Path) -> Text {
    core_text(key).with("name", TextArg::Text(name_of(path)))
}

#[cfg(test)]
pub(super) mod tests;
