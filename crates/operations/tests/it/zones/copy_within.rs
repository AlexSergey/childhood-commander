//! A copy that the phone makes within itself, and the move that is such a copy and then a removal: within one storage
//! and between two. What is asked, the order of the acts, what each stop leaves and says. Every call of every way that
//! fails is in `move_within/sweep.rs`, a copy under a new name in `copy_as.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CoreKey, FieldValue, Kept, LineKind, Location, Metadata, OPERATION_REFUSED_NO_COPY_WITHIN,
    Operation, OperationError, OperationReport, Question, REPORT_DELETED_FIRST, REPORT_DELETED_FIRST_UNKNOWN,
    REPORT_FAILED_CANCELLED, REPORT_FAILED_VERIFY, REPORT_KEPT_ONE_FOLDER, REPORT_LEFT_UNFINISHED,
    REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_TWIN, REPORT_UNKNOWN, ReportLine, TextArg,
    ZoneError, ZoneFacts, conflicts_note, core_text, no_dates_note, zone_note,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind,
};

use super::doubled_folder::refusal;
use super::move_within::{
    B, NEW, OLD, OLDER, S, T, VISIBLE, beside, changed, changing, empty, gone, holds, notes, of_the_phone, replace,
    shown_at, skipped,
};
use super::storages::Storage;
use super::support::{
    PHONE_NAME, SERVER_NAME, copy_of, dated, failed, failed_with, file, move_of, on_phone, sides, the_server,
};
use super::to_phone::{KIB, answers, bytes_at, odd, removed, rename};
use crate::copying::{cancelled, key, line};
use crate::support::{Ran, confirm};

/// The hidden name of the copy at `T`.
const HIDDEN: &str = "/B/.a.jpg.ccpart-1-1";

/// What the phone in memory dates a file of its own with.
const OWN_DATE: u64 = 1_780_272_000;

/// Some blocks, and more than is read for a proof.
const BIG: usize = 200 * KIB;

type Does = fn(Vec<Location>, Location) -> Operation;

/// A copy, and the move of a phone that moves nothing itself.
const BOTH: [Does; 2] = [copy_of, move_of];

/// `zone` copies within itself and moves nothing.
pub(super) fn copying(zone: MemoryZoneFiles) -> MemoryZoneFiles {
    zone.with_facts(|facts| (facts.moves, facts.copies_within) = (false, true))
}

/// Such a phone with `S`, and the empty folder `B`.
fn one(renames: bool) -> MemoryZoneFiles {
    copying(empty(renames)).with_node(S, file(NEW))
}

/// `one` with an old file at `T`.
fn over(renames: bool) -> MemoryZoneFiles {
    one(renames).with_node(T, file(OLDER))
}

pub(super) fn within(from: &str, to: &str) -> ZoneCall {
    ZoneCall::CopyWithin { from: from.into(), to: to.into() }
}

/// The line of a file whose date the copy has not.
pub(super) fn undated(item: &str) -> ReportLine {
    let text = Kept::Partly { lost: vec![Metadata::Modified] }.text(item).unwrap();
    ReportLine { kind: LineKind::KeptPartly, text }
}

/// The line of a part of `item` that may be at `at`.
fn left(item: &str, at: &str) -> ReportLine {
    let mut line = of_the_phone(LineKind::Failed, REPORT_LEFT_UNFINISHED, item);
    line.text = line.text.with("left", TextArg::Path(at.to_owned()));
    line
}

/// `items` copied or moved into `B` of `zone`, the question confirmed, then `replies`.
#[track_caller]
fn ran(zone: &Arc<MemoryZoneFiles>, does: Does, items: &[&str], replies: Vec<ScriptedReply>) -> (Ran, Vec<Question>) {
    let (sides, questions) = (sides(&[], Arc::clone(zone)), answers(replies));
    let items = items.iter().map(|item| on_phone(item)).collect();
    let ran = sides.run(&does(items, on_phone(B)), &questions);
    assert_eq!(questions.refused(), []);
    (ran, questions.questions())
}

/// The report of `S`, and every reply taken.
#[track_caller]
fn report(zone: &Arc<MemoryZoneFiles>, does: Does, replies: Vec<ScriptedReply>) -> OperationReport {
    let wanted = replies.len() + 1;
    let (ran, asked) = ran(zone, does, &[S], replies);
    assert_eq!(asked.len(), wanted, "{:?}", ran.result);
    zone.assert_kept();
    ran.result.unwrap()
}

/// `S` was neither copied nor counted: it is as it was.
#[track_caller]
fn stays(zone: &MemoryZoneFiles, report: &OperationReport) {
    assert_eq!((report.items_done, &report.done), (0, &Vec::new()), "{report:?}");
    holds(zone, S, NEW);
}

/// No byte went through the app: every file that was made the phone made itself.
#[track_caller]
fn no_stream(zone: &MemoryZoneFiles) {
    assert!(!zone.calls().iter().any(|call| matches!(call, ZoneCall::WriteNew { .. })), "{:?}", zone.calls());
}

mod negative {
    use super::*;

    /// `operation` ends so before anything is asked.
    #[track_caller]
    fn refused_unasked(zone: MemoryZoneFiles, operation: &Operation) -> OperationError {
        let sides = sides(&[], zone);
        let questions = ScriptedQuestions::new(Vec::new());
        let ended = sides.run(operation, &questions).result.unwrap_err();
        assert_eq!(questions.questions(), []);
        sides.the_phone_is_untouched();
        ended
    }

    #[test]
    fn a_copy_within_that_cannot_be_is_refused_before_the_question() {
        for renames in [true, false] {
            for does in BOTH {
                let zone = one(renames).with_facts(|facts| facts.copies_within = false);
                let ended = refused_unasked(zone, &does(vec![on_phone(S)], on_phone(B)));
                let zone = TextArg::Text(PHONE_NAME.to_owned());
                let reason = core_text(OPERATION_REFUSED_NO_COPY_WITHIN).with("zone", zone);
                assert_eq!(ended, OperationError::Refused { reason });
            }
        }
    }

    #[test]
    fn one_file_by_two_paths_is_never_replaced_by_itself() {
        for renames in [true, false] {
            for does in BOTH {
                let zone = || one(renames).with_second_entry("/A", "a");
                for item in [S, "/A"] {
                    let operation = does(vec![on_phone(item)], on_phone("/a"));
                    let reason = refusal("a", "A");
                    assert_eq!(refused_unasked(zone(), &operation), OperationError::Refused { reason });
                }
            }
        }
    }

    #[test]
    fn an_item_found_under_another_name_than_the_panel_showed_is_skipped_and_not_asked_about() {
        for does in BOTH {
            let zone = Arc::new(one(true).ignoring_case().with_node("/A/b.jpg", file(b"b")));
            let (ran, asked) = ran(&zone, does, &["/A/A.JPG", "/A/b.jpg"], Vec::new());
            let report = ran.result.unwrap();
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "A.JPG"), undated("b.jpg")]);
            assert!(!format!("{asked:?}").contains("A.JPG"), "{asked:?}");
            assert_eq!(bytes_at(&zone, "/B/b.jpg").as_deref(), Some(&b"b"[..]));
        }
    }

    #[test]
    fn a_source_without_its_file_never_costs_the_last_copy() {
        use LeftoverActs::{Done, Refused};
        for does in BOTH {
            for renames in [true, false] {
                let mut ways = vec![replace(renames), vec![key(AnswerKey::KeepBoth)]];
                if renames {
                    ways.push(vec![key(AnswerKey::RenameExisting)]);
                }
                for replies in ways {
                    for (bytes, acts) in [(NEW, Refused), (NEW, Done), (&b""[..], Refused)] {
                        let zone = copying(empty(renames)).with_node(T, file(OLDER)).with_leftover(S, file(bytes));
                        let zone = Arc::new(zone.with_leftover_acts(acts));
                        let is_asked = acts == Refused;
                        let replies = [replies.clone(), vec![key(AnswerKey::Skip); usize::from(is_asked)]].concat();

                        let report = report(&zone, does, replies);

                        assert_eq!((report.items_done, report.lines.len()), (0, 1), "{:?}", report.lines);
                        assert!(is_asked || report.lines == [changed("a.jpg")], "{:?}", report.lines);
                        assert_eq!(zone.acts(), [], "{renames} {acts:?}");
                        holds(&zone, T, OLDER);
                    }
                }
            }
        }
    }

    #[test]
    fn an_old_one_that_does_not_stand_alone_is_never_replaced() {
        type Company = (fn(&MemoryZoneFiles), CoreKey, &'static str);
        let companies: [Company; 2] = [
            (|zone| zone.add_second_entry(T, "A.JPG"), REPORT_SKIPPED_ONE_FILE, "A.JPG"),
            (|zone| zone.add_twin(T, "a (2).jpg", file(b"twin")), REPORT_SKIPPED_TWIN, "a (2).jpg"),
        ];
        for does in BOTH {
            for renames in [true, false] {
                for (add, key_of_line, other) in companies {
                    let skipped = [beside(LineKind::Skipped, key_of_line, "a.jpg", other)];
                    let zone = Arc::new(over(renames));
                    add(&zone);
                    let first = report(&zone, does, vec![key(AnswerKey::Replace)]);
                    assert_eq!((&first.lines[..], zone.acts()), (&skipped[..], Vec::new()));

                    // Or it gets one after the question, as the source is read.
                    let zone = changing(ZoneCallKind::Open, 1, over(renames), add);
                    let late = report(&zone, does, replace(renames));
                    assert_eq!(late.lines, skipped);
                    stays(&zone, &late);
                    holds(&zone, T, OLDER);
                    assert_eq!(bytes_at(&zone, HIDDEN), None, "what was copied went again");
                }
            }
        }
    }

    #[test]
    fn a_cancelled_copy_within_leaves_nothing() {
        for does in BOTH {
            for (renames, over_one) in [(true, false), (true, true), (false, false), (false, true)] {
                let big = vec![7; BIG];
                let room = |facts: &mut ZoneFacts| facts.free = Some(ByteSize::new(1 << 20));
                let zone = copying(empty(renames)).with_node(S, file(&big)).with_facts(room);
                let zone = Arc::new(if over_one { zone.with_node(T, file(OLDER)) } else { zone });
                let sides = sides(&[], Arc::clone(&zone));
                let replies = if over_one { replace(renames) } else { Vec::new() };

                let ran = sides.run_told(&does(vec![on_phone(S)], on_phone(B)), &answers(replies), |told, token| {
                    if told.bytes_done.get() > 0 {
                        token.cancel();
                    }
                });

                let report = cancelled(ran.result);
                let deleted = over_one && !renames;
                let lines =
                    [REPORT_DELETED_FIRST, REPORT_FAILED_CANCELLED].map(|key| line(LineKind::Failed, key, "a.jpg"));
                assert_eq!(report.lines, if deleted { lines.to_vec() } else { Vec::new() });
                assert_eq!((report.items_done, report.bytes_done.get()), (0, 0));
                holds(&zone, S, &big);
                assert_eq!(bytes_at(&zone, T), (over_one && renames).then(|| OLDER.to_vec()));
                assert_eq!(bytes_at(&zone, HIDDEN), None);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn an_unplug_in_a_copy_within_names_the_part() {
        for does in BOTH {
            for (renames, over_one) in [(true, false), (true, true), (false, false), (false, true)] {
                let zone = if over_one { over(renames) } else { one(renames) };
                let zone = Arc::new(zone.stopping_after(2, ZoneError::Gone, LeftBehind::Unknown));
                let replies = if over_one { replace(renames) } else { Vec::new() };

                let (reason, report) = failed(ran(&zone, does, &[S], replies).0.result);

                let part = if renames { HIDDEN } else { T };
                assert_eq!(reason, gone());
                assert!(report.lines.contains(&left("a.jpg", part)), "{:?}", report.lines);
                let deleted = line(LineKind::Failed, REPORT_DELETED_FIRST_UNKNOWN, "a.jpg");
                assert_eq!(report.lines.contains(&deleted), over_one && !renames, "{:?}", report.lines);
                stays(&zone, &report);
                if over_one && renames {
                    holds(&zone, T, OLDER);
                }
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_copy_within_never_deletes_what_may_stand_for_an_old_file() {
        for does in BOTH {
            for renames in [true, false] {
                let part = if renames { HIDDEN } else { T };
                for bytes in [0, 2] {
                    let build = one(renames).ignoring_case();
                    let build = build.stopping_after(bytes, ZoneError::Changed, LeftBehind::TheItem);
                    // Another case of its name comes before the clean-up.
                    let add: fn(&MemoryZoneFiles) = if renames {
                        |zone| zone.add_second_entry(HIDDEN, ".A.JPG.ccpart-1-1")
                    } else {
                        |zone| zone.add_second_entry(T, "A.JPG")
                    };
                    let zone = changing(ZoneCallKind::Remove, 1, build, add);

                    let report = report(&zone, does, Vec::new());

                    assert_eq!(report.lines, [left("a.jpg", part), changed("a.jpg")], "{renames} {bytes}");
                    assert_eq!(zone.acts().last(), Some(&removed(part)));
                    assert_eq!(bytes_at(&zone, part), (bytes > 0).then(|| NEW[..2].to_vec()));
                    stays(&zone, &report);
                }
            }
        }
    }

    #[test]
    fn what_may_be_left_is_named_and_its_name_taken_by_nobody() {
        for does in BOTH {
            for renames in [true, false] {
                let zone = one(renames).with_node("/C/a.jpg", file(b"later"));
                let zone = Arc::new(zone.stopping_after(2, odd(), LeftBehind::Unknown));
                let (ran, _) = ran(&zone, does, &[S, "/C/a.jpg"], vec![key(AnswerKey::Skip)]);
                let part = if renames { HIDDEN } else { T };
                let lines = ran.result.unwrap().lines;
                assert_eq!(lines[0], left("a.jpg", part));
                assert_eq!(bytes_at(&zone, part), Some(NEW[..2].to_vec()), "it is neither removed nor written over");
                holds(&zone, S, NEW);
            }
        }
    }

    #[test]
    fn a_copy_whose_answer_is_lost_is_neither_counted_nor_removed() {
        for does in BOTH {
            for (renames, over_one) in [(true, true), (false, true), (true, false), (false, false)] {
                let zone = if over_one { over(renames) } else { one(renames) };
                let zone = Arc::new(zone.losing_the_answer(ZoneCallKind::CopyWithin, 1));
                let replies = if over_one { replace(renames) } else { Vec::new() };
                let (_, report) = failed(ran(&zone, does, &[S], replies).0.result);
                let part = if renames { HIDDEN } else { T };
                assert!(report.lines.contains(&left("a.jpg", part)), "{:?}", report.lines);
                stays(&zone, &report);
                holds(&zone, part, NEW);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_verify_mismatch_removes_the_copy_and_keeps_the_source() {
        for does in BOTH {
            for renames in [true, false] {
                let part = if renames { HIDDEN } else { T };
                // The proof of the source, then both sides whole: the copy is the third.
                let write: fn(&MemoryZoneFiles) = if renames {
                    |zone| zone.write_over(HIDDEN, dated(b"neX", OWN_DATE))
                } else {
                    |zone| zone.write_over(T, dated(b"neX", OWN_DATE))
                };
                let zone = changing(ZoneCallKind::Open, 2, one(renames), write);
                let sides = sides(&[], Arc::clone(&zone));
                let questions = ScriptedQuestions::new(vec![confirm(&[("verify", FieldValue::Check(true))])]);

                let report = sides.run(&does(vec![on_phone(S)], on_phone(B)), &questions).result.unwrap();

                assert!(report.lines.contains(&line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")));
                stays(&zone, &report);
                assert!(zone.calls().contains(&ZoneCall::Open(part.into())), "it is read over the cable");
                assert_eq!(bytes_at(&zone, T).filter(|_| renames), None);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_copy_that_is_not_read_in_its_place_is_not_counted() {
        for does in BOTH {
            for renames in [true, false] {
                let build = one(renames).with_leftover_acts(LeftoverActs::Done);
                // Right after it was made, or after it got its name.
                let zone = changing(ZoneCallKind::Open, 2, build, |zone| zone.lose_file(T));
                let (ran, _) = ran(&zone, does, &[S], Vec::new());
                let report = ran.result.unwrap();
                assert!(report.lines.contains(&changed("a.jpg")), "{:?}", report.lines);
                stays(&zone, &report);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_replacing_copy_renamed_in_the_list_alone_removes_nothing() {
        for does in BOTH {
            // The old one's rename, then the new one's.
            for nth in [1, 2] {
                let zone = Arc::new(over(true).changing_the_list_alone(ZoneCallKind::Rename, nth));
                let report = report(&zone, does, replace(true));
                stays(&zone, &report);
                let old = [T, VISIBLE].iter().any(|at| bytes_at(&zone, at).as_deref() == Some(OLDER));
                assert!(old, "{nth}: {:?}", zone.files());
                assert!(nth == 1 || report.lines.contains(&shown_at(VISIBLE)), "{:?}", report.lines);
                assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::Remove(at) if at != Path::new(HIDDEN))));
            }
        }
    }

    #[test]
    fn a_removal_of_the_old_one_that_is_only_said_names_the_hidden_one_alone() {
        let zone = Arc::new(over(true).failing(ZoneCallKind::Remove, ZoneError::OnlySaid));
        let report = report(&zone, copy_of, replace(true));
        let unknown = of_the_phone(LineKind::Failed, REPORT_UNKNOWN, ".a.jpg.ccold-1-1");
        assert_eq!((report.items_done, &report.lines[..]), (1, &[unknown, undated("a.jpg")][..]));
        holds(&zone, T, NEW);
        holds(&zone, OLD, OLDER);
    }

    #[test]
    fn a_refused_copy_is_tried_again_only_when_the_user_says_so() {
        for (answer, done) in [(AnswerKey::Retry, 1), (AnswerKey::Skip, 0)] {
            let zone = Arc::new(one(true).failing(ZoneCallKind::CopyWithin, odd()));
            let report = report(&zone, copy_of, vec![key(answer)]);
            assert_eq!(report.items_done, done);
            assert_eq!(zone.acts().iter().filter(|act| **act == within(S, HIDDEN)).count() as u64, 1 + done);
            assert_eq!(report.lines, [if done == 1 { undated("a.jpg") } else { skipped(&odd(), "a.jpg") }]);
        }
    }

    #[test]
    fn a_source_written_to_after_its_copy_is_kept() {
        for renames in [true, false] {
            // Its removal is the first act but the copy and its name.
            let zone = changing(ZoneCallKind::Remove, 1, one(renames), |zone| zone.write_over(S, file(b"another")));
            let (ran, _) = ran(&zone, move_of, &[S], Vec::new());
            let report = ran.result.unwrap();
            assert_eq!(report.items_done, 0);
            holds(&zone, S, b"another");
            holds(&zone, T, NEW);
            zone.assert_kept();
        }
    }

    #[test]
    fn an_emptied_folder_that_may_be_one_with_another_stays() {
        let zone = copying(empty(true)).with_node("/A/trip/a", file(b"a"));
        let zone = Arc::new(zone.with_twin("/A/trip", "trip (2)", MemoryNode::Folder));
        zone.write_over("/A/trip (2)/his", file(b"his"));

        let (ran, _) = ran(&zone, move_of, &["/A/trip"], Vec::new());

        let report = ran.result.unwrap();
        let kept = beside(LineKind::Skipped, REPORT_KEPT_ONE_FOLDER, "trip", "trip (2)");
        assert_eq!((report.items_done, report.lines), (0, vec![undated("a"), kept]));
        assert!(!zone.acts().contains(&removed("/A/trip")));
        holds(&zone, "/B/trip/a", b"a");
    }

    #[test]
    fn a_refusal_of_the_phone_before_the_second_storage_gets_it_moves_nothing() {
        let phone = Arc::new(storages().failing(ZoneCallKind::CopyWithin, ZoneError::NoSpace));
        let (ran, _) = between(&phone, move_of, &["/a.jpg"], Vec::new());
        let report = ran.result.unwrap();
        assert_eq!(report.lines, [failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]);
        holds(&phone, "/1/a.jpg", NEW);
        assert_eq!(phone.acts().len(), 1);
    }
}

/// A phone of two storages, `/1` with `a.jpg` and the folder `trip`, `/2` with the empty folder `dst`. It moves its
/// items itself, within a storage.
fn storages() -> MemoryZoneFiles {
    let zone = MemoryZoneFiles::new(&[]).with_node("/1/a.jpg", file(NEW)).with_node("/1/trip/x", file(b"x"));
    zone.with_node("/2/dst", MemoryNode::Folder).with_facts(|facts| {
        facts.device = Some("one".to_owned());
        (facts.moves, facts.copies_within) = (true, true);
    })
}

/// `items` of the first storage of `phone` into `dst` of the second.
#[track_caller]
fn between(
    phone: &Arc<MemoryZoneFiles>,
    does: Does,
    items: &[&str],
    replies: Vec<ScriptedReply>,
) -> (Ran, Vec<Question>) {
    let sides = sides(&[], Arc::clone(phone)).through(Storage::new(phone, "/1"));
    let sides = sides.server_through(Storage::new(phone, "/2"));
    let questions = answers(replies);
    let to = Location { zone: the_server(), path: PathBuf::from("/dst") };
    let ran = sides.run(&does(items.iter().map(|item| on_phone(item)).collect(), to), &questions);
    assert_eq!(questions.refused(), []);
    phone.assert_kept();
    (ran, questions.questions())
}

mod positive {
    use super::*;

    #[test]
    fn a_copy_is_made_hidden_then_named_or_at_once() {
        for (renames, acts) in [(true, vec![within(S, HIDDEN), rename(HIDDEN, T)]), (false, vec![within(S, T)])] {
            let zone = Arc::new(one(renames));
            let report = report(&zone, copy_of, Vec::new());
            assert_eq!((report.items_done, report.bytes_done.get()), (1, 3));
            assert_eq!(report.done, [PathBuf::from(S)]);
            assert_eq!(zone.acts(), acts);
            holds(&zone, S, NEW);
            holds(&zone, T, NEW);
            no_stream(&zone);
        }
    }

    #[test]
    fn the_lost_date_is_a_line() {
        for does in BOTH {
            for renames in [true, false] {
                let none = MemoryNode::File { bytes: b"n".to_vec(), modified: None, protected: None };
                let zone = Arc::new(one(renames).with_node("/A/none", none));
                let (ran, asked) = ran(&zone, does, &[S, "/A/none"], Vec::new());
                assert_eq!(ran.result.unwrap().lines, [undated("a.jpg")]);
                // It is known before, so the question says it.
                assert_eq!(notes(&asked[0]), [zone_note(PHONE_NAME), no_dates_note(PHONE_NAME)]);
            }
        }
    }

    #[test]
    fn each_answer_to_a_conflict_keeps_what_it_says() {
        for does in BOTH {
            for renames in [true, false] {
                let zone = Arc::new(over(renames));
                let (ran, asked) = ran(&zone, does, &[S], replace(renames));
                assert_eq!(ran.result.unwrap().items_done, 1);
                assert!(notes(&asked[0]).contains(&conflicts_note(1)));
                holds(&zone, T, NEW);
                let files = zone.files().keys().filter(|path| path.starts_with(B)).count();
                assert_eq!(files, 2, "the folder and the file: {:?}", zone.files());

                let zone = Arc::new(over(renames));
                assert_eq!(report(&zone, does, vec![key(AnswerKey::KeepBoth)]).items_done, 1);
                holds(&zone, T, OLDER);
                holds(&zone, VISIBLE, NEW);
            }
            let zone = Arc::new(over(true));
            assert_eq!(report(&zone, does, vec![key(AnswerKey::RenameExisting)]).items_done, 1);
            holds(&zone, T, NEW);
            holds(&zone, VISIBLE, OLDER);
        }
    }

    #[test]
    fn an_old_one_goes_first_only_where_nothing_is_renamed() {
        let zone = Arc::new(over(false));
        report(&zone, copy_of, replace(false));
        assert_eq!(zone.acts(), [removed(T), within(S, T)]);
        let zone = Arc::new(over(true));
        report(&zone, copy_of, replace(true));
        assert_eq!(zone.acts(), [within(S, HIDDEN), rename(T, OLD), rename(HIDDEN, T), removed(OLD)]);
    }

    #[test]
    fn an_empty_file_and_an_empty_folder_are_copied() {
        for does in BOTH {
            let zone = copying(empty(true)).with_node("/A/in/none", MemoryNode::Folder);
            let zone = Arc::new(zone.with_node("/A/in/empty", file(b"")));
            let (ran, _) = ran(&zone, does, &["/A/in"], Vec::new());
            assert_eq!(ran.result.unwrap().items_done, 1);
            holds(&zone, "/B/in/empty", b"");
            assert!(zone.files().contains_key(Path::new("/B/in/none")));
        }
    }

    #[test]
    fn copies_a_tree_into_a_folder_of_its_name() {
        let zone = copying(empty(true))
            .with_node("/A/trip/a", file(b"a"))
            .with_node("/A/trip/in/b", file(b"b"))
            .with_node("/B/trip/his", file(b"his"));
        let zone = Arc::new(zone);
        let (ran, asked) = ran(&zone, copy_of, &["/A/trip"], Vec::new());
        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines, asked.len()), (1, vec![undated("a"), undated("b")], 1));
        for (path, bytes) in [("/B/trip/a", &b"a"[..]), ("/B/trip/in/b", b"b"), ("/B/trip/his", b"his")] {
            holds(&zone, path, bytes);
        }
        holds(&zone, "/A/trip/in/b", b"b");
        no_stream(&zone);
    }

    #[test]
    fn bytes_never_stream_between_two_storages() {
        for (does, is_move) in [(copy_of as Does, false), (move_of, true)] {
            let phone = Arc::new(storages());

            let (ran, _) = between(&phone, does, &["/a.jpg", "/trip"], Vec::new());

            let report = ran.result.unwrap();
            assert_eq!((report.items_done, &report.lines), (2, &vec![undated("a.jpg"), undated("x")]));
            no_stream(&phone);
            assert!(phone.acts().iter().all(|act| !matches!(act, ZoneCall::MoveTo { .. })));
            // Each read is of a proof: the source's before, the copy's in its place, and once more before a removal.
            let reads = phone.reads().into_iter().filter(|path| path.ends_with("a.jpg")).collect::<Vec<_>>();
            let copy = PathBuf::from("/2/dst/a.jpg");
            let wanted = if is_move { vec![copy.clone(); 2] } else { vec![copy.clone()] };
            assert_eq!(reads, [vec![PathBuf::from("/1/a.jpg")], wanted].concat());
            holds(&phone, "/2/dst/a.jpg", NEW);
            holds(&phone, "/2/dst/trip/x", b"x");
            assert_eq!(bytes_at(&phone, "/1/a.jpg").is_none(), is_move);
        }
    }

    #[test]
    fn moves_between_two_storages_after_the_check() {
        let phone = Arc::new(storages());
        let (ran, _) = between(&phone, move_of, &["/a.jpg"], Vec::new());
        assert_eq!(ran.result.unwrap().done, [PathBuf::from("/a.jpg")]);
        let hidden = "/2/dst/.a.jpg.ccpart-1-1";
        let acts = [within("/1/a.jpg", hidden), rename(hidden, "/2/dst/a.jpg"), removed("/1/a.jpg")];
        assert_eq!(phone.acts(), acts);
        // The copy is read in its place right before the source goes.
        let calls = phone.calls();
        let at = calls.iter().position(|call| *call == acts[2]).unwrap();
        let read = calls[..at].iter().rposition(|call| *call == ZoneCall::Open("/2/dst/a.jpg".into())).unwrap();
        assert!(calls[..read].contains(&acts[1]));
        let look = ZoneCall::Look("/1/a.jpg".into());
        assert_eq!(calls[read + 1..at], [look], "only the source is looked at between");
    }
}
