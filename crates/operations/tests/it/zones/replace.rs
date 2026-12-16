//! A file that takes the place of another on a zone that renames and whose answers prove nothing, as a phone's: by two
//! renames, the old one last. What each stop leaves there, under which names, and what is said of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, CoreKey, FieldValue, LineKind, OPERATION_ZONE_GONE, OperationError,
    OperationReport, REPORT_FAILED_BEING_WRITTEN, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_VERIFY,
    REPORT_KEPT_RENAMED, REPORT_KEPT_REPLACED, REPORT_LEFT_REPLACING, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_ONE_FILE,
    REPORT_SKIPPED_TWIN, ReportLine, SourceError, Text, TextArg, ZoneError, ZoneFiles, core_text,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind,
    remove_item,
};

use super::support::{SERVER_NAME, copy_to_server, failed, failed_with, file, kept, renaming, sides};
use super::to_phone::{
    BIG, HIDDEN, answers, beside, bytes_at, copied, either, for_all, left, listed, look_after_with, odd, pictures,
    removed, rename, sent, watched,
};
use crate::copying::{cancelled, key, line};
use crate::support::confirm;

/// The name at which `/DCIM/a.jpg` lands, and which the old file has.
const TARGET: &str = "/dst/a.jpg";

/// The hidden name of the old file in the first run.
const OLD: &str = "/dst/.a.jpg.ccold-1-1";

/// The first free name beside it.
const VISIBLE: &str = "/dst/a (2).jpg";

const BOTH: [&str; 2] = ["/DCIM/a.jpg", "/DCIM/b.jpg"];

/// The old file `/dst/a.jpg`, of the bytes `old`.
fn old() -> MemoryZoneFiles {
    renaming(&[(TARGET, b"old")])
}

/// `/DCIM/a.jpg` and `/DCIM/b.jpg` copied, the first one answered Replace; `then` is answered after it.
fn replaced(zone: &Arc<MemoryZoneFiles>, then: Vec<ScriptedReply>) -> (Result<OperationReport, OperationError>, usize) {
    let (ran, asked) = copied(zone, &BOTH, [vec![key(AnswerKey::Replace)], then].concat());
    (ran.result, asked)
}

/// The number of the first look after `act` in a Replace by which nothing goes wrong.
fn look_after(act: &ZoneCall) -> usize {
    look_after_with(act, old(), &BOTH, vec![key(AnswerKey::Replace)])
}

fn kept_at(at: &str) -> ReportLine {
    kept(REPORT_KEPT_REPLACED, "a.jpg", Path::new(at))
}

fn moved_to(at: &str) -> ReportLine {
    kept(REPORT_KEPT_RENAMED, "a.jpg", Path::new(at))
}

fn changed() -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")
}

fn unknown(name: &str) -> ReportLine {
    failed_with(&ZoneError::Unconfirmed, name, SERVER_NAME)
}

/// The line of a replacement that was cut.
fn cut(old: &str, new: &str) -> ReportLine {
    let path = |path: &str| TextArg::Path(path.to_owned());
    let text = core_text(REPORT_LEFT_REPLACING)
        .with("name", TextArg::Text("a.jpg".to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
        .with("old", path(old))
        .with("new", path(new));
    ReportLine { kind: LineKind::Failed, text }
}

fn company(key_of_line: CoreKey, other: &str) -> ReportLine {
    let text = core_text(key_of_line)
        .with("name", TextArg::Text("a.jpg".to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
        .with("other", TextArg::Text(other.to_owned()));
    ReportLine { kind: LineKind::Skipped, text }
}

fn silent() -> Text {
    Text::new(SourceError::Silent.text())
}

/// The file at `path` on the disk of `zone`.
#[track_caller]
fn holds(zone: &MemoryZoneFiles, path: &str, bytes: &[u8]) {
    assert_eq!(bytes_at(zone, path).as_deref(), Some(bytes), "{path}: {:?}", zone.files());
}

/// An app takes the entry at `path` away.
fn take(zone: &MemoryZoneFiles, path: &str) {
    let there = zone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    remove_item(zone, &there).unwrap();
}

/// The removals among the acts.
fn removals(zone: &MemoryZoneFiles) -> Vec<ZoneCall> {
    zone.acts().into_iter().filter(|act| matches!(act, ZoneCall::Remove(_))).collect()
}

fn put_aside() -> ZoneCall {
    rename(TARGET, OLD)
}

fn placed() -> ZoneCall {
    rename(HIDDEN, TARGET)
}

mod negative {
    use super::*;

    #[test]
    fn a_send_not_read_back_replaces_nothing() {
        let zone = Arc::new(old().unplugged_at(ZoneCallKind::Look, look_after(&sent(HIDDEN, 3))));

        let (reason, report) = failed(replaced(&zone, Vec::new()).0);

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(report.lines, [left("a.jpg", HIDDEN), failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME)]);
        holds(&zone, TARGET, b"old");
        holds(&zone, HIDDEN, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn a_short_object_never_replaces() {
        let short = ZoneError::Failed { kind: "not-as-sent".to_owned() };
        let zone = Arc::new(old().stopping_after(2, short.clone(), LeftBehind::TheItem));

        let report = replaced(&zone, vec![key(AnswerKey::Skip)]).0.unwrap();

        let text = short.text("a.jpg", SERVER_NAME);
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(zone.acts()[..2], [sent(HIDDEN, 2), removed(HIDDEN)]);
        assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_verify_mismatch_never_replaces() {
        let zone = watched(ZoneCallKind::Open, 1, old, |zone| zone.write_over(HIDDEN, file(b"abX")));
        let sides = beside(&zone);
        let verify = confirm(&[("verify", FieldValue::Check(true))]);
        let questions = ScriptedQuestions::new(vec![verify, key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")]);
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)]);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_zone_lost_before_the_first_rename_was_replacing_nothing() {
        let gone = (core_text(OPERATION_ZONE_GONE), ZoneError::Gone, vec![left("a.jpg", HIDDEN)]);
        let no_answer = (silent(), ZoneError::Silent, Vec::new());
        // The proof of the old one, and the last look at it before its rename.
        let look = look_after(&put_aside()) - 1;
        for (zone, (reason, error, named)) in [
            (old().unplugged_at(ZoneCallKind::Open, 1), gone.clone()),
            (old().unplugged_at(ZoneCallKind::Look, look), gone),
            (old().failing(ZoneCallKind::Open, ZoneError::Silent), no_answer.clone()),
            (old().failing_at(ZoneCallKind::Look, look, ZoneError::Silent), no_answer),
        ] {
            let zone = Arc::new(zone);

            let (said, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(said, reason);
            assert_eq!(report.lines, [named, vec![failed_with(&error, "a.jpg", SERVER_NAME)]].concat());
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)]);
            holds(&zone, TARGET, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_refused_first_rename_keeps_the_old_one() {
        let refused = || old().failing(ZoneCallKind::Rename, odd());

        let zone = Arc::new(refused());
        let (result, asked) = replaced(&zone, vec![key(AnswerKey::Skip)]);
        let text = odd().text("a.jpg", SERVER_NAME);
        assert_eq!(result.unwrap().lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(asked, 3);
        assert_eq!(zone.acts()[..3], [sent(HIDDEN, 3), put_aside(), removed(HIDDEN)]);
        assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();

        // Tried again, the old one gets a hidden name that was never tried.
        let zone = Arc::new(refused());
        let report = replaced(&zone, vec![key(AnswerKey::Retry), key(AnswerKey::Replace)]).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert!(zone.acts().contains(&rename(TARGET, "/dst/.a.jpg.ccold-1-2")));
        assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
        holds(&zone, TARGET, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn a_lost_first_rename_names_both_files() {
        for (zone, reason) in [
            (old().losing_the_answer(ZoneCallKind::Rename, 1), silent()),
            (old().unplugged_at(ZoneCallKind::Rename, 1), core_text(OPERATION_ZONE_GONE)),
            (old().failing(ZoneCallKind::Rename, ZoneError::Silent), silent()),
            (old().failing(ZoneCallKind::Rename, ZoneError::Busy), Text::new(SourceError::Busy.text())),
            (old().failing(ZoneCallKind::Rename, ZoneError::Locked), Text::new(SourceError::Locked.text())),
        ] {
            let zone = Arc::new(zone);

            let (said, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(said, reason);
            assert_eq!(
                (report.items_done, &report.lines[..]),
                (0, &[either("a.jpg", TARGET, OLD), left("a.jpg", HIDDEN)][..])
            );
            // Nothing more is sent.
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), put_aside()]);
            holds(&zone, HIDDEN, b"abc");
            assert_eq!(zone.files().len(), 3);
            zone.assert_kept();
        }
    }

    #[test]
    fn an_unplug_between_the_renames_names_both_files() {
        // Until it was read there the old one may be at either name; from then on the new one may, once it was sent
        // for.
        let unread = || vec![either("a.jpg", TARGET, OLD), left("a.jpg", HIDDEN)];
        for (zone, acts, lines) in [
            (old().unplugged_at(ZoneCallKind::Look, look_after(&put_aside())), vec![put_aside()], unread()),
            (old().unplugged_at(ZoneCallKind::Open, 2), vec![put_aside()], unread()),
            (
                old().unplugged_at(ZoneCallKind::Rename, 2),
                vec![put_aside(), placed()],
                vec![kept_at(OLD), either("a.jpg", HIDDEN, TARGET)],
            ),
        ] {
            let zone = Arc::new(zone);

            let (reason, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
            assert_eq!((report.items_done, report.lines), (0, lines));
            assert_eq!(zone.acts()[1..], acts);
            holds(&zone, OLD, b"old");
            holds(&zone, HIDDEN, b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_refused_second_rename_gives_the_old_one_its_name() {
        let zone = Arc::new(old().failing_at(ZoneCallKind::Rename, 2, odd()));

        let (result, asked) = replaced(&zone, vec![key(AnswerKey::Skip)]);

        let text = odd().text("a.jpg", SERVER_NAME);
        assert_eq!(result.unwrap().lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(asked, 3);
        let acts = [sent(HIDDEN, 3), put_aside(), placed(), rename(OLD, TARGET), removed(HIDDEN)];
        assert_eq!(zone.acts()[..5], acts);
        // It was read under its name again before the new one went.
        let calls = zone.calls();
        let at = |call: &ZoneCall| calls.iter().position(|other| other == call).unwrap();
        let after = &calls[at(&rename(OLD, TARGET))..at(&removed(HIDDEN))];
        assert!(after.contains(&ZoneCall::Open(TARGET.into())));
        assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn the_old_one_gets_its_own_name_back_whatever_case_the_new_one_has() {
        let build = || renaming(&[("/dst/A.JPG", b"old")]).ignoring_case();

        let zone = Arc::new(build().failing_at(ZoneCallKind::Rename, 2, odd()));
        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);
        assert_eq!(ran.result.unwrap().lines.len(), 1);
        assert_eq!(listed(&zone), ["A.JPG"]);
        holds(&zone, "/dst/A.JPG", b"old");
        zone.assert_kept();

        // A name beside it is its own, numbered.
        let zone = Arc::new(build().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Replace)]);
        assert_eq!(ran.result.unwrap().lines, [kept(REPORT_KEPT_REPLACED, "A.JPG", Path::new("/dst/A (2).JPG"))]);
        assert_eq!(listed(&zone), ["A (2).JPG", "a.jpg"]);
        zone.assert_kept();

        let zone = Arc::new(build());
        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::RenameExisting)]);
        assert_eq!(ran.result.unwrap().lines, []);
        assert_eq!(listed(&zone), ["A (2).JPG", "a.jpg"]);
        zone.assert_kept();
    }

    #[test]
    fn another_file_at_the_hidden_name_never_gets_the_name_of_the_old_one() {
        // Of the same size and date as the old one, which had none: only its id tells.
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        let replies = vec![key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let look = look_after_with(&placed(), refused(), &BOTH, replies);
        let zone = watched(ZoneCallKind::Look, look, refused, |zone| {
            take(zone, OLD);
            let his = MemoryNode::File { bytes: b"his".to_vec(), modified: None, protected: None };
            zone.write_over(OLD, his);
        });

        let (result, asked) = replaced(&zone, Vec::new());

        assert_eq!(result.unwrap().lines[0], either("a.jpg", TARGET, OLD));
        assert_eq!(asked, 2);
        let of_his = |act: &ZoneCall| matches!(act, ZoneCall::Rename { from, .. } if from == Path::new(OLD));
        assert!(!zone.acts().iter().any(of_his), "{:?}", zone.acts());
        holds(&zone, OLD, b"his");
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_written_to_at_its_hidden_name_is_shown_with_its_new_bytes() {
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        let replies = vec![key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let look = look_after_with(&placed(), refused(), &BOTH, replies);
        let zone = watched(ZoneCallKind::Look, look, refused, |zone| zone.write_over(OLD, file(b"precious")));

        let (result, _) = replaced(&zone, vec![key(AnswerKey::Skip)]);

        assert_eq!(result.unwrap().lines[0], kept_at(VISIBLE));
        assert!(!zone.acts().contains(&rename(OLD, TARGET)));
        holds(&zone, VISIBLE, b"precious");
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_gone_before_its_name_is_given_back_is_not_said_to_be_there() {
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        let replies = vec![key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let look = look_after_with(&placed(), refused(), &BOTH, replies);
        let zone = watched(ZoneCallKind::Look, look, refused, |zone| take(zone, OLD));

        let (result, asked) = replaced(&zone, Vec::new());

        assert_eq!(result.unwrap().lines[0], either("a.jpg", TARGET, OLD));
        assert_eq!(asked, 2);
        zone.assert_kept();
    }

    #[test]
    fn a_zone_lost_before_the_name_is_given_back_says_where_both_are() {
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        let replies = vec![key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let look = look_after_with(&placed(), refused(), &BOTH, replies);
        let zone = Arc::new(refused().unplugged_at(ZoneCallKind::Look, look));

        let (reason, report) = failed(replaced(&zone, Vec::new()).0);

        assert_eq!((reason, report.lines), (core_text(OPERATION_ZONE_GONE), vec![cut(OLD, HIDDEN)]));
        holds(&zone, OLD, b"old");
        holds(&zone, HIDDEN, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn a_new_one_of_the_same_first_bytes_and_another_size_removes_nothing() {
        let longer = file(&vec![7; BIG + 1]);
        let zone = renaming(&[("/dst/big.bin", b"old")]).written_over_as(ZoneCallKind::Rename, 2, longer);
        let zone = Arc::new(zone);

        let (ran, _) = copied(&zone, &["/DCIM/big.bin"], vec![key(AnswerKey::Replace)]);

        assert_eq!(ran.result.unwrap().items_done, 0);
        holds(&zone, "/dst/big (2).bin", b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_second_rename_done_on_the_disk_alone_names_both_places_of_the_new_one() {
        let zone = Arc::new(old().changing_the_disk_alone(ZoneCallKind::Rename, 2));

        let (result, asked) = replaced(&zone, Vec::new());

        assert_eq!(result.unwrap().lines, [kept_at(VISIBLE), either("a.jpg", HIDDEN, TARGET), changed()]);
        assert_eq!(asked, 2);
        assert_eq!(removals(&zone), []);
        holds(&zone, VISIBLE, b"old");
        holds(&zone, TARGET, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_whose_name_is_too_long_for_a_number_is_named_where_it_hides() {
        // 251 bytes: hidden it is cut, numbered it would be longer than the zone takes.
        let name = format!("{}.jpg", "n".repeat(247));
        let (target, source) = (format!("/dst/{name}"), format!("/DCIM/{name}"));
        let zone = renaming(&[(&target, b"old")]).with_facts(|facts| facts.limits.name_max = 254);
        let zone = Arc::new(zone.failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let phone = MemoryZoneFiles::new(&[]).with_node(&source, file(b"new"));
        let both = sides(&[], phone).with_server(&zone);

        let questions = answers(vec![key(AnswerKey::Replace)]);
        let report = both.run(&copy_to_server(&[&source]), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines.len()), (1, 1));
        let hidden = zone.files().into_keys().find(|path| path.to_string_lossy().contains(".ccold-")).unwrap();
        assert_eq!(report.lines, [kept(REPORT_KEPT_REPLACED, &name, &hidden)]);
        assert_eq!(zone.acts().iter().filter(|act| matches!(act, ZoneCall::Rename { .. })).count(), 2);
        holds(&zone, hidden.to_str().unwrap(), b"old");
        holds(&zone, &target, b"new");
        zone.assert_kept();
    }

    #[test]
    fn a_new_one_that_changed_gives_the_old_one_its_name() {
        // Written over by an app between the renames: no longer the copy that was checked.
        let zone = watched(ZoneCallKind::Rename, 2, old, |zone| zone.write_over(HIDDEN, file(b"longer")));

        let (result, asked) = replaced(&zone, Vec::new());

        assert_eq!(result.unwrap().lines, [left("a.jpg", HIDDEN), changed()]);
        assert_eq!(asked, 2);
        holds(&zone, TARGET, b"old");
        holds(&zone, HIDDEN, b"longer");
        zone.assert_kept();
    }

    #[test]
    fn a_name_taken_between_the_renames_loses_nothing() {
        let zone = Arc::new(old().adding_before(ZoneCallKind::Rename, 2, TARGET, file(b"his")));

        let (result, asked) = replaced(&zone, Vec::new());

        let exists = line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg");
        assert_eq!(result.unwrap().lines, [kept_at(VISIBLE), exists]);
        assert_eq!(asked, 2);
        holds(&zone, TARGET, b"his");
        holds(&zone, VISIBLE, b"old");
        assert_eq!(listed(&zone), ["a (2).jpg", "a.jpg", "b.jpg"]);
        assert_eq!(removals(&zone), [removed(HIDDEN)]);
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_that_gets_no_name_back_is_named_with_the_new_one() {
        // Neither its own name nor a visible one: the new one is not removed beside it, as it is whole.
        let refused = || (2..=3).fold(old(), |zone, nth| zone.failing_at(ZoneCallKind::Rename, nth, odd()));

        let zone = Arc::new(refused().failing_at(ZoneCallKind::Rename, 4, odd()));
        let (result, asked) = replaced(&zone, Vec::new());
        let text = odd().text("a.jpg", SERVER_NAME);
        assert_eq!(result.unwrap().lines, [cut(OLD, HIDDEN), ReportLine { kind: LineKind::Failed, text }]);
        assert_eq!((asked, removals(&zone)), (2, Vec::new()));
        holds(&zone, OLD, b"old");
        holds(&zone, HIDDEN, b"abc");
        zone.assert_kept();

        let zone = Arc::new(refused());
        let report = replaced(&zone, vec![key(AnswerKey::Skip)]).0.unwrap();
        assert_eq!(report.lines[0], kept_at(VISIBLE));
        holds(&zone, VISIBLE, b"old");
        assert_eq!(listed(&zone), ["a (2).jpg", "b.jpg"]);
        zone.assert_kept();
    }

    #[test]
    fn a_zone_lost_while_the_name_is_given_back_names_both_files() {
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        for zone in [
            refused().losing_the_answer(ZoneCallKind::Rename, 3),
            refused().unplugged_at(ZoneCallKind::Rename, 3),
            refused().unplugged_at(ZoneCallKind::Open, 3),
        ] {
            let zone = Arc::new(zone);

            let (_, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(report.lines, [either("a.jpg", TARGET, OLD), left("a.jpg", HIDDEN)]);
            assert_eq!(removals(&zone), []);
            holds(&zone, HIDDEN, b"abc");
            assert!(
                zone.files().values().any(|node| matches!(node, MemoryNode::File { bytes, .. } if bytes == b"old"))
            );
            zone.assert_kept();
        }
    }

    #[test]
    fn a_name_given_back_in_the_list_alone_is_taken_by_nobody() {
        let refused = || old().failing_at(ZoneCallKind::Rename, 2, odd());
        let alone = Arc::new(refused().changing_the_list_alone(ZoneCallKind::Rename, 3));

        let (result, asked) = replaced(&alone, Vec::new());

        let text = odd().text("a.jpg", SERVER_NAME);
        assert_eq!(result.unwrap().lines, [either("a.jpg", TARGET, OLD), ReportLine { kind: LineKind::Failed, text }]);
        assert_eq!(asked, 2);
        holds(&alone, OLD, b"old");
        alone.assert_kept();
    }

    #[test]
    fn a_lost_second_rename_never_removes_the_old_one() {
        for (zone, reason) in [
            (old().losing_the_answer(ZoneCallKind::Rename, 2), silent()),
            (old().failing_at(ZoneCallKind::Rename, 2, ZoneError::Silent), silent()),
            (old().failing_at(ZoneCallKind::Rename, 2, ZoneError::Busy), Text::new(SourceError::Busy.text())),
        ] {
            let zone = Arc::new(zone);

            let (said, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(said, reason);
            assert_eq!(
                (report.items_done, &report.lines[..]),
                (0, &[kept_at(OLD), either("a.jpg", HIDDEN, TARGET)][..])
            );
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), put_aside(), placed()]);
            holds(&zone, OLD, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_zone_lost_before_the_new_one_was_read_never_removes_the_old_one() {
        let look = look_after(&placed());
        for zone in [
            old().unplugged_at(ZoneCallKind::Look, look),
            old().unplugged_at(ZoneCallKind::Open, 3),
            old().failing_at(ZoneCallKind::Open, 3, ZoneError::Silent),
        ] {
            let zone = Arc::new(zone);

            let (_, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(
                (report.items_done, &report.lines[..]),
                (0, &[kept_at(OLD), either("a.jpg", HIDDEN, TARGET)][..])
            );
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), put_aside(), placed()]);
            holds(&zone, OLD, b"old");
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn the_old_one_stays_when_the_new_one_is_not_seen() {
        // Another program's file in its place, and nothing.
        let swapped: [fn(&MemoryZoneFiles); 2] = [
            |zone| {
                take(zone, TARGET);
                zone.write_over(TARGET, file(b"his own"));
            },
            |zone| take(zone, TARGET),
        ];
        for act in swapped {
            let zone = watched(ZoneCallKind::Look, look_after(&placed()), old, act);

            let (result, asked) = replaced(&zone, Vec::new());

            assert_eq!(result.unwrap().lines, [kept_at(VISIBLE), changed()]);
            assert_eq!(asked, 2);
            holds(&zone, VISIBLE, b"old");
            assert!(!zone.acts().contains(&rename(OLD, TARGET)));
            zone.assert_kept();
        }
    }

    #[test]
    fn an_old_one_renamed_in_the_list_alone_is_never_written_over() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let alone = || old().changing_the_list_alone(ZoneCallKind::Rename, 1).with_leftover_acts(acts);
            for (answer, aside) in [(AnswerKey::Replace, OLD), (AnswerKey::RenameExisting, VISIBLE)] {
                let zone = Arc::new(alone());

                // Every question of an error would be answered Retry: none is asked.
                let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(answer), key(AnswerKey::Retry)]);

                assert_eq!(asked, 2, "{acts:?}, {answer:?}");
                let back = acts == LeftoverActs::Done;
                let lines = if back { vec![changed()] } else { vec![either("a.jpg", TARGET, aside), changed()] };
                assert_eq!(ran.result.unwrap().lines, lines, "{acts:?}");
                holds(&zone, TARGET, b"old");
                let renames = [rename(TARGET, aside), rename(aside, TARGET)];
                assert_eq!(zone.acts(), [vec![sent(HIDDEN, 3)], renames.to_vec(), vec![removed(HIDDEN)]].concat());
                let there = Path::new(aside).file_name().unwrap().to_str().unwrap();
                assert_eq!(listed(&zone), [if back { "a.jpg" } else { there }]);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_name_that_is_free_in_the_list_alone_is_taken_by_no_later_item() {
        // Two spellings of one name on the zone: the second source lands where the old file lies unlisted.
        let (composed, parted) = ("r\u{e9}.jpg", "re\u{301}.jpg");
        let target = format!("/dst/{composed}");
        let zone = renaming(&[(&target, b"old")]).ignoring_case();
        let zone = Arc::new(zone.changing_the_list_alone(ZoneCallKind::Rename, 1));
        let from = [composed, parted].map(|name| format!("/DCIM/{name}"));
        let phone = from.iter().fold(MemoryZoneFiles::new(&[]), |phone, path| phone.with_node(path, file(b"new")));
        let both = sides(&[], phone).with_server(&zone);

        let items = [from[0].as_str(), &from[1]];
        let report = both.run(&copy_to_server(&items), &answers(vec![for_all(AnswerKey::Replace)])).result.unwrap();

        assert_eq!(report.lines.last(), Some(&line(LineKind::Failed, REPORT_FAILED_EXISTS, parted)));
        assert_eq!(report.items_done, 0);
        holds(&zone, &target, b"old");
        zone.assert_kept();

        // Nor is it the free name of another one.
        let zone = renaming(&[(VISIBLE, b"old"), (TARGET, b"first")]);
        let zone = Arc::new(zone.changing_the_list_alone(ZoneCallKind::Rename, 1));
        let phone = pictures().with_node("/DCIM/a (2).jpg", file(b"second"));
        let both = sides(&[], phone).with_server(&zone);
        let replies = answers(vec![key(AnswerKey::Replace), key(AnswerKey::KeepBoth)]);
        let report = both.run(&copy_to_server(&["/DCIM/a (2).jpg", "/DCIM/a.jpg"]), &replies).result.unwrap();
        assert_eq!(report.items_done, 1);
        holds(&zone, VISIBLE, b"old");
        holds(&zone, "/dst/a (3).jpg", b"abc");
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_that_cannot_be_read_under_its_new_name_stops_the_item() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let zone =
                watched(ZoneCallKind::Open, 2, move || old().with_leftover_acts(acts), |zone| zone.lose_file(OLD));

            let (result, asked) = replaced(&zone, Vec::new());

            // Also when its name is called given back: it is not read there either.
            assert_eq!(result.unwrap().lines, [either("a.jpg", TARGET, OLD), changed()]);
            assert_eq!(asked, 2);
            assert!(!zone.acts().contains(&placed()));
            assert_eq!(bytes_at(&zone, HIDDEN), None);
            zone.assert_kept();
        }
    }

    #[test]
    fn an_old_one_that_went_under_its_new_name_is_not_called_back() {
        let look = look_after(&put_aside());
        for his in [false, true] {
            let zone = watched(ZoneCallKind::Look, look, old, move |zone| {
                take(zone, OLD);
                if his {
                    zone.write_over(OLD, file(b"his"));
                }
            });

            let (result, asked) = replaced(&zone, Vec::new());

            assert_eq!(result.unwrap().lines, [either("a.jpg", TARGET, OLD), changed()]);
            assert_eq!(asked, 2);
            assert!(!zone.acts().contains(&rename(OLD, TARGET)), "another program's file never gets the name");
            assert!(!zone.acts().contains(&placed()));
            assert_eq!(bytes_at(&zone, OLD).is_some(), his);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_first_rename_that_is_only_said_names_the_old_one_when_it_cannot_be_read() {
        let only_said = || old().failing(ZoneCallKind::Rename, ZoneError::OnlySaid);

        let zone = Arc::new(only_said());
        assert_eq!(replaced(&zone, Vec::new()).0.unwrap().lines, [changed()]);
        holds(&zone, TARGET, b"old");
        assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
        zone.assert_kept();

        // Listed at its name, and its file is elsewhere: perhaps at the hidden one.
        let zone = Arc::new(old().changing_the_disk_alone(ZoneCallKind::Rename, 1));
        assert_eq!(replaced(&zone, Vec::new()).0.unwrap().lines, [either("a.jpg", TARGET, OLD), changed()]);
        holds(&zone, OLD, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_new_one_that_cannot_be_read_under_the_name_removes_nothing() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let build = move || old().with_leftover_acts(acts);
            let alone = Arc::new(build().changing_the_list_alone(ZoneCallKind::Rename, 2));
            let lost = watched(ZoneCallKind::Open, 3, build, |zone| zone.lose_file(TARGET));
            for zone in [alone, lost] {
                let (result, asked) = replaced(&zone, Vec::new());

                // The entry at the name is ours, and has no file.
                assert_eq!(result.unwrap().lines, [kept_at(VISIBLE), either("a.jpg", HIDDEN, TARGET), changed()]);
                assert_eq!(asked, 2);
                holds(&zone, VISIBLE, b"old");
                assert_eq!(removals(&zone), []);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_second_rename_that_is_only_said_never_gives_the_name_back() {
        let zone = Arc::new(old().failing_at(ZoneCallKind::Rename, 2, ZoneError::OnlySaid));

        let (result, asked) = replaced(&zone, Vec::new());

        assert_eq!(result.unwrap().lines, [kept_at(VISIBLE), changed()]);
        assert_eq!(asked, 2);
        let acts = [sent(HIDDEN, 3), put_aside(), placed(), rename(OLD, VISIBLE), removed(HIDDEN)];
        assert_eq!(zone.acts()[..5], acts);
        holds(&zone, VISIBLE, b"old");
        zone.assert_kept();
    }

    #[test]
    fn the_old_one_is_looked_at_once_more_and_asked_about_again() {
        for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
            // As its proof is read it is written over, and replaced by another file.
            let acts: [fn(&MemoryZoneFiles); 2] = [
                |zone| zone.write_over(TARGET, file(b"precious")),
                |zone| {
                    take(zone, TARGET);
                    zone.write_over(TARGET, file(b"precious"));
                },
            ];
            for act in acts {
                let zone = watched(ZoneCallKind::Open, 1, old, act);

                let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(answer), key(AnswerKey::Skip)]);

                let skipped = line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg");
                assert_eq!((ran.result.unwrap().lines, asked), (vec![skipped], 3), "{answer:?}");
                assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::Rename { .. })));
                holds(&zone, TARGET, b"precious");
                assert_eq!(listed(&zone), ["a.jpg"]);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn an_old_one_that_keeps_changing_fails_the_item() {
        let zone = Arc::new_cyclic(|zone: &std::sync::Weak<MemoryZoneFiles>| {
            (1..=3).fold(old(), |built, nth| {
                let zone = std::sync::Weak::clone(zone);
                let longer = vec![b'x'; 10 + nth];
                built.watching(ZoneCallKind::Open, nth, move || {
                    zone.upgrade().unwrap().write_over(TARGET, file(&longer));
                })
            })
        });

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Replace); 3]);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_BEING_WRITTEN, "a.jpg")]);
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)]);
        assert_eq!(listed(&zone), ["a.jpg"]);
        zone.assert_kept();
    }

    /// Company that comes to the old one as its proof is read, after the answer.
    #[track_caller]
    fn company_stops(answer: AnswerKey) {
        type Comes = fn(&MemoryZoneFiles);
        let rows: [(Comes, ReportLine); 2] = [
            (|zone| zone.add_second_entry(TARGET, "A.JPG"), company(REPORT_SKIPPED_ONE_FILE, "A.JPG")),
            (|zone| zone.add_twin(TARGET, "a.jpg [2]", file(b"twin")), company(REPORT_SKIPPED_TWIN, "a.jpg [2]")),
        ];
        for (act, said) in rows {
            let zone = watched(ZoneCallKind::Open, 1, old, act);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(answer)]);

            assert_eq!((ran.result.unwrap().lines, asked), (vec![said], 2), "{answer:?}");
            assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)]);
            assert_eq!(listed(&zone).len(), 2);
            holds(&zone, TARGET, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn company_that_comes_after_the_answer_stops_the_replacement() {
        company_stops(AnswerKey::Replace);
    }

    #[test]
    fn rename_existing_looks_at_the_old_one_once_more() {
        company_stops(AnswerKey::RenameExisting);
    }

    #[test]
    fn an_old_entry_without_its_file_costs_nothing() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
                let zone = renaming(&[]).with_leftover(TARGET, file(b"lost")).with_leftover_acts(acts);
                let zone = Arc::new(zone);

                let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(answer), key(AnswerKey::Skip)]);

                // Its read is refused, which may be tried again; or it is called done and gives nothing.
                let no_file = ZoneError::Failed { kind: "no-file".to_owned() }.text("a.jpg", SERVER_NAME);
                let refused = ReportLine { kind: LineKind::Skipped, text: no_file };
                let (said, questions) = if acts == LeftoverActs::Refused { (refused, 3) } else { (changed(), 2) };
                assert_eq!((ran.result.unwrap().lines, asked), (vec![said], questions));
                assert_eq!(zone.acts(), [sent(HIDDEN, 3), removed(HIDDEN)], "{answer:?}");
                assert_eq!(listed(&zone), ["a.jpg"]);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_source_without_its_file_replaces_nothing() {
        for (bytes, acts) in
            [(&b"abc"[..], LeftoverActs::Refused), (b"abc", LeftoverActs::Done), (b"", LeftoverActs::Refused)]
        {
            for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
                let zone = Arc::new(old());
                let phone =
                    MemoryZoneFiles::new(&[]).with_leftover("/DCIM/a.jpg", file(bytes)).with_leftover_acts(acts);
                let both = sides(&[], phone).with_server(&zone);

                let questions = answers(vec![key(answer), key(AnswerKey::Skip)]);
                let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

                assert_eq!(report.items_done, 0, "{acts:?}");
                assert_ne!(report.lines, []);
                assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::Rename { .. })));
                holds(&zone, TARGET, b"old");
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn an_old_file_that_stays_gets_a_visible_name_on_the_phone() {
        let zone = Arc::new(old().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let phone = pictures().with_node("/DCIM/a (2).jpg", file(b"second"));
        let both = sides(&[], phone).with_server(&zone);

        // Its visible name is where a later item lands: "for all" never reaches it.
        let questions = answers(vec![for_all(AnswerKey::Replace)]);
        let report = both.run(&copy_to_server(&["/DCIM/a.jpg", "/DCIM/a (2).jpg"]), &questions).result.unwrap();

        let taken = line(LineKind::Failed, REPORT_FAILED_EXISTS, "a (2).jpg");
        assert_eq!((report.items_done, report.lines), (1, vec![kept_at(VISIBLE), taken]));
        holds(&zone, TARGET, b"abc");
        holds(&zone, VISIBLE, b"old");
        assert_eq!(listed(&zone), ["a (2).jpg", "a.jpg"]);
        zone.assert_kept();
    }

    #[test]
    fn an_old_file_that_can_be_neither_removed_nor_shown_is_named_where_it_hides() {
        let no = || old().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied);

        let zone = Arc::new(no().failing_at(ZoneCallKind::Rename, 3, odd()));
        let report = replaced(&zone, Vec::new()).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, vec![kept_at(OLD)]));
        holds(&zone, OLD, b"old");
        zone.assert_kept();

        // Shown in the list alone: named at both, as the list has it at one and the disk at the other.
        let zone = Arc::new(no().changing_the_list_alone(ZoneCallKind::Rename, 3));
        let report = replaced(&zone, Vec::new()).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, vec![either("a.jpg", OLD, VISIBLE)]));
        holds(&zone, OLD, b"old");
        zone.assert_kept();

        // Nobody says whether it got the name.
        let zone = Arc::new(no().losing_the_answer(ZoneCallKind::Rename, 3));
        let (reason, report) = failed(replaced(&zone, Vec::new()).0);
        assert_eq!((reason, report.items_done), (silent(), 1));
        assert_eq!(report.lines, [either("a.jpg", OLD, VISIBLE)]);
        holds(&zone, VISIBLE, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_removal_nobody_answered_ends_the_run_after_the_item() {
        for error in [ZoneError::Silent, ZoneError::Busy] {
            let zone = Arc::new(old().failing(ZoneCallKind::Remove, error));
            let (_, report) = failed(replaced(&zone, Vec::new()).0);
            assert_eq!(report.done, [PathBuf::from("/DCIM/a.jpg")]);
            assert_eq!(report.lines, [unknown(".a.jpg.ccold-1-1")]);
            assert_eq!(removals(&zone), [removed(OLD)]);
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }

        let zone = Arc::new(old().losing_the_answer(ZoneCallKind::Remove, 1));
        let (reason, report) = failed(replaced(&zone, Vec::new()).0);
        assert_eq!((reason, report.items_done), (silent(), 1));
        assert_eq!(report.lines, [unknown(".a.jpg.ccold-1-1")]);
        zone.assert_kept();
    }

    #[test]
    fn a_removal_that_is_only_said_names_the_hidden_one() {
        let only_said = Arc::new(old().failing(ZoneCallKind::Remove, ZoneError::OnlySaid));
        // Called done, and listed on.
        let listed_on = watched(ZoneCallKind::Remove, 1, old, |zone| zone.lose_file(OLD));
        for zone in [only_said, listed_on] {
            let report = replaced(&zone, Vec::new()).0.unwrap();

            // The new one was read at its own name, so the old one is not there.
            assert_eq!((report.items_done, report.lines), (2, vec![unknown(".a.jpg.ccold-1-1")]));
            assert_eq!(removals(&zone), [removed(OLD)]);
            assert_eq!(listed(&zone), [".a.jpg.ccold-1-1", "a.jpg", "b.jpg"]);
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_old_one_that_is_not_the_one_answered_about_any_more_is_never_removed() {
        // Looked at again right before its removal: the look after the one of the new file.
        let look = look_after(&removed(OLD)) - 1;

        let written = watched(ZoneCallKind::Look, look, old, |zone| zone.write_over(OLD, file(b"precious")));
        let report = replaced(&written, Vec::new()).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, vec![kept_at(VISIBLE)]));
        holds(&written, VISIBLE, b"precious");
        assert_eq!(removals(&written), []);
        // The one that is renamed is the one that was looked at: no other look at that name comes between.
        let calls = written.calls();
        let at = calls.iter().position(|call| *call == rename(OLD, VISIBLE)).unwrap();
        let before = calls[..at].iter().rev().take_while(|call| **call != placed());
        assert_eq!(before.filter(|call| **call == ZoneCall::Look(OLD.into())).count(), 2);
        written.assert_kept();

        // Another program's file: neither removed nor renamed.
        let his = watched(ZoneCallKind::Look, look, old, |zone| {
            take(zone, OLD);
            zone.write_over(OLD, file(b"his"));
        });
        let report = replaced(&his, Vec::new()).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, vec![either("a.jpg", TARGET, OLD)]));
        holds(&his, OLD, b"his");
        his.assert_kept();

        let gone = watched(ZoneCallKind::Look, look, old, |zone| take(zone, OLD));
        let report = replaced(&gone, Vec::new()).0.unwrap();
        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        gone.assert_kept();
    }

    #[test]
    fn a_zone_lost_before_the_removal_names_the_old_one() {
        let zone = Arc::new(old().unplugged_at(ZoneCallKind::Look, look_after(&removed(OLD)) - 1));

        let (reason, report) = failed(replaced(&zone, Vec::new()).0);

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!((report.items_done, report.lines), (1, vec![kept_at(OLD)]));
        holds(&zone, OLD, b"old");
        holds(&zone, TARGET, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn a_hidden_name_already_there_is_never_taken_by_the_old_one() {
        let zone = Arc::new(renaming(&[(TARGET, b"old"), (OLD, b"keep")]));

        let report = replaced(&zone, Vec::new()).0.unwrap();

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        holds(&zone, OLD, b"keep");
        holds(&zone, TARGET, b"abc");
        assert_eq!(listed(&zone), [".a.jpg.ccold-1-1", "a.jpg", "b.jpg"]);
        zone.assert_kept();
    }

    #[test]
    fn an_item_made_room_for_that_then_fails_is_named() {
        let zone = Arc::new(old().failing_at(ZoneCallKind::Rename, 2, odd()));
        let replies = vec![key(AnswerKey::RenameExisting), key(AnswerKey::Skip)];

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], replies);

        let text = odd().text("a.jpg", SERVER_NAME);
        assert_eq!(ran.result.unwrap().lines, [moved_to(VISIBLE), ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(listed(&zone), ["a (2).jpg"]);
        holds(&zone, VISIBLE, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_rename_for_room_nobody_answered_names_both_names() {
        // It was done, or it was not: nothing of it is said as a fact.
        for (zone, at) in [
            (old().losing_the_answer(ZoneCallKind::Rename, 1), VISIBLE),
            (old().unplugged_at(ZoneCallKind::Rename, 1), TARGET),
        ] {
            let zone = Arc::new(zone);

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::RenameExisting)]);

            let (_, report) = failed(ran.result);
            assert_eq!(report.lines, [either("a.jpg", TARGET, VISIBLE), left("a.jpg", HIDDEN)]);
            holds(&zone, at, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_existing_file_this_run_renamed_is_never_replaced_by_it() {
        let zone = Arc::new(renaming(&[(TARGET, b"old"), ("/dst/b.jpg", b"older")]));
        let phone = pictures().with_node("/DCIM/a (2).jpg", file(b"second"));
        let both = sides(&[], phone).with_server(&zone);
        let questions = answers(vec![key(AnswerKey::RenameExisting), for_all(AnswerKey::Replace)]);

        let items = ["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/a (2).jpg"];
        let report = both.run(&copy_to_server(&items), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "a (2).jpg")]);
        holds(&zone, VISIBLE, b"old");
        holds(&zone, "/dst/b.jpg", b"de");
        zone.assert_kept();
    }

    #[test]
    fn a_file_that_cannot_make_room_for_a_folder_is_named_and_nothing_is_made() {
        let zone = renaming(&[("/dst/DCIM", b"old")]).changing_the_list_alone(ZoneCallKind::Rename, 1);
        let zone = Arc::new(zone);

        let (ran, _) = copied(&zone, &["/DCIM"], vec![key(AnswerKey::RenameExisting)]);

        let report = ran.result.unwrap();
        let named = either("DCIM", "/dst/DCIM", "/dst/DCIM (2)");
        assert_eq!(report.lines, [named, line(LineKind::Failed, REPORT_FAILED_CHANGED, "DCIM")]);
        assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::MakeFolder(_) | ZoneCall::WriteNew { .. })));
        holds(&zone, "/dst/DCIM", b"old");
        zone.assert_kept();
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_old_one_goes_last() {
        let (target, hidden, aside) = ("/dst/big.bin", "/dst/.big.bin.ccpart-1-1", "/dst/.big.bin.ccold-1-1");
        let before = vec![1; BIG];
        let zone = watched(
            ZoneCallKind::Rename,
            1,
            move || renaming(&[(target, &before)]),
            move |zone| holds(zone, hidden, &vec![7; BIG]),
        );

        let (ran, asked) = copied(&zone, &["/DCIM/big.bin"], vec![key(AnswerKey::Replace)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(BIG as u64)));
        assert_eq!((report.lines, asked), (Vec::new(), 2));
        let acts = [sent(hidden, BIG as u64), rename(target, aside), rename(hidden, target), removed(aside)];
        assert_eq!(zone.acts(), acts);
        let calls = zone.calls();
        let at = |call: ZoneCall| calls.iter().position(|other| *other == call).unwrap();
        let last = |path: &str| calls.iter().rposition(|call| *call == ZoneCall::Open(path.into())).unwrap();
        let [_, first, second, removal] = acts.map(at);
        assert!(first < last(aside) && last(aside) < second, "{calls:?}");
        assert!(second < last(target) && last(target) < removal, "{calls:?}");
        // The old one under both its names and the new one under its own, each read once, however long.
        assert_eq!(zone.reads(), [target, aside, target].map(PathBuf::from));
        assert_eq!(listed(&zone), ["big.bin"]);
        holds(&zone, target, &vec![7; BIG]);
        zone.assert_kept();
    }

    #[test]
    fn a_cancel_in_a_replacement_waits_for_its_end() {
        for (kind, nth) in [(ZoneCallKind::Rename, 1), (ZoneCallKind::Rename, 2), (ZoneCallKind::Remove, 1)] {
            let token = CancelToken::new();
            let cancel = token.clone();
            let zone = Arc::new(old().watching(kind, nth, move || cancel.cancel()));
            let both = beside(&zone);

            let questions = answers(vec![key(AnswerKey::Replace)]);
            let ran = both.run_with(&token, &copy_to_server(&BOTH), &questions, |_, _| {});

            let report = cancelled(ran.result);
            assert_eq!((report.done, report.lines), (vec![PathBuf::from("/DCIM/a.jpg")], Vec::new()));
            assert_eq!(listed(&zone), ["a.jpg"]);
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_old_one_that_went_after_the_answer_leaves_a_free_name() {
        // As its proof is read, and right before its rename.
        for kind in [ZoneCallKind::Open, ZoneCallKind::Rename] {
            let zone = watched(kind, 1, old, |zone| take(zone, TARGET));

            let (result, asked) = replaced(&zone, Vec::new());

            let report = result.unwrap();
            assert_eq!((report.items_done, report.lines, asked), (2, Vec::new(), 2));
            holds(&zone, TARGET, b"abc");
            assert_eq!(listed(&zone), ["a.jpg", "b.jpg"]);
            zone.assert_kept();
        }
    }

    #[test]
    fn the_existing_file_is_renamed_and_read_before_the_new_one_takes_its_name() {
        let zone = Arc::new(old());

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::RenameExisting)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(zone.acts(), [sent(HIDDEN, 3), rename(TARGET, VISIBLE), placed()]);
        assert_eq!(zone.reads(), [TARGET, VISIBLE, TARGET].map(PathBuf::from));
        holds(&zone, TARGET, b"abc");
        holds(&zone, VISIBLE, b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_file_makes_room_for_a_folder_and_a_folder_for_a_file() {
        let zone = Arc::new(renaming(&[("/dst/DCIM", b"old")]));
        let (ran, _) = copied(&zone, &["/DCIM"], vec![key(AnswerKey::RenameExisting)]);
        assert_eq!((ran.result.unwrap().lines, listed(&zone)), (Vec::new(), vec!["DCIM".into(), "DCIM (2)".into()]));
        holds(&zone, "/dst/DCIM (2)", b"old");
        holds(&zone, "/dst/DCIM/a.jpg", b"abc");
        zone.assert_kept();

        let zone = Arc::new(renaming(&[("/dst/a.jpg/inside", b"old")]));
        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::RenameExisting)]);
        assert_eq!(ran.result.unwrap().lines, []);
        holds(&zone, TARGET, b"abc");
        holds(&zone, "/dst/a.jpg (2)/inside", b"old");
        zone.assert_kept();
    }

    #[test]
    fn replaces_every_file_of_a_tree() {
        let zone = renaming(&[("/dst/DCIM/a.jpg", b"old"), ("/dst/DCIM/b.jpg", b""), ("/dst/DCIM/other", b"his")]);
        let zone = Arc::new(zone);

        let (ran, asked) = copied(&zone, &["/DCIM"], vec![for_all(AnswerKey::Replace)]);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines, asked), (1, Vec::new(), 2));
        for (path, bytes) in [("a.jpg", &b"abc"[..]), ("b.jpg", b"de"), ("other", b"his")] {
            holds(&zone, &format!("/dst/DCIM/{path}"), bytes);
        }
        assert!(!zone.files().keys().any(|path| path.to_string_lossy().contains(".cc")), "{:?}", zone.files());
        zone.assert_kept();
    }
}
