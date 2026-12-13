//! An operation in the core's words: its title while it runs and the one sentence that sums up how it ended.

use crate::operation::{LineKind, Operation, OperationKind, OperationOutcome};
use crate::text::{Text, TextArg, TextKey};

/// Every kind of operation, in the catalog's order.
const KINDS: [OperationKind; 10] = [
    OperationKind::MakeFolder,
    OperationKind::MakeFile,
    OperationKind::Copy,
    OperationKind::Move,
    OperationKind::Rename,
    OperationKind::CopyAs,
    OperationKind::Trash,
    OperationKind::DeletePermanently,
    OperationKind::WriteText,
    OperationKind::MoveToNewFolder,
];

/// Every way an operation ends, as its summary's key names it.
const ENDS: [&str; 4] = ["done", "cancelled", "failed", "refused"];

/// The kind as a key segment.
fn segment(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::MakeFolder => "make-folder",
        OperationKind::MakeFile => "make-file",
        OperationKind::Copy => "copy",
        OperationKind::Move => "move",
        OperationKind::Rename => "rename",
        OperationKind::CopyAs => "copy-as",
        OperationKind::Trash => "trash",
        OperationKind::DeletePermanently => "delete-permanently",
        OperationKind::WriteText => "write-text",
        OperationKind::MoveToNewFolder => "move-to-new-folder",
    }
}

fn title_key(kind: OperationKind) -> String {
    format!("core.operation.title.{}", segment(kind))
}

fn outcome_key(kind: OperationKind, end: &str) -> String {
    format!("core.outcome.{}.{end}", segment(kind))
}

/// The summaries of a delete to the Trash that deleted items permanently after the no-Trash question: some moved to the
/// Trash and some deleted permanently, or every item deleted permanently.
const TRASH_WITH_PERMANENT: &str = "core.outcome.trash.done-with-permanent";
const TRASH_ALL_PERMANENT: &str = "core.outcome.trash.deleted-permanently";

/// The summary of a rename that ended without renaming anything: its own name, or an item that changed and was skipped.
const RENAME_NOTHING: &str = "core.outcome.rename.done-nothing";

/// The summaries of a copy under a new name that ended with nothing at that name, and with something of it missing there.
const COPY_AS_NOTHING: &str = "core.outcome.copy-as.done-nothing";
const COPY_AS_PARTLY: &str = "core.outcome.copy-as.done-partly";

/// Every title and summary key, for the core's catalog.
pub(crate) fn report_keys() -> Vec<String> {
    let titles = KINDS.iter().map(|kind| title_key(*kind));
    let outcomes = KINDS.iter().flat_map(|kind| ENDS.iter().map(|end| outcome_key(*kind, end)));
    let others = [TRASH_WITH_PERMANENT, TRASH_ALL_PERMANENT, RENAME_NOTHING, COPY_AS_NOTHING, COPY_AS_PARTLY];
    titles.chain(outcomes).chain(others.map(str::to_owned)).collect()
}

/// `core.outcome.<kind>.<end>`: `count` = `items_done` (plural), `failed` = the items with a `Failed` line
/// (Done, Cancelled, Failed); a `Refused` outcome is `core.outcome.<kind>.refused` with no argument. A done run that
/// deleted items permanently (its `DeletedPermanently` lines) never says they went to the Trash: `TRASH_WITH_PERMANENT`
/// with `count` moved to the Trash and `deleted` deleted permanently, or, when none went to the Trash,
/// `TRASH_ALL_PERMANENT` with `count` deleted permanently. A done rename of no item is `RENAME_NOTHING`: "Renamed." has
/// no count to say it. Nor has a copy under a new name: `COPY_AS_NOTHING`, or `COPY_AS_PARTLY` for one that is there,
/// or may be, and is not whole.
pub fn summary(kind: OperationKind, outcome: &OperationOutcome) -> Text {
    let (end, report) = match outcome {
        OperationOutcome::Done { report } => ("done", report),
        OperationOutcome::Cancelled { report } => ("cancelled", report),
        OperationOutcome::Failed { report, .. } => ("failed", report),
        OperationOutcome::Refused { .. } => return Text::new(TextKey::derived(outcome_key(kind, "refused"))),
    };
    let lines = |kind| u64::try_from(report.lines.iter().filter(|line| line.kind == kind).count()).unwrap_or(u64::MAX);
    let failed = lines(LineKind::Failed).saturating_sub(u64::from(report.failed_again));
    let deleted = lines(LineKind::DeletedPermanently);
    let counted = |key: String, count: u64| {
        Text::new(TextKey::derived(key)).with("count", TextArg::Count(count)).with("failed", TextArg::Count(failed))
    };
    if kind == OperationKind::Rename && end == "done" && report.items_done == 0 {
        return counted(RENAME_NOTHING.to_owned(), 0);
    }
    if kind == OperationKind::CopyAs && end == "done" {
        if report.partly {
            return counted(COPY_AS_PARTLY.to_owned(), report.items_done);
        }
        if report.items_done == 0 {
            return counted(COPY_AS_NOTHING.to_owned(), 0);
        }
    }
    if end != "done" || deleted == 0 {
        return counted(outcome_key(kind, end), report.items_done);
    }
    match report.items_done.saturating_sub(deleted) {
        0 => counted(TRASH_ALL_PERMANENT.to_owned(), deleted),
        moved => counted(TRASH_WITH_PERMANENT.to_owned(), moved).with("deleted", TextArg::Count(deleted)),
    }
}

/// `core.operation.title.<kind>`, `count` the number of items (1 for a new folder or file, or a written text), plural.
pub fn operation_title(operation: &Operation) -> Text {
    let count = match operation {
        Operation::MakeFolder { .. } | Operation::MakeFile { .. } | Operation::WriteText { .. } => 1,
        Operation::Copy { items, .. }
        | Operation::Move { items, .. }
        | Operation::Delete { items, .. }
        | Operation::MoveToNewFolder { items, .. } => items.len(),
    };
    Text::new(TextKey::derived(title_key(operation.kind())))
        .with("count", TextArg::Count(u64::try_from(count).unwrap_or(u64::MAX)))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::ids::ZoneId;
    use crate::location::Location;
    use crate::operation::{CopyOptions, DeleteMode, OperationReport, ReportLine};
    use crate::{Destination, core_dictionary, core_text, texts};

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: PathBuf::from(path) }
    }

    fn line(kind: LineKind) -> ReportLine {
        ReportLine { kind, text: core_text(texts::ERROR_INTERNAL) }
    }

    fn report(items_done: u64, lines: Vec<ReportLine>) -> OperationReport {
        OperationReport { items_done, lines, ..OperationReport::default() }
    }

    fn counted(key: &str, count: u64, failed: u64) -> Text {
        Text::new(TextKey::new(key).unwrap())
            .with("count", TextArg::Count(count))
            .with("failed", TextArg::Count(failed))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_refused_outcome_has_no_counts() {
            let outcome = OperationOutcome::Refused { reason: core_text(texts::ERROR_NOT_LISTED) };
            let expected = Text::new(TextKey::new("core.outcome.copy.refused").unwrap());
            assert_eq!(summary(OperationKind::Copy, &outcome), expected);
        }

        #[test]
        fn a_trash_whose_every_item_was_deleted_permanently_never_says_moved_to_the_trash() {
            let lines = vec![line(LineKind::DeletedPermanently), line(LineKind::DeletedPermanently)];
            let outcome = OperationOutcome::Done { report: report(2, lines) };
            let expected = Text::new(TextKey::new("core.outcome.trash.deleted-permanently").unwrap())
                .with("count", TextArg::Count(2))
                .with("failed", TextArg::Count(0));
            assert_eq!(summary(OperationKind::Trash, &outcome), expected);
        }

        #[test]
        fn a_rename_that_renamed_nothing_never_says_renamed() {
            for lines in [Vec::new(), vec![line(LineKind::Skipped)]] {
                let outcome = OperationOutcome::Done { report: report(0, lines) };
                let key = "core.outcome.rename.done-nothing";
                assert_eq!(summary(OperationKind::Rename, &outcome), counted(key, 0, 0));
            }
        }

        #[test]
        fn a_copy_under_a_new_name_that_is_not_there_whole_never_says_copied() {
            for lines in [Vec::new(), vec![line(LineKind::Skipped)], vec![line(LineKind::Failed)]] {
                let failed = lines.iter().filter(|line| line.kind == LineKind::Failed).count() as u64;
                let nothing = OperationOutcome::Done { report: report(0, lines.clone()) };
                let key = "core.outcome.copy-as.done-nothing";
                assert_eq!(summary(OperationKind::CopyAs, &nothing), counted(key, 0, failed));
                // A folder whose child was skipped, and one that has all but what the destination refused.
                for done in [0, 1] {
                    let report = OperationReport { partly: true, ..report(done, lines.clone()) };
                    let part = OperationOutcome::Done { report };
                    let key = "core.outcome.copy-as.done-partly";
                    assert_eq!(summary(OperationKind::CopyAs, &part), counted(key, done, failed));
                }
            }
        }

        #[test]
        fn a_second_line_of_one_item_is_no_second_failed_item() {
            let lines = vec![line(LineKind::Failed), line(LineKind::Failed), line(LineKind::Failed)];
            let report = OperationReport { failed_again: 1, ..report(0, lines) };
            let outcome = OperationOutcome::Done { report };
            assert_eq!(summary(OperationKind::Copy, &outcome), counted("core.outcome.copy.done", 0, 2));
        }

        #[test]
        fn a_cancelled_copy_says_how_far_it_went() {
            let outcome = OperationOutcome::Cancelled { report: report(3, Vec::new()) };
            assert_eq!(summary(OperationKind::Copy, &outcome), counted("core.outcome.copy.cancelled", 3, 0));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn each_kind_has_its_done_summary() {
            let outcome = OperationOutcome::Done { report: report(2, Vec::new()) };
            let keys: Vec<String> =
                KINDS.iter().map(|kind| summary(*kind, &outcome).key().as_str().to_owned()).collect();
            assert_eq!(
                keys,
                [
                    "core.outcome.make-folder.done",
                    "core.outcome.make-file.done",
                    "core.outcome.copy.done",
                    "core.outcome.move.done",
                    "core.outcome.rename.done",
                    "core.outcome.copy-as.done",
                    "core.outcome.trash.done",
                    "core.outcome.delete-permanently.done",
                    "core.outcome.write-text.done",
                    "core.outcome.move-to-new-folder.done",
                ]
            );
            assert_eq!(summary(OperationKind::Trash, &outcome), counted("core.outcome.trash.done", 2, 0));
        }

        #[test]
        fn failed_counts_only_failed_lines() {
            let lines = vec![line(LineKind::Failed), line(LineKind::Skipped)];
            let outcome =
                OperationOutcome::Failed { reason: core_text(texts::ERROR_INTERNAL), report: report(4, lines) };
            assert_eq!(summary(OperationKind::Move, &outcome), counted("core.outcome.move.failed", 4, 1));
        }

        #[test]
        fn a_trash_partly_deleted_permanently_says_both_counts() {
            let lines = vec![line(LineKind::DeletedPermanently), line(LineKind::DeletedPermanently)];
            let outcome = OperationOutcome::Done { report: report(3, lines) };
            let expected = counted("core.outcome.trash.done-with-permanent", 1, 0).with("deleted", TextArg::Count(2));
            assert_eq!(summary(OperationKind::Trash, &outcome), expected);
        }

        #[test]
        fn the_title_counts_the_items() {
            let copy = Operation::Copy {
                items: vec![at("/h/a"), at("/h/b")],
                to: Destination::Into(at("/d")),
                options: CopyOptions::default(),
            };
            let expected =
                Text::new(TextKey::new("core.operation.title.copy").unwrap()).with("count", TextArg::Count(2));
            assert_eq!(operation_title(&copy), expected);
            let make = Operation::MakeFolder { parent: at("/h"), name: "New folder".to_owned() };
            let expected =
                Text::new(TextKey::new("core.operation.title.make-folder").unwrap()).with("count", TextArg::Count(1));
            assert_eq!(operation_title(&make), expected);
            let delete = Operation::Delete { items: vec![at("/h/a")], mode: DeleteMode::Permanent };
            assert_eq!(operation_title(&delete).key().as_str(), "core.operation.title.delete-permanently");
            let move_to_new = Operation::MoveToNewFolder {
                items: vec![at("/h/a"), at("/h/b")],
                parent: at("/h"),
                name: "New folder".to_owned(),
            };
            let expected = Text::new(TextKey::new("core.operation.title.move-to-new-folder").unwrap())
                .with("count", TextArg::Count(2));
            assert_eq!(operation_title(&move_to_new), expected);
        }

        #[test]
        fn write_text_has_a_title_and_its_summaries() {
            let write = Operation::WriteText { parent: at("/h"), name: "selection.txt".to_owned(), lines: Vec::new() };
            let expected =
                Text::new(TextKey::new("core.operation.title.write-text").unwrap()).with("count", TextArg::Count(1));
            assert_eq!(operation_title(&write), expected);
            let done = OperationOutcome::Done { report: report(1, Vec::new()) };
            assert_eq!(summary(OperationKind::WriteText, &done), counted("core.outcome.write-text.done", 1, 0));
            let refused = OperationOutcome::Refused { reason: core_text(texts::ERROR_NOT_LISTED) };
            let expected = Text::new(TextKey::new("core.outcome.write-text.refused").unwrap());
            assert_eq!(summary(OperationKind::WriteText, &refused), expected);
        }

        #[test]
        fn every_summary_key_is_in_english() {
            let english = core_dictionary(&crate::Locale::parse("en").unwrap()).unwrap().unwrap();
            for key in report_keys() {
                assert!(english.has(&TextKey::new(&key).unwrap()), "{key} is missing in English");
            }
            assert_eq!(report_keys().len(), KINDS.len() * (1 + ENDS.len()) + 5);
        }
    }
}
