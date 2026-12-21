//! A file that is copied to a zone that cannot rename: written under its real name, and for a Replace only after the
//! old one was deleted, which a question of its own asks. What each stop leaves there and what is said of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, CoreKey, FieldValue, LineKind, OPERATION_ZONE_GONE, OperationError,
    OperationReport, QUESTION_DELETE_FIRST_TITLE, QuestionBody, QuestionId, QuestionView, REPORT_DELETED_FIRST,
    REPORT_DELETED_FIRST_UNKNOWN, REPORT_FAILED_CANCELLED, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS,
    REPORT_FAILED_STILL_LISTED, REPORT_FAILED_VERIFY, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED,
    REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_TWIN, ReportLine, SourceError, Text, TextArg, ZoneError, ZoneFiles,
    core_text,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind, remove_item,
};

use super::support::{SERVER_NAME, copy_to_server, dated, direct, failed, failed_with, file, sides};
use super::to_phone::{
    BIG, answers, beside, bytes_at, copied, for_all, left, listed, look_after_with, odd, pictures, removed, sent,
    watched,
};
use crate::copying::{cancelled, key, line};
use crate::support::confirm;

/// The name at which `/DCIM/a.jpg` lands, and which the old file has.
const TARGET: &str = "/dst/a.jpg";

const ONE: [&str; 1] = ["/DCIM/a.jpg"];

const BOTH: [&str; 2] = ["/DCIM/a.jpg", "/DCIM/b.jpg"];

/// The old file `/dst/a.jpg`, of the bytes `old`.
fn old() -> MemoryZoneFiles {
    direct(&[(TARGET, b"old")])
}

/// Replace, then Delete the old one.
fn deleting() -> Vec<ScriptedReply> {
    vec![key(AnswerKey::Replace), key(AnswerKey::Replace)]
}

/// `BOTH` copied, the old file answered Replace and Delete the old one; `then` is answered after it. The result, and
/// how many questions came.
fn replaced(zone: &Arc<MemoryZoneFiles>, then: Vec<ScriptedReply>) -> (Result<OperationReport, OperationError>, usize) {
    let (ran, asked) = copied(zone, &BOTH, [deleting(), then].concat());
    (ran.result, asked)
}

/// The number of the first look after `act` when `items` are copied, the first one a Replace by which nothing goes
/// wrong.
fn look_after(act: &ZoneCall, items: &[&str]) -> usize {
    look_after_with(act, old(), items, deleting())
}

/// The number of the question for the facts that is the last before the old one is deleted.
fn the_room_is_asked() -> usize {
    let zone = Arc::new(old());
    replaced(&zone, Vec::new()).0.unwrap();
    let calls = zone.calls();
    let until = calls.iter().position(|call| *call == removed(TARGET)).unwrap();
    calls[..until].iter().filter(|call| **call == ZoneCall::Facts).count()
}

fn changed() -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")
}

/// The line of an old file that is gone while the new one was not written.
fn deleted_first() -> ReportLine {
    line(LineKind::Failed, REPORT_DELETED_FIRST, "a.jpg")
}

/// As `deleted_first`, where nobody said whether the new one was written.
fn not_known() -> ReportLine {
    line(LineKind::Failed, REPORT_DELETED_FIRST_UNKNOWN, "a.jpg")
}

/// The lines of a copy that was cancelled after the old file was deleted.
fn not_written() -> Vec<ReportLine> {
    vec![deleted_first(), line(LineKind::Failed, REPORT_FAILED_CANCELLED, "a.jpg")]
}

/// The line of an old file that is listed on after its delete.
fn still_listed() -> ReportLine {
    let text = core_text(REPORT_FAILED_STILL_LISTED)
        .with("name", TextArg::Text("a.jpg".to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
    ReportLine { kind: LineKind::Failed, text }
}

fn company(key_of_line: CoreKey, other: &str) -> ReportLine {
    let text = core_text(key_of_line)
        .with("name", TextArg::Text("a.jpg".to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()))
        .with("other", TextArg::Text(other.to_owned()));
    ReportLine { kind: LineKind::Skipped, text }
}

#[track_caller]
fn holds(zone: &MemoryZoneFiles, path: &str, bytes: &[u8]) {
    assert_eq!(bytes_at(zone, path).as_deref(), Some(bytes), "{path}: {:?}", zone.files());
}

/// An app takes the entry at `path` away.
fn take(zone: &MemoryZoneFiles, path: &str) {
    let there = zone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    remove_item(zone, &there).unwrap();
}

/// Every question as the user sees it.
fn shown(questions: &ScriptedQuestions) -> Vec<QuestionView> {
    questions.questions().iter().map(|question| question.view(QuestionId::new(1))).collect()
}

fn asks_to_delete(view: &QuestionView) -> bool {
    view.title.key().as_str() == QUESTION_DELETE_FIRST_TITLE.as_str()
}

mod negative {
    use super::*;

    #[test]
    fn replace_for_all_still_asks_to_delete_first() {
        let zone = Arc::new(direct(&[(TARGET, b"old"), ("/dst/b.jpg", b"older")]));
        let before = zone.files();
        let both = beside(&zone);
        let questions = answers(vec![for_all(AnswerKey::Replace), key(AnswerKey::Skip), key(AnswerKey::Skip)]);

        let report = both.run(&copy_to_server(&BOTH), &questions).result.unwrap();

        let shown = shown(&questions);
        assert_eq!(shown.iter().map(asks_to_delete).collect::<Vec<_>>(), [false, false, true, true]);
        assert!(shown[2..].iter().all(|view| view.default == AnswerKey::Skip));
        let skipped = |name| line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, name);
        assert_eq!((report.items_done, report.lines), (0, vec![skipped("a.jpg"), skipped("b.jpg")]));
        assert_eq!((zone.acts(), zone.files()), (Vec::new(), before));
        zone.assert_kept();
    }

    #[test]
    fn skip_keeps_the_old_one() {
        let zone = Arc::new(old());

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);

        let skipped = line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg");
        assert_eq!((ran.result.unwrap().lines, asked), (vec![skipped], 3));
        assert_eq!(zone.acts(), []);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn cancel_on_the_question_deletes_nothing() {
        let zone = Arc::new(old());

        let (ran, _) = copied(&zone, &BOTH, vec![key(AnswerKey::Replace), key(AnswerKey::Cancel)]);

        assert_eq!(cancelled(ran.result).lines, []);
        assert_eq!(zone.acts(), []);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn rename_existing_is_not_offered() {
        // Nor for a file that meets a folder.
        for zone in [old(), direct(&[("/dst/a.jpg/inside", b"old")])] {
            let zone = Arc::new(zone);
            let both = beside(&zone);
            let questions = answers(vec![key(AnswerKey::Cancel)]);

            cancelled(both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result);

            let conflict = &shown(&questions)[1];
            assert!(matches!(conflict.body, QuestionBody::Conflict { .. }));
            let offered: Vec<AnswerKey> = conflict.answers.iter().map(|answer| answer.key).collect();
            assert!(offered.contains(&AnswerKey::KeepBoth), "{offered:?}");
            assert!(!offered.contains(&AnswerKey::RenameExisting), "{offered:?}");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_under_the_real_name_removes_what_was_sent() {
        let zone = Arc::new(direct(&[]));
        let both = beside(&zone);

        let ran = both.run_told(&copy_to_server(&["/DCIM/big.bin"]), &answers(Vec::new()), |told, token| {
            if told.bytes_done > ByteSize::new(0) {
                token.cancel();
            }
        });

        let report = cancelled(ran.result);
        assert_eq!((report.items_done, report.bytes_done, report.lines), (0, ByteSize::new(0), Vec::new()));
        assert_eq!(zone.acts(), [sent("/dst/big.bin", 64 * 1024), removed("/dst/big.bin")]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        both.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn an_unplug_under_the_real_name_is_named() {
        for error in [ZoneError::Gone, ZoneError::Silent] {
            let zone = Arc::new(direct(&[]).stopping_after(2, error.clone(), LeftBehind::Unknown));

            let (ran, _) = copied(&zone, &BOTH, Vec::new());

            let (_, report) = failed(ran.result);
            assert_eq!(report.lines, [left("a.jpg", TARGET), failed_with(&error, "a.jpg", SERVER_NAME)]);
            assert_eq!(report.items_done, 0);
            // Never looked for by its name, never removed.
            assert_eq!(zone.acts(), [sent(TARGET, 2)]);
            zone.assert_kept();
        }
    }

    /// `/DCIM/a.jpg` of `phone` is not read to its first bytes: what is said, and the old file is untouched.
    #[track_caller]
    fn nothing_deleted(phone: MemoryZoneFiles, then: Vec<ScriptedReply>) -> Vec<ReportLine> {
        let zone = Arc::new(old());
        let both = sides(&[], phone).with_server(&zone);
        let questions = answers([deleting(), then].concat());

        let ended = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result;

        let lines = match ended {
            Ok(report) => report.lines,
            Err(OperationError::Cancelled { report } | OperationError::Failed { report, .. }) => report.lines,
            other => unreachable!("{other:?}"),
        };
        assert_eq!((zone.acts(), questions.refused()), (Vec::new(), Vec::new()));
        holds(&zone, TARGET, b"old");
        both.the_phone_is_untouched();
        zone.assert_kept();
        lines
    }

    #[test]
    fn nothing_is_deleted_before_the_source_was_read() {
        let text = odd().text("a.jpg", super::super::support::PHONE_NAME);
        let refused = pictures().failing(ZoneCallKind::Open, odd());
        let lines = nothing_deleted(refused, vec![key(AnswerKey::Skip)]);
        assert_eq!(lines, [ReportLine { kind: LineKind::Skipped, text }]);

        let gone = nothing_deleted(pictures().unplugged_at(ZoneCallKind::Open, 1), Vec::new());
        assert_eq!(gone, [failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME)]);

        // Touched while the questions waited: the plan looks first, then the attempt, then it is looked at after them.
        let phone = Arc::new_cyclic(|phone: &std::sync::Weak<MemoryZoneFiles>| {
            let phone = std::sync::Weak::clone(phone);
            pictures().watching(ZoneCallKind::Look, 3, move || {
                phone.upgrade().unwrap().write_over("/DCIM/a.jpg", file(b"other"));
            })
        });
        let zone = Arc::new(old());
        let both = sides(&[], phone).with_server(&zone);
        let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(deleting())).result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        assert_eq!(zone.acts(), []);
        both.phone.assert_kept();
        zone.assert_kept();
    }

    #[test]
    fn a_source_without_its_file_replaces_nothing() {
        for (bytes, acts) in
            [(&b"abc"[..], LeftoverActs::Refused), (b"abc", LeftoverActs::Done), (b"", LeftoverActs::Refused)]
        {
            let phone = MemoryZoneFiles::new(&[]).with_leftover("/DCIM/a.jpg", file(bytes)).with_leftover_acts(acts);

            let then = if acts == LeftoverActs::Refused { vec![key(AnswerKey::Skip)] } else { Vec::new() };
            assert_eq!(nothing_deleted(phone, then).len(), 1, "{acts:?}");
        }
    }

    #[test]
    fn nothing_is_deleted_before_the_room_is_known() {
        // The old one has 1 byte, so 3 fit from 2 free bytes on.
        let one_byte = || direct(&[(TARGET, b"1")]);
        let unknown = ZoneError::Failed { kind: "free-space-unknown".to_owned() };
        for (zone, error) in [
            (one_byte().with_facts(|facts| facts.free = Some(ByteSize::new(1))), ZoneError::NoSpace),
            (one_byte(), unknown),
        ] {
            let zone = Arc::new(zone);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], deleting());

            assert_eq!(ran.result.unwrap().lines, [failed_with(&error, "a.jpg", SERVER_NAME)]);
            assert_eq!((asked, zone.acts()), (3, Vec::new()));
            holds(&zone, TARGET, b"1");
            zone.assert_kept();
        }

        let fits = Arc::new(one_byte().with_facts(|facts| facts.free = Some(ByteSize::new(2))));
        let (ran, _) = copied(&fits, &["/DCIM/a.jpg"], deleting());
        assert_eq!(ran.result.unwrap().lines, []);
        holds(&fits, TARGET, b"abc");
        fits.assert_kept();
    }

    #[test]
    fn a_zone_lost_while_its_room_is_asked_keeps_the_old_one() {
        let zone = Arc::new(old().unplugged_at(ZoneCallKind::Facts, the_room_is_asked()));

        let (_, report) = failed(replaced(&zone, Vec::new()).0);

        assert_eq!(report.lines, [failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME)]);
        assert_eq!(zone.acts(), []);
        zone.assert_kept();
    }

    #[test]
    fn a_cancel_before_the_delete_keeps_the_old_one() {
        // As the source gives its first bytes, and at the very last question before the delete.
        for at_the_source in [true, false] {
            let token = CancelToken::new();
            let cancel = token.clone();
            let cancels = move || cancel.cancel();
            let (phone, zone) = if at_the_source {
                (pictures().watching(ZoneCallKind::Open, 1, cancels), old())
            } else {
                (pictures(), old().watching(ZoneCallKind::Facts, the_room_is_asked(), cancels))
            };
            let zone = Arc::new(zone);
            let both = sides(&[], phone).with_server(&zone);

            let ran = both.run_with(&token, &copy_to_server(&BOTH), &answers(deleting()), |_, _| {});

            assert_eq!(cancelled(ran.result).lines, []);
            assert_eq!(zone.acts(), []);
            holds(&zone, TARGET, b"old");
            both.the_phone_is_untouched();
            zone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_after_delete_first_is_said() {
        let token = CancelToken::new();
        let cancel = token.clone();
        let zone = Arc::new(old().watching(ZoneCallKind::Remove, 1, move || cancel.cancel()));
        let both = beside(&zone);

        let ran = both.run_with(&token, &copy_to_server(&BOTH), &answers(deleting()), |_, _| {});

        assert_eq!(cancelled(ran.result).lines, not_written());
        assert_eq!(zone.acts(), [removed(TARGET)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        both.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn a_cancel_while_the_new_one_is_sent_is_said_and_leaves_nothing() {
        let zone = Arc::new(old().stopping_after(2, ZoneError::Cancelled, LeftBehind::TheItem));

        let (result, _) = replaced(&zone, Vec::new());

        assert_eq!(cancelled(result).lines, not_written());
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 2), removed(TARGET)]);
        assert_eq!(listed(&zone), Vec::<String>::new());
        zone.assert_kept();
    }

    #[test]
    fn after_the_delete_every_end_of_the_run_is_said() {
        let refused = || old().stopping_after(0, odd(), LeftBehind::Nothing);

        // Cancelled in the question whether to try again.
        let zone = Arc::new(refused());
        let (result, asked) = replaced(&zone, vec![key(AnswerKey::Cancel)]);
        assert_eq!((cancelled(result).lines, asked), (not_written(), 4));
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 0)]);
        zone.assert_kept();

        // The zone is lost at the first look after the delete, and at the first one of another try.
        let after_the_delete = look_after(&removed(TARGET), &BOTH);
        let again =
            look_after_with(&sent(TARGET, 0), refused(), &BOTH, [deleting(), vec![key(AnswerKey::Retry)]].concat());
        for (zone, then, error) in
            [((old(), after_the_delete), Vec::new()), ((refused(), again), vec![key(AnswerKey::Retry)])]
                .into_iter()
                .flat_map(|((zone, nth), then)| {
                    // One that only fell silent did not go away.
                    let silent = if then.is_empty() { old() } else { refused() };
                    [
                        (zone.unplugged_at(ZoneCallKind::Look, nth), then.clone(), ZoneError::Gone),
                        (silent.failing_at(ZoneCallKind::Look, nth, ZoneError::Silent), then, ZoneError::Silent),
                    ]
                })
        {
            let zone = Arc::new(zone);
            let (_, report) = failed(replaced(&zone, then).0);
            assert_eq!(report.lines, [failed_with(&error, "a.jpg", SERVER_NAME), deleted_first()]);
            zone.assert_kept();
        }
    }

    #[test]
    fn once_a_new_file_was_not_written_each_further_delete_is_asked() {
        // Three old ones, and both questions answered for all. The room the first one gave does not come back.
        let three = || direct(&[(TARGET, b"old"), ("/dst/b.jpg", b"older"), ("/dst/c.jpg", b"oldest")]);
        let phone = || pictures().with_node("/DCIM/c.jpg", file(b"c"));
        let items = ["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/c.jpg"];
        let full = three().stopping_after(0, ZoneError::NoSpace, LeftBehind::Nothing);
        // Its delete is called done, and it is listed on.
        let listed_on = watched(ZoneCallKind::Remove, 1, three, |zone| zone.lose_file(TARGET));
        for (zone, lines) in [
            (Arc::new(full), vec![deleted_first(), failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]),
            (listed_on, vec![still_listed()]),
        ] {
            let both = sides(&[], phone()).with_server(&zone);
            let questions = answers(vec![
                for_all(AnswerKey::Replace),
                for_all(AnswerKey::Replace),
                key(AnswerKey::Skip),
                key(AnswerKey::Skip),
            ]);

            let report = both.run(&copy_to_server(&items), &questions).result.unwrap();

            let skipped = |name| line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, name);
            assert_eq!(report.lines, [lines, vec![skipped("b.jpg"), skipped("c.jpg")]].concat());
            let asked = shown(&questions);
            assert_eq!(asked.iter().map(asks_to_delete).collect::<Vec<_>>(), [false, false, true, true, true]);
            let offers: Vec<bool> = asked[2..].iter().map(|view| view.for_all.is_some()).collect();
            assert_eq!(offers, [true, false, false]);
            holds(&zone, "/dst/b.jpg", b"older");
            holds(&zone, "/dst/c.jpg", b"oldest");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_end_says_whether_the_old_one_is_gone() {
        // The same errors before the delete and after it.
        let no_room = || failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME);
        let before = direct(&[(TARGET, b"1")]).with_facts(|facts| facts.free = Some(ByteSize::new(1)));
        let after = old().stopping_after(0, ZoneError::NoSpace, LeftBehind::Nothing);
        let refused = old().failing(ZoneCallKind::Remove, odd());
        let sent = old().stopping_after(0, odd(), LeftBehind::Nothing);
        // What the phone has is not what was sent.
        let short = ZoneError::Failed { kind: "not-as-sent".to_owned() };
        let not_as_sent = old().stopping_after(2, short.clone(), LeftBehind::TheItem);
        let said = |kind, error: &ZoneError| ReportLine { kind, text: error.text("a.jpg", SERVER_NAME) };
        for (zone, is_asked, lines) in [
            (before, false, vec![no_room()]),
            (after, false, vec![deleted_first(), no_room()]),
            (refused, true, vec![said(LineKind::Skipped, &odd())]),
            (sent, true, vec![deleted_first(), said(LineKind::Failed, &odd())]),
            (not_as_sent, true, vec![deleted_first(), said(LineKind::Failed, &short)]),
        ] {
            let zone = Arc::new(zone);
            let then = if is_asked { vec![key(AnswerKey::Skip)] } else { Vec::new() };

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], [deleting(), then].concat());

            assert_eq!(ran.result.unwrap().lines, lines);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_source_that_goes_after_the_delete_is_said_with_the_old_one() {
        // At the look after the last byte: the plan, the attempt, the one after the questions, and this.
        for (phone, is_lost) in [
            (pictures().unplugged_at(ZoneCallKind::Look, 4), true),
            (pictures().failing_at(ZoneCallKind::Look, 4, ZoneError::PermissionDenied), false),
        ] {
            let zone = Arc::new(old());
            let both = sides(&[], phone).with_server(&zone);
            let then = if is_lost { Vec::new() } else { vec![key(AnswerKey::Skip)] };
            let questions = answers([deleting(), then].concat());

            let ended = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result;

            let report = if is_lost { failed(ended).1 } else { ended.unwrap() };
            assert!(report.lines.contains(&deleted_first()), "{:?}", report.lines);
            assert_eq!(report.lines.len(), 2);
            assert!(report.lines.iter().all(|line| line.kind == LineKind::Failed));
            assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 3), removed(TARGET)]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_new_one_that_cannot_be_read_under_its_name_is_not_counted() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            for other_bytes in [false, true] {
                // As it is opened to be read back.
                let zone = watched(
                    ZoneCallKind::Open,
                    1,
                    move || old().with_leftover_acts(acts),
                    move |zone| {
                        if other_bytes { zone.write_over(TARGET, file(b"abX")) } else { zone.lose_file(TARGET) }
                    },
                );

                let (result, asked) = replaced(&zone, Vec::new());

                let report = result.unwrap();
                assert_eq!(report.lines, [left("a.jpg", TARGET), deleted_first(), changed()], "{acts:?}");
                assert_eq!((report.done, asked), (vec![PathBuf::from("/DCIM/b.jpg")], 3), "no Retry");
                // What lies there is not surely ours: never removed.
                assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 3), sent("/dst/b.jpg", 2)]);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_zone_lost_before_the_new_one_was_read_back_is_unknown() {
        for (is_free, error) in [(true, ZoneError::Gone), (false, ZoneError::Gone), (false, ZoneError::Silent)] {
            let build = if is_free { direct(&[]) } else { old() };
            let zone = Arc::new(build.failing_at(ZoneCallKind::Open, 1, error.clone()));
            let replies = if is_free { Vec::new() } else { deleting() };

            let (ran, _) = copied(&zone, &BOTH, replies);

            let (_, report) = failed(ran.result);
            let unknown = failed_with(&ZoneError::Unconfirmed, "a.jpg", SERVER_NAME);
            let of_the_old = if is_free { Vec::new() } else { vec![not_known()] };
            assert_eq!(report.lines, [vec![unknown, left("a.jpg", TARGET)], of_the_old].concat(), "{error:?}");
            assert_eq!(report.items_done, 0);
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn after_delete_first_an_unplug_names_the_part() {
        let zone = Arc::new(old().stopping_after(2, ZoneError::Gone, LeftBehind::Unknown));

        let (reason, report) = failed(replaced(&zone, Vec::new()).0);

        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(
            report.lines,
            [left("a.jpg", TARGET), failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME), not_known()]
        );
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 2)]);
        zone.assert_kept();
    }

    /// Every byte was sent: it likely lies there.
    #[test]
    fn a_zone_lost_after_the_whole_send_leaves_it_unknown_whether_the_new_one_was_written() {
        let confirmed = confirm(&[("verify", FieldValue::Check(true))]);
        // In the verify, and in the clean-up after one that did not match.
        let verify = (pictures(), old().unplugged_at(ZoneCallKind::Open, 1), true);
        let other = pictures().adding_before(ZoneCallKind::Open, 2, "/DCIM/a.jpg", file(b"abX"));
        let clean_up = (other, old().unplugged_at(ZoneCallKind::Remove, 2), false);
        for (phone, zone, is_lost_in_the_verify) in [verify, clean_up] {
            let zone = Arc::new(zone);
            let both = sides(&[], phone).with_server(&zone);
            let questions = ScriptedQuestions::new([vec![confirmed.clone()], deleting()].concat());

            let (reason, report) = failed(both.run(&copy_to_server(&ONE), &questions).result);

            let ended = if is_lost_in_the_verify {
                failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME)
            } else {
                line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")
            };
            assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
            assert_eq!(report.lines, [left("a.jpg", TARGET), ended, not_known()]);
            both.phone.assert_kept();
            zone.assert_kept();
        }
    }

    /// Two old files in a row at one name: the second is listed on, the first is gone for sure.
    #[test]
    fn a_second_old_one_that_is_listed_on_does_not_hide_that_the_first_went() {
        let build = || old().adding_before(ZoneCallKind::WriteNew, 1, TARGET, file(b"his"));
        let zone = watched(ZoneCallKind::Remove, 2, build, |zone| zone.lose_file(TARGET));

        let (ran, _) = copied(&zone, &ONE, [deleting(), deleting()].concat());

        assert_eq!(ran.result.unwrap().lines, [deleted_first(), still_listed()]);
        zone.assert_kept();
    }

    /// Called done, the look after it refused, and the next try finds it listed still.
    #[test]
    fn an_old_one_found_by_another_try_is_not_said_to_be_gone() {
        let look = look_after(&removed(TARGET), &ONE);
        let build = move || old().failing_at(ZoneCallKind::Look, look, odd());
        let zone = watched(ZoneCallKind::Remove, 1, build, |zone| zone.lose_file(TARGET));

        let (ran, _) = copied(&zone, &ONE, [deleting(), vec![key(AnswerKey::Retry)]].concat());

        assert_eq!(ran.result.unwrap().lines, [still_listed()]);
        assert_eq!(zone.acts(), [removed(TARGET)]);
        zone.assert_kept();
    }

    #[test]
    fn a_lost_delete_writes_nothing() {
        let silent = || Text::new(SourceError::Silent.text());
        for (zone, reason) in [
            (old().losing_the_answer(ZoneCallKind::Remove, 1), silent()),
            (old().unplugged_at(ZoneCallKind::Remove, 1), core_text(OPERATION_ZONE_GONE)),
            (old().failing(ZoneCallKind::Remove, ZoneError::Silent), silent()),
            (old().failing(ZoneCallKind::Remove, ZoneError::Busy), Text::new(SourceError::Busy.text())),
            (old().failing(ZoneCallKind::Remove, ZoneError::Locked), Text::new(SourceError::Locked.text())),
        ] {
            let zone = Arc::new(zone);

            let (said, report) = failed(replaced(&zone, Vec::new()).0);

            assert_eq!(said, reason);
            assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "a.jpg", SERVER_NAME)]);
            assert_eq!(zone.acts(), [removed(TARGET)]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_refused_delete_keeps_the_old_one_and_writes_nothing() {
        let zone = Arc::new(old().failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], [deleting(), vec![key(AnswerKey::Skip)]].concat());

        let text = ZoneError::PermissionDenied.text("a.jpg", SERVER_NAME);
        assert_eq!(ran.result.unwrap().lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(zone.acts(), [removed(TARGET)]);
        holds(&zone, TARGET, b"old");
        zone.assert_kept();
    }

    #[test]
    fn an_old_entry_without_its_file_costs_nothing() {
        // Its delete is called done, and it is listed on; or the zone itself says that it was only said.
        let entry = |acts| direct(&[]).with_leftover(TARGET, file(b"lost")).with_leftover_acts(acts);
        for zone in [
            entry(LeftoverActs::Refused),
            entry(LeftoverActs::Done),
            old().failing(ZoneCallKind::Remove, ZoneError::OnlySaid),
        ] {
            let zone = Arc::new(zone);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], deleting());

            assert_eq!((ran.result.unwrap().lines, asked), (vec![still_listed()], 3));
            assert_eq!(zone.acts(), [removed(TARGET)]);
            assert_eq!(listed(&zone), ["a.jpg"]);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_delete_that_is_only_said_writes_nothing_though_the_name_looks_free() {
        let only_said = || old().failing(ZoneCallKind::Remove, ZoneError::OnlySaid);
        // Gone from the list right after it: its file may lie there.
        let zone =
            watched(ZoneCallKind::Look, look_after(&removed(TARGET), &ONE), only_said, |zone| take(zone, TARGET));

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], deleting());

        assert_eq!(ran.result.unwrap().lines, [still_listed()]);
        assert_eq!(zone.acts(), [removed(TARGET)]);
        zone.forget_cues();
    }

    #[test]
    fn an_old_one_that_changed_after_the_answer_is_asked_about_again() {
        // As the source is read: written over, and replaced by another file.
        let acts: [fn(&MemoryZoneFiles); 2] = [
            |zone| zone.write_over(TARGET, file(b"precious")),
            |zone| {
                take(zone, TARGET);
                zone.write_over(TARGET, file(b"precious"));
            },
        ];
        // The last look before the delete.
        let last = look_after(&removed(TARGET), &ONE) - 1;
        for act in acts {
            let zone = watched(ZoneCallKind::Look, last, old, act);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], [deleting(), vec![key(AnswerKey::Skip)]].concat());

            let skipped = line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg");
            assert_eq!((ran.result.unwrap().lines, asked), (vec![skipped], 4));
            holds(&zone, TARGET, b"precious");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_name_taken_after_the_delete_is_asked_about_and_never_written_over() {
        let comes = |kind, nth| old().adding_before(kind, nth, TARGET, file(b"his"));
        for zone in [comes(ZoneCallKind::Look, look_after(&removed(TARGET), &ONE)), comes(ZoneCallKind::WriteNew, 1)] {
            let zone = Arc::new(zone);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], [deleting(), vec![key(AnswerKey::Skip)]].concat());

            // Not called skipped, which says that nothing was touched.
            let answered = line(LineKind::Failed, REPORT_SKIPPED_ANSWERED, "a.jpg");
            assert_eq!((ran.result.unwrap().lines, asked), (vec![deleted_first(), answered], 4));
            holds(&zone, TARGET, b"his");
            zone.assert_kept();
        }
    }

    /// `/dst/a.jpg` of `zone`, which does not stand alone, is kept by every answer that would touch it, and it is never
    /// asked whether it may be deleted.
    #[track_caller]
    fn never_touched(zone: impl Fn() -> MemoryZoneFiles, said: &ReportLine) {
        for answer in [AnswerKey::Replace, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers] {
            for reply in [key(answer), for_all(answer)] {
                let zone = Arc::new(zone());
                let both = beside(&zone);
                let questions = answers(vec![reply, key(AnswerKey::Skip)]);

                let report = both.run(&copy_to_server(&BOTH), &questions).result.unwrap();

                assert_eq!(&report.lines[0], said, "{answer:?}");
                assert!(!shown(&questions).iter().any(asks_to_delete));
                assert_eq!(zone.acts(), [sent("/dst/b.jpg", 2)], "{answer:?}");
                holds(&zone, TARGET, b"older");
                zone.assert_kept();
            }
        }
    }

    fn older() -> MemoryZoneFiles {
        direct(&[]).with_node(TARGET, dated(b"older", 1_000))
    }

    #[test]
    fn one_of_two_entries_of_one_file_is_never_replaced() {
        never_touched(|| older().with_second_entry(TARGET, "A.JPG"), &company(REPORT_SKIPPED_ONE_FILE, "A.JPG"));
    }

    #[test]
    fn one_of_two_twins_is_never_replaced() {
        let twin = || older().with_twin(TARGET, "a.jpg [2]", file(b"twin"));
        never_touched(twin, &company(REPORT_SKIPPED_TWIN, "a.jpg [2]"));
    }

    #[test]
    fn company_that_comes_after_the_answer_stops_the_replacement() {
        type Comes = fn(&MemoryZoneFiles);
        let rows: [(Comes, ReportLine); 2] = [
            (|zone| zone.add_second_entry(TARGET, "A.JPG"), company(REPORT_SKIPPED_ONE_FILE, "A.JPG")),
            (|zone| zone.add_twin(TARGET, "a.jpg [2]", file(b"twin")), company(REPORT_SKIPPED_TWIN, "a.jpg [2]")),
        ];
        let last = look_after(&removed(TARGET), &ONE) - 1;
        for (act, said) in rows {
            let zone = watched(ZoneCallKind::Look, last, old, act);

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], deleting());

            assert_eq!((ran.result.unwrap().lines, asked), (vec![said], 3));
            assert_eq!(zone.acts(), []);
            assert_eq!(listed(&zone).len(), 2);
            holds(&zone, TARGET, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_announced_entry_is_cleaned_up_or_named() {
        // Stopped before its first byte: an entry without its file, whose delete is called done and takes nothing.
        for error in [ZoneError::Cancelled, odd(), ZoneError::Changed] {
            for behind in [LeftBehind::TheItem, LeftBehind::Nothing] {
                let zone = Arc::new(direct(&[]).stopping_after(0, error.clone(), behind));
                // What lies at the real name stands in the way of another try: none is offered then.
                let retried = error == odd() && behind == LeftBehind::Nothing;

                let replies = if retried { vec![key(AnswerKey::Skip)] } else { Vec::new() };
                let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], replies);

                let report = match ran.result {
                    Ok(report) => report,
                    Err(OperationError::Cancelled { report }) => *report,
                    other => unreachable!("{other:?}"),
                };
                let named = report.lines.contains(&left("a.jpg", TARGET));
                assert_eq!(named, behind == LeftBehind::TheItem, "{error:?}");
                assert_eq!(report.lines.len(), usize::from(named) + usize::from(error != ZoneError::Cancelled));
                assert_eq!(asked, 1 + usize::from(retried), "{error:?}, {behind:?}");
                let removals = zone.acts().into_iter().filter(|act| *act == removed(TARGET)).count();
                assert_eq!(removals, usize::from(named), "never twice");
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_leftover_that_may_stand_for_an_old_file_is_never_deleted() {
        let stopped =
            |bytes| move || direct(&[]).ignoring_case().stopping_after(bytes, ZoneError::Changed, LeftBehind::TheItem);
        let company = |zone: &MemoryZoneFiles| zone.add_second_entry(TARGET, "A.JPG");
        let after_nothing = watched(ZoneCallKind::Remove, 1, stopped(0), company);
        let after_a_part = watched(ZoneCallKind::Remove, 1, stopped(2), company);
        let verified = watched(
            ZoneCallKind::Open,
            1,
            || direct(&[]).ignoring_case(),
            move |zone| {
                zone.write_over(TARGET, file(b"abX"));
                company(zone);
            },
        );
        for (zone, verify, kept) in
            [(after_nothing, false, None), (after_a_part, false, Some(&b"ab"[..])), (verified, true, Some(b"abX"))]
        {
            let both = beside(&zone);
            let questions = ScriptedQuestions::new(vec![confirm(&[("verify", FieldValue::Check(verify))])]);

            let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

            let key = if verify { REPORT_FAILED_VERIFY } else { REPORT_FAILED_CHANGED };
            assert_eq!(report.lines, [left("a.jpg", TARGET), line(LineKind::Failed, key, "a.jpg")]);
            assert_eq!(zone.acts().last(), Some(&removed(TARGET)));
            assert_eq!(listed(&zone).len(), 2);
            assert_eq!(bytes_at(&zone, TARGET).as_deref(), kept);
            zone.assert_kept();
        }
    }

    #[test]
    fn what_stays_under_the_real_name_is_replaced_by_no_later_item() {
        // Two spellings of one name on the zone: the second source lands where the part of the first may be.
        let (composed, parted) = ("r\u{e9}.jpg", "re\u{301}.jpg");
        let from = [composed, parted].map(|name| format!("/DCIM/{name}"));
        let free = || direct(&[]).ignoring_case();
        let stopped = |behind| Arc::new(free().stopping_after(0, ZoneError::Changed, behind));
        let target = format!("/dst/{composed}");
        // Sent whole, and without its file when it is read back.
        let lost = watched(ZoneCallKind::Open, 1, free, move |zone| zone.lose_file(&target));
        for zone in [stopped(LeftBehind::TheItem), stopped(LeftBehind::Unknown), lost] {
            let phone = from.iter().fold(MemoryZoneFiles::new(&[]), |phone, path| phone.with_node(path, file(b"new")));
            let both = sides(&[], phone).with_server(&zone);

            let questions = answers(Vec::new());
            let report = both.run(&copy_to_server(&[&from[0], &from[1]]), &questions).result.unwrap();

            assert_eq!(report.lines.last(), Some(&line(LineKind::Failed, REPORT_FAILED_EXISTS, parted)));
            assert_eq!((report.items_done, questions.questions().len()), (0, 1));
            assert_eq!(listed(&zone).len(), 1);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_verify_mismatch_after_the_delete_removes_the_new_one_and_is_said() {
        let zone = watched(ZoneCallKind::Open, 1, old, |zone| zone.write_over(TARGET, file(b"abX")));
        let both = beside(&zone);
        let verify = confirm(&[("verify", FieldValue::Check(true))]);
        let questions = ScriptedQuestions::new([vec![verify], deleting()].concat());

        let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [deleted_first(), line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")]);
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 3), removed(TARGET)]);
        both.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn a_source_that_changes_while_it_is_sent_is_no_copy() {
        let zone = Arc::new(old());
        let phone = Arc::new_cyclic(|phone: &std::sync::Weak<MemoryZoneFiles>| {
            let phone = std::sync::Weak::clone(phone);
            // The look after the last byte: the plan, the attempt, the one after the questions, and this.
            pictures().watching(ZoneCallKind::Look, 4, move || {
                phone.upgrade().unwrap().write_over("/DCIM/a.jpg", file(b"other"));
            })
        });
        let both = sides(&[], phone).with_server(&zone);

        let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(deleting())).result.unwrap();

        assert_eq!(report.lines, [deleted_first(), changed()]);
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 3), removed(TARGET)]);
        both.phone.assert_kept();
        zone.assert_kept();
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_new_one_is_read_back_before_it_counts() {
        let zone = Arc::new(old());

        let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], deleting());

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(zone.reads(), [PathBuf::from(TARGET)]);
        let calls = zone.calls();
        let at = |call: ZoneCall| calls.iter().position(|other| *other == call).unwrap();
        assert!(at(sent(TARGET, 3)) < at(ZoneCall::Open(TARGET.into())));
        zone.assert_kept();
    }

    #[test]
    fn a_free_name_is_written_once_under_the_real_one() {
        let zone = Arc::new(direct(&[]));

        let (ran, asked) = copied(&zone, &["/DCIM/big.bin"], Vec::new());

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.bytes_done, report.lines), (1, ByteSize::new(BIG as u64), Vec::new()));
        assert_eq!((asked, zone.acts()), (1, vec![sent("/dst/big.bin", BIG as u64)]));
        holds(&zone, "/dst/big.bin", &vec![7; BIG]);
        zone.assert_kept();
    }

    #[test]
    fn delete_the_old_one_then_writes() {
        // Long enough to be read on after its first bytes, and an empty one.
        let big: Vec<u8> = (0..BIG).map(|at| u8::try_from(at % 251).unwrap()).collect();
        for bytes in [&big[..], b"abc", b""] {
            let phone = MemoryZoneFiles::new(&[]).with_node("/DCIM/a.jpg", file(bytes));
            let reader = Arc::new(phone);
            let read = Arc::clone(&reader);
            let zone = old().with_facts(|facts| facts.free = Some(ByteSize::new(BIG as u64)));
            let zone = Arc::new(zone.watching(ZoneCallKind::Remove, 1, move || {
                assert_eq!(read.reads(), [PathBuf::from("/DCIM/a.jpg")], "read before the delete");
            }));
            let both = sides(&[], Arc::clone(&reader)).with_server(&zone);

            let report = both.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(deleting())).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(report.bytes_done, ByteSize::new(bytes.len() as u64));
            assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, bytes.len() as u64)]);
            holds(&zone, TARGET, bytes);
            // The reader of the first bytes is the one of the rest.
            assert_eq!(reader.reads(), [PathBuf::from("/DCIM/a.jpg")]);
            both.the_phone_is_untouched();
            zone.assert_kept();
        }
    }

    #[test]
    fn delete_the_old_one_for_all_is_asked_once() {
        let zone = Arc::new(direct(&[(TARGET, b"old"), ("/dst/b.jpg", b"older")]));

        let (ran, asked) = copied(&zone, &BOTH, vec![for_all(AnswerKey::Replace), for_all(AnswerKey::Replace)]);

        assert_eq!((ran.result.unwrap().items_done, asked), (2, 3));
        holds(&zone, TARGET, b"abc");
        holds(&zone, "/dst/b.jpg", b"de");
        zone.assert_kept();
    }

    #[test]
    fn keep_both_instead_of_the_delete_is_numbered() {
        // Asked to delete, and in the conflict itself.
        for replies in [vec![key(AnswerKey::Replace), key(AnswerKey::KeepBoth)], vec![key(AnswerKey::KeepBoth)]] {
            let zone = Arc::new(old());

            let (ran, _) = copied(&zone, &["/DCIM/a.jpg"], replies);

            assert_eq!(ran.result.unwrap().items_done, 1);
            assert_eq!(zone.acts(), [sent("/dst/a (2).jpg", 3)]);
            holds(&zone, TARGET, b"old");
            holds(&zone, "/dst/a (2).jpg", b"abc");
            zone.assert_kept();
        }
    }

    #[test]
    fn another_try_after_the_delete_finds_the_name_free() {
        let zone = Arc::new(old().stopping_after(0, odd(), LeftBehind::Nothing));

        let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], [deleting(), vec![key(AnswerKey::Retry)]].concat());

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.bytes_done, report.lines), (1, ByteSize::new(3), Vec::new()));
        assert_eq!(asked, 4);
        assert_eq!(zone.acts(), [removed(TARGET), sent(TARGET, 0), sent(TARGET, 3)]);
        holds(&zone, TARGET, b"abc");
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_that_went_after_the_answer_leaves_a_free_name() {
        for (kind, nth) in [(ZoneCallKind::Look, look_after(&removed(TARGET), &ONE) - 1), (ZoneCallKind::Remove, 1)] {
            let zone = watched(kind, nth, old, |zone| take(zone, TARGET));

            let (ran, asked) = copied(&zone, &["/DCIM/a.jpg"], deleting());

            let report = ran.result.unwrap();
            assert_eq!((report.items_done, report.lines, asked), (1, Vec::new(), 3));
            holds(&zone, TARGET, b"abc");
            zone.assert_kept();
        }
    }
}
