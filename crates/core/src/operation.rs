//! Operations as data and their port: a module describes what it wants, the engine hands it to `Operations`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::cancel::CancelToken;
use crate::destination::Destination;
use crate::location::Location;
use crate::questions::Questions;
use crate::size::ByteSize;
use crate::text::Text;
use crate::texts;

/// What a module asks for; the engine checks every item is one it listed before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Create a folder named `name` inside `parent`.
    MakeFolder {
        /// The folder to create it in.
        parent: Location,
        /// The name of the new folder.
        name: String,
    },
    /// Create an empty file named `name` inside `parent`.
    MakeFile {
        /// The folder to create it in.
        parent: Location,
        /// The name of the new file.
        name: String,
    },
    /// Copy `items` to `to`.
    Copy {
        /// What to copy.
        items: Vec<Location>,
        /// Into a folder, or one item under a new name.
        to: Destination,
        /// Which names to take, and whether to verify.
        options: CopyOptions,
    },
    /// Move `items` to `to`.
    Move {
        /// What to move.
        items: Vec<Location>,
        /// Into a folder, or one item under a new name.
        to: Destination,
        /// Which names to take, and whether to verify.
        options: CopyOptions,
    },
    /// Delete `items` the way `mode` says.
    Delete {
        /// What to delete.
        items: Vec<Location>,
        /// Trash or permanent.
        mode: DeleteMode,
    },
    /// Write `lines` (each followed by `\n`) as the file `name` in `parent`; an existing file is asked about.
    WriteText {
        /// The folder to write it in.
        parent: Location,
        /// The file's name.
        name: String,
        /// The lines, without their line ends.
        lines: Vec<String>,
    },
    /// Ask the folder's name (`name` proposed), make it in `parent` and move `items` (all in `parent`) into it.
    MoveToNewFolder {
        /// What to move.
        items: Vec<Location>,
        /// The folder the new folder is made in, the items' own.
        parent: Location,
        /// The new folder's proposed name.
        name: String,
    },
}

impl Operation {
    /// Every location the operation reads or changes (sources, then the parent or destination), for the engine's
    /// check.
    pub fn locations(&self) -> Vec<&Location> {
        match self {
            Self::MakeFolder { parent, .. } | Self::MakeFile { parent, .. } | Self::WriteText { parent, .. } => {
                vec![parent]
            }
            Self::Copy { items, to, .. } | Self::Move { items, to, .. } => {
                items.iter().chain(std::iter::once(to.folder())).collect()
            }
            Self::Delete { items, .. } => items.iter().collect(),
            Self::MoveToNewFolder { items, parent, .. } => items.iter().chain(std::iter::once(parent)).collect(),
        }
    }

    /// The places it changes: the destination; of a move, a move to a new folder and a delete, the items too.
    pub fn written(&self) -> Vec<&Location> {
        match self {
            Self::Copy { to, .. } => vec![to.folder()],
            Self::MakeFolder { .. }
            | Self::MakeFile { .. }
            | Self::Move { .. }
            | Self::Delete { .. }
            | Self::WriteText { .. }
            | Self::MoveToNewFolder { .. } => self.locations(),
        }
    }

    /// What the operation is, a rename or a copy under a new name by its destination, a delete by its mode.
    pub fn kind(&self) -> OperationKind {
        match self {
            Self::MakeFolder { .. } => OperationKind::MakeFolder,
            Self::MakeFile { .. } => OperationKind::MakeFile,
            Self::Copy { to: Destination::Into(_), .. } => OperationKind::Copy,
            Self::Copy { to: Destination::As { .. }, .. } => OperationKind::CopyAs,
            Self::Move { items, to, .. } if matches!(items.as_slice(), [item] if to.is_rename_of(item)) => {
                OperationKind::Rename
            }
            Self::Move { .. } => OperationKind::Move,
            Self::Delete { mode: DeleteMode::Trash, .. } => OperationKind::Trash,
            Self::Delete { mode: DeleteMode::Permanent, .. } => OperationKind::DeletePermanently,
            Self::WriteText { .. } => OperationKind::WriteText,
            Self::MoveToNewFolder { .. } => OperationKind::MoveToNewFolder,
        }
    }
}

/// The options of a copy or a move.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopyOptions {
    /// Read every written file back and compare.
    pub verify: bool,
}

/// What an operation or an act is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind {
    /// Make a folder.
    MakeFolder,
    /// Make an empty file.
    MakeFile,
    /// Copy.
    Copy,
    /// Move.
    Move,
    /// Rename: a move of one item under a new name in its own folder.
    Rename,
    /// Copy one item under a new name.
    CopyAs,
    /// Move to the Trash.
    Trash,
    /// Delete for good.
    DeletePermanently,
    /// Write a text file (a saved list).
    WriteText,
    /// Move the items into a new folder.
    MoveToNewFolder,
}

/// The Trash by default; a permanent delete is a separate, explicit choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum DeleteMode {
    /// Move to the Trash.
    #[default]
    Trash,
    /// Remove for good.
    Permanent,
}

/// Executes an operation item by item, checking `cancel` between items.
pub trait Operations: Send + Sync {
    /// Runs `operation`, reporting to `progress`, asking through `questions`; stops between items when `cancel` is
    /// cancelled.
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError>;
}

/// Receives the progress of a running operation.
pub trait ProgressSink {
    /// Called after each item.
    fn progress(&mut self, progress: OperationProgress);
}

impl ProgressSink for Vec<OperationProgress> {
    fn progress(&mut self, progress: OperationProgress) {
        self.push(progress);
    }
}

/// How far a running operation is; a total is `None` while it is not known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OperationProgress {
    /// What the operation is doing now.
    pub phase: Phase,
    /// Items finished so far.
    #[ts(type = "number")]
    pub items_done: u64,
    /// Items to do, when known.
    #[ts(type = "number | null")]
    pub items_total: Option<u64>,
    /// Bytes handled so far.
    pub bytes_done: ByteSize,
    /// Bytes to handle, when known.
    pub bytes_total: Option<ByteSize>,
    /// The item being handled, its display name.
    pub current: Option<String>,
    /// Filled by the engine from its clock and the bytes per second so far; `None` until a second has passed.
    #[ts(type = "number | null")]
    pub seconds_left: Option<u64>,
    /// The folder the user typed in the question, once it is answered; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub written_to: Option<PathBuf>,
}

/// What a running operation is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Walking the items and checking the destination.
    Planning,
    /// Waiting for the user's answer before the first act.
    Confirming,
    /// Acting item by item.
    Acting,
    /// Reading the written files back.
    Verifying,
}

/// What was done.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OperationReport {
    /// Items finished without a failure.
    #[ts(type = "number")]
    pub items_done: u64,
    /// Bytes handled.
    pub bytes_done: ByteSize,
    /// What became of each item that failed, was skipped, was refused by the destination, or kept its metadata in part;
    /// an item may have more than one line.
    pub lines: Vec<ReportLine>,
    /// How many of the `Failed` lines are about an item that has one already, so that the summary counts items; never
    /// sent.
    #[serde(skip)]
    #[ts(skip)]
    pub failed_again: u32,
    /// Of a copy under a new name: it is there, or may be, and something of the item is not in it; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub partly: bool,
    /// Checked and logged, nothing done: a development build outside a sandbox.
    pub dry_run: bool,
    /// The name the panel puts its cursor on after the run (a new item, a renamed one, a copy under a new name);
    /// never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub land_on: Option<OsString>,
    /// The folder actually written when the user typed another destination than the proposed one; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub written_to: Option<PathBuf>,
    /// The operation's own items finished whole (copied, moved, renamed, deleted), as their source paths; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub done: Vec<PathBuf>,
    /// The items, the operation's own or inside them, that a Keep both answer put beside the one already at their
    /// destination, under another name no report gives, as their source paths; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub kept_both: Vec<PathBuf>,
    /// The folders moved whole inside an item of a move that did not finish whole (something of it was skipped, failed
    /// or cancelled), as their source paths, the outermost alone; never sent.
    #[serde(skip)]
    #[ts(skip)]
    pub moved_inside: Vec<PathBuf>,
}

impl OperationReport {
    /// Names `source` in `kept_both`, once: a Keep both put it beside the item already at its destination.
    pub fn kept_beside(&mut self, source: &Path) {
        if !self.kept_both.iter().any(|kept| kept == source) {
            self.kept_both.push(source.to_path_buf());
        }
    }

    /// The operation's own item `source` is finished whole: counted and named in `done`, and the folders named inside
    /// it are not told apart any more.
    pub fn finished(&mut self, source: PathBuf) {
        self.forget_inside(&source);
        self.items_done += 1;
        self.done.push(source);
    }

    /// The folder `source`, inside an item of a move, was moved whole: named in `moved_inside`, until its item is
    /// `finished`.
    pub fn moved_folder(&mut self, source: &Path) {
        self.forget_inside(source);
        self.moved_inside.push(source.to_path_buf());
    }

    /// `source` stands for the folders named inside it. A run goes through its items one by one, so they are the last.
    fn forget_inside(&mut self, source: &Path) {
        while self.moved_inside.pop_if(|inside| inside.starts_with(source)).is_some() {}
    }
}

/// One line of a report: what became of one item, in the core's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReportLine {
    /// What kind of line it is.
    pub kind: LineKind,
    /// What happened, naming the item.
    pub text: Text,
}

/// What became of an item a report line is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LineKind {
    /// It failed.
    Failed,
    /// It was skipped.
    Skipped,
    /// The destination or the guard refused it.
    Refused,
    /// It was done, without some of its metadata.
    KeptPartly,
    /// A delete to the Trash removed it permanently instead, after the user confirmed the no-Trash question.
    DeletedPermanently,
    /// It was done, and the user is to look at something beside it.
    Note,
}

/// Why a run did not finish.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    /// Stopped between items; the report says what was done.
    #[error("the operation was cancelled")]
    Cancelled {
        /// What was done before it stopped; boxed, as `Failed`'s, so a `Result` of a run stays small.
        report: Box<OperationReport>,
    },
    /// No adapter can run it.
    #[error("no adapter can run the operation")]
    Unavailable,
    /// Stopped by a failure that ended the run.
    #[error("the operation failed")]
    Failed {
        /// Why it stopped.
        reason: Text,
        /// What was done before it stopped; boxed, so a `Result` of a run stays small.
        report: Box<OperationReport>,
    },
    /// Never started: a path was refused before anything was done.
    #[error("the operation was refused")]
    Refused {
        /// Why it did not start.
        reason: Text,
    },
}

/// How an operation ended, as the UI is told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum OperationOutcome {
    /// Finished; the report may still list failed items.
    Done {
        /// What was done.
        report: OperationReport,
    },
    /// Stopped by the user between items.
    Cancelled {
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// Ended by a failure.
    Failed {
        /// Why it stopped.
        reason: Text,
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// Never started: busy, not listed, unavailable.
    Refused {
        /// Why it did not start.
        reason: Text,
    },
}

impl From<Result<OperationReport, OperationError>> for OperationOutcome {
    fn from(result: Result<OperationReport, OperationError>) -> Self {
        match result {
            Ok(report) => Self::Done { report },
            Err(OperationError::Cancelled { report }) => Self::Cancelled { report: *report },
            Err(OperationError::Failed { reason, report }) => Self::Failed { reason, report: *report },
            Err(OperationError::Refused { reason }) => Self::Refused { reason },
            Err(OperationError::Unavailable) => {
                Self::Refused { reason: texts::core_text(texts::OPERATION_UNAVAILABLE) }
            }
        }
    }
}

/// Where the UI shows how an operation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum OutcomeDisplay {
    /// The status strip at the bottom of the window.
    Strip,
    /// A modal dialog with the reason and one OK button: nothing was done and there is a reason.
    Dialog,
}

impl OperationOutcome {
    /// A dialog when nothing was done and there is a reason: a refusal, a failure with no item done, or a run done
    /// with no item done and a refused or failed line. Anything else (a success, a partial success, a cancel, only
    /// skipped lines, a dry run's report) goes to the strip.
    pub fn display(&self) -> OutcomeDisplay {
        let nothing_done = |report: &OperationReport| !report.dry_run && report.items_done == 0;
        let dialog = match self {
            Self::Refused { .. } => true,
            Self::Failed { report, .. } => nothing_done(report),
            Self::Done { report } => {
                nothing_done(report)
                    && report.lines.iter().any(|line| matches!(line.kind, LineKind::Refused | LineKind::Failed))
            }
            Self::Cancelled { .. } => false,
        };
        if dialog { OutcomeDisplay::Dialog } else { OutcomeDisplay::Strip }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ZoneId;
    use crate::text::TextKey;
    use crate::{Question, Reply, Unanswered};
    use std::path::PathBuf;

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: PathBuf::from(path) }
    }

    fn report(items_done: u64) -> OperationReport {
        OperationReport { items_done, ..OperationReport::default() }
    }

    fn reason() -> Text {
        Text::new(TextKey::new("core.operation.disk-full").unwrap())
    }

    fn with_line(kind: LineKind, items_done: u64) -> OperationReport {
        OperationReport { lines: vec![ReportLine { kind, text: reason() }], ..report(items_done) }
    }

    /// A questions port that is never answered.
    struct NoQuestions;

    impl Questions for NoQuestions {
        fn ask(&self, _: Question) -> Result<Reply, Unanswered> {
            Err(Unanswered::Cancelled)
        }
    }

    /// Proves the port is object safe.
    struct Fake(Result<OperationReport, OperationError>);

    impl Operations for Fake {
        fn run(
            &self,
            _: &Operation,
            _: &CancelToken,
            progress: &mut dyn ProgressSink,
            _: &dyn Questions,
        ) -> Result<OperationReport, OperationError> {
            progress.progress(OperationProgress {
                phase: Phase::Acting,
                items_done: 1,
                items_total: Some(2),
                bytes_done: ByteSize::new(10),
                bytes_total: None,
                current: None,
                seconds_left: None,
                written_to: None,
            });
            self.0.clone()
        }
    }

    fn copy_into(items: Vec<Location>, to: &str) -> Operation {
        Operation::Copy { items, to: Destination::Into(at(to)), options: CopyOptions::default() }
    }

    fn move_into(items: Vec<Location>, to: &str) -> Operation {
        Operation::Move { items, to: Destination::Into(at(to)), options: CopyOptions::default() }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_copy_does_not_write_where_it_reads() {
            let folder = at("/to");
            for to in [Destination::Into(folder.clone()), Destination::As { folder: folder.clone(), name: "n".into() }]
            {
                let copy = Operation::Copy { items: vec![at("/a"), at("/b")], to, options: CopyOptions::default() };
                assert_eq!(copy.written(), vec![&folder]);
            }
        }

        #[test]
        fn a_report_never_sends_land_on() {
            let report = OperationReport {
                land_on: Some(OsString::from("new")),
                written_to: Some(PathBuf::from("/typed")),
                done: vec![PathBuf::from("/h/a")],
                ..OperationReport::default()
            };
            let json = serde_json::to_value(report).unwrap();
            assert_eq!(json, serde_json::json!({ "itemsDone": 0, "bytesDone": 0, "lines": [], "dryRun": false }));
        }

        #[test]
        fn an_as_destination_takes_one_item() {
            let to = Destination::As { folder: at("/h"), name: "n".into() };
            let two = Operation::Move { items: vec![at("/h/a"), at("/h/b")], to, options: CopyOptions::default() };
            assert_eq!(two.kind(), OperationKind::Move);
        }

        #[test]
        fn a_move_as_in_another_folder_is_a_move() {
            let to = Destination::As { folder: at("/other"), name: "n".into() };
            let moved = Operation::Move { items: vec![at("/h/a")], to, options: CopyOptions::default() };
            assert_eq!(moved.kind(), OperationKind::Move);
        }

        #[test]
        fn an_unavailable_operation_is_refused_with_its_text() {
            let outcome = OperationOutcome::from(Err(OperationError::Unavailable));
            let expected = Text::new(TextKey::new("core.operation.unavailable").unwrap());
            assert_eq!(outcome, OperationOutcome::Refused { reason: expected });
        }

        #[test]
        fn a_refused_run_becomes_a_refused_outcome() {
            let outcome = OperationOutcome::from(Err(OperationError::Refused { reason: reason() }));
            assert_eq!(outcome, OperationOutcome::Refused { reason: reason() });
        }

        #[test]
        fn a_cancelled_run_keeps_its_report() {
            let outcome = OperationOutcome::from(Err(OperationError::Cancelled { report: Box::new(report(3)) }));
            assert_eq!(outcome, OperationOutcome::Cancelled { report: report(3) });
        }

        #[test]
        fn a_partial_success_goes_to_the_strip() {
            let done = OperationOutcome::Done { report: with_line(LineKind::Failed, 2) };
            assert_eq!(done.display(), OutcomeDisplay::Strip);
            let failed = OperationOutcome::Failed { reason: reason(), report: report(1) };
            assert_eq!(failed.display(), OutcomeDisplay::Strip);
        }

        #[test]
        fn a_cancelled_run_goes_to_the_strip_even_with_nothing_done() {
            let cancelled = OperationOutcome::Cancelled { report: with_line(LineKind::Refused, 0) };
            assert_eq!(cancelled.display(), OutcomeDisplay::Strip);
        }

        #[test]
        fn a_run_with_only_skipped_lines_goes_to_the_strip() {
            let done = OperationOutcome::Done { report: with_line(LineKind::Skipped, 0) };
            assert_eq!(done.display(), OutcomeDisplay::Strip);
        }

        #[test]
        fn a_success_goes_to_the_strip() {
            assert_eq!(OperationOutcome::Done { report: report(3) }.display(), OutcomeDisplay::Strip);
            let partly = OperationOutcome::Done { report: with_line(LineKind::KeptPartly, 1) };
            assert_eq!(partly.display(), OutcomeDisplay::Strip);
        }

        #[test]
        fn a_dry_run_goes_to_the_strip() {
            let noted = OperationOutcome::Done { report: with_line(LineKind::Note, 1) };
            assert_eq!(noted.display(), OutcomeDisplay::Strip);

            let dry = OperationReport { dry_run: true, ..with_line(LineKind::Refused, 0) };
            assert_eq!(OperationOutcome::Done { report: dry.clone() }.display(), OutcomeDisplay::Strip);
            assert_eq!(OperationOutcome::Failed { reason: reason(), report: dry }.display(), OutcomeDisplay::Strip);
        }

        #[test]
        fn a_failed_run_keeps_its_reason_and_report() {
            let error = OperationError::Failed { reason: reason(), report: Box::new(report(2)) };
            assert_eq!(
                OperationOutcome::from(Err(error)),
                OperationOutcome::Failed { reason: reason(), report: report(2) }
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_delete_mode_serializes_kebab_case() {
            assert_eq!(serde_json::to_string(&DeleteMode::Trash).unwrap(), "\"trash\"");
            assert_eq!(serde_json::to_string(&DeleteMode::Permanent).unwrap(), "\"permanent\"");
        }

        /// The places each variant writes, its items `/from/a` and its folder `/to`. No wildcard: a new variant does not
        /// compile until it says what it writes.
        fn written_by(operation: &Operation) -> Vec<Location> {
            let (item, folder) = (at("/from/a"), at("/to"));
            match operation {
                Operation::MakeFolder { .. }
                | Operation::MakeFile { .. }
                | Operation::WriteText { .. }
                | Operation::Copy { .. } => vec![folder],
                Operation::Move { .. } | Operation::MoveToNewFolder { .. } => vec![item, folder],
                Operation::Delete { .. } => vec![item],
            }
        }

        #[test]
        fn a_move_and_a_delete_write_where_their_items_are() {
            let (items, folder, name) = (vec![at("/from/a")], at("/to"), "n".to_owned());
            let renamed = Destination::As { folder: folder.clone(), name: "n".into() };
            let operations = [
                move_into(items.clone(), "/to"),
                Operation::Move { items: items.clone(), to: renamed, options: CopyOptions::default() },
                Operation::MoveToNewFolder { items: items.clone(), parent: folder.clone(), name: name.clone() },
                Operation::Delete { items: items.clone(), mode: DeleteMode::Trash },
                Operation::Delete { items: items.clone(), mode: DeleteMode::Permanent },
                copy_into(items, "/to"),
                Operation::MakeFolder { parent: folder.clone(), name: name.clone() },
                Operation::MakeFile { parent: folder.clone(), name: name.clone() },
                Operation::WriteText { parent: folder, name, lines: Vec::new() },
            ];
            for operation in operations {
                let written: Vec<Location> = operation.written().into_iter().cloned().collect();
                assert_eq!(written, written_by(&operation), "{operation:?}");
            }
        }

        #[test]
        fn a_copy_lists_its_sources_then_the_destinations_folder() {
            let copy = copy_into(vec![at("/a"), at("/b")], "/to");
            assert_eq!(copy.locations(), vec![&at("/a"), &at("/b"), &at("/to")]);
        }

        #[test]
        fn a_move_lists_its_sources_then_the_destinations_folder() {
            let relocate = Operation::Move {
                items: vec![at("/a"), at("/b")],
                to: Destination::Into(at("/to")),
                options: CopyOptions::default(),
            };
            assert_eq!(relocate.locations(), vec![&at("/a"), &at("/b"), &at("/to")]);
        }

        #[test]
        fn make_file_lists_its_parent() {
            let make = Operation::MakeFile { parent: at("/p"), name: "x".to_owned() };
            assert_eq!(make.locations(), vec![&at("/p")]);
        }

        #[test]
        fn write_text_is_its_own_kind_and_reads_its_parent() {
            let write = Operation::WriteText {
                parent: at("/p"),
                name: "selection.txt".to_owned(),
                lines: vec!["a".to_owned()],
            };
            assert_eq!(write.kind(), OperationKind::WriteText);
            assert_eq!(write.locations(), vec![&at("/p")]);
            assert_eq!(serde_json::to_string(&OperationKind::WriteText).unwrap(), "\"write-text\"");
        }

        #[test]
        fn a_move_to_a_new_folder_is_its_own_kind_and_names_its_locations() {
            let move_to_new = Operation::MoveToNewFolder {
                items: vec![at("/p/a"), at("/p/b")],
                parent: at("/p"),
                name: "New folder".to_owned(),
            };
            assert_eq!(move_to_new.kind(), OperationKind::MoveToNewFolder);
            assert_eq!(move_to_new.locations(), vec![&at("/p/a"), &at("/p/b"), &at("/p")]);
            assert_eq!(serde_json::to_string(&OperationKind::MoveToNewFolder).unwrap(), "\"move-to-new-folder\"");
        }

        #[test]
        fn kind_names_rename_and_copy_as() {
            let to = Destination::As { folder: at("/h"), name: "n".into() };
            let rename = Operation::Move { items: vec![at("/h/a")], to: to.clone(), options: CopyOptions::default() };
            let copy_as = Operation::Copy { items: vec![at("/h/a")], to, options: CopyOptions::default() };
            assert_eq!(rename.kind(), OperationKind::Rename);
            assert_eq!(copy_as.kind(), OperationKind::CopyAs);
        }

        #[test]
        fn kind_names_every_shape() {
            let kind = |operation: Operation| operation.kind();
            let delete = |mode| Operation::Delete { items: vec![at("/h/a")], mode };
            assert_eq!(kind(Operation::MakeFolder { parent: at("/h"), name: "n".into() }), OperationKind::MakeFolder);
            assert_eq!(kind(Operation::MakeFile { parent: at("/h"), name: "n".into() }), OperationKind::MakeFile);
            assert_eq!(kind(copy_into(vec![at("/h/a")], "/d")), OperationKind::Copy);
            assert_eq!(kind(move_into(vec![at("/h/a")], "/d")), OperationKind::Move);
            assert_eq!(kind(delete(DeleteMode::Trash)), OperationKind::Trash);
            assert_eq!(kind(delete(DeleteMode::Permanent)), OperationKind::DeletePermanently);
            let to = Destination::As { folder: at("/h"), name: "n".into() };
            let options = CopyOptions::default();
            assert_eq!(
                kind(Operation::Move { items: vec![at("/h/a")], to: to.clone(), options: options.clone() }),
                OperationKind::Rename
            );
            assert_eq!(kind(Operation::Copy { items: vec![at("/h/a")], to, options }), OperationKind::CopyAs);
        }

        #[test]
        fn an_operation_kind_serializes_kebab_case() {
            assert_eq!(serde_json::to_string(&OperationKind::CopyAs).unwrap(), "\"copy-as\"");
            assert_eq!(serde_json::to_string(&OperationKind::DeletePermanently).unwrap(), "\"delete-permanently\"");
        }

        #[test]
        fn making_a_folder_lists_its_parent() {
            let make = Operation::MakeFolder { parent: at("/p"), name: "x".to_owned() };
            assert_eq!(make.locations(), vec![&at("/p")]);
        }

        #[test]
        fn a_delete_lists_its_items() {
            let delete = Operation::Delete { items: vec![at("/a")], mode: DeleteMode::Trash };
            assert_eq!(delete.locations(), vec![&at("/a")]);
        }

        #[test]
        fn delete_defaults_to_the_trash() {
            assert_eq!(DeleteMode::default(), DeleteMode::Trash);
        }

        #[test]
        fn a_finished_run_is_done() {
            assert_eq!(OperationOutcome::from(Ok(report(4))), OperationOutcome::Done { report: report(4) });
        }

        #[test]
        fn a_refusal_is_a_dialog() {
            assert_eq!(OperationOutcome::Refused { reason: reason() }.display(), OutcomeDisplay::Dialog);
        }

        #[test]
        fn a_failure_with_nothing_done_is_a_dialog() {
            let failed = OperationOutcome::Failed { reason: reason(), report: report(0) };
            assert_eq!(failed.display(), OutcomeDisplay::Dialog);
        }

        #[test]
        fn a_run_done_with_nothing_done_and_a_refused_or_failed_line_is_a_dialog() {
            let refused = OperationOutcome::Done { report: with_line(LineKind::Refused, 0) };
            assert_eq!(refused.display(), OutcomeDisplay::Dialog);
            let failed = OperationOutcome::Done { report: with_line(LineKind::Failed, 0) };
            assert_eq!(failed.display(), OutcomeDisplay::Dialog);
        }

        #[test]
        fn an_outcome_display_serializes_kebab_case() {
            assert_eq!(serde_json::to_string(&OutcomeDisplay::Strip).unwrap(), "\"strip\"");
            assert_eq!(serde_json::to_string(&OutcomeDisplay::Dialog).unwrap(), "\"dialog\"");
        }

        #[test]
        fn outcome_serializes_tagged_kebab() {
            let line = ReportLine { kind: LineKind::KeptPartly, text: reason() };
            let done = OperationReport { lines: vec![line], bytes_done: ByteSize::new(7), ..report(4) };
            let json = serde_json::to_value(OperationOutcome::Done { report: done }).unwrap();
            assert_eq!(
                json,
                serde_json::json!({ "kind": "done", "report": {
                    "itemsDone": 4,
                    "bytesDone": 7,
                    "lines": [{ "kind": "kept-partly", "text": { "key": "core.operation.disk-full", "args": {} } }],
                    "dryRun": false,
                } })
            );
            let refused = serde_json::to_value(OperationOutcome::Refused { reason: reason() }).unwrap();
            assert_eq!(refused["kind"], "refused");
        }

        #[test]
        fn a_report_serializes_dry_run_as_camel_case() {
            let line = ReportLine { kind: LineKind::Refused, text: reason() };
            let report = OperationReport { lines: vec![line], dry_run: true, ..OperationReport::default() };
            let json = serde_json::to_value(report).unwrap();
            assert_eq!(json["dryRun"], true);
            assert_eq!(json["bytesDone"], 0);
            assert_eq!(json["lines"][0]["kind"], "refused");
        }

        #[test]
        fn a_progress_serializes_its_phase_kebab_case() {
            let progress = OperationProgress {
                phase: Phase::Verifying,
                items_done: 1,
                items_total: None,
                bytes_done: ByteSize::new(3),
                bytes_total: Some(ByteSize::new(9)),
                current: Some("a.txt".to_owned()),
                seconds_left: Some(4),
                written_to: None,
            };
            let json = serde_json::to_value(progress).unwrap();
            assert_eq!(
                json,
                serde_json::json!({
                    "phase": "verifying",
                    "itemsDone": 1,
                    "itemsTotal": null,
                    "bytesDone": 3,
                    "bytesTotal": 9,
                    "current": "a.txt",
                    "secondsLeft": 4,
                })
            );
            assert_eq!(serde_json::to_string(&Phase::Planning).unwrap(), "\"planning\"");
        }

        #[test]
        fn a_typed_folder_is_never_sent() {
            let progress = OperationProgress {
                phase: Phase::Acting,
                items_done: 0,
                items_total: Some(1),
                bytes_done: ByteSize::new(0),
                bytes_total: None,
                current: None,
                seconds_left: None,
                written_to: Some(PathBuf::from("/Volumes/CARD/typed")),
            };
            let json = serde_json::to_value(progress).unwrap();
            assert_eq!(json.get("writtenTo"), None);
            assert!(!json.to_string().contains("typed"));
        }

        #[test]
        fn a_vec_sink_records_progress_in_order() {
            let fake: Box<dyn Operations> = Box::new(Fake(Ok(report(1))));
            let mut sink: Vec<OperationProgress> = Vec::new();
            let operation = Operation::MakeFolder { parent: at("/p"), name: "x".to_owned() };
            fake.run(&operation, &CancelToken::new(), &mut sink, &NoQuestions).unwrap();
            fake.run(&operation, &CancelToken::new(), &mut sink, &NoQuestions).unwrap();
            assert_eq!(sink.len(), 2);
            assert_eq!(sink[0].items_done, 1);
        }
    }
}
