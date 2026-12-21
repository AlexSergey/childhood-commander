//! A copy to a phone, from another one and from the Mac: what is refused and said before it, and for one file placed
//! where a zone renames what each stop leaves there and what is said.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use commander_core::{
    AnswerKey, ByteSize, CancelToken, CoreKey, FieldValue, Kept, LineKind, Metadata, OPERATION_REFUSED_DEVELOPMENT,
    OPERATION_REFUSED_NO_COPY_WITHIN, OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_ZONE_GONE, Operation, OperationError,
    OperationReport, QuestionBody, QuestionId, REPORT_FAILED_CHANGED, REPORT_FAILED_VERIFY, REPORT_LEFT_UNFINISHED,
    REPORT_ONE_OF_TWO, REPORT_REFUSED_LINK, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_TWIN,
    ReportLine, SourceError, Text, TextArg, ZoneError, ZoneFacts, ZoneFiles, conflicts_note, core_text, no_dates_note,
    only_content_note, space_note, zone_note,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ScriptedReply, ZoneCall,
    ZoneCallKind,
};

use super::support::{
    SERVER_NAME, Sides, copy_of, copy_to_server, dated, direct, failed, failed_with, file, hidden_in, on_the_server,
    renaming, sides,
};
use crate::copying::{cancelled, key, line};
use crate::support::{Ran, confirm};

pub(super) const KIB: usize = 1024;

/// Some blocks of the zone's write, and more than is read for a proof.
pub(super) const BIG: usize = 200 * KIB;

/// The hidden name of `/dst/a.jpg` in the first run.
pub(super) const HIDDEN: &str = "/dst/.a.jpg.ccpart-1-1";

/// `/DCIM/a.jpg` (3 bytes), `/DCIM/b.jpg` (2 bytes) and `/DCIM/big.bin`, dated.
pub(super) fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[])
        .with_node("/DCIM/a.jpg", file(b"abc"))
        .with_node("/DCIM/b.jpg", file(b"de"))
        .with_node("/DCIM/big.bin", file(&vec![7; BIG]))
}

/// `pictures` beside `zone`.
pub(super) fn beside(zone: &Arc<MemoryZoneFiles>) -> Sides {
    sides(&[], pictures()).with_server(zone)
}

pub(super) fn answers(replies: Vec<ScriptedReply>) -> ScriptedQuestions {
    ScriptedQuestions::new([vec![confirm(&[])], replies].concat())
}

pub(super) fn for_all(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::Answer { answer, for_all: true, values: Vec::new() }
}

/// `items` copied to `zone`; what the run comes to, and how many questions it asked. The source is never changed.
#[track_caller]
pub(super) fn copied(zone: &Arc<MemoryZoneFiles>, items: &[&str], replies: Vec<ScriptedReply>) -> (Ran, usize) {
    let (sides, questions) = (beside(zone), answers(replies));
    let ran = sides.run(&copy_to_server(items), &questions);
    sides.the_phone_is_untouched();
    assert_eq!(questions.refused(), []);
    (ran, questions.questions().len())
}

pub(super) fn odd() -> ZoneError {
    ZoneError::Failed { kind: "odd".to_owned() }
}

pub(super) fn sent(path: &str, bytes: u64) -> ZoneCall {
    ZoneCall::WriteNew { path: path.into(), bytes }
}

pub(super) fn rename(from: &str, to: &str) -> ZoneCall {
    ZoneCall::Rename { from: from.into(), to: to.into() }
}

pub(super) fn removed(path: &str) -> ZoneCall {
    ZoneCall::Remove(path.into())
}

/// The line of a part of `item` that may be left at `at`.
pub(super) fn left(item: &str, at: &str) -> ReportLine {
    let text = core_text(REPORT_LEFT_UNFINISHED)
        .with("name", TextArg::Text(item.to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
        .with("left", TextArg::Path(at.to_owned()));
    ReportLine { kind: LineKind::Failed, text }
}

/// The line of `item`, whose rename was not answered or not proved.
pub(super) fn either(item: &str, one: &str, other: &str) -> ReportLine {
    let text = core_text(REPORT_ONE_OF_TWO)
        .with("name", TextArg::Text(item.to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
        .with("one", TextArg::Path(one.to_owned()))
        .with("other", TextArg::Path(other.to_owned()));
    ReportLine { kind: LineKind::Failed, text }
}

pub(super) fn bytes_at(zone: &MemoryZoneFiles, path: &str) -> Option<Vec<u8>> {
    match zone.files().remove(Path::new(path))? {
        MemoryNode::File { bytes, .. } => Some(bytes),
        MemoryNode::Folder => None,
    }
}

/// The names listed in `/dst`, also of an entry without its file.
pub(super) fn listed(zone: &MemoryZoneFiles) -> Vec<String> {
    let token = CancelToken::new();
    let folder = zone.look(Path::new("/dst"), &token).unwrap().unwrap();
    let names = zone.children(&folder, &token).unwrap().into_iter();
    names.map(|item| item.path.file_name().unwrap().to_str().unwrap().to_owned()).collect()
}

/// A zone, as `build` makes it, where `act` happens right before call number `nth` of `kind`.
pub(super) fn watched(
    kind: ZoneCallKind,
    nth: usize,
    build: impl Fn() -> MemoryZoneFiles,
    act: impl Fn(&MemoryZoneFiles) + Send + Sync + 'static,
) -> Arc<MemoryZoneFiles> {
    Arc::new_cyclic(|zone: &Weak<MemoryZoneFiles>| {
        let zone = Weak::clone(zone);
        build().watching(kind, nth, move || act(&zone.upgrade().unwrap()))
    })
}

/// The number of the first look after `act`, when `items` are copied to `zone`: it is counted by such a copy.
fn look_after(act: &ZoneCall, zone: MemoryZoneFiles, items: &[&str]) -> usize {
    look_after_with(act, zone, items, Vec::new())
}

/// As `look_after`, with these answers.
pub(super) fn look_after_with(
    act: &ZoneCall,
    zone: MemoryZoneFiles,
    items: &[&str],
    replies: Vec<ScriptedReply>,
) -> usize {
    let zone = Arc::new(zone);
    copied(&zone, items, replies).0.result.unwrap();
    let calls = zone.calls();
    let at = calls.iter().position(|call| call == act).unwrap();
    calls[..at].iter().filter(|call| matches!(call, ZoneCall::Look(_))).count() + 1
}

mod negative {
    use super::*;

    /// The copy of `/DCIM/a.jpg` to `zone` ends so before anything is asked, and nothing is written.
    #[track_caller]
    fn refused_unasked(sides: &Sides, zone: &MemoryZoneFiles) -> OperationError {
        let questions = ScriptedQuestions::new(Vec::new());
        let ended = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap_err();
        assert_eq!((questions.questions(), zone.acts()), (Vec::new(), Vec::new()));
        sides.the_phone_is_untouched();
        zone.assert_kept();
        ended
    }

    #[test]
    fn a_read_only_zone_is_refused_before_the_question() {
        for build in [renaming, direct] {
            let zone = Arc::new(build(&[]).with_facts(|facts| facts.read_only = true));

            let ended = refused_unasked(&beside(&zone), &zone);

            let reason =
                core_text(OPERATION_REFUSED_READ_ONLY_ZONE).with("zone", TextArg::Text(SERVER_NAME.to_owned()));
            assert_eq!(ended, OperationError::Refused { reason });
        }
    }

    #[test]
    fn a_zone_the_rule_does_not_name_is_refused_before_the_question() {
        for build in [renaming, direct] {
            // Its own fault would be said only by a run that came further.
            let zone = Arc::new(build(&[]).with_facts(|facts| facts.read_only = true));

            let ended = refused_unasked(&beside(&zone).read_only(), &zone);

            let reason = core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text(SERVER_NAME.to_owned()));
            assert_eq!(ended, OperationError::Refused { reason });
            assert_eq!(zone.calls(), [], "it is asked nothing");
        }
    }

    #[test]
    fn two_zones_of_a_device_that_cannot_copy_within_itself_are_refused() {
        // The reader of the one would wait for the turn of the write to the other, which waits for its bytes.
        let of = |device: &str| {
            let device = device.to_owned();
            move |facts: &mut ZoneFacts| facts.device = Some(device)
        };
        let zone = Arc::new(renaming(&[]).with_facts(of("one")));
        let same = sides(&[], pictures().with_facts(of("one"))).with_server(&zone);
        let reason = core_text(OPERATION_REFUSED_NO_COPY_WITHIN).with("zone", TextArg::Text(SERVER_NAME.to_owned()));
        assert_eq!(refused_unasked(&same, &zone), OperationError::Refused { reason });

        let other = sides(&[], pictures().with_facts(of("two"))).with_server(&zone);
        let report = other.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(Vec::new())).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        zone.assert_kept();
    }

    #[test]
    fn a_link_is_refused_by_name() {
        let zone = Arc::new(renaming(&[]));
        let sides = sides(&[Node::File("docs/a.txt", 3), Node::File("far/b.txt", 4)], pictures()).with_server(&zone);
        symlink(sides.sandbox.home("far"), sides.sandbox.home("docs/link")).unwrap();

        let copy = copy_of(vec![sides.sandbox.at("docs")], on_the_server());
        let report = sides.run(&copy, &answers(Vec::new())).result.unwrap();

        let text = core_text(REPORT_REFUSED_LINK)
            .with("name", TextArg::Text("link".to_owned()))
            .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Refused, text }]);
        let made: Vec<PathBuf> = zone.files().into_keys().collect();
        assert_eq!(made, ["/dst", "/dst/docs", "/dst/docs/a.txt"].map(PathBuf::from));
        zone.assert_kept();
    }

    #[test]
    fn a_folder_that_may_be_anywhere_is_named_and_gets_nothing() {
        for kind in ["put-elsewhere", "not-as-sent"] {
            let error = ZoneError::Failed { kind: kind.to_owned() };
            let zone = Arc::new(renaming(&[]).failing(ZoneCallKind::MakeFolder, error.clone()));

            let (ran, asked) = copied(&zone, &["/DCIM"], Vec::new());

            let report = ran.result.unwrap();
            assert_eq!(report.lines, [left("DCIM", "/dst/DCIM"), failed_with(&error, "DCIM", SERVER_NAME)]);
            // A Retry would take what may lie there for the user's own folder.
            assert_eq!((report.items_done, asked), (0, 1));
            assert_eq!(zone.acts(), [ZoneCall::MakeFolder("/dst/DCIM".into())]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_folder_nobody_answered_for_is_unknown_and_ends_the_run() {
        for error in [ZoneError::Unconfirmed, ZoneError::Gone, ZoneError::Silent, ZoneError::Busy, ZoneError::Locked] {
            let zone = Arc::new(renaming(&[]).failing(ZoneCallKind::MakeFolder, error));

            let (ran, _) = copied(&zone, &["/DCIM", "/DCIM/a.jpg"], Vec::new());

            let (_, report) = failed(ran.result);
            assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "DCIM", SERVER_NAME)]);
            assert_eq!(zone.acts(), [ZoneCall::MakeFolder("/dst/DCIM".into())]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_while_sending_leaves_nothing() {
        let zone = Arc::new(renaming(&[]));
        let sides = beside(&zone);

        let ran = sides.run_told(&copy_to_server(&["/DCIM/big.bin"]), &answers(Vec::new()), |told, token| {
            if told.bytes_done > ByteSize::new(0) {
                token.cancel();
            }
        });

        let report = cancelled(ran.result);
        assert_eq!((report.items_done, report.bytes_done, report.lines), (0, ByteSize::new(0), Vec::new()));
        let hidden = "/dst/.big.bin.ccpart-1-1";
        assert_eq!(zone.acts(), [sent(hidden, 64 * KIB as u64), removed(hidden)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        sides.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn an_unplug_while_sending_never_leaves_a_real_name() {
        let cut = |error| renaming(&[]).stopping_after(2, error, LeftBehind::Unknown);
        for (zone, error, reason) in [
            (cut(ZoneError::Gone), ZoneError::Gone, core_text(OPERATION_ZONE_GONE)),
            (cut(ZoneError::Silent), ZoneError::Silent, Text::new(SourceError::Silent.text())),
            // Every byte went, and nobody said so.
            (
                renaming(&[]).losing_the_answer(ZoneCallKind::WriteNew, 1),
                ZoneError::Unconfirmed,
                Text::new(SourceError::Silent.text()),
            ),
        ] {
            let zone = Arc::new(zone);

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

            let (said, report) = failed(ran.result);
            assert_eq!(said, reason);
            assert_eq!(report.lines, [left("a.jpg", HIDDEN), failed_with(&error, "a.jpg", SERVER_NAME)]);
            assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(0)));
            // Never looked for by its name, never removed.
            assert_eq!(zone.acts().len(), 1);
            assert_eq!((hidden_in(&zone), zone.files().len()), (vec![PathBuf::from(HIDDEN)], 2));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_the_zone_does_not_come_back_from_names_what_may_be_left() {
        let zone = Arc::new(renaming(&[]).stopping_after(2, ZoneError::Cancelled, LeftBehind::Unknown));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], Vec::new());

        assert_eq!(cancelled(ran.result).lines, [left("a.jpg", HIDDEN)]);
        assert_eq!(zone.acts(), [sent(HIDDEN, 2)]);
        zone.assert_kept();
    }

    #[test]
    fn a_send_not_read_back_takes_no_name() {
        let nth = look_after(&sent(HIDDEN, 3), renaming(&[]), &["/DCIM/a.jpg"]);
        let zone = Arc::new(renaming(&[]).unplugged_at(ZoneCallKind::Look, nth));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], Vec::new());

        let (reason, report) = failed(ran.result);
        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.lines, [left("a.jpg", HIDDEN), failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME)]);
        assert_eq!((hidden_in(&zone), zone.files().len()), (vec![PathBuf::from(HIDDEN)], 2));
        zone.assert_kept();
    }

    #[test]
    fn a_short_object_never_takes_the_name() {
        let not_as_sent = ZoneError::Failed { kind: "not-as-sent".to_owned() };
        let zone = Arc::new(renaming(&[]).stopping_after(2, not_as_sent.clone(), LeftBehind::TheItem));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Skip)]);

        let text = not_as_sent.text("a.jpg", SERVER_NAME);
        assert_eq!(ran.result.unwrap().lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(zone.acts(), [sent(HIDDEN, 2), removed(HIDDEN)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        zone.assert_kept();
    }

    #[test]
    fn a_verify_mismatch_never_takes_the_name() {
        // The same size and date, other bytes: only reading it back can tell.
        let zone = watched(ZoneCallKind::Open, 1, || renaming(&[]), |zone| zone.write_over(HIDDEN, file(b"abX")));
        let sides = beside(&zone);
        let questions = ScriptedQuestions::new(vec![confirm(&[("verify", FieldValue::Check(true))])]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")]);
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        sides.the_phone_is_untouched();
        zone.assert_kept();
    }

    /// What is asked and sent after the rename of `zone`, whose new file then does not stand, and the run's report.
    #[track_caller]
    fn not_counted(zone: &Arc<MemoryZoneFiles>) -> OperationReport {
        let (ran, asked) = copied(zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());
        let report = ran.result.unwrap();
        assert_eq!(
            report.lines,
            [either("a.jpg", HIDDEN, "/dst/a.jpg"), line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]
        );
        // No Retry: the name would be free in the list, and land on the file that lies there.
        assert_eq!(asked, 1);
        assert_eq!((&report.done[..], report.bytes_done), (&[PathBuf::from("/DCIM/b.jpg")][..], ByteSize::new(2)));
        let b = "/dst/.b.jpg.ccpart-1-1";
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(HIDDEN, "/dst/a.jpg"), sent(b, 2), rename(b, "/dst/b.jpg")]);
        zone.assert_kept();
        report
    }

    #[test]
    fn a_new_one_that_cannot_be_read_is_not_counted() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let alone = renaming(&[]).changing_the_list_alone(ZoneCallKind::Rename, 1).with_leftover_acts(acts);
            let zone = Arc::new(alone);
            not_counted(&zone);
            // Whole on the disk, where the list has nothing.
            assert_eq!(bytes_at(&zone, HIDDEN).as_deref(), Some(&b"abc"[..]));

            let lost = move || renaming(&[]).with_leftover_acts(acts);
            not_counted(&watched(ZoneCallKind::Open, 1, lost, |zone| zone.lose_file("/dst/a.jpg")));
        }
    }

    #[test]
    fn a_new_one_of_other_bytes_or_another_size_is_not_counted() {
        for bytes in [&b"abX"[..], b"abcd"] {
            let write = move |zone: &MemoryZoneFiles| zone.write_over("/dst/a.jpg", file(bytes));
            let renamed = rename(HIDDEN, "/dst/a.jpg");
            let nth = look_after(&renamed, renaming(&[]), &["/DCIM/a.jpg", "/DCIM/b.jpg"]);

            not_counted(&watched(ZoneCallKind::Look, nth, || renaming(&[]), write));
        }
    }

    #[test]
    fn a_zone_lost_before_the_new_one_was_read_ends_the_run_without_counting_it() {
        for (zone, reason) in [
            (renaming(&[]).unplugged_at(ZoneCallKind::Open, 1), core_text(OPERATION_ZONE_GONE)),
            (renaming(&[]).failing(ZoneCallKind::Open, ZoneError::Silent), Text::new(SourceError::Silent.text())),
            (renaming(&[]).failing(ZoneCallKind::Open, ZoneError::Busy), Text::new(SourceError::Busy.text())),
        ] {
            let zone = Arc::new(zone);

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

            let (said, report) = failed(ran.result);
            assert_eq!(said, reason);
            assert_eq!(report.lines, [either("a.jpg", HIDDEN, "/dst/a.jpg")]);
            assert_eq!(report.items_done, 0);
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(HIDDEN, "/dst/a.jpg")]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_rename_nobody_answered_is_never_sent_again_nor_called_not_done() {
        let silent = || Text::new(SourceError::Silent.text());
        for (zone, reason) in [
            (renaming(&[]).unplugged_at(ZoneCallKind::Rename, 1), core_text(OPERATION_ZONE_GONE)),
            (renaming(&[]).losing_the_answer(ZoneCallKind::Rename, 1), silent()),
            (renaming(&[]).failing(ZoneCallKind::Rename, ZoneError::Silent), silent()),
        ] {
            let zone = Arc::new(zone);

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

            let (said, report) = failed(ran.result);
            assert_eq!(said, reason);
            assert_eq!(report.lines, [either("a.jpg", HIDDEN, "/dst/a.jpg")]);
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(HIDDEN, "/dst/a.jpg")]);
            zone.assert_kept();
        }
    }

    #[test]
    fn another_file_at_the_hidden_name_is_not_called_a_part_of_ours() {
        let short = || renaming(&[]).stopping_after(2, ZoneError::Changed, LeftBehind::TheItem);
        let nth = look_after(&removed(HIDDEN), short(), &["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let zone = Arc::new(short().adding_before(ZoneCallKind::Look, nth, HIDDEN, file(b"his")));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]);
        assert_eq!(bytes_at(&zone, HIDDEN).as_deref(), Some(&b"his"[..]));
        zone.assert_kept();
    }

    #[test]
    fn a_rename_that_is_only_said_is_cleaned_up_and_not_tried_again() {
        let zone = Arc::new(renaming(&[]).failing(ZoneCallKind::Rename, ZoneError::OnlySaid));

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], Vec::new());

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]);
        assert_eq!(asked, 1);
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(HIDDEN, "/dst/a.jpg"), removed(HIDDEN)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        zone.assert_kept();
    }

    #[test]
    fn a_rename_that_is_only_said_names_both_places_when_the_file_is_not_at_the_first() {
        let zone = Arc::new(renaming(&[]).changing_the_disk_alone(ZoneCallKind::Rename, 1));

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], Vec::new());

        let changed = line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg");
        assert_eq!(ran.result.unwrap().lines, [either("a.jpg", HIDDEN, "/dst/a.jpg"), changed]);
        assert_eq!(asked, 1);
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(HIDDEN, "/dst/a.jpg")]);
        zone.assert_kept();
    }

    #[test]
    fn a_new_one_of_the_same_first_bytes_and_another_size_is_not_counted() {
        let longer = file(&vec![7; BIG + 1]);
        let zone = Arc::new(renaming(&[]).written_over_as(ZoneCallKind::Rename, 1, longer));

        let (ran, _) = copied(&zone, &["/DCIM/big.bin"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!(
            (report.items_done, report.lines.last()),
            (0, Some(&line(LineKind::Failed, REPORT_FAILED_CHANGED, "big.bin")))
        );
        zone.assert_kept();
    }

    #[test]
    fn an_announced_entry_is_cleaned_up_or_named() {
        // Stopped before its first byte: an entry without its file, whose delete is called done and takes nothing.
        for (error, replies) in
            [(ZoneError::Cancelled, Vec::new()), (odd(), vec![key(AnswerKey::Skip)]), (ZoneError::Changed, Vec::new())]
        {
            for behind in [LeftBehind::TheItem, LeftBehind::Nothing] {
                let zone = Arc::new(renaming(&[]).stopping_after(0, error.clone(), behind));

                let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], replies.clone());

                let report = match ran.result {
                    Ok(report) => report,
                    Err(OperationError::Cancelled { report }) => *report,
                    other => unreachable!("{other:?}"),
                };
                let named = report.lines.contains(&left("a.jpg", HIDDEN));
                assert_eq!(named, behind == LeftBehind::TheItem, "{error:?}");
                assert_eq!(report.lines.len(), usize::from(named) + usize::from(error != ZoneError::Cancelled));
                let removals = zone.acts().into_iter().filter(|act| *act == removed(HIDDEN)).count();
                assert_eq!(removals, usize::from(named), "never twice");
                assert_eq!(zone.files().len(), 1, "{:?}", zone.files());
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_leftover_that_may_stand_for_an_old_file_is_never_deleted() {
        let stopped = |bytes| {
            move || renaming(&[]).ignoring_case().stopping_after(bytes, ZoneError::Changed, LeftBehind::TheItem)
        };
        let other = ".A.JPG.ccpart-1-1";
        let company = |zone: &MemoryZoneFiles| zone.add_second_entry(HIDDEN, other);
        let after_nothing = watched(ZoneCallKind::Remove, 1, stopped(0), company);
        let after_a_part = watched(ZoneCallKind::Remove, 1, stopped(2), company);
        let verified = watched(
            ZoneCallKind::Open,
            1,
            || renaming(&[]).ignoring_case(),
            move |zone| {
                zone.write_over(HIDDEN, file(b"abX"));
                company(zone);
            },
        );
        for (zone, verify, kept) in
            [(after_nothing, false, None), (after_a_part, false, Some(&b"ab"[..])), (verified, true, Some(b"abX"))]
        {
            let sides = beside(&zone);
            let questions = ScriptedQuestions::new(vec![confirm(&[("verify", FieldValue::Check(verify))])]);

            let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

            let key = if verify { REPORT_FAILED_VERIFY } else { REPORT_FAILED_CHANGED };
            assert_eq!(report.lines, [left("a.jpg", HIDDEN), line(LineKind::Failed, key, "a.jpg")]);
            assert_eq!(zone.acts().last(), Some(&removed(HIDDEN)));
            assert_eq!(listed(&zone).len(), 2);
            assert_eq!(bytes_at(&zone, HIDDEN).as_deref(), kept);
            sides.the_phone_is_untouched();
            zone.assert_kept();
        }
    }

    #[test]
    fn a_clean_up_that_fails_is_tried_once_and_named() {
        let short = || renaming(&[]).stopping_after(2, ZoneError::Changed, LeftBehind::TheItem);
        for error in [ZoneError::PermissionDenied, ZoneError::Changed, ZoneError::OnlySaid, odd()] {
            let zone = Arc::new(short().failing(ZoneCallKind::Remove, error));

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

            let report = ran.result.unwrap();
            let lines = [left("a.jpg", HIDDEN), line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")];
            assert_eq!((report.items_done, &report.lines[..]), (1, &lines[..]));
            assert_eq!(zone.acts().into_iter().filter(|act| *act == removed(HIDDEN)).count(), 1);
            assert_eq!(hidden_in(&zone), [PathBuf::from(HIDDEN)]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_clean_up_nobody_answered_ends_the_run_and_is_named() {
        let short = || renaming(&[]).stopping_after(2, ZoneError::Changed, LeftBehind::TheItem);
        let after_the_removal = look_after(&removed(HIDDEN), short(), &["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        for zone in [
            short().losing_the_answer(ZoneCallKind::Remove, 1),
            short().unplugged_at(ZoneCallKind::Remove, 1),
            // Removed, and the look that would show it is not answered.
            short().unplugged_at(ZoneCallKind::Look, after_the_removal),
        ] {
            let zone = Arc::new(zone);

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

            let (_, report) = failed(ran.result);
            let lines = [left("a.jpg", HIDDEN), line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")];
            assert_eq!((report.items_done, &report.lines[..]), (0, &lines[..]));
            assert_eq!(zone.acts(), [sent(HIDDEN, 2), removed(HIDDEN)]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_full_phone_fails_the_item_before_it_sends() {
        let zone = Arc::new(renaming(&[]).with_facts(|facts| facts.free = Some(ByteSize::new(2))));

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]);
        assert_eq!((report.items_done, asked), (1, 1));
        assert_eq!(zone.acts()[0], sent(HIDDEN, 0));
        assert_eq!(listed(&zone), ["b.jpg"]);
        zone.assert_kept();
    }

    /// `/dst/a.jpg` of `zone`, which does not stand alone, is left as it is by every answer that would touch it.
    #[track_caller]
    fn never_touched(zone: impl Fn() -> MemoryZoneFiles, key_of_line: CoreKey, other: &str) {
        let touching =
            [AnswerKey::Replace, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers, AnswerKey::RenameExisting];
        for answer in touching {
            for reply in [key(answer), for_all(answer)] {
                let zone = Arc::new(zone());
                let before = zone.files();
                // The last of two has no "for all".
                let (ran, _) = copied(&zone, &["/DCIM/a.jpg", "/DCIM/b.jpg"], vec![reply, key(AnswerKey::Skip)]);

                let text = core_text(key_of_line)
                    .with("name", TextArg::Text("a.jpg".to_owned()))
                    .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
                    .with("other", TextArg::Text(other.to_owned()));
                let report = ran.result.unwrap();
                assert_eq!(report.lines[0], ReportLine { kind: LineKind::Skipped, text }, "{answer:?}");
                // `b.jpg` came beside it.
                assert_eq!(
                    zone.files().into_iter().filter(|(path, _)| before.contains_key(path)).count(),
                    before.len()
                );
                assert_eq!(bytes_at(&zone, "/dst/a.jpg").as_deref(), Some(&b"older"[..]));
                assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::Remove(_))), "{answer:?}");
                assert_eq!(zone.acts().len(), 2, "{answer:?}");
                zone.assert_kept();
            }
        }
    }

    /// `/dst/a.jpg`, older than the incoming one and of another size.
    fn older() -> MemoryZoneFiles {
        renaming(&[]).with_node("/dst/a.jpg", dated(b"older", 1_000))
    }

    #[test]
    fn one_of_two_entries_of_one_file_is_never_replaced() {
        never_touched(|| older().with_second_entry("/dst/a.jpg", "A.JPG"), REPORT_SKIPPED_ONE_FILE, "A.JPG");
    }

    #[test]
    fn one_of_two_twins_is_never_replaced() {
        never_touched(|| older().with_twin("/dst/a.jpg", "a.jpg [2]", file(b"twin")), REPORT_SKIPPED_TWIN, "a.jpg [2]");
    }

    #[test]
    fn a_source_without_its_file_makes_nothing() {
        for (bytes, acts, makes) in [
            (&b"abc"[..], LeftoverActs::Refused, false),
            // Its read is called done and gives nothing.
            (b"abc", LeftoverActs::Done, true),
            (b"", LeftoverActs::Refused, false),
        ] {
            let zone = Arc::new(renaming(&[]));
            let phone = MemoryZoneFiles::new(&[]).with_leftover("/DCIM/lost", file(bytes)).with_leftover_acts(acts);
            let sides = sides(&[], phone).with_server(&zone);

            let questions = answers(vec![key(AnswerKey::Skip)]);
            let report = sides.run(&copy_to_server(&["/DCIM/lost"]), &questions).result.unwrap();

            assert_eq!(report.items_done, 0, "{acts:?}");
            assert!(!report.lines.is_empty(), "{acts:?}");
            // The entry that was announced for it has no file, so its delete takes nothing: it is named.
            assert_eq!(report.lines.contains(&left("lost", "/dst/.lost.ccpart-1-1")), makes);
            assert_eq!(zone.files().len(), 1);
            sides.the_phone_is_untouched();
            zone.assert_kept();
        }
    }

    #[test]
    fn a_hidden_name_already_there_is_left_alone() {
        let zone = Arc::new(renaming(&[(HIDDEN, b"keep")]));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(bytes_at(&zone, HIDDEN).as_deref(), Some(&b"keep"[..]));
        assert_eq!(listed(&zone), [".a.jpg.ccpart-1-1", "a.jpg"]);
        let next = "/dst/.a.jpg.ccpart-1-2";
        assert_eq!(zone.acts(), [sent(HIDDEN, 0), sent(next, 3), rename(next, "/dst/a.jpg")]);
        zone.assert_kept();
    }

    #[test]
    fn a_name_taken_while_the_file_was_sent_is_asked_about() {
        let taken = || renaming(&[]).adding_before(ZoneCallKind::WriteNew, 1, "/dst/a.jpg", file(b"his"));

        let skipped = Arc::new(taken());
        let (ran, asked) = copied(&skipped, &["/DCIM/a.jpg"], vec![key(AnswerKey::Skip)]);
        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
        assert_eq!((asked, listed(&skipped)), (2, vec!["a.jpg".to_owned()]));
        skipped.assert_kept();

        let both = Arc::new(taken());
        let (ran, _) = copied(&both, &["/DCIM/a.jpg"], vec![key(AnswerKey::KeepBoth)]);
        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(listed(&both), ["a (2).jpg", "a.jpg"]);
        assert_eq!(bytes_at(&both, "/dst/a.jpg").as_deref(), Some(&b"his"[..]));
        both.assert_kept();

        let replaced = Arc::new(taken());
        let (ran, _) = copied(&replaced, &["/DCIM/a.jpg"], vec![key(AnswerKey::Replace)]);
        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(listed(&replaced), ["a.jpg"]);
        assert_eq!(bytes_at(&replaced, "/dst/a.jpg").as_deref(), Some(&b"abc"[..]));
        replaced.assert_kept();
    }

    #[test]
    fn a_refused_rename_may_be_tried_again() {
        let zone = Arc::new(renaming(&[]).failing(ZoneCallKind::Rename, odd()));

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Retry)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.bytes_done, report.lines), (1, ByteSize::new(3), Vec::new()));
        assert_eq!((asked, listed(&zone)), (2, vec!["a.jpg".to_owned()]));
        zone.assert_kept();
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_file_is_read_under_its_name_before_it_is_done() {
        let zone = Arc::new(renaming(&[]));

        let (ran, _) = copied(&zone, &["/DCIM/big.bin"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(BIG as u64)));
        assert_eq!(report.lines, []);
        let (hidden, target) = ("/dst/.big.bin.ccpart-1-1", "/dst/big.bin");
        let calls = zone.calls();
        let from_the_send = calls.iter().position(|call| *call == sent(hidden, BIG as u64)).unwrap();
        let look = |path: &str| ZoneCall::Look(path.into());
        assert_eq!(
            calls[from_the_send + 1..][..5],
            [look(hidden), look(target), rename(hidden, target), look(target), ZoneCall::Open(target.into())]
        );
        // One read proves it, however long it is.
        assert_eq!(zone.reads(), [PathBuf::from(target)]);
        assert_eq!(bytes_at(&zone, target), Some(vec![7; BIG]));
        zone.assert_kept();
    }

    #[test]
    fn a_cancel_after_the_last_check_waits_for_the_name() {
        let token = CancelToken::new();
        let cancel = token.clone();
        let zone = Arc::new(renaming(&[]).watching(ZoneCallKind::Rename, 1, move || cancel.cancel()));
        let sides = beside(&zone);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let report = cancelled(sides.run_with(&token, &operation, &answers(Vec::new()), |_, _| {}).result);

        assert_eq!((report.done, report.lines), (vec![PathBuf::from("/DCIM/a.jpg")], Vec::new()));
        assert_eq!(listed(&zone), ["a.jpg"]);
        zone.assert_kept();
    }

    /// The notes of the question of a copy to `zone`, which is cancelled.
    #[track_caller]
    fn notes(sides: &Sides, operation: &Operation) -> Vec<Text> {
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);
        cancelled(sides.run(operation, &questions).result);
        match questions.questions()[0].view(QuestionId::new(1)).body {
            QuestionBody::Transfer { notes, .. } => notes,
            other => unreachable!("{other:?}"),
        }
    }

    #[test]
    fn the_notes_say_what_the_zone_keeps() {
        for (keeps_dates, from_the_mac, from_the_phone) in [
            (None, vec![only_content_note(SERVER_NAME)], Vec::new()),
            (Some(true), vec![only_content_note(SERVER_NAME)], Vec::new()),
            (Some(false), vec![no_dates_note(SERVER_NAME)], vec![no_dates_note(SERVER_NAME)]),
        ] {
            // Room for the new one only once the old one is gone, and that is at the end.
            let zone = renaming(&[("/dst/a.jpg", b"old")]).with_facts(|facts| {
                facts.keeps_dates = keeps_dates;
                facts.free = Some(ByteSize::new(2));
            });
            let zone = Arc::new(zone);
            let sides = sides(&[Node::File("a.jpg", 3)], pictures()).with_server(&zone);
            let on_the_mac = copy_of(vec![sides.sandbox.at("a.jpg")], on_the_server());

            for (operation, of_the_zone) in
                [(on_the_mac, from_the_mac), (copy_to_server(&["/DCIM/a.jpg"]), from_the_phone)]
            {
                let first = vec![zone_note(SERVER_NAME)];
                let last = vec![conflicts_note(1), space_note(ByteSize::new(3), ByteSize::new(2))];
                assert_eq!(notes(&sides, &operation), [first, of_the_zone, last].concat(), "{keeps_dates:?}");
            }
            assert_eq!(zone.acts(), []);
        }
    }

    #[test]
    fn a_date_not_kept_is_a_line() {
        for build in [renaming, direct] {
            let zone = Arc::new(build(&[]).dropping_dates());
            // The last one has no date to lose.
            let phone = pictures()
                .with_node("/DCIM/none", MemoryNode::File { bytes: b"n".to_vec(), modified: None, protected: None });
            let sides = sides(&[], phone).with_server(&zone);

            let items = ["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/none"];
            let report = sides.run(&copy_to_server(&items), &answers(Vec::new())).result.unwrap();

            let lost = Kept::lost(vec![Metadata::Modified]);
            let said = |name: &str| ReportLine { kind: LineKind::KeptPartly, text: lost.text(name).unwrap() };
            // Seen at the first file already: its own report says it.
            assert_eq!((report.items_done, report.lines), (3, vec![said("a.jpg"), said("b.jpg")]));
            assert_eq!(notes(&sides, &copy_to_server(&["/DCIM/big.bin"]))[1], no_dates_note(SERVER_NAME));
            zone.assert_kept();
        }
    }

    #[test]
    fn copies_a_tree_and_merges_a_folder() {
        for build in [renaming, direct] {
            let zone = Arc::new(build(&[("/dst/docs/sub/his.txt", b"his")]));
            let nodes = [Node::File("docs/a.txt", 3), Node::File("docs/sub/b.txt", 4), Node::Folder("docs/empty")];
            let sides = sides(&nodes, pictures()).with_server(&zone);

            let copy = copy_of(vec![sides.sandbox.at("docs")], on_the_server());
            let questions = answers(Vec::new());
            let report = sides.run(&copy, &questions).result.unwrap();

            // Two folders are no conflict.
            assert_eq!((report.items_done, report.lines, questions.questions().len()), (1, Vec::new(), 1));
            for (path, length) in [("a.txt", 3), ("sub/b.txt", 4)] {
                let there = bytes_at(&zone, &format!("/dst/docs/{path}")).unwrap();
                assert_eq!(there, std::fs::read(sides.sandbox.home("docs").join(path)).unwrap());
                assert_eq!(there.len(), length);
            }
            assert_eq!(bytes_at(&zone, "/dst/docs/sub/his.txt").as_deref(), Some(&b"his"[..]));
            let made: Vec<ZoneCall> =
                zone.acts().into_iter().filter(|act| matches!(act, ZoneCall::MakeFolder(_))).collect();
            assert_eq!(made, [ZoneCall::MakeFolder("/dst/docs/empty".into())]);
            zone.assert_kept();
        }
    }

    #[test]
    fn copies_a_tree_and_an_empty_file() {
        let zone = Arc::new(renaming(&[]));
        let phone = pictures().with_node("/DCIM/sub/empty", file(b""));
        let sides = sides(&[], phone).with_server(&zone);

        let report = sides.run(&copy_to_server(&["/DCIM"]), &answers(Vec::new())).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let copied = |path: &Path| Path::new("/dst").join(path.strip_prefix("/").unwrap());
        for (path, node) in sides.phone.files() {
            assert_eq!(zone.files().get(&copied(&path)), Some(&node), "{}", path.display());
        }
        assert_eq!(zone.files().len(), sides.phone.files().len() + 1);
        sides.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn keep_both_is_numbered_on_the_phone() {
        let zone =
            Arc::new(renaming(&[("/dst/a.jpg", b"old")]).ignoring_case().with_node("/dst/A (2).JPG", file(b"2")));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::KeepBoth)]);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(bytes_at(&zone, "/dst/a (3).jpg").as_deref(), Some(&b"abc"[..]));
        assert_eq!(bytes_at(&zone, "/dst/a.jpg").as_deref(), Some(&b"old"[..]));
        assert_eq!(listed(&zone), ["A (2).JPG", "a (3).jpg", "a.jpg"]);
        zone.assert_kept();
    }

    #[test]
    fn keep_both_beside_two_entries_of_one_file_touches_neither() {
        let zone = renaming(&[("/dst/a.jpg", b"old")]).ignoring_case().with_second_entry("/dst/a.jpg", "A.JPG");
        let zone = Arc::new(zone);

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::KeepBoth)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(listed(&zone), ["A.JPG", "a (2).jpg", "a.jpg"]);
        assert_eq!(bytes_at(&zone, "/dst/a.jpg").as_deref(), Some(&b"old"[..]));
        assert_eq!(bytes_at(&zone, "/dst/a (2).jpg").as_deref(), Some(&b"abc"[..]));
        zone.assert_kept();
    }
}
